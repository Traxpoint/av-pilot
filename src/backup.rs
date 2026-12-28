//! Komplett-Sicherung des Datenverzeichnisses und Absicherung von App-Updates.
//!
//! - **Komplett-Sicherung** (`data/backups/*.avpbak`): alle Daten aus `DATA_DIR`
//!   (Benutzer, Verbindungen, Tresore, Schlüssel, CA, Geräte-Inventar, Monitoring-
//!   Verlauf, Firmware, optional App-Log) in einer Datei. SQLite-Datenbanken werden
//!   per `VACUUM INTO` als stimmige Momentaufnahme im laufenden Betrieb gesichert.
//! - **Format**: `AVPILOT-BACKUP 1\n` + eine Zeile JSON-Kopf + tar.gz. Mit Passphrase
//!   ist der tar.gz-Teil in Blöcken von 1 MiB mit AES-256-GCM verschlüsselt
//!   (STREAM-Konstruktion: Nonce = 7 Byte Präfix + Blockzähler + Schluss-Kennung,
//!   Kopfzeile als AAD jedes Blocks; abgeschnittene oder vertauschte Blöcke fallen auf).
//!   Schlüssel = PBKDF2-HMAC-SHA256 (600 000 Runden) aus der Passphrase.
//! - **Automatische Sicherung beim Update**: Beim Start vergleicht [`on_startup`]
//!   die Version in `data/app-version.json` mit der laufenden Version. Weicht sie ab,
//!   sichert die App den alten Stand, bevor irgendein Modul Daten migriert
//!   (`BACKUP_AUTO=off` schaltet ab, `BACKUP_KEEP` automatische Stände bleiben).
//! - **Wiederherstellung**: Die Sicherung wird vollständig geprüft und nach
//!   `data/.restore-staging` entpackt, danach startet die App sich selbst neu (`exec`)
//!   und tauscht beim Start die Daten aus, bevor sie irgendetwas lädt. Was nicht in
//!   der Sicherung enthalten ist (z. B. App-Log, Firmware), bleibt unverändert.

use std::fs;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::rng::OsRng;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use axum::extract::{Path as AxPath, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::state::AppState;

const MAGIC: &[u8] = b"AVPILOT-BACKUP 1\n";
const FORMAT: &str = "avpilot-backup";
pub const EXT: &str = ".avpbak";
const DIR: &str = "backups";
const STAGING: &str = ".restore-staging";
const PENDING: &str = ".restore-pending.json";
const OLD: &str = ".restore-old";
/// Marke in `.restore-old`: alle alten Einträge sind beiseitegelegt.
const OLD_DONE: &str = ".alt-vollstaendig";
const VERSION_FILE: &str = "app-version.json";
const LAST_RESTORE: &str = "last-restore.json";
const CHUNK: usize = 1 << 20;
const KDF_ITER: u32 = 600_000;
const MAX_HEADER: usize = 64 * 1024;
/// Sicherheitsabstand beim Platz-Check (Bytes).
const SPACE_MARGIN: u64 = 64 * 1024 * 1024;
/// Obergrenze für hochgeladene Sicherungen.
pub const UPLOAD_MAX: u64 = 32 * 1024 * 1024 * 1024;
/// Mindestlänge der Passphrase.
const MIN_PASS: usize = 8;

/// SQLite-Datenbanken, die als Momentaufnahme gesichert werden (relativ zu DATA_DIR).
const SQLITE_DBS: &[&str] = &[
    "monitoring.db",
    "devices/inventory.db",
    crate::manuals::DB_FILE,
];

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn stamp() -> String {
    let f = time::macros::format_description!("[year][month][day]-[hour][minute][second]");
    time::OffsetDateTime::now_utc()
        .format(&f)
        .unwrap_or_else(|_| now_epoch().to_string())
}

/// Version "a.b.c" als vergleichbares Tupel (fehlende/ungültige Teile = 0).
pub fn parse_version(v: &str) -> (u64, u64, u64) {
    let mut it = v
        .trim()
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .map(|p| p.parse::<u64>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

// ---------------------------------------------------------------------------
// Kopf und Optionen
// ---------------------------------------------------------------------------

/// Was eine Sicherung enthält (der Rest von DATA_DIR ist immer dabei).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Includes {
    /// Monitoring-Verlauf (monitoring.db: Messwerte, Traps, Alarme)
    pub history: bool,
    /// Firmware-Ablage (firmware/)
    pub firmware: bool,
    /// App-Log (logs/)
    pub logs: bool,
    /// Handbücher/Datenblätter (manuals/). Ohne sie bleiben die Einträge in manuals.db,
    /// die Verweise auf die Dateien werden in der Sicherung aber getrennt.
    #[serde(default)]
    pub manuals: bool,
}

impl Default for Includes {
    fn default() -> Self {
        Includes {
            history: true,
            firmware: true,
            logs: false,
            manuals: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Kdf {
    pub alg: String,
    pub iter: u32,
    pub salt: String,
    pub nonce_prefix: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Header {
    pub format: String,
    /// Version, die die Sicherung geschrieben hat
    pub app_version: String,
    /// Version, mit der die gesicherten Daten zuletzt geschrieben wurden (None = vor 1.53)
    #[serde(default)]
    pub data_version: Option<String>,
    pub created_at: i64,
    /// manual | auto | pre-restore
    pub kind: String,
    #[serde(default)]
    pub note: String,
    pub includes: Includes,
    pub files: u64,
    pub data_bytes: u64,
    #[serde(default)]
    pub kdf: Option<Kdf>,
}

impl Header {
    pub fn encrypted(&self) -> bool {
        self.kdf.is_some()
    }
    /// Für den Versionsvergleich beim Einspielen: Stand der Daten, sonst Schreiber-Version.
    pub fn effective_data_version(&self) -> &str {
        self.data_version.as_deref().unwrap_or(&self.app_version)
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

// ---------------------------------------------------------------------------
// Verschlüsselung (STREAM, 1-MiB-Blöcke)
// ---------------------------------------------------------------------------

fn nonce(prefix: &[u8; 7], counter: u32, last: bool) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..7].copy_from_slice(prefix);
    n[7..11].copy_from_slice(&counter.to_be_bytes());
    n[11] = last as u8;
    n
}

struct EncWriter<W: Write> {
    inner: W,
    cipher: Aes256Gcm,
    prefix: [u8; 7],
    aad: Vec<u8>,
    counter: u32,
    buf: Vec<u8>,
}

impl<W: Write> EncWriter<W> {
    fn new(inner: W, key: &[u8; 32], prefix: [u8; 7], aad: Vec<u8>) -> Self {
        EncWriter {
            inner,
            cipher: Aes256Gcm::new(key.into()),
            prefix,
            aad,
            counter: 0,
            buf: Vec::with_capacity(CHUNK),
        }
    }

    fn seal(&mut self, last: bool) -> io::Result<()> {
        let n = nonce(&self.prefix, self.counter, last);
        let ct = self
            .cipher
            .encrypt(
                crate::vault::nonce_of(&n),
                Payload {
                    msg: &self.buf,
                    aad: &self.aad,
                },
            )
            .map_err(|_| io::Error::other("Verschlüsselung fehlgeschlagen"))?;
        self.inner.write_all(&[last as u8])?;
        self.inner.write_all(&(ct.len() as u32).to_be_bytes())?;
        self.inner.write_all(&ct)?;
        self.buf.clear();
        self.counter = self
            .counter
            .checked_add(1)
            .ok_or_else(|| io::Error::other("Sicherung zu groß"))?;
        Ok(())
    }

    fn finish(mut self) -> io::Result<W> {
        self.seal(true)?;
        self.inner.flush()?;
        Ok(self.inner)
    }
}

impl<W: Write> Write for EncWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let room = CHUNK - self.buf.len();
        let n = room.min(data.len());
        self.buf.extend_from_slice(&data[..n]);
        if self.buf.len() == CHUNK {
            self.seal(false)?;
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct DecReader<R: Read> {
    inner: R,
    cipher: Aes256Gcm,
    prefix: [u8; 7],
    aad: Vec<u8>,
    counter: u32,
    plain: Vec<u8>,
    pos: usize,
    done: bool,
}

fn bad_data(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

impl<R: Read> DecReader<R> {
    fn next_block(&mut self) -> io::Result<()> {
        let mut head = [0u8; 5];
        match self.inner.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(bad_data(
                    "Sicherung ist abgeschnitten (unvollständige Datei)",
                ))
            }
            Err(e) => return Err(e),
        }
        let last = match head[0] {
            0 => false,
            1 => true,
            _ => return Err(bad_data("Sicherung ist beschädigt")),
        };
        let len = u32::from_be_bytes([head[1], head[2], head[3], head[4]]) as usize;
        if !(16..=CHUNK + 16).contains(&len) {
            return Err(bad_data("Sicherung ist beschädigt"));
        }
        let mut ct = vec![0u8; len];
        self.inner
            .read_exact(&mut ct)
            .map_err(|_| bad_data("Sicherung ist abgeschnitten (unvollständige Datei)"))?;
        let n = nonce(&self.prefix, self.counter, last);
        self.plain = self
            .cipher
            .decrypt(
                crate::vault::nonce_of(&n),
                Payload {
                    msg: &ct,
                    aad: &self.aad,
                },
            )
            .map_err(|_| {
                bad_data(if self.counter == 0 {
                    "Falsche Passphrase oder beschädigte Sicherung"
                } else {
                    "Sicherung ist beschädigt"
                })
            })?;
        self.pos = 0;
        self.counter = self.counter.wrapping_add(1);
        if last {
            self.done = true;
            let mut extra = [0u8; 1];
            if self.inner.read(&mut extra)? != 0 {
                return Err(bad_data("Sicherung enthält unerwartete Daten am Ende"));
            }
        }
        Ok(())
    }
}

impl<R: Read> Read for DecReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.pos >= self.plain.len() {
            if self.done {
                return Ok(0);
            }
            self.next_block()?;
        }
        let n = (self.plain.len() - self.pos).min(out.len());
        out[..n].copy_from_slice(&self.plain[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

enum Sink {
    Plain(BufWriter<fs::File>),
    Enc(Box<EncWriter<BufWriter<fs::File>>>),
}

impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            Sink::Plain(w) => w.write(b),
            Sink::Enc(w) => w.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Sink::Plain(w) => w.flush(),
            Sink::Enc(w) => w.flush(),
        }
    }
}

impl Sink {
    fn finish(self) -> io::Result<fs::File> {
        let w = match self {
            Sink::Plain(w) => w,
            Sink::Enc(w) => w.finish()?,
        };
        w.into_inner().map_err(|e| e.into_error())
    }
}

enum Source {
    Plain(BufReader<fs::File>),
    Enc(Box<DecReader<BufReader<fs::File>>>),
}

impl Read for Source {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self {
            Source::Plain(r) => r.read(b),
            Source::Enc(r) => r.read(b),
        }
    }
}

impl Source {
    /// Prüft, dass der Datenstrom vollständig ist (letzter Block gelesen).
    fn finish_check(&mut self) -> io::Result<()> {
        io::copy(self, &mut io::sink())?;
        match self {
            Source::Enc(r) if !r.done => Err(bad_data("Sicherung ist abgeschnitten")),
            _ => Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------
// Dateien sammeln
// ---------------------------------------------------------------------------

/// Top-Level-Einträge, die nie in eine Sicherung gehören.
fn always_skip(top: &str) -> bool {
    matches!(top, DIR | STAGING | OLD | PENDING)
}

/// Gehört der Top-Level-Eintrag zu einem optionalen Teil, der nicht gewählt ist?
fn excluded_part(top: &str, inc: &Includes) -> bool {
    match top {
        "logs" => !inc.logs,
        "firmware" => !inc.firmware,
        crate::manuals::DIR => !inc.manuals,
        "monitoring.db" | "monitoring.db-wal" | "monitoring.db-shm" => !inc.history,
        _ => false,
    }
}

fn is_sqlite_aux(rel: &str) -> bool {
    SQLITE_DBS.iter().any(|db| {
        rel == *db
            || rel == format!("{db}-wal")
            || rel == format!("{db}-shm")
            || rel == format!("{db}-journal")
    })
}

fn is_temp_name(name: &str) -> bool {
    name.ends_with(".tmp") || name.starts_with(".upload-")
}

/// Alle zu sichernden normalen Dateien (relativer Pfad, Größe), ohne SQLite-DBs.
fn collect_files(data_dir: &Path, inc: &Includes) -> io::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    // Archivziele (LOG_ARCHIVE_DIRS) können im Datenverzeichnis liegen: nie mitsichern
    let targets = crate::applog::targets_from_env();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel_dir) = stack.pop() {
        let dir = data_dir.join(&rel_dir);
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for ent in rd {
            let ent = ent?;
            let name = ent.file_name().to_string_lossy().to_string();
            let rel = rel_dir.join(&name);
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            if rel_dir.as_os_str().is_empty() && (always_skip(&name) || excluded_part(&name, inc)) {
                continue;
            }
            if is_temp_name(&name) || is_sqlite_aux(&rel_s) {
                continue;
            }
            let ft = ent.file_type()?;
            if ft.is_dir() {
                if targets.iter().any(|t| *t == data_dir.join(&rel)) {
                    continue;
                }
                stack.push(rel);
            } else if ft.is_file() {
                out.push((rel_s, ent.metadata()?.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Welche SQLite-Datenbanken gehören in die Sicherung?
fn sqlite_dbs(data_dir: &Path, inc: &Includes) -> Vec<&'static str> {
    SQLITE_DBS
        .iter()
        .copied()
        .filter(|db| *db != "monitoring.db" || inc.history)
        .filter(|db| data_dir.join(db).is_file())
        .collect()
}

fn file_len(p: &Path) -> u64 {
    fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// Geschätzter Platzbedarf der Daten (Bytes, unkomprimiert).
pub fn estimate(data_dir: &Path, inc: &Includes) -> u64 {
    let files: u64 = collect_files(data_dir, inc)
        .map(|v| v.iter().map(|(_, s)| *s).sum())
        .unwrap_or(0);
    let dbs: u64 = sqlite_dbs(data_dir, inc)
        .iter()
        .map(|db| {
            let p = data_dir.join(db);
            file_len(&p) + file_len(&PathBuf::from(format!("{}-wal", p.display())))
        })
        .sum();
    files + dbs
}

/// Freier Platz im Dateisystem von `p` (Bytes).
#[cfg(not(unix))]
pub fn free_space(p: &Path) -> Option<u64> {
    crate::monitoring::disk_space(p).map(|(free, _)| free)
}

/// Freier Platz im Dateisystem von `p` (Bytes).
#[cfg(unix)]
pub fn free_space(p: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: c ist ein gültiger, nullterminierter Pfad, st ein gültiger Puffer.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    if rc != 0 {
        return None;
    }
    Some(st.f_bavail as u64 * st.f_frsize as u64)
}

/// Für Tests anderer Module.
#[cfg(test)]
pub fn sqlite_snapshot_pub(src: &Path, dst: &Path) -> anyhow::Result<()> {
    sqlite_snapshot(src, dst)
}

/// Konsistente Kopie einer SQLite-Datenbank (auch während die App schreibt).
fn sqlite_snapshot(src: &Path, dst: &Path) -> anyhow::Result<()> {
    let _ = fs::remove_file(dst);
    let c = rusqlite::Connection::open_with_flags(
        src,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    c.busy_timeout(std::time::Duration::from_secs(30))?;
    c.execute("VACUUM INTO ?1", [dst.to_string_lossy().as_ref()])?;
    Ok(())
}

pub fn backups_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

fn ensure_private_dir(p: &Path) -> io::Result<()> {
    fs::create_dir_all(p)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Dateiname einer Sicherung prüfen (nur eigene Namen, kein Pfad).
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 160
        && name.ends_with(EXT)
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

fn note_slug(note: &str) -> String {
    let s: String = note
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    s.chars().take(40).collect()
}

/// Legt eine Sicherung in `data/backups` an. Liefert Dateiname und Kopf.
pub fn create(
    data_dir: &Path,
    kind: &str,
    note: &str,
    inc: Includes,
    passphrase: Option<&str>,
) -> anyhow::Result<(String, Header)> {
    let dir = backups_dir(data_dir);
    ensure_private_dir(&dir)?;
    // Platz prüfen: Datenmenge (unkomprimiert, obere Schranke) + Momentaufnahmen + Reserve
    let need = estimate(data_dir, &inc) * 2 + SPACE_MARGIN;
    if let Some(free) = free_space(&dir) {
        if free < need {
            anyhow::bail!(
                "Zu wenig freier Speicher für die Sicherung: frei {} MB, benötigt bis zu {} MB",
                free / 1_048_576,
                need / 1_048_576
            );
        }
    }
    let work = dir.join(format!(".tmp-{}", uuid::Uuid::new_v4().simple()));
    ensure_private_dir(&work)?;
    let res = create_inner(data_dir, &dir, &work, kind, note, inc, passphrase);
    let _ = fs::remove_dir_all(&work);
    res
}

fn create_inner(
    data_dir: &Path,
    dir: &Path,
    work: &Path,
    kind: &str,
    note: &str,
    inc: Includes,
    passphrase: Option<&str>,
) -> anyhow::Result<(String, Header)> {
    // 1. SQLite-Momentaufnahmen
    let mut snaps: Vec<(String, PathBuf)> = Vec::new();
    for (i, db) in sqlite_dbs(data_dir, &inc).into_iter().enumerate() {
        let dst = work.join(format!("db{i}.sqlite"));
        sqlite_snapshot(&data_dir.join(db), &dst)
            .map_err(|e| anyhow::anyhow!("Momentaufnahme von {db} fehlgeschlagen: {e}"))?;
        // Ohne Handbücher: Verweise auf die nicht gesicherten Dateien trennen, damit die
        // wiederhergestellten Daten stimmig bleiben (Einträge lassen sich neu laden)
        if db == crate::manuals::DB_FILE && !inc.manuals {
            crate::manuals::detach_files(&dst)
                .map_err(|e| anyhow::anyhow!("Handbuch-Verweise nicht trennbar: {e}"))?;
        }
        snaps.push((db.to_string(), dst));
    }
    // 2. Dateiliste
    let files = collect_files(data_dir, &inc)?;
    let data_bytes = files.iter().map(|(_, s)| *s).sum::<u64>()
        + snaps.iter().map(|(_, p)| file_len(p)).sum::<u64>();
    // 3. Kopf
    let (kdf, key) = match passphrase {
        Some(pp) => {
            let mut salt = [0u8; 16];
            let mut prefix = [0u8; 7];
            OsRng.fill_bytes(&mut salt);
            OsRng.fill_bytes(&mut prefix);
            let key = crate::auth::pbkdf2_sha256(pp.as_bytes(), &salt, KDF_ITER);
            (
                Some(Kdf {
                    alg: "pbkdf2-sha256/aes-256-gcm-stream".into(),
                    iter: KDF_ITER,
                    salt: hex(&salt),
                    nonce_prefix: hex(&prefix),
                }),
                Some((key, prefix)),
            )
        }
        None => (None, None),
    };
    let header = Header {
        format: FORMAT.into(),
        app_version: version().into(),
        data_version: data_version(data_dir),
        created_at: now_epoch(),
        kind: kind.into(),
        note: note.chars().take(200).collect(),
        includes: inc,
        files: (files.len() + snaps.len()) as u64,
        data_bytes,
        kdf,
    };
    let head_json = serde_json::to_string(&header)?;
    // 4. Datei schreiben (erst tmp, dann umbenennen)
    let mut name = format!(
        "avpilot-{}-{}-{}",
        version(),
        stamp(),
        match kind {
            "auto" => "auto",
            "pre-restore" => "vor-wiederherstellung",
            _ => "manuell",
        }
    );
    let slug = note_slug(note);
    if !slug.is_empty() && kind == "manual" {
        name.push('-');
        name.push_str(&slug);
    }
    name.push_str(EXT);
    let tmp = work.join("out.avpbak");
    let mut f = crate::fsutil::create_private(&tmp)?;
    f.write_all(MAGIC)?;
    f.write_all(head_json.as_bytes())?;
    f.write_all(b"\n")?;
    let bw = BufWriter::with_capacity(256 * 1024, f);
    let sink = match key {
        Some((key, prefix)) => Sink::Enc(Box::new(EncWriter::new(
            bw,
            &key,
            prefix,
            head_json.clone().into_bytes(),
        ))),
        None => Sink::Plain(bw),
    };
    let gz = flate2::write::GzEncoder::new(sink, flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    tar.mode(tar::HeaderMode::Deterministic);
    for (rel, _) in &files {
        let p = data_dir.join(rel);
        match fs::File::open(&p) {
            Ok(mut src) => {
                tar.append_file(rel, &mut src)
                    .map_err(|e| anyhow::anyhow!("{rel}: {e}"))?;
            }
            // Zwischen Auflisten und Lesen gelöscht (z. B. rotiertes Log): überspringen
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => anyhow::bail!("{rel}: {e}"),
        }
    }
    for (rel, p) in &snaps {
        let mut src = fs::File::open(p)?;
        tar.append_file(rel, &mut src)?;
    }
    let gz = tar.into_inner()?;
    let sink = gz.finish()?;
    let file = sink.finish()?;
    file.sync_all()?;
    drop(file);
    let dst = dir.join(&name);
    fs::rename(&tmp, &dst)?;
    Ok((name, header))
}

// ---------------------------------------------------------------------------
// Lesen, Prüfen, Entpacken
// ---------------------------------------------------------------------------

/// Kopf einer Sicherung lesen. Liefert Kopf, Kopf-JSON (AAD) und Datei ab Datenbeginn.
fn open_header(path: &Path) -> anyhow::Result<(Header, String, BufReader<fs::File>)> {
    let f = fs::File::open(path)?;
    let mut r = BufReader::with_capacity(256 * 1024, f);
    let mut magic = vec![0u8; MAGIC.len()];
    r.read_exact(&mut magic)
        .map_err(|_| anyhow::anyhow!("Keine AV-Pilot-Sicherung"))?;
    if magic != MAGIC {
        anyhow::bail!("Keine AV-Pilot-Sicherung (unbekanntes Dateiformat)");
    }
    let mut line = Vec::new();
    loop {
        let mut b = [0u8; 1];
        if r.read(&mut b)? == 0 {
            anyhow::bail!("Sicherung ist beschädigt (Kopf unvollständig)");
        }
        if b[0] == b'\n' {
            break;
        }
        line.push(b[0]);
        if line.len() > MAX_HEADER {
            anyhow::bail!("Sicherung ist beschädigt (Kopf zu groß)");
        }
    }
    let head_json = String::from_utf8(line).map_err(|_| anyhow::anyhow!("Kopf ungültig"))?;
    let header: Header = serde_json::from_str(&head_json)
        .map_err(|e| anyhow::anyhow!("Kopf der Sicherung ungültig: {e}"))?;
    if header.format != FORMAT {
        anyhow::bail!("Unbekanntes Sicherungsformat");
    }
    Ok((header, head_json, r))
}

pub fn read_header(path: &Path) -> anyhow::Result<Header> {
    open_header(path).map(|(h, _, _)| h)
}

fn open_source(path: &Path, passphrase: Option<&str>) -> anyhow::Result<(Header, Source)> {
    let (header, head_json, r) = open_header(path)?;
    let src = match &header.kdf {
        None => Source::Plain(r),
        Some(k) => {
            let pp = passphrase.filter(|p| !p.is_empty()).ok_or_else(|| {
                anyhow::anyhow!("Sicherung ist verschlüsselt – Passphrase erforderlich")
            })?;
            let salt = unhex(&k.salt).ok_or_else(|| anyhow::anyhow!("Kopf ungültig"))?;
            let prefix: [u8; 7] = unhex(&k.nonce_prefix)
                .and_then(|v| v.try_into().ok())
                .ok_or_else(|| anyhow::anyhow!("Kopf ungültig"))?;
            if !(100_000..=10_000_000).contains(&k.iter) {
                anyhow::bail!("Kopf ungültig (KDF)");
            }
            let key = crate::auth::pbkdf2_sha256(pp.as_bytes(), &salt, k.iter);
            Source::Enc(Box::new(DecReader {
                inner: r,
                cipher: Aes256Gcm::new(&key.into()),
                prefix,
                aad: head_json.into_bytes(),
                counter: 0,
                plain: Vec::new(),
                pos: 0,
                done: false,
            }))
        }
    };
    Ok((header, src))
}

/// Passphrase schnell prüfen (entschlüsselt nur den ersten Block).
pub fn check_passphrase(path: &Path, passphrase: Option<&str>) -> anyhow::Result<()> {
    let (_, mut src) = open_source(path, passphrase)?;
    let mut b = [0u8; 1];
    src.read(&mut b).map_err(map_io)?;
    Ok(())
}

/// Pfad aus dem Archiv prüfen: nur relative, normale Bestandteile.
fn safe_rel(p: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Sicherung vollständig prüfen und nach `dst` entpacken (`dst` wird neu angelegt).
pub fn extract(path: &Path, passphrase: Option<&str>, dst: &Path) -> anyhow::Result<Header> {
    let (header, src) = open_source(path, passphrase)?;
    let _ = fs::remove_dir_all(dst);
    ensure_private_dir(dst)?;
    let gz = flate2::read::GzDecoder::new(src);
    let mut ar = tar::Archive::new(gz);
    let mut count = 0u64;
    for ent in ar.entries().map_err(map_io)? {
        let mut ent = ent.map_err(map_io)?;
        let rel = ent.path().map_err(map_io)?.to_path_buf();
        let rel = safe_rel(&rel).ok_or_else(|| {
            anyhow::anyhow!(
                "Sicherung enthält einen unzulässigen Pfad: {}",
                rel.display()
            )
        })?;
        let top = rel
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .unwrap_or_default();
        if always_skip(&top) {
            anyhow::bail!(
                "Sicherung enthält einen unzulässigen Pfad: {}",
                rel.display()
            );
        }
        match ent.header().entry_type() {
            tar::EntryType::Regular => {
                let out = dst.join(&rel);
                if let Some(parent) = out.parent() {
                    ensure_private_dir(parent)?;
                }
                let mut f = crate::fsutil::create_private(&out)?;
                io::copy(&mut ent, &mut f).map_err(map_io)?;
                count += 1;
            }
            tar::EntryType::Directory => ensure_private_dir(&dst.join(&rel))?,
            other => anyhow::bail!("Sicherung enthält einen unzulässigen Eintrag ({other:?})"),
        }
    }
    let gz = ar.into_inner();
    let mut src = gz.into_inner();
    src.finish_check().map_err(map_io)?;
    if count != header.files {
        anyhow::bail!(
            "Sicherung unvollständig: {count} von {} Dateien",
            header.files
        );
    }
    Ok(header)
}

fn map_io(e: io::Error) -> anyhow::Error {
    if e.kind() == io::ErrorKind::InvalidData {
        anyhow::anyhow!("{e}")
    } else {
        anyhow::anyhow!("Sicherung konnte nicht gelesen werden: {e}")
    }
}

// ---------------------------------------------------------------------------
// Wiederherstellung
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pending {
    name: String,
    requested_at: i64,
    backup_version: String,
    backup_created_at: i64,
    includes: Includes,
    #[serde(default)]
    safety: Option<String>,
}

/// Prüft und entpackt eine Sicherung und merkt die Wiederherstellung für den nächsten Start vor.
pub fn stage_restore(
    data_dir: &Path,
    name: &str,
    passphrase: Option<&str>,
    safety: Option<String>,
) -> anyhow::Result<Header> {
    let path = backups_dir(data_dir).join(name);
    let header = read_header(&path)?;
    let dv = header.effective_data_version().to_string();
    if parse_version(&dv) > parse_version(version()) {
        anyhow::bail!(
            "Die Daten der Sicherung stammen von AV Pilot {dv} und sind neuer als die laufende Version {}. Bitte zuerst AV Pilot auf {dv} oder neuer aktualisieren.",
            version(),
        );
    }
    // Platz: entpackte Daten müssen neben den aktuellen Platz haben
    if let Some(free) = free_space(data_dir) {
        let need = header.data_bytes + SPACE_MARGIN;
        if free < need {
            anyhow::bail!(
                "Zu wenig freier Speicher zum Entpacken: frei {} MB, benötigt {} MB",
                free / 1_048_576,
                need / 1_048_576
            );
        }
    }
    let staging = data_dir.join(STAGING);
    if let Err(e) = extract(&path, passphrase, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    let p = Pending {
        name: name.into(),
        requested_at: now_epoch(),
        backup_version: header.effective_data_version().to_string(),
        backup_created_at: header.created_at,
        includes: header.includes,
        safety,
    };
    crate::fsutil::atomic_write(&data_dir.join(PENDING), &serde_json::to_vec_pretty(&p)?)?;
    Ok(header)
}

/// Einträge im Datenverzeichnis, die die Wiederherstellung nicht anfasst.
fn keep_on_restore(top: &str, inc: &Includes) -> bool {
    always_skip(top) || excluded_part(top, inc)
}

/// Führt eine vorgemerkte Wiederherstellung aus (beim Start, bevor etwas geladen wird).
/// Liefert eine Meldung für das App-Log.
fn apply_pending(data_dir: &Path) -> Option<Result<String, String>> {
    let pending_path = data_dir.join(PENDING);
    let staging = data_dir.join(STAGING);
    let Ok(raw) = fs::read(&pending_path) else {
        // nichts vorgemerkt: Reste eines früheren, abgeschlossenen Anlaufs wegräumen
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_dir_all(data_dir.join(OLD));
        return None;
    };
    let p: Pending = match serde_json::from_slice(&raw) {
        Ok(p) if staging.is_dir() => p,
        _ => {
            let _ = fs::remove_file(&pending_path);
            let _ = fs::remove_dir_all(&staging);
            return Some(Err(
                "Vorgemerkte Wiederherstellung unvollständig – verworfen, Daten unverändert".into(),
            ));
        }
    };
    let old = data_dir.join(OLD);
    // Liegt `.restore-old` schon vor, wurde ein früherer Anlauf unterbrochen (z. B.
    // Stromausfall). Dann stehen dort Originale: nicht löschen, sondern fortsetzen.
    // Die Marke sagt, dass alle alten Einträge schon beiseitegelegt sind und im
    // Datenverzeichnis nur noch neue stehen.
    let marker = old.join(OLD_DONE);
    let moved_out = marker.exists();
    // Sicherungen vor 1.58 enthalten keine manuals.db: die vorhandene behalten
    let keep_mdb = !staging.join(crate::manuals::DB_FILE).exists();
    let keep = |name: &str| {
        keep_on_restore(name, &p.includes)
            || (keep_mdb && name.starts_with(crate::manuals::DB_FILE))
    };
    let res = (|| -> io::Result<()> {
        ensure_private_dir(&old)?;
        let mut added: Vec<String> = Vec::new();
        let step = (|| -> io::Result<()> {
            if !moved_out {
                for ent in fs::read_dir(data_dir)? {
                    let name = ent?.file_name().to_string_lossy().to_string();
                    if keep(&name) {
                        continue;
                    }
                    fs::rename(data_dir.join(&name), old.join(&name))?;
                }
                fs::write(&marker, b"")?;
            }
            for ent in fs::read_dir(&staging)? {
                let name = ent?.file_name().to_string_lossy().to_string();
                if keep(&name) {
                    continue;
                }
                fs::rename(staging.join(&name), data_dir.join(&name))?;
                added.push(name);
            }
            Ok(())
        })();
        if let Err(e) = step {
            // Zurückrollen: bereits eingespielte Einträge entfernen, alte zurückholen
            for name in &added {
                let _ = remove_any(&data_dir.join(name));
            }
            if let Ok(rd) = fs::read_dir(&old) {
                for ent in rd.flatten() {
                    let name = ent.file_name().to_string_lossy().to_string();
                    if name == OLD_DONE {
                        continue;
                    }
                    let _ = remove_any(&data_dir.join(&name));
                    let _ = fs::rename(old.join(&name), data_dir.join(&name));
                }
            }
            return Err(e);
        }
        Ok(())
    })();
    let _ = fs::remove_file(&pending_path);
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&old);
    let summary = json!({
        "name": p.name,
        "backup_version": p.backup_version,
        "backup_created_at": p.backup_created_at,
        "restored_at": now_epoch(),
        "ok": res.is_ok(),
        "error": res.as_ref().err().map(|e| e.to_string()),
        "safety": p.safety,
    });
    let _ = ensure_private_dir(&backups_dir(data_dir));
    let _ = crate::fsutil::atomic_write(
        &backups_dir(data_dir).join(LAST_RESTORE),
        summary.to_string().as_bytes(),
    );
    Some(match res {
        Ok(()) => Ok(format!(
            "Sicherung {} (AV Pilot {}) wiederhergestellt",
            p.name, p.backup_version
        )),
        Err(e) => Err(format!(
            "Wiederherstellung von {} fehlgeschlagen, alte Daten behalten: {e}",
            p.name
        )),
    })
}

fn remove_any(p: &Path) -> io::Result<()> {
    if p.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

// ---------------------------------------------------------------------------
// Start: Wiederherstellung anwenden, Versionswechsel absichern
// ---------------------------------------------------------------------------

/// Meldungen aus [`on_startup`] (werden nach dem Start des App-Logs protokolliert).
#[derive(Default, Debug)]
pub struct StartupReport {
    pub infos: Vec<String>,
    pub warnings: Vec<String>,
    /// Sicherung vor dem Update fehlgeschlagen: Die App startet dann nicht mit
    /// ungesichertem Stand, sondern bleibt im Wartebetrieb (`startgate`).
    pub backup_failed: Option<String>,
}

/// Was [`on_startup`] vor dem Laden der Daten zu tun hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupWork {
    /// Vorgemerkte Wiederherstellung einspielen.
    Restore,
    /// Automatische Sicherung vor dem Update.
    Backup,
}

/// Erste Arbeit, die [`on_startup`] erledigen wird (None = nichts, Start sofort).
/// Billig: liest nur Marker-Dateien.
pub fn startup_work(data_dir: &Path) -> Option<StartupWork> {
    if data_dir.join(PENDING).exists() {
        return Some(StartupWork::Restore);
    }
    if backup_due(data_dir) {
        return Some(StartupWork::Backup);
    }
    None
}

/// Steht beim Start eine automatische Sicherung an (Daten vorhanden, Versionswechsel,
/// BACKUP_AUTO nicht aus)?
fn backup_due(data_dir: &Path) -> bool {
    has_data(data_dir) && data_version(data_dir).as_deref() != Some(version()) && auto_enabled()
}

#[derive(Serialize, Deserialize)]
struct VersionFile {
    version: String,
    updated_at: i64,
}

/// Version, mit der die Daten zuletzt geschrieben wurden (None = unbekannt, vor v1.53).
pub fn data_version(data_dir: &Path) -> Option<String> {
    let raw = fs::read(data_dir.join(VERSION_FILE)).ok()?;
    serde_json::from_slice::<VersionFile>(&raw)
        .ok()
        .map(|v| v.version)
}

/// Nach erfolgreichem Laden: aktuelle Version als Datenstand vermerken.
pub fn mark_version(data_dir: &Path) {
    if data_version(data_dir).as_deref() == Some(version()) {
        return;
    }
    let v = VersionFile {
        version: version().into(),
        updated_at: now_epoch(),
    };
    if let Ok(b) = serde_json::to_vec_pretty(&v) {
        if let Err(e) = crate::fsutil::atomic_write(&data_dir.join(VERSION_FILE), &b) {
            tracing::warn!("{VERSION_FILE} nicht geschrieben: {e}");
        }
    }
}

fn has_data(data_dir: &Path) -> bool {
    ["auth.json", "store.json", "devices", "vaults"]
        .iter()
        .any(|n| data_dir.join(n).exists())
}

pub fn auto_enabled() -> bool {
    !matches!(
        crate::appcfg::var("BACKUP_AUTO")
            .ok()
            .as_deref()
            .map(str::trim),
        Some("off") | Some("0") | Some("false") | Some("no")
    )
}

pub fn keep_count() -> usize {
    crate::appcfg::var("BACKUP_KEEP")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(3)
        .clamp(1, 20)
}

/// Beim Programmstart, VOR dem Laden der Daten aufrufen.
pub fn on_startup(data_dir: &Path) -> StartupReport {
    on_startup_with(data_dir, &mut |_| {})
}

/// Wie [`on_startup`]; `progress` erfährt, welcher Schritt gerade läuft.
pub fn on_startup_with(data_dir: &Path, progress: &mut dyn FnMut(StartupWork)) -> StartupReport {
    let mut rep = StartupReport::default();
    if data_dir.join(PENDING).exists() {
        progress(StartupWork::Restore);
    }
    let restored = match apply_pending(data_dir) {
        Some(Ok(m)) => {
            rep.infos.push(m);
            true
        }
        Some(Err(m)) => {
            rep.warnings.push(m);
            false
        }
        None => false,
    };
    // Reste abgebrochener Sicherungen entfernen
    if let Ok(rd) = fs::read_dir(backups_dir(data_dir)) {
        for ent in rd.flatten() {
            let n = ent.file_name().to_string_lossy().to_string();
            if n.starts_with(".tmp-") || n.starts_with(".upload-") {
                let _ = remove_any(&ent.path());
            }
        }
    }
    if restored || !has_data(data_dir) {
        return rep;
    }
    let old = data_version(data_dir);
    if old.as_deref() == Some(version()) {
        return rep;
    }
    let old_label = old.clone().unwrap_or_else(|| "älter als 1.53".into());
    if let Some(o) = &old {
        if parse_version(o) > parse_version(version()) {
            rep.warnings.push(format!(
                "Die Daten stammen von der neueren Version AV Pilot {o}; laufende Version {}. Ältere Versionen kennen neue Felder nicht – bei Problemen die automatische Sicherung oder die neuere Version verwenden.",
                version()
            ));
        }
    }
    if !auto_enabled() {
        rep.infos.push(format!(
            "Versionswechsel {old_label} → {} ohne automatische Sicherung (BACKUP_AUTO=off)",
            version()
        ));
        return rep;
    }
    progress(StartupWork::Backup);
    let note = format!("vor Update {old_label} → {}", version());
    let mut inc = Includes::default();
    let mut res = create(data_dir, "auto", &note, inc, None);
    if res.is_err() {
        // Ohne Monitoring-Verlauf erneut versuchen (meist der größte Teil)
        inc.history = false;
        res = create(data_dir, "auto", &note, inc, None);
    }
    match res {
        Ok((name, h)) => {
            rep.infos.push(format!(
                "Automatische Sicherung vor dem Update {old_label} → {}: {name} ({} Dateien{})",
                version(),
                h.files,
                if inc.history {
                    ""
                } else {
                    ", ohne Monitoring-Verlauf (zu wenig Speicher)"
                }
            ));
            prune_auto(data_dir, keep_count());
        }
        Err(e) => {
            rep.backup_failed = Some(format!(
                "Automatische Sicherung vor dem Update {old_label} → {} fehlgeschlagen: {e}",
                version()
            ))
        }
    }
    rep
}

/// Nur die neuesten `keep` automatischen Sicherungen behalten (auto + vor-wiederherstellung).
pub fn prune_auto(data_dir: &Path, keep: usize) {
    let mut autos: Vec<(i64, PathBuf)> = list(data_dir)
        .into_iter()
        .filter(|b| b.kind == "auto" || b.kind == "pre-restore")
        .map(|b| (b.created_at, backups_dir(data_dir).join(&b.name)))
        .collect();
    autos.sort_by_key(|b| std::cmp::Reverse(b.0));
    for (_, p) in autos.into_iter().skip(keep) {
        let _ = fs::remove_file(p);
    }
}

// ---------------------------------------------------------------------------
// Liste
// ---------------------------------------------------------------------------

#[derive(Serialize, Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub kind: String,
    pub created_at: i64,
    pub app_version: String,
    pub data_version: Option<String>,
    pub note: String,
    pub encrypted: bool,
    pub includes: Option<Includes>,
    pub files: u64,
    pub error: Option<String>,
}

pub fn list(data_dir: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(backups_dir(data_dir)) else {
        return out;
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if !valid_name(&name) {
            continue;
        }
        let size = ent.metadata().map(|m| m.len()).unwrap_or(0);
        match read_header(&ent.path()) {
            Ok(h) => out.push(Entry {
                encrypted: h.encrypted(),
                name,
                size,
                kind: h.kind,
                created_at: h.created_at,
                app_version: h.app_version,
                data_version: h.data_version,
                note: h.note,
                includes: Some(h.includes),
                files: h.files,
                error: None,
            }),
            Err(e) => out.push(Entry {
                name,
                size,
                kind: "invalid".into(),
                created_at: ent
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
                app_version: String::new(),
                data_version: None,
                note: String::new(),
                encrypted: false,
                includes: None,
                files: 0,
                error: Some(e.to_string()),
            }),
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.name.cmp(&b.name)));
    out
}

// ---------------------------------------------------------------------------
// Neustart nach der Wiederherstellung
// ---------------------------------------------------------------------------

/// Startet den Prozess neu (gleiche PID, `exec`), damit die vorgemerkte
/// Wiederherstellung vor dem Laden der Daten eingespielt wird.
pub fn restart_soon(state: Arc<AppState>) {
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let _ = tokio::task::spawn_blocking(move || {
            crate::health::shutdown(&state);
            restart_now();
        })
        .await;
    });
}

#[cfg(unix)]
pub(crate) fn restart_now() {
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/proc/self/exe"));
    let err = std::process::Command::new(&exe)
        .args(std::env::args_os().skip(1))
        .exec();
    // exec kehrt nur bei Fehler zurück: Prozess beenden, der Container-Neustart übernimmt
    tracing::error!("Neustart per exec fehlgeschlagen ({err}) – Prozess wird beendet");
    std::process::exit(75);
}

/// Windows kennt kein exec: neuen Prozess mit denselben Argumenten starten
/// (erbt Konsole und Umgebung) und diesen beenden. Als Windows-Dienst startet
/// der Dienstmanager neu.
#[cfg(not(unix))]
pub(crate) fn restart_now() {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("av-pilot.exe"));
    match std::process::Command::new(&exe)
        .args(std::env::args_os().skip(1))
        .env("AVPILOT_RESTARTED", "1")
        .spawn()
    {
        Ok(_) => std::process::exit(0),
        Err(e) => {
            tracing::error!("Neustart fehlgeschlagen ({e}) – Prozess wird beendet");
            std::process::exit(75);
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP-API (nur Admins)
// ---------------------------------------------------------------------------

fn bad(e: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(e.to_string())
}

fn check_name(name: &str) -> Result<(), ApiError> {
    if valid_name(name) {
        Ok(())
    } else {
        Err(ApiError::bad_request("Ungültiger Name der Sicherung"))
    }
}

fn check_pass(pp: &str) -> Result<(), ApiError> {
    if pp.chars().count() < MIN_PASS {
        return Err(ApiError::bad_request(format!(
            "Passphrase zu kurz (mindestens {MIN_PASS} Zeichen)"
        )));
    }
    Ok(())
}

/// GET /api/backups – Liste, Speicher, Einstellungen.
pub async fn api_list(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let v = tokio::task::spawn_blocking(move || {
        let last_restore = fs::read(backups_dir(&dd).join(LAST_RESTORE))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        let targets: Vec<serde_json::Value> = crate::applog::targets_from_env()
            .into_iter()
            .map(|p| json!({"path": p.to_string_lossy(), "available": p.is_dir()}))
            .collect();
        json!({
            "backups": list(&dd),
            "version": version(),
            "data_version": data_version(&dd),
            "auto": auto_enabled(),
            "keep": keep_count(),
            "free_bytes": free_space(&dd),
            "data_bytes": estimate(&dd, &Includes { history: true, firmware: true, logs: false, manuals: false }),
            "history_bytes": file_len(&dd.join("monitoring.db")) + file_len(&dd.join("monitoring.db-wal")),
            "firmware_bytes": collect_files(&dd, &Includes { history: false, firmware: true, logs: false, manuals: false })
                .map(|f| f.iter().filter(|(r, _)| r.starts_with("firmware/")).map(|(_, s)| *s).sum::<u64>())
                .unwrap_or(0),
            "logs_bytes": collect_files(&dd, &Includes { history: false, firmware: false, logs: true, manuals: false })
                .map(|f| f.iter().filter(|(r, _)| r.starts_with("logs/")).map(|(_, s)| *s).sum::<u64>())
                .unwrap_or(0),
            "manuals_bytes": crate::manuals::Manuals::dir_bytes(&dd),
            "targets": targets,
            "last_restore": last_restore,
        })
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct CreateBody {
    pub passphrase: String,
    #[serde(default)]
    pub note: String,
    #[serde(default = "yes")]
    pub history: bool,
    #[serde(default = "yes")]
    pub firmware: bool,
    #[serde(default)]
    pub logs: bool,
    /// Handbücher einschließen (Nein = Verweise in der Sicherung trennen)
    #[serde(default)]
    pub manuals: bool,
}

fn yes() -> bool {
    true
}

/// POST /api/backups – manuelle, verschlüsselte Komplett-Sicherung anlegen.
pub async fn api_create(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<CreateBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_pass(&body.passphrase)?;
    let inc = Includes {
        history: body.history,
        firmware: body.firmware,
        logs: body.logs,
        manuals: body.manuals,
    };
    let dd = state.data_dir.clone();
    let note = body.note.trim().to_string();
    let pp = body.passphrase.clone();
    let (name, h) =
        tokio::task::spawn_blocking(move || create(&dd, "manual", &note, inc, Some(&pp)))
            .await
            .map_err(|e| ApiError::internal(e.into()))?
            .map_err(bad)?;
    let size = file_len(&backups_dir(&state.data_dir).join(&name));
    crate::api::audit_pub(
        &state,
        &headers,
        "backup.create",
        &format!(
            "{name} ({} Dateien, {} MB, Verlauf={}, Firmware={}, Log={}, Handbücher={})",
            h.files,
            size / 1_048_576,
            inc.history,
            inc.firmware,
            inc.logs,
            inc.manuals
        ),
    );
    Ok(Json(
        json!({"ok": true, "name": name, "size": size, "files": h.files}),
    ))
}

/// GET /api/backups/{name} – Download (nur verschlüsselte Sicherungen).
pub async fn api_download(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_name(&name)?;
    let path = backups_dir(&state.data_dir).join(&name);
    let h = read_header(&path).map_err(|_| ApiError::not_found("Sicherung nicht gefunden"))?;
    if !h.encrypted() {
        return Err(ApiError::bad_request(
            "Unverschlüsselte automatische Sicherungen lassen sich nicht herunterladen – bitte eine Komplett-Sicherung mit Passphrase anlegen",
        ));
    }
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| ApiError::not_found("Sicherung nicht gefunden"))?;
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    crate::api::audit_pub(&state, &headers, "backup.download", &name);
    crate::setup::note_backup_exported(&state.data_dir);
    let stream = futures_util::stream::unfold(file, |mut f| async move {
        use tokio::io::AsyncReadExt;
        let mut buf = vec![0u8; 256 * 1024];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, io::Error>(bytes_of(buf)), f))
            }
            Err(e) => Some((Err(e), f)),
        }
    });
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_LENGTH, len.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        axum::body::Body::from_stream(stream),
    )
        .into_response())
}

fn bytes_of(v: Vec<u8>) -> axum::body::Bytes {
    axum::body::Bytes::from(v)
}

/// DELETE /api/backups/{name}
pub async fn api_delete(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_name(&name)?;
    let path = backups_dir(&state.data_dir).join(&name);
    fs::remove_file(&path).map_err(|_| ApiError::not_found("Sicherung nicht gefunden"))?;
    crate::api::audit_pub(&state, &headers, "backup.delete", &name);
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct UploadQuery {
    #[serde(default)]
    pub filename: String,
}

/// PUT /api/backups/upload – Sicherungsdatei hochladen (z. B. auf einem neuen Controller).
pub async fn api_upload(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<UploadQuery>,
    body: axum::body::Body,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dir = backups_dir(&state.data_dir);
    ensure_private_dir(&dir).map_err(|e| ApiError::internal(e.into()))?;
    if let (Some(len), Some(free)) = (
        headers
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok()),
        free_space(&dir),
    ) {
        if len + SPACE_MARGIN > free {
            return Err(ApiError::bad_request(format!(
                "Zu wenig freier Speicher: frei {} MB, Datei {} MB",
                free / 1_048_576,
                len / 1_048_576
            )));
        }
    }
    let tmp = dir.join(format!(".upload-{}", uuid::Uuid::new_v4().simple()));
    let res = crate::api::stream_to_file_pub(body, &tmp, UPLOAD_MAX).await;
    if let Err(e) = res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    let h = match read_header(&tmp) {
        Ok(h) => h,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(bad(e));
        }
    };
    // Name: Originalname, falls gültig und frei; sonst eigener Name
    let orig = Path::new(&q.filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut name = if valid_name(&orig) && !dir.join(&orig).exists() {
        orig
    } else {
        format!("avpilot-{}-{}-hochgeladen{EXT}", h.app_version, stamp())
    };
    if !valid_name(&name) {
        name = format!("hochgeladen-{}{EXT}", stamp());
    }
    fs::rename(&tmp, dir.join(&name)).map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "backup.upload",
        &format!("{name} (AV Pilot {})", h.app_version),
    );
    Ok(Json(
        json!({"ok": true, "name": name, "app_version": h.app_version, "encrypted": h.encrypted()}),
    ))
}

#[derive(Deserialize)]
pub struct CopyBody {
    pub target: String,
}

/// POST /api/backups/{name}/copy – auf ein Archivziel (USB/SSD, LOG_ARCHIVE_DIRS) kopieren.
pub async fn api_copy(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
    Json(body): Json<CopyBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_name(&name)?;
    let target = crate::applog::targets_from_env()
        .into_iter()
        .find(|p| p.to_string_lossy() == body.target)
        .ok_or_else(|| ApiError::bad_request("Archivziel nicht freigegeben (LOG_ARCHIVE_DIRS)"))?;
    let src = backups_dir(&state.data_dir).join(&name);
    let h = read_header(&src).map_err(|_| ApiError::not_found("Sicherung nicht gefunden"))?;
    if !h.encrypted() {
        return Err(ApiError::bad_request(
            "Nur verschlüsselte Sicherungen werden auf externe Ziele kopiert",
        ));
    }
    let n2 = name.clone();
    let dst = tokio::task::spawn_blocking(move || -> anyhow::Result<PathBuf> {
        if !target.is_dir() {
            anyhow::bail!("Archivziel {} ist nicht eingebunden", target.display());
        }
        let dir = target.join("av-pilot-backups");
        fs::create_dir_all(&dir)?;
        let size = file_len(&src);
        if let Some(free) = free_space(&dir) {
            if free < size + 16 * 1024 * 1024 {
                anyhow::bail!("Zu wenig Platz auf {}", target.display());
            }
        }
        let tmp = dir.join(format!(".{n2}.tmp"));
        fs::copy(&src, &tmp)?;
        fs::File::open(&tmp)?.sync_all()?;
        let dst = dir.join(&n2);
        fs::rename(&tmp, &dst)?;
        Ok(dst)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(bad)?;
    crate::setup::note_backup_exported(&state.data_dir);
    crate::api::audit_pub(
        &state,
        &headers,
        "backup.copy",
        &format!("{name} → {}", dst.display()),
    );
    Ok(Json(json!({"ok": true, "path": dst.to_string_lossy()})))
}

#[derive(Deserialize)]
pub struct RestoreBody {
    #[serde(default)]
    pub passphrase: Option<String>,
    /// true = keine Sicherheitskopie des aktuellen Stands anlegen (nicht empfohlen)
    #[serde(default)]
    pub no_safety: bool,
}

/// POST /api/backups/{name}/restore – Sicherung prüfen, vormerken, App neu starten.
pub async fn api_restore(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
    Json(body): Json<RestoreBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_name(&name)?;
    let dd = state.data_dir.clone();
    let n2 = name.clone();
    let pp = body.passphrase.clone();
    let no_safety = body.no_safety;
    let (header, safety) =
        tokio::task::spawn_blocking(move || -> anyhow::Result<(Header, Option<String>)> {
            let path = backups_dir(&dd).join(&n2);
            let h = read_header(&path)?;
            if h.encrypted() && pp.as_deref().unwrap_or("").is_empty() {
                anyhow::bail!("Sicherung ist verschlüsselt – Passphrase erforderlich");
            }
            // Erst Passphrase prüfen, dann den aktuellen Stand sichern, dann prüfen + vormerken
            check_passphrase(&path, pp.as_deref())?;
            let safety = if no_safety {
                None
            } else {
                let (s, _) = create(
                    &dd,
                    "pre-restore",
                    &format!("vor Wiederherstellung von {n2}"),
                    Includes::default(),
                    None,
                )
                .map_err(|e| {
                    anyhow::anyhow!("Sicherheitskopie des aktuellen Stands fehlgeschlagen: {e}")
                })?;
                Some(s)
            };
            match stage_restore(&dd, &n2, pp.as_deref(), safety.clone()) {
                Ok(h) => Ok((h, safety)),
                Err(e) => {
                    if let Some(s) = &safety {
                        let _ = fs::remove_file(backups_dir(&dd).join(s));
                    }
                    Err(e)
                }
            }
        })
        .await
        .map_err(|e| ApiError::internal(e.into()))?
        .map_err(bad)?;
    prune_auto(&state.data_dir, keep_count().max(1) + 1);
    crate::api::audit_pub(
        &state,
        &headers,
        "backup.restore",
        &format!(
            "{name} (AV Pilot {}, {} Dateien), Sicherheitskopie: {}",
            header.app_version,
            header.files,
            safety.as_deref().unwrap_or("keine")
        ),
    );
    crate::applog::app(
        crate::applog::Level::Warn,
        "system",
        "backup.restore",
        &format!("Wiederherstellung von {name} vorgemerkt – App startet neu"),
        None,
    );
    restart_soon(state.clone());
    Ok(Json(json!({
        "ok": true,
        "restarting": true,
        "backup_version": header.app_version,
        "safety": safety,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "avp-backup-{tag}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample_data(d: &Path) {
        fs::write(d.join("auth.json"), b"{\"users\":[]}").unwrap();
        fs::write(d.join("store.json"), b"{\"connections\":[]}").unwrap();
        fs::create_dir_all(d.join("keys")).unwrap();
        fs::write(d.join("keys/k1"), b"PRIVATE").unwrap();
        fs::create_dir_all(d.join("ca")).unwrap();
        fs::write(d.join("ca/ca.json"), b"{}").unwrap();
        fs::create_dir_all(d.join("firmware")).unwrap();
        fs::write(d.join("firmware/fw.bin"), vec![7u8; 3 * CHUNK + 5]).unwrap();
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::write(d.join("logs/app.jsonl"), b"log").unwrap();
        fs::write(d.join(".store.json.1.2.tmp"), b"tmp").unwrap();
        let c = rusqlite::Connection::open(d.join("monitoring.db")).unwrap();
        c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES (42);")
            .unwrap();
        // Verbindung offen lassen wäre realistischer; WAL-Inhalt muss in der Kopie landen
        std::mem::forget(c);
    }

    #[test]
    fn version_compare() {
        assert!(parse_version("1.53.0") > parse_version("1.52.9"));
        assert!(parse_version("v2.0.0") > parse_version("1.99.99"));
        assert_eq!(parse_version("1.2"), (1, 2, 0));
    }

    #[test]
    fn roundtrip_encrypted_with_sqlite_snapshot() {
        let d = tmpdir("enc");
        sample_data(&d);
        let (name, h) = create(
            &d,
            "manual",
            "Test Notiz",
            Includes::default(),
            Some("geheim123"),
        )
        .unwrap();
        assert!(name.ends_with("-manuell-test-notiz.avpbak"), "{name}");
        assert!(h.encrypted());
        let path = backups_dir(&d).join(&name);
        // Inhalt nicht im Klartext lesbar
        let raw = fs::read(&path).unwrap();
        assert!(!raw.windows(7).any(|w| w == b"PRIVATE"));
        let out = d.join("out");
        let h2 = extract(&path, Some("geheim123"), &out).unwrap();
        assert_eq!(h2.files, h.files);
        assert_eq!(fs::read(out.join("keys/k1")).unwrap(), b"PRIVATE");
        assert_eq!(fs::read(out.join("ca/ca.json")).unwrap(), b"{}");
        assert_eq!(
            fs::read(out.join("firmware/fw.bin")).unwrap().len(),
            3 * CHUNK + 5
        );
        assert!(
            !out.join("logs").exists(),
            "App-Log standardmäßig nicht enthalten"
        );
        assert!(!out.join(".store.json.1.2.tmp").exists());
        let c = rusqlite::Connection::open(out.join("monitoring.db")).unwrap();
        let x: i64 = c.query_row("SELECT x FROM t", [], |r| r.get(0)).unwrap();
        assert_eq!(x, 42);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn wrong_passphrase_and_tampering_rejected() {
        let d = tmpdir("tamper");
        sample_data(&d);
        let (name, _) = create(&d, "manual", "", Includes::default(), Some("geheim123")).unwrap();
        let path = backups_dir(&d).join(&name);
        let e = extract(&path, Some("falsch-123"), &d.join("o1")).unwrap_err();
        assert!(e.to_string().contains("Passphrase"), "{e}");
        assert!(extract(&path, None, &d.join("o0")).is_err());
        // Kopf verändern (AAD) → Fehler
        let raw = fs::read(&path).unwrap();
        let s = String::from_utf8_lossy(&raw[..400]).to_string();
        let pos = s.find("\"manual\"").unwrap();
        let mut t = raw.clone();
        t[pos + 1] = b'M';
        let p2 = d.join("t.avpbak");
        fs::write(&p2, &t).unwrap();
        assert!(extract(&p2, Some("geheim123"), &d.join("o2")).is_err());
        // Abschneiden → Fehler
        let p3 = d.join("cut.avpbak");
        fs::write(&p3, &raw[..raw.len() - 40]).unwrap();
        assert!(extract(&p3, Some("geheim123"), &d.join("o3")).is_err());
        // Ein Byte im Datenteil kippen → Fehler
        let mut f = raw.clone();
        let n = f.len();
        f[n / 2] ^= 1;
        let p4 = d.join("flip.avpbak");
        fs::write(&p4, &f).unwrap();
        assert!(extract(&p4, Some("geheim123"), &d.join("o4")).is_err());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn options_exclude_parts() {
        let d = tmpdir("opts");
        sample_data(&d);
        let inc = Includes {
            history: false,
            firmware: false,
            logs: true,
            manuals: false,
        };
        let (name, _) = create(&d, "auto", "", inc, None).unwrap();
        let out = d.join("out");
        extract(&backups_dir(&d).join(&name), None, &out).unwrap();
        assert!(out.join("logs/app.jsonl").exists());
        assert!(!out.join("firmware").exists());
        assert!(!out.join("monitoring.db").exists());
        assert!(
            !out.join("backups").exists(),
            "Sicherungen nie in Sicherungen"
        );
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn path_traversal_rejected() {
        let d = tmpdir("trav");
        // Handgebaute Sicherung mit ../-Pfad
        let head = Header {
            format: FORMAT.into(),
            app_version: "1.0.0".into(),
            data_version: None,
            created_at: 1,
            kind: "manual".into(),
            note: String::new(),
            includes: Includes::default(),
            files: 1,
            data_bytes: 1,
            kdf: None,
        };
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(serde_json::to_string(&head).unwrap().as_bytes());
        buf.push(b'\n');
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tb = tar::Builder::new(gz);
        let mut th = tar::Header::new_gnu();
        th.set_size(1);
        th.set_mode(0o600);
        // set_path verweigert "..", daher Rohbytes in das Namensfeld schreiben
        {
            let name = b"../evil";
            let g = th.as_gnu_mut().unwrap();
            g.name[..name.len()].copy_from_slice(name);
        }
        th.set_cksum();
        tb.append(&th, &b"x"[..]).unwrap();
        buf.extend_from_slice(&tb.into_inner().unwrap().finish().unwrap());
        let p = d.join("evil.avpbak");
        fs::write(&p, &buf).unwrap();
        let e = extract(&p, None, &d.join("out")).unwrap_err();
        assert!(e.to_string().contains("unzulässig"), "{e}");
        assert!(!d.join("evil").exists());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn restore_swaps_data_and_keeps_excluded_parts() {
        let d = tmpdir("restore");
        sample_data(&d);
        let inc = Includes {
            history: true,
            firmware: false,
            logs: false,
            manuals: false,
        };
        let (name, _) = create(&d, "manual", "", inc, Some("geheim123")).unwrap();
        // Nach der Sicherung ändern sich Daten
        fs::write(d.join("store.json"), b"{\"connections\":[\"neu\"]}").unwrap();
        fs::write(d.join("neu.json"), b"x").unwrap();
        fs::write(d.join("firmware/fw2.bin"), b"neu").unwrap();
        stage_restore(&d, &name, Some("geheim123"), None).unwrap();
        assert!(d.join(PENDING).exists());
        let rep = on_startup(&d);
        assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
        assert!(rep.infos[0].contains("wiederhergestellt"));
        assert_eq!(
            fs::read(d.join("store.json")).unwrap(),
            b"{\"connections\":[]}"
        );
        assert!(
            !d.join("neu.json").exists(),
            "nach der Sicherung angelegte Datei entfernt"
        );
        assert!(
            d.join("firmware/fw2.bin").exists(),
            "nicht gesicherte Firmware bleibt"
        );
        assert!(d.join("logs/app.jsonl").exists(), "App-Log bleibt");
        assert!(!d.join(STAGING).exists() && !d.join(OLD).exists() && !d.join(PENDING).exists());
        assert!(backups_dir(&d).join(&name).exists(), "Sicherungen bleiben");
        assert!(backups_dir(&d).join(LAST_RESTORE).exists());
        fs::remove_dir_all(&d).ok();
    }

    /// Stromausfall mitten im Einspielen: Der zweite Anlauf setzt fort.
    #[test]
    fn restore_resumes_after_interruption() {
        for phase in 1..=2 {
            let d = tmpdir(&format!("resume{phase}"));
            sample_data(&d);
            let (name, _) = create(&d, "manual", "", Includes::default(), None).unwrap();
            fs::write(d.join("store.json"), b"{\"connections\":[\"neu\"]}").unwrap();
            fs::write(d.join("neu.json"), b"x").unwrap();
            stage_restore(&d, &name, None, None).unwrap();
            // Zwischenstand eines abgebrochenen Anlaufs nachstellen
            let old = d.join(OLD);
            fs::create_dir_all(&old).unwrap();
            if phase == 1 {
                // erst ein alter Eintrag ist beiseitegelegt
                fs::rename(d.join("store.json"), old.join("store.json")).unwrap();
            } else {
                // alle alten Einträge beiseite, ein neuer schon eingespielt
                for ent in fs::read_dir(&d).unwrap() {
                    let n = ent.unwrap().file_name().to_string_lossy().to_string();
                    if !keep_on_restore(&n, &Includes::default()) {
                        fs::rename(d.join(&n), old.join(&n)).unwrap();
                    }
                }
                fs::write(old.join(OLD_DONE), b"").unwrap();
                fs::rename(d.join(STAGING).join("store.json"), d.join("store.json")).unwrap();
            }
            let rep = on_startup(&d);
            assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
            assert_eq!(
                fs::read(d.join("store.json")).unwrap(),
                b"{\"connections\":[]}",
                "Phase {phase}"
            );
            assert!(!d.join("neu.json").exists(), "Phase {phase}");
            assert!(!d.join(STAGING).exists() && !d.join(OLD).exists());
            fs::remove_dir_all(&d).ok();
        }
    }

    #[test]
    fn manuals_optional_and_links_detached() {
        let d = tmpdir("manuals");
        sample_data(&d);
        // Handbuch-Ablage mit einer hochgeladenen Datei anlegen
        let id = {
            let m = crate::manuals::Manuals::load(&d);
            m.add_test_file(b"%PDF-1.4 handbuch")
        };
        let files = d.join("manuals/files");
        assert_eq!(fs::read_dir(&files).unwrap().count(), 1);
        // Ohne Handbücher: Datei fehlt, DB-Verweis getrennt
        let (name, h) = create(&d, "manual", "", Includes::default(), None).unwrap();
        assert!(!h.includes.manuals);
        let out = d.join("out1");
        extract(&backups_dir(&d).join(&name), None, &out).unwrap();
        assert!(!out.join("manuals").exists());
        let c = rusqlite::Connection::open(out.join("manuals.db")).unwrap();
        let (file, status): (Option<String>, String) = c
            .query_row("SELECT file, status FROM docs WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert!(file.is_none(), "Verweis getrennt");
        assert_eq!(status, "missing");
        drop(c);
        // Das Original bleibt unverändert verknüpft
        let c = rusqlite::Connection::open(d.join("manuals.db")).unwrap();
        let file: Option<String> = c
            .query_row("SELECT file FROM docs WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert!(file.is_some());
        drop(c);
        // Mit Handbüchern: Datei und Verweis enthalten
        let inc = Includes {
            manuals: true,
            ..Includes::default()
        };
        let (name2, _) = create(&d, "manual", "mit", inc, None).unwrap();
        let out2 = d.join("out2");
        extract(&backups_dir(&d).join(&name2), None, &out2).unwrap();
        assert_eq!(fs::read_dir(out2.join("manuals/files")).unwrap().count(), 1);
        let c = rusqlite::Connection::open(out2.join("manuals.db")).unwrap();
        let status: String = c
            .query_row("SELECT status FROM docs WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "ok");
        drop(c);
        // Wiederherstellen ohne Handbücher: Dateien bleiben, Eintrag wird beim Laden neu verknüpft
        stage_restore(&d, &name, None, None).unwrap();
        on_startup(&d);
        assert_eq!(fs::read_dir(&files).unwrap().count(), 1, "Dateien bleiben");
        let m = crate::manuals::Manuals::load(&d);
        assert_eq!(m.get(id).unwrap().unwrap().status, "ok");
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn restore_of_old_backup_keeps_manuals_db() {
        let d = tmpdir("oldmanuals");
        sample_data(&d);
        let (name, _) = create(&d, "manual", "", Includes::default(), None).unwrap();
        // Sicherung „vor 1.58“ simulieren: danach erst Handbücher anlegen
        fs::remove_file(d.join("manuals.db")).ok();
        let id = {
            let m = crate::manuals::Manuals::load(&d);
            m.add_test_file(b"%PDF-1.4 neu")
        };
        // manuals.db aus der Sicherung entfernen = alte Sicherung
        stage_restore(&d, &name, None, None).unwrap();
        fs::remove_file(d.join(STAGING).join("manuals.db")).ok();
        on_startup(&d);
        let m = crate::manuals::Manuals::load(&d);
        assert_eq!(
            m.get(id).unwrap().unwrap().status,
            "ok",
            "vorhandene Handbücher bleiben"
        );
        fs::remove_dir_all(&d).ok();
    }

    /// Unverschlüsselt ist der Kopf kein AAD: Schreiber-Version direkt ersetzen.
    fn patch_app_version(p: &Path, to: &str) {
        let raw = fs::read(p).unwrap();
        let first_nl = raw.iter().position(|b| *b == b'\n').unwrap() + 1;
        let second_nl = first_nl + raw[first_nl..].iter().position(|b| *b == b'\n').unwrap() + 1;
        let head = String::from_utf8(raw[first_nl..second_nl].to_vec())
            .unwrap()
            .replacen(
                &format!("\"app_version\":\"{}\"", version()),
                &format!("\"app_version\":\"{to}\""),
                1,
            );
        let mut out = raw[..first_nl].to_vec();
        out.extend_from_slice(head.as_bytes());
        out.extend_from_slice(&raw[second_nl..]);
        fs::write(p, &out).unwrap();
    }

    #[test]
    fn newer_backup_refused() {
        let d = tmpdir("newer");
        sample_data(&d);
        // Daten ohne Versionsdatei, geschrieben von einer neueren App → abgelehnt
        let (name, _) = create(&d, "manual", "", Includes::default(), None).unwrap();
        patch_app_version(&backups_dir(&d).join(&name), "99.0.0");
        let e = stage_restore(&d, &name, None, None).unwrap_err();
        assert!(e.to_string().contains("neuer"), "{e}");
        assert!(!d.join(PENDING).exists());
        // Rückweg nach misslungenem Update: neuere App hat den alten Datenstand gesichert → erlaubt
        fs::write(
            d.join(VERSION_FILE),
            br#"{"version":"1.0.0","updated_at":1}"#,
        )
        .unwrap();
        let (name2, h2) = create(&d, "auto", "", Includes::default(), None).unwrap();
        assert_eq!(h2.data_version.as_deref(), Some("1.0.0"));
        patch_app_version(&backups_dir(&d).join(&name2), "99.0.0");
        stage_restore(&d, &name2, None, None).unwrap();
        assert!(d.join(PENDING).exists());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn startup_snapshot_on_version_change_and_prune() {
        let d = tmpdir("startup");
        // Leeres Verzeichnis: keine Sicherung
        let rep = on_startup(&d);
        assert!(rep.infos.is_empty() && list(&d).is_empty());
        sample_data(&d);
        // Ohne Versionsdatei (vor 1.53) → automatische Sicherung
        let rep = on_startup(&d);
        assert!(
            rep.infos
                .iter()
                .any(|m| m.contains("Automatische Sicherung")),
            "{rep:?}"
        );
        assert_eq!(list(&d).len(), 1);
        assert_eq!(list(&d)[0].kind, "auto");
        mark_version(&d);
        assert_eq!(data_version(&d).as_deref(), Some(version()));
        // Gleiche Version → keine weitere Sicherung
        on_startup(&d);
        assert_eq!(list(&d).len(), 1);
        // Mehrere automatische Stände → nur `keep` bleiben, manuelle nie gelöscht
        for i in 0..4 {
            let (n, _) = create(&d, "auto", "", Includes::default(), None).unwrap();
            // Erstellungszeit unterscheidbar machen
            let p = backups_dir(&d).join(&n);
            let np = backups_dir(&d).join(format!("x{i}-{n}"));
            fs::rename(p, np).unwrap();
        }
        create(&d, "manual", "", Includes::default(), Some("geheim123")).unwrap();
        prune_auto(&d, 2);
        let l = list(&d);
        assert_eq!(l.iter().filter(|b| b.kind == "auto").count(), 2);
        assert_eq!(l.iter().filter(|b| b.kind == "manual").count(), 1);
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn startup_work_detected_and_failure_reported() {
        let d = tmpdir("startwork");
        assert_eq!(startup_work(&d), None, "leeres Verzeichnis");
        sample_data(&d);
        assert_eq!(startup_work(&d), Some(StartupWork::Backup));
        mark_version(&d);
        assert_eq!(startup_work(&d), None, "gleiche Version");
        fs::write(d.join(PENDING), b"{}").unwrap();
        assert_eq!(startup_work(&d), Some(StartupWork::Restore));
        fs::remove_file(d.join(PENDING)).unwrap();
        // Sicherung scheitert (Sicherungsordner ist eine Datei) → backup_failed, kein Start
        fs::write(
            d.join(VERSION_FILE),
            br#"{"version":"1.0.0","updated_at":1}"#,
        )
        .unwrap();
        fs::write(backups_dir(&d), b"x").unwrap();
        let mut seen = Vec::new();
        let rep = on_startup_with(&d, &mut |w| seen.push(w));
        assert_eq!(seen, vec![StartupWork::Backup]);
        assert!(rep.backup_failed.is_some(), "{rep:?}");
        assert_eq!(
            data_version(&d).as_deref(),
            Some("1.0.0"),
            "Datenstand unverändert"
        );
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn names_validated() {
        assert!(valid_name("avpilot-1.53.0-20261213-101010-manuell.avpbak"));
        assert!(!valid_name("../x.avpbak"));
        assert!(!valid_name(".tmp-x.avpbak"));
        assert!(!valid_name("x.json"));
        assert!(!valid_name("a b.avpbak"));
    }
}
