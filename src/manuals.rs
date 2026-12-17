//! Handbücher, Datenblätter und weitere technische Dokumentation zu Geräten (seit v1.58.0).
//!
//! - **Ablage:** Metadaten in `data/manuals.db` (SQLite), Dateien inhaltsadressiert in
//!   `data/manuals/files/<sha256>.<ext>` (gleiche Datei für mehrere Einträge nur einmal).
//!   Ein Eintrag gilt für einen Hersteller und optional ein Modell; die Geräteansicht zeigt
//!   alle Einträge, deren Hersteller (und ggf. Modell) zum Gerät passen.
//! - **Quellen:** Admins tragen eine Adresse ein (die App lädt die Datei herunter), speichern
//!   eine Adresse nur als Link (z. B. Support-Seite des Herstellers) oder laden eine Datei hoch.
//!   Die App sucht **nicht** selbst im Internet (kein Scraping, kein Raten von Adressen);
//!   sie schlägt nur die bekannte Support-Seite des Herstellers und eine Websuche vor, die der
//!   Benutzer im eigenen Browser öffnet.
//! - **Regelbetrieb geht vor:** genau ein Download zur Zeit, bandbreitenbegrenzt
//!   (Standard 256 KiB/s), Pause zwischen Downloads, abschaltbar (Pause), Größengrenzen pro
//!   Datei und insgesamt sowie eine Reserve von 1 GiB freiem Speicher. Vorübergehende Fehler
//!   werden höchstens dreimal mit wachsendem Abstand wiederholt.
//! - **Komplett-Sicherung:** Die Datenbank ist immer Teil der Sicherung. Ohne Handbücher
//!   trennt [`detach_files`] in der Momentaufnahme die Verweise auf die Dateien (Status
//!   „missing“), die Wiederherstellung bleibt so stimmig. Beim Start verknüpft [`Manuals::load`]
//!   Einträge wieder mit noch vorhandenen Dateien (gleiche Prüfsumme) und räumt verwaiste auf.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Path as AxPath, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::state::AppState;

pub const DB_FILE: &str = "manuals.db";
pub const DIR: &str = "manuals";
const FILES: &str = "files";
const MB: u64 = 1_048_576;
/// So viel Speicher bleibt immer frei (Bytes).
const RESERVE: u64 = 1024 * MB;
/// Pause zwischen zwei Downloads.
const GAP: Duration = Duration::from_secs(5);
/// Höchstens so viele Versuche bei vorübergehenden Fehlern.
const MAX_ATTEMPTS: i64 = 3;
/// Arten von Dokumenten (Schlüssel für die UI-Texte man.kind.*).
pub const KINDS: &[&str] = &[
    "datasheet",
    "manual",
    "quickstart",
    "install",
    "release_notes",
    "api",
    "other",
];
/// Dateiendungen, die als solche gespeichert werden (sonst „bin“).
const KNOWN_EXT: &[&str] = &[
    "pdf", "zip", "txt", "md", "png", "jpg", "jpeg", "doc", "docx", "xls", "xlsx", "csv", "mib",
    "my", "chm", "epub", "xml", "json",
];

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Vergleichsschlüssel für Hersteller/Modell: klein, Leerraum zusammengefasst.
pub fn norm_key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn clip(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(n)
        .collect::<String>()
        .trim()
        .to_string()
}

// ---------------------------------------------------------------------------
// Einstellungen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Downloads angehalten
    pub paused: bool,
    /// Bandbreite in KiB/s (16 … 102400)
    pub rate_kib: u32,
    /// größte Datei (MB, 1 … 2048)
    pub max_file_mb: u32,
    /// Speichergrenze für alle Dokumente (MB, 16 … 32768)
    pub max_total_mb: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            paused: false,
            rate_kib: 256,
            max_file_mb: 200,
            max_total_mb: 2048,
        }
    }
}

impl Settings {
    fn clamp(mut self) -> Self {
        self.rate_kib = self.rate_kib.clamp(16, 102_400);
        self.max_file_mb = self.max_file_mb.clamp(1, 2048);
        self.max_total_mb = self.max_total_mb.clamp(16, 32_768);
        self
    }
    fn rate_bytes(&self) -> u64 {
        self.rate_kib as u64 * 1024
    }
}

// ---------------------------------------------------------------------------
// Datensatz
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
pub struct Doc {
    pub id: i64,
    pub vendor: String,
    pub model: String,
    pub title: String,
    pub kind: String,
    /// url (herunterladen) | link (nur Verweis) | upload
    pub source: String,
    pub url: String,
    pub filename: String,
    pub mime: String,
    pub ext: String,
    pub size: i64,
    pub sha256: String,
    /// Pfad relativ zu data/manuals (None = keine Datei verknüpft)
    #[serde(skip)]
    pub file: Option<String>,
    /// link | queued | downloading | ok | error | missing
    pub status: String,
    pub error: String,
    pub added_by: String,
    pub added_at: i64,
    pub fetched_at: i64,
    pub attempts: i64,
    pub next_try: i64,
    /// Fortschritt des laufenden Downloads (Bytes, gesamt)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<(u64, Option<u64>)>,
}

impl Doc {
    pub fn has_file(&self) -> bool {
        self.file.is_some()
    }
}

const COLS: &str = "id, vendor, model, title, kind, source, url, filename, mime, ext, size, sha256, file, status, error, added_by, added_at, fetched_at, attempts, next_try";

fn row_doc(r: &rusqlite::Row) -> rusqlite::Result<Doc> {
    Ok(Doc {
        id: r.get(0)?,
        vendor: r.get(1)?,
        model: r.get(2)?,
        title: r.get(3)?,
        kind: r.get(4)?,
        source: r.get(5)?,
        url: r.get(6)?,
        filename: r.get(7)?,
        mime: r.get(8)?,
        ext: r.get(9)?,
        size: r.get(10)?,
        sha256: r.get(11)?,
        file: r.get(12)?,
        status: r.get(13)?,
        error: r.get(14)?,
        added_by: r.get(15)?,
        added_at: r.get(16)?,
        fetched_at: r.get(17)?,
        attempts: r.get(18)?,
        next_try: r.get(19)?,
        progress: None,
    })
}

fn init(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE IF NOT EXISTS docs(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            vendor TEXT NOT NULL, vendor_key TEXT NOT NULL,
            model TEXT NOT NULL DEFAULT '', model_key TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL, kind TEXT NOT NULL, source TEXT NOT NULL,
            url TEXT NOT NULL DEFAULT '', filename TEXT NOT NULL DEFAULT '',
            mime TEXT NOT NULL DEFAULT '', ext TEXT NOT NULL DEFAULT '',
            size INTEGER NOT NULL DEFAULT 0, sha256 TEXT NOT NULL DEFAULT '',
            file TEXT, status TEXT NOT NULL, error TEXT NOT NULL DEFAULT '',
            added_by TEXT NOT NULL DEFAULT '', added_at INTEGER NOT NULL,
            fetched_at INTEGER NOT NULL DEFAULT 0, attempts INTEGER NOT NULL DEFAULT 0,
            next_try INTEGER NOT NULL DEFAULT 0);
         CREATE INDEX IF NOT EXISTS docs_vendor ON docs(vendor_key, model_key);
         CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);",
    )
}

/// Trennt in einer (kopierten) Datenbank alle Verweise auf gespeicherte Dateien.
/// Für Komplett-Sicherungen ohne Handbücher: Einträge bleiben (Titel, Adresse,
/// Prüfsumme), gelten aber als „nicht vorhanden“ und lassen sich neu laden.
pub fn detach_files(db: &Path) -> anyhow::Result<usize> {
    let c = Connection::open(db)?;
    let n = c.execute(
        "UPDATE docs SET file = NULL,
            status = CASE WHEN source = 'link' THEN 'link' ELSE 'missing' END,
            error = '' WHERE file IS NOT NULL OR status IN ('queued','downloading')",
        [],
    )?;
    c.execute(
        "INSERT OR REPLACE INTO meta(k, v) VALUES('detached_at', ?1)",
        [now().to_string()],
    )?;
    Ok(n)
}

// ---------------------------------------------------------------------------
// Prüfungen
// ---------------------------------------------------------------------------

/// Adresse prüfen: nur http/https, keine Zugangsdaten, nicht der Controller selbst.
pub fn check_url(s: &str) -> Result<reqwest::Url, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Bitte eine Adresse angeben".into());
    }
    if s.len() > 2048 {
        return Err("Adresse zu lang (max. 2048 Zeichen)".into());
    }
    let u = reqwest::Url::parse(s).map_err(|_| "Ungültige Adresse".to_string())?;
    if u.scheme() != "http" && u.scheme() != "https" {
        return Err("Nur http:// und https:// sind erlaubt".into());
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err("Zugangsdaten in der Adresse sind nicht erlaubt".into());
    }
    let host = u.host_str().unwrap_or("").to_ascii_lowercase();
    if host.is_empty() {
        return Err("Adresse ohne Host".into());
    }
    #[cfg(test)]
    if tests::ALLOW_LOCAL.with(|c| c.get()) {
        return Ok(u);
    }
    if host == "localhost" || host.ends_with(".localhost") {
        return Err("Adressen auf dem Controller selbst sind nicht erlaubt".into());
    }
    // Die geparste Form der Adresse prüfen: Sie erfasst auch Schreibweisen wie
    // „2130706433“, „0x7f.1“ oder „[::ffff:127.0.0.1]“. Namen werden beim Verbinden
    // geprüft (siehe `GuardedResolver`).
    let ip = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<std::net::IpAddr>()
        .ok();
    if ip.is_some_and(ip_blocked) {
        return Err("Diese Adresse ist nicht erlaubt (Loopback/Link-Local/Multicast)".into());
    }
    Ok(u)
}

/// Adressen, von denen keine Handbücher geladen werden: der Controller selbst
/// (Loopback, unbestimmt), Link-Local, Multicast und Broadcast. IPv6-Adressen, die
/// eine IPv4-Adresse einbetten (`::ffff:a.b.c.d`), zählen wie diese.
pub fn ip_blocked(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v) => {
            v.is_loopback()
                || v.is_unspecified()
                || v.is_link_local()
                || v.is_multicast()
                || v.is_broadcast()
        }
        std::net::IpAddr::V6(v) => match v.to_ipv4_mapped() {
            Some(v4) => ip_blocked(std::net::IpAddr::V4(v4)),
            None => {
                v.is_loopback()
                    || v.is_unspecified()
                    || v.is_multicast()
                    || (v.segments()[0] & 0xffc0) == 0xfe80
            }
        },
    }
}

/// Namensauflösung für den Handbuch-Download: verwirft gesperrte Adressen. So führt
/// auch ein Name, der auf 127.0.0.1 zeigt (oder nach der Prüfung umgebogen wird), nicht
/// auf den Controller selbst.
struct GuardedResolver;

impl reqwest::dns::Resolve for GuardedResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let host = name.as_str().to_string();
            let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| !ip_blocked(a.ip()))
                .collect();
            if addrs.is_empty() {
                return Err(format!(
                    "{host}: Name zeigt auf eine nicht erlaubte Adresse (Loopback/Link-Local/Multicast)"
                )
                .into());
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// Dateiart anhand der ersten Bytes, des Content-Type und des Namens bestimmen.
/// Webseiten werden abgelehnt: sie gehören als Link gespeichert, nicht als Datei.
pub fn classify(head: &[u8], mime: &str, name: &str) -> Result<(String, String), String> {
    let mime = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if head.starts_with(b"%PDF") {
        return Ok(("pdf".into(), "application/pdf".into()));
    }
    if head.starts_with(b"PK\x03\x04") {
        let e = name_ext(name).filter(|e| ["docx", "xlsx", "epub"].contains(&e.as_str()));
        let e = e.unwrap_or_else(|| "zip".into());
        return Ok((e, "application/zip".into()));
    }
    if head.starts_with(b"\x89PNG") {
        return Ok(("png".into(), "image/png".into()));
    }
    if head.starts_with(&[0xff, 0xd8, 0xff]) {
        return Ok(("jpg".into(), "image/jpeg".into()));
    }
    let lower: String = String::from_utf8_lossy(&head[..head.len().min(512)])
        .trim_start_matches('\u{feff}')
        .trim_start()
        .chars()
        .take(64)
        .collect::<String>()
        .to_ascii_lowercase();
    if mime == "text/html"
        || mime == "application/xhtml+xml"
        || lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || lower.starts_with("<head")
    {
        return Err(
            "Die Adresse liefert eine Webseite statt eines Dokuments. Bitte die direkte Adresse der Datei angeben oder die Seite als Link speichern."
                .into(),
        );
    }
    let ext = name_ext(name);
    if let Some(e) = ext.as_deref() {
        if KNOWN_EXT.contains(&e) {
            let m = match e {
                "txt" | "md" | "mib" | "my" | "csv" => "text/plain",
                "xml" => "application/xml",
                "json" => "application/json",
                _ => "application/octet-stream",
            };
            return Ok((e.to_string(), m.into()));
        }
    }
    if mime.starts_with("text/plain") {
        return Ok(("txt".into(), "text/plain".into()));
    }
    Ok(("bin".into(), "application/octet-stream".into()))
}

fn name_ext(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (_, e) = base.rsplit_once('.')?;
    let e = e.to_ascii_lowercase();
    (!e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())).then_some(e)
}

/// Dateiname aus Content-Disposition oder dem letzten Pfadteil der Adresse.
fn filename_of(cd: Option<&str>, url: &reqwest::Url) -> String {
    if let Some(cd) = cd {
        for part in cd.split(';') {
            let p = part.trim();
            if let Some(v) = p.strip_prefix("filename=") {
                let v = v.trim_matches('"');
                if !v.is_empty() {
                    return clip(v.rsplit(['/', '\\']).next().unwrap_or(v), 160);
                }
            }
        }
    }
    let last = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or("")
        .to_string();
    clip(&pct_decode(&last), 160)
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hx = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hx(b[i + 1]), hx(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

// ---------------------------------------------------------------------------
// Hersteller-Support-Seiten (feste, geprüfte Liste – keine Suche, kein Raten)
// ---------------------------------------------------------------------------

/// (Stichwörter, Anzeigename, Support-/Download-Seite)
const VENDORS: &[(&[&str], &str, &str)] = &[
    (&["netgear"], "NETGEAR", "https://www.netgear.com/support/"),
    (
        &["crestron"],
        "Crestron",
        "https://www.crestron.com/Support",
    ),
    (
        &["amx", "harman"],
        "AMX / HARMAN",
        "https://harman.helpjuice.com/en_US/general-amx-inquiries",
    ),
    (
        &["matrox"],
        "Matrox Video",
        "https://video.matrox.com/en/apps/drivers/home",
    ),
    (
        &["lightware"],
        "Lightware",
        "https://lightware.com/support/guides-and-white-papers",
    ),
    (
        &["audinate", "dante"],
        "Audinate (Dante)",
        "https://audinate.com/support",
    ),
    (&["biamp"], "Biamp", "https://support.biamp.com/"),
    (
        &["qsc", "q-sys"],
        "Q-SYS (QSC)",
        "https://q-syshelp.qsc.com/Content/Support.htm",
    ),
    (&["barco"], "Barco", "https://www.barco.com/en/support"),
    (&["shure"], "Shure", "https://www.shure.com/en-US/support"),
    (
        &["blackmagic"],
        "Blackmagic Design",
        "https://www.blackmagicdesign.com/support",
    ),
    (&["aja"], "AJA", "https://www.aja.com/support"),
    (&["extron"], "Extron", "https://www.extron.com/"),
];

/// Bekannte Support-Seite eines Herstellers (Name, Adresse).
pub fn vendor_link(vendor: &str) -> Option<(&'static str, &'static str)> {
    let key = norm_key(vendor);
    if key.is_empty() {
        return None;
    }
    let tokens: Vec<&str> = key
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    VENDORS.iter().find_map(|(aliases, name, url)| {
        aliases
            .iter()
            .any(|a| {
                if a.chars().all(|c| c.is_ascii_alphanumeric()) {
                    tokens.contains(a)
                } else {
                    key.contains(a)
                }
            })
            .then_some((*name, *url))
    })
}

/// Websuche, die der Benutzer im eigenen Browser öffnet (die App selbst sucht nicht).
pub fn search_url(vendor: &str, model: &str) -> Option<String> {
    let q = format!("{} {} datasheet manual pdf", vendor.trim(), model.trim());
    if vendor.trim().is_empty() && model.trim().is_empty() {
        return None;
    }
    reqwest::Url::parse_with_params("https://duckduckgo.com/", &[("q", q.trim())])
        .ok()
        .map(|u| u.to_string())
}

// ---------------------------------------------------------------------------
// Ablage
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Current {
    id: i64,
    title: String,
    done: u64,
    total: Option<u64>,
}

pub struct Manuals {
    dir: PathBuf,
    conn: Mutex<Connection>,
    settings: Mutex<Settings>,
    current: Mutex<Option<Current>>,
    /// Download dieses Eintrags abbrechen (gelöscht)
    cancel: AtomicI64,
    wake: tokio::sync::Notify,
}

pub struct NewDoc {
    pub vendor: String,
    pub model: String,
    pub title: String,
    pub kind: String,
    pub source: String,
    pub url: String,
    pub added_by: String,
}

impl Manuals {
    pub fn load(data_dir: &Path) -> Self {
        let dir = data_dir.join(DIR);
        let _ = fs::create_dir_all(dir.join(FILES));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        }
        let path = data_dir.join(DB_FILE);
        let conn = match Connection::open(&path).and_then(|c| init(&c).map(|_| c)) {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(
                    "Handbuch-Datenbank {} nicht nutzbar ({e}) – verwende In-Memory-Datenbank",
                    path.display()
                );
                let c = Connection::open_in_memory().expect("SQLite in-memory");
                init(&c).expect("SQLite-Schema");
                c
            }
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if path.exists() {
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
            }
        }
        let settings = conn
            .query_row("SELECT v FROM meta WHERE k = 'settings'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
            .clamp();
        let m = Manuals {
            dir,
            conn: Mutex::new(conn),
            settings: Mutex::new(settings),
            current: Mutex::new(None),
            cancel: AtomicI64::new(0),
            wake: tokio::sync::Notify::new(),
        };
        if let Err(e) = m.reconcile() {
            tracing::warn!("Handbücher: Abgleich mit der Ablage fehlgeschlagen: {e}");
        }
        m
    }

    fn file_path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    fn rel_name(sha: &str, ext: &str) -> String {
        format!("{FILES}/{sha}.{ext}")
    }

    /// Beim Start: unterbrochene Downloads neu einreihen, fehlende Dateien kennzeichnen,
    /// getrennte Einträge mit noch vorhandenen Dateien verknüpfen, Verwaistes löschen.
    fn reconcile(&self) -> anyhow::Result<()> {
        let c = self.conn.lk();
        c.execute(
            "UPDATE docs SET status = 'queued' WHERE status = 'downloading'",
            [],
        )?;
        let docs: Vec<Doc> = {
            let mut st = c.prepare(&format!("SELECT {COLS} FROM docs"))?;
            let v = st
                .query_map([], row_doc)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        let mut keep = std::collections::HashSet::new();
        for d in &docs {
            if !d.sha256.is_empty() && !d.ext.is_empty() {
                keep.insert(format!("{}.{}", d.sha256, d.ext));
            }
            match &d.file {
                Some(rel) if !self.file_path(rel).is_file() => {
                    c.execute(
                        "UPDATE docs SET file = NULL, status = 'missing' WHERE id = ?1",
                        [d.id],
                    )?;
                }
                None if d.status == "missing" && !d.sha256.is_empty() && !d.ext.is_empty() => {
                    let rel = Self::rel_name(&d.sha256, &d.ext);
                    if self.file_path(&rel).is_file() {
                        c.execute(
                            "UPDATE docs SET file = ?2, status = 'ok', error = '' WHERE id = ?1",
                            params![d.id, rel],
                        )?;
                    }
                }
                _ => {}
            }
        }
        drop(c);
        // Verwaiste Dateien und abgebrochene Downloads entfernen
        for dir in [self.dir.clone(), self.dir.join(FILES)] {
            if let Ok(rd) = fs::read_dir(&dir) {
                for ent in rd.flatten() {
                    let name = ent.file_name().to_string_lossy().to_string();
                    let p = ent.path();
                    if !p.is_file() {
                        continue;
                    }
                    let tmp = name.ends_with(".tmp");
                    if tmp || (dir.ends_with(FILES) && !keep.contains(&name)) {
                        let _ = fs::remove_file(&p);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        self.settings.lk().clone()
    }

    pub fn set_settings(&self, s: Settings) -> anyhow::Result<Settings> {
        let s = s.clamp();
        self.conn.lk().execute(
            "INSERT OR REPLACE INTO meta(k, v) VALUES('settings', ?1)",
            [serde_json::to_string(&s)?],
        )?;
        *self.settings.lk() = s.clone();
        self.wake.notify_one();
        Ok(s)
    }

    fn with_progress(&self, mut d: Doc) -> Doc {
        if let Some(c) = self.current.lk().as_ref() {
            if c.id == d.id {
                d.progress = Some((c.done, c.total));
            }
        }
        d
    }

    /// Einträge, die zu Hersteller + Modell eines Geräts passen.
    pub fn list_for(&self, vendor: &str, model: &str) -> anyhow::Result<Vec<Doc>> {
        let (vk, mk) = (norm_key(vendor), norm_key(model));
        if vk.is_empty() {
            return Ok(Vec::new());
        }
        let c = self.conn.lk();
        let mut st = c.prepare(&format!(
            "SELECT {COLS} FROM docs WHERE vendor_key = ?1 AND (model_key = '' OR model_key = ?2)
             ORDER BY model_key = '', kind, title COLLATE NOCASE"
        ))?;
        let v = st
            .query_map(params![vk, mk], row_doc)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(st);
        drop(c);
        Ok(v.into_iter().map(|d| self.with_progress(d)).collect())
    }

    pub fn get(&self, id: i64) -> anyhow::Result<Option<Doc>> {
        let c = self.conn.lk();
        Ok(c.query_row(
            &format!("SELECT {COLS} FROM docs WHERE id = ?1"),
            [id],
            row_doc,
        )
        .optional()?)
    }

    pub fn add(&self, n: NewDoc) -> anyhow::Result<i64> {
        let status = if n.source == "link" { "link" } else { "queued" };
        let c = self.conn.lk();
        c.execute(
            "INSERT INTO docs(vendor, vendor_key, model, model_key, title, kind, source, url, status, added_by, added_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                n.vendor,
                norm_key(&n.vendor),
                n.model,
                norm_key(&n.model),
                n.title,
                n.kind,
                n.source,
                n.url,
                status,
                n.added_by,
                now()
            ],
        )?;
        let id = c.last_insert_rowid();
        drop(c);
        if status == "queued" {
            self.wake.notify_one();
        }
        Ok(id)
    }

    /// Hochgeladene Datei (bereits unter `tmp` gespeichert) übernehmen.
    #[allow(clippy::too_many_arguments)]
    fn add_file(
        &self,
        n: NewDoc,
        tmp: &Path,
        size: u64,
        sha: &str,
        ext: &str,
        mime: &str,
        filename: &str,
    ) -> anyhow::Result<i64> {
        let rel = self.store_file(tmp, sha, ext)?;
        let c = self.conn.lk();
        c.execute(
            "INSERT INTO docs(vendor, vendor_key, model, model_key, title, kind, source, url, filename, mime, ext, size, sha256, file, status, added_by, added_at, fetched_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'upload', '', ?7, ?8, ?9, ?10, ?11, ?12, 'ok', ?13, ?14, ?14)",
            params![
                n.vendor,
                norm_key(&n.vendor),
                n.model,
                norm_key(&n.model),
                n.title,
                n.kind,
                filename,
                mime,
                ext,
                size as i64,
                sha,
                rel,
                n.added_by,
                now()
            ],
        )?;
        Ok(c.last_insert_rowid())
    }

    /// Demo-Szenarien: Dokument aus Bytes ablegen (PDF).
    pub fn demo_add(&self, n: NewDoc, content: &[u8], filename: &str) -> anyhow::Result<i64> {
        use sha2::Digest;
        let sha: String = sha2::Sha256::digest(content)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let (ext, mime) = classify(content, "", filename).map_err(|e| anyhow::anyhow!(e))?;
        let tmp = self.dir.join(format!("demo-{}.tmp", &sha[..16]));
        fs::write(&tmp, content)?;
        let r = self.add_file(n, &tmp, content.len() as u64, &sha, &ext, &mime, filename);
        if r.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        r
    }

    /// Alle Einträge löschen, die `who` hinzugefügt hat (Demo-Szenarien).
    pub fn delete_added_by(&self, who: &str) -> usize {
        let ids: Vec<i64> = {
            let c = self.conn.lk();
            let Ok(mut st) = c.prepare("SELECT id FROM docs WHERE added_by = ?1") else {
                return 0;
            };
            st.query_map([who], |r| r.get(0))
                .map(|it| it.filter_map(Result::ok).collect())
                .unwrap_or_default()
        };
        ids.iter()
            .filter(|id| matches!(self.delete(**id), Ok(Some(_))))
            .count()
    }

    /// Temporäre Datei in die inhaltsadressierte Ablage verschieben.
    fn store_file(&self, tmp: &Path, sha: &str, ext: &str) -> anyhow::Result<String> {
        let rel = Self::rel_name(sha, ext);
        let dst = self.file_path(&rel);
        fs::create_dir_all(self.dir.join(FILES))?;
        if dst.is_file() {
            let _ = fs::remove_file(tmp);
        } else {
            fs::rename(tmp, &dst)?;
        }
        Ok(rel)
    }

    /// Eintrag löschen; die Datei nur, wenn kein anderer Eintrag sie nutzt.
    pub fn delete(&self, id: i64) -> anyhow::Result<Option<Doc>> {
        let Some(d) = self.get(id)? else {
            return Ok(None);
        };
        let c = self.conn.lk();
        c.execute("DELETE FROM docs WHERE id = ?1", [id])?;
        let still_used: i64 = if d.sha256.is_empty() {
            0
        } else {
            c.query_row(
                "SELECT COUNT(*) FROM docs WHERE sha256 = ?1 AND ext = ?2",
                params![d.sha256, d.ext],
                |r| r.get(0),
            )?
        };
        drop(c);
        if let Some(rel) = &d.file {
            if still_used == 0 {
                let _ = fs::remove_file(self.file_path(rel));
            }
        }
        if self.current.lk().as_ref().map(|c| c.id) == Some(id) {
            self.cancel.store(id, Ordering::SeqCst);
        }
        Ok(Some(d))
    }

    /// Erneut herunterladen (nach Fehler oder wenn die Datei fehlt).
    pub fn retry(&self, id: i64) -> anyhow::Result<bool> {
        let n = self.conn.lk().execute(
            "UPDATE docs SET status = 'queued', error = '', attempts = 0, next_try = 0
             WHERE id = ?1 AND source = 'url' AND status IN ('error','missing','queued')",
            [id],
        )?;
        self.wake.notify_one();
        Ok(n > 0)
    }

    /// Alle fehlenden/fehlerhaften Downloads erneut einreihen.
    pub fn retry_all(&self) -> anyhow::Result<usize> {
        let n = self.conn.lk().execute(
            "UPDATE docs SET status = 'queued', error = '', attempts = 0, next_try = 0
             WHERE source = 'url' AND status IN ('error','missing')",
            [],
        )?;
        self.wake.notify_one();
        Ok(n)
    }

    /// Belegter Speicher (jede Datei einmal gezählt).
    pub fn used_bytes(&self) -> u64 {
        self.conn
            .lk()
            .query_row(
                "SELECT COALESCE(SUM(size), 0) FROM (SELECT DISTINCT file, size FROM docs WHERE file IS NOT NULL)",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as u64
    }

    pub fn counts(&self) -> (i64, i64, i64, i64) {
        self.conn
            .lk()
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(status IN ('queued','downloading')), 0),
                        COALESCE(SUM(status = 'error'), 0),
                        COALESCE(SUM(status = 'missing'), 0) FROM docs",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap_or((0, 0, 0, 0))
    }

    fn next_due(&self) -> anyhow::Result<Option<Doc>> {
        let c = self.conn.lk();
        Ok(c.query_row(
            &format!(
                "SELECT {COLS} FROM docs WHERE status = 'queued' AND source = 'url' AND next_try <= ?1 ORDER BY id LIMIT 1"
            ),
            [now()],
            row_doc,
        )
        .optional()?)
    }

    fn earliest_retry(&self) -> Option<i64> {
        self.conn
            .lk()
            .query_row(
                "SELECT MIN(next_try) FROM docs WHERE status = 'queued' AND source = 'url'",
                [],
                |r| r.get::<_, Option<i64>>(0),
            )
            .ok()
            .flatten()
    }

    fn set_status(&self, id: i64, status: &str, error: &str) {
        let _ = self.conn.lk().execute(
            "UPDATE docs SET status = ?2, error = ?3 WHERE id = ?1",
            params![id, status, error],
        );
    }

    /// Belegung und Grenzen prüfen, bevor eine Datei mit `len` Bytes gespeichert wird.
    fn check_space(&self, len: u64) -> Result<(), String> {
        let s = self.settings();
        if len > s.max_file_mb as u64 * MB {
            return Err(format!(
                "Datei zu groß ({} MB, Grenze {} MB)",
                len.div_ceil(MB),
                s.max_file_mb
            ));
        }
        let used = self.used_bytes();
        if used + len > s.max_total_mb as u64 * MB {
            return Err(format!(
                "Speichergrenze für Handbücher erreicht (belegt {} MB von {} MB)",
                used / MB,
                s.max_total_mb
            ));
        }
        if let Some(free) = crate::backup::free_space(&self.dir) {
            if free < len + RESERVE {
                return Err(format!(
                    "Zu wenig freier Speicher (frei {} MB, mindestens {} MB bleiben frei)",
                    free / MB,
                    RESERVE / MB
                ));
            }
        }
        Ok(())
    }

    pub fn status_json(&self) -> serde_json::Value {
        let (total, queued, errors, missing) = self.counts();
        let cur = self.current.lk().clone();
        let s = self.settings();
        json!({
            "count": total,
            "queued": queued,
            "errors": errors,
            "missing": missing,
            "used_bytes": self.used_bytes(),
            "max_total_bytes": s.max_total_mb as u64 * MB,
            "free_bytes": crate::backup::free_space(&self.dir),
            "current": cur.map(|c| json!({"id": c.id, "title": c.title, "done": c.done, "total": c.total})),
            "settings": s,
        })
    }

    /// Belegter Speicher aller Dateien in data/manuals (für die Sicherungs-Übersicht).
    pub fn dir_bytes(data_dir: &Path) -> u64 {
        fs::read_dir(data_dir.join(DIR).join(FILES))
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| e.metadata().ok())
                    .filter(|m| m.is_file())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// Download (Hintergrund, eine Datei zur Zeit, bandbreitenbegrenzt)
// ---------------------------------------------------------------------------

enum DlErr {
    /// vorübergehend (Netz, Zeitüberschreitung, 5xx): später erneut versuchen
    Temp(String),
    /// dauerhaft (404, Webseite, zu groß …)
    Perm(String),
    /// abgebrochen (gelöscht oder pausiert)
    Cancelled,
}

pub fn spawn(state: Arc<AppState>) {
    crate::health::supervise("manuals", None, move || {
        let state = state.clone();
        async move { run(state).await }
    });
}

fn client() -> anyhow::Result<reqwest::Client> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            attempt.error("zu viele Weiterleitungen")
        } else if let Err(e) = check_url(attempt.url().as_str()) {
            attempt.error(e)
        } else {
            attempt.follow()
        }
    });
    Ok(reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .redirect(policy)
        .dns_resolver(std::sync::Arc::new(GuardedResolver))
        .user_agent(concat!(
            "AV-Pilot/",
            env!("CARGO_PKG_VERSION"),
            " (manuals)"
        ))
        .build()?)
}

async fn run(state: Arc<AppState>) -> anyhow::Result<()> {
    let client = client()?;
    // Nach dem Start erst den Regelbetrieb anlaufen lassen
    tokio::time::sleep(Duration::from_secs(30)).await;
    let m = &state.manuals;
    loop {
        if m.settings().paused {
            let _ = tokio::time::timeout(Duration::from_secs(300), m.wake.notified()).await;
            continue;
        }
        let st = state.clone();
        let next = tokio::task::spawn_blocking(move || st.manuals.next_due()).await??;
        let Some(doc) = next else {
            let wait = m
                .earliest_retry()
                .map(|t| (t - now()).clamp(5, 600) as u64)
                .unwrap_or(600);
            let _ = tokio::time::timeout(Duration::from_secs(wait), m.wake.notified()).await;
            continue;
        };
        m.cancel.store(0, Ordering::SeqCst);
        m.set_status(doc.id, "downloading", "");
        *m.current.lk() = Some(Current {
            id: doc.id,
            title: doc.title.clone(),
            done: 0,
            total: None,
        });
        let res = download(m, &client, &doc).await;
        *m.current.lk() = None;
        match res {
            Ok(()) => {
                crate::applog::app(
                    crate::applog::Level::Info,
                    "manuals",
                    "manuals.download",
                    &format!(
                        "Dokument „{}“ ({} {}) geladen",
                        doc.title, doc.vendor, doc.model
                    ),
                    None,
                );
            }
            Err(DlErr::Cancelled) => {
                // gelöscht: nichts zu tun; pausiert: wieder einreihen
                if m.get(doc.id).ok().flatten().is_some() {
                    m.set_status(doc.id, "queued", "");
                }
            }
            Err(DlErr::Temp(e)) if doc.attempts + 1 < MAX_ATTEMPTS => {
                let attempts = doc.attempts + 1;
                let _ = m.conn.lk().execute(
                    "UPDATE docs SET status = 'queued', error = ?2, attempts = ?3, next_try = ?4 WHERE id = ?1",
                    params![doc.id, e, attempts, now() + 600 * attempts],
                );
            }
            Err(DlErr::Temp(e)) | Err(DlErr::Perm(e)) => {
                let _ = m.conn.lk().execute(
                    "UPDATE docs SET status = 'error', error = ?2, attempts = attempts + 1 WHERE id = ?1",
                    params![doc.id, e],
                );
                crate::applog::app(
                    crate::applog::Level::Warn,
                    "manuals",
                    "manuals.download",
                    &format!("Dokument „{}“ nicht geladen: {e}", doc.title),
                    None,
                );
            }
        }
        tokio::time::sleep(GAP).await;
    }
}

/// Wartet so lange, dass im Mittel höchstens `rate` Bytes/s übertragen werden.
pub fn throttle_wait(elapsed: Duration, bytes: u64, rate: u64) -> Duration {
    if rate == 0 {
        return Duration::ZERO;
    }
    let want = Duration::from_secs_f64(bytes as f64 / rate as f64);
    want.saturating_sub(elapsed)
}

async fn download(m: &Manuals, client: &reqwest::Client, doc: &Doc) -> Result<(), DlErr> {
    use sha2::Digest;
    use tokio::io::AsyncWriteExt;
    let url = check_url(&doc.url).map_err(DlErr::Perm)?;
    let resp = client
        .get(url.clone())
        .header(
            header::ACCEPT,
            "application/pdf, application/octet-stream;q=0.9, */*;q=0.5",
        )
        .send()
        .await
        .map_err(|e| {
            if e.is_redirect() {
                DlErr::Perm(format!("Weiterleitung abgelehnt: {e}"))
            } else {
                DlErr::Temp(format!("Verbindung fehlgeschlagen: {e}"))
            }
        })?;
    let status = resp.status();
    if !status.is_success() {
        let msg = format!("Server antwortet mit HTTP {}", status.as_u16());
        return Err(if status.is_server_error() || status.as_u16() == 429 {
            DlErr::Temp(msg)
        } else {
            DlErr::Perm(msg)
        });
    }
    let mime = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let cd = resp
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let final_url = resp.url().clone();
    let filename = filename_of(cd.as_deref(), &final_url);
    // Webseiten früh erkennen (vor dem Laden)
    if let Err(e) = classify(b"", &mime, &filename) {
        return Err(DlErr::Perm(e));
    }
    let total = resp.content_length();
    if let Some(len) = total {
        m.check_space(len).map_err(DlErr::Perm)?;
    }
    if let Some(c) = m.current.lk().as_mut() {
        c.total = total;
    }
    let tmp = m.dir.join(format!(".dl-{}.tmp", doc.id));
    let mut f = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| DlErr::Temp(format!("Datei nicht anlegbar: {e}")))?;
    let max = m.settings().max_file_mb as u64 * MB;
    let mut hasher = sha2::Sha256::new();
    let mut head: Vec<u8> = Vec::with_capacity(512);
    let mut done: u64 = 0;
    let mut rate = m.settings().rate_bytes();
    let mut t0 = Instant::now();
    let mut since: u64 = 0;
    let mut resp = resp;
    let res: Result<(), DlErr> = async {
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| DlErr::Temp(format!("Übertragung abgebrochen: {e}")))?
        {
            if m.cancel.load(Ordering::SeqCst) == doc.id || m.settings().paused {
                return Err(DlErr::Cancelled);
            }
            done += chunk.len() as u64;
            if done > max {
                return Err(DlErr::Perm(format!(
                    "Datei zu groß (Grenze {} MB)",
                    max / MB
                )));
            }
            if head.len() < 512 {
                let n = (512 - head.len()).min(chunk.len());
                head.extend_from_slice(&chunk[..n]);
            }
            hasher.update(&chunk);
            f.write_all(&chunk)
                .await
                .map_err(|e| DlErr::Temp(format!("Schreiben fehlgeschlagen: {e}")))?;
            if let Some(c) = m.current.lk().as_mut() {
                c.done = done;
            }
            // Bandbreite: Änderung der Einstellung gilt sofort
            let r = m.settings().rate_bytes();
            if r != rate {
                rate = r;
                t0 = Instant::now();
                since = 0;
            }
            since += chunk.len() as u64;
            let w = throttle_wait(t0.elapsed(), since, rate);
            if !w.is_zero() {
                tokio::time::sleep(w).await;
            }
        }
        f.sync_all()
            .await
            .map_err(|e| DlErr::Temp(format!("Schreiben fehlgeschlagen: {e}")))?;
        Ok(())
    }
    .await;
    drop(f);
    if let Err(e) = res {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(e);
    }
    let (ext, mime) = match classify(&head, &mime, &filename) {
        Ok(v) => v,
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(DlErr::Perm(e));
        }
    };
    if total.is_none() {
        if let Err(e) = m.check_space(done) {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(DlErr::Perm(e));
        }
    }
    let sha: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    // Gelöscht während des Ladens?
    if m.get(doc.id).ok().flatten().is_none() {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(DlErr::Cancelled);
    }
    let rel = m.store_file(&tmp, &sha, &ext).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        DlErr::Temp(format!("Ablage fehlgeschlagen: {e}"))
    })?;
    let _ = m.conn.lk().execute(
        "UPDATE docs SET file = ?2, sha256 = ?3, ext = ?4, mime = ?5, size = ?6, filename = ?7,
            status = 'ok', error = '', fetched_at = ?8, attempts = 0, next_try = 0 WHERE id = ?1",
        params![doc.id, rel, sha, ext, mime, done as i64, filename, now()],
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// API
// ---------------------------------------------------------------------------

fn bad(e: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(e.to_string())
}

fn user_of(state: &AppState, headers: &axum::http::HeaderMap) -> String {
    crate::api::auth_user(state, headers)
        .username
        .unwrap_or_default()
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub model: String,
}

/// GET /api/manuals?vendor=&model= – Dokumente zu einem Gerät (jeder Angemeldete).
pub async fn api_list(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<ListQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let admin = crate::devices::require_viewer(&state, &headers)?;
    let st = state.clone();
    let (vendor, model) = (q.vendor.clone(), q.model.clone());
    let (docs, status) = tokio::task::spawn_blocking(move || {
        let docs = st.manuals.list_for(&vendor, &model);
        let status = admin.then(|| st.manuals.status_json());
        (docs, status)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?;
    let docs = docs.map_err(ApiError::internal)?;
    let docs: Vec<serde_json::Value> = docs
        .into_iter()
        .map(|d| {
            let mut v = serde_json::to_value(&d).unwrap_or_default();
            v["has_file"] = json!(d.has_file());
            if !admin {
                v["added_by"] = json!("");
            }
            v
        })
        .collect();
    let vl = vendor_link(&q.vendor).map(|(n, u)| json!({"name": n, "url": u}));
    Ok(Json(json!({
        "docs": docs,
        "vendor_link": vl,
        "search_url": search_url(&q.vendor, &q.model),
        "kinds": KINDS,
        "admin": admin,
        "status": status,
    })))
}

#[derive(Deserialize)]
pub struct AddBody {
    pub vendor: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: String,
    pub url: String,
    /// download | link
    #[serde(default)]
    pub mode: String,
}

fn check_meta(
    vendor: &str,
    model: &str,
    title: &str,
    kind: &str,
) -> Result<(String, String, String, String), ApiError> {
    let vendor = clip(vendor, 80);
    if vendor.is_empty() {
        return Err(bad(
            "Hersteller fehlt – bitte zuerst im Reiter Allgemein eintragen",
        ));
    }
    let model = clip(model, 80);
    let title = clip(title, 160);
    let kind = if KINDS.contains(&kind) {
        kind.to_string()
    } else {
        "other".to_string()
    };
    Ok((vendor, model, title, kind))
}

/// POST /api/manuals – Adresse eintragen (herunterladen oder nur als Link) (Admin).
pub async fn api_add(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(b): Json<AddBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let (vendor, model, mut title, kind) = check_meta(&b.vendor, &b.model, &b.title, &b.kind)?;
    let url = check_url(&b.url).map_err(bad)?;
    let link = b.mode == "link";
    if title.is_empty() {
        title = if link {
            url.host_str().unwrap_or("Link").to_string()
        } else {
            let f = filename_of(None, &url);
            if f.is_empty() {
                url.host_str().unwrap_or("Dokument").to_string()
            } else {
                f
            }
        };
    }
    let n = NewDoc {
        vendor: vendor.clone(),
        model: model.clone(),
        title: title.clone(),
        kind,
        source: if link { "link".into() } else { "url".into() },
        url: url.to_string(),
        added_by: user_of(&state, &headers),
    };
    let st = state.clone();
    let id = tokio::task::spawn_blocking(move || st.manuals.add(n))
        .await
        .map_err(|e| ApiError::internal(e.into()))?
        .map_err(ApiError::internal)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "manuals.add",
        &format!(
            "{title} ({vendor} {model}, {}): {url}",
            if link { "Link" } else { "Download" }
        ),
    );
    Ok(Json(json!({"ok": true, "id": id})))
}

#[derive(Deserialize)]
pub struct UploadQuery {
    pub vendor: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub filename: String,
}

/// PUT /api/manuals/upload?vendor=&model=&title=&kind=&filename= – Datei hochladen (Admin).
pub async fn api_upload(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<UploadQuery>,
    body: axum::body::Body,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let (vendor, model, mut title, kind) = check_meta(&q.vendor, &q.model, &q.title, &q.kind)?;
    let filename = clip(q.filename.rsplit(['/', '\\']).next().unwrap_or(""), 160);
    if title.is_empty() {
        title = if filename.is_empty() {
            "Dokument".into()
        } else {
            filename.clone()
        };
    }
    let m = &state.manuals;
    let max = m.settings().max_file_mb as u64 * MB;
    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
    {
        m.check_space(len).map_err(bad)?;
    }
    let tmp = m
        .dir
        .join(format!(".upload-{}.tmp", uuid::Uuid::new_v4().simple()));
    let (size, sha) = match crate::api::stream_to_file_pub(body, &tmp, max).await {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    };
    let fail = |e: ApiError| {
        let _ = fs::remove_file(&tmp);
        e
    };
    if size == 0 {
        return Err(fail(bad("Leere Datei")));
    }
    m.check_space(size).map_err(|e| fail(bad(e)))?;
    let mut head = vec![0u8; 512];
    let n = fs::File::open(&tmp)
        .and_then(|mut f| f.read(&mut head))
        .map_err(|e| fail(ApiError::internal(e.into())))?;
    head.truncate(n);
    let (ext, mime) = classify(&head, "", &filename).map_err(|e| fail(bad(e)))?;
    let nd = NewDoc {
        vendor: vendor.clone(),
        model: model.clone(),
        title: title.clone(),
        kind,
        source: "upload".into(),
        url: String::new(),
        added_by: user_of(&state, &headers),
    };
    let st = state.clone();
    let tmp2 = tmp.clone();
    let fname = filename.clone();
    let id = tokio::task::spawn_blocking(move || {
        st.manuals
            .add_file(nd, &tmp2, size, &sha, &ext, &mime, &fname)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(|e| fail(ApiError::internal(e)))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "manuals.upload",
        &format!("{title} ({vendor} {model}): {filename}, {} KB", size / 1024),
    );
    Ok(Json(json!({"ok": true, "id": id, "size": size})))
}

/// DELETE /api/manuals/{id} (Admin)
pub async fn api_delete(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let st = state.clone();
    let d = tokio::task::spawn_blocking(move || st.manuals.delete(id))
        .await
        .map_err(|e| ApiError::internal(e.into()))?
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Dokument nicht gefunden"))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "manuals.delete",
        &format!("{} ({} {})", d.title, d.vendor, d.model),
    );
    Ok(Json(json!({"ok": true})))
}

/// POST /api/manuals/{id}/retry (Admin)
pub async fn api_retry(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let ok = state.manuals.retry(id).map_err(ApiError::internal)?;
    if !ok {
        return Err(bad("Dieses Dokument lässt sich nicht erneut laden"));
    }
    crate::api::audit_pub(&state, &headers, "manuals.retry", &id.to_string());
    Ok(Json(json!({"ok": true})))
}

/// POST /api/manuals/retry – alle fehlenden/fehlerhaften erneut laden (Admin)
pub async fn api_retry_all(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let n = state.manuals.retry_all().map_err(ApiError::internal)?;
    crate::api::audit_pub(&state, &headers, "manuals.retry", &format!("alle ({n})"));
    Ok(Json(json!({"ok": true, "queued": n})))
}

/// GET /api/manuals/settings (Admin)
pub async fn api_get_settings(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    Ok(Json(state.manuals.status_json()))
}

/// PUT /api/manuals/settings (Admin)
pub async fn api_put_settings(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(s): Json<Settings>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let s = state.manuals.set_settings(s).map_err(ApiError::internal)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "manuals.settings",
        &format!(
            "Pause={}, {} KiB/s, Datei max. {} MB, gesamt max. {} MB",
            s.paused, s.rate_kib, s.max_file_mb, s.max_total_mb
        ),
    );
    Ok(Json(state.manuals.status_json()))
}

fn header_filename(d: &Doc) -> (String, String) {
    let mut base = if d.filename.is_empty() {
        d.title.clone()
    } else {
        d.filename.clone()
    };
    if name_ext(&base).as_deref() != Some(d.ext.as_str()) && !d.ext.is_empty() {
        base = format!("{base}.{}", d.ext);
    }
    let ascii: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.() ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let enc: String = base
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    (ascii, enc)
}

#[derive(Deserialize)]
pub struct FileQuery {
    #[serde(default)]
    pub download: Option<String>,
}

/// GET /api/manuals/{id}/file – Dokument öffnen/herunterladen (jeder Angemeldete).
pub async fn api_file(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<i64>,
    Query(q): Query<FileQuery>,
) -> Result<Response, ApiError> {
    crate::devices::require_viewer(&state, &headers)?;
    let d = state
        .manuals
        .get(id)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("Dokument nicht gefunden"))?;
    let Some(rel) = d.file.clone() else {
        return Err(ApiError::not_found("Datei nicht vorhanden"));
    };
    let path = state.manuals.file_path(&rel);
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|_| ApiError::not_found("Datei nicht vorhanden"))?;
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    // Nur harmlose Arten direkt anzeigen; alles andere als Download (kein HTML aus dem Netz
    // im Ursprung der App!)
    let (ct, inline) = match d.ext.as_str() {
        "pdf" => ("application/pdf", true),
        "png" => ("image/png", true),
        "jpg" | "jpeg" => ("image/jpeg", true),
        "txt" | "md" | "mib" | "my" | "csv" => ("text/plain; charset=utf-8", true),
        _ => ("application/octet-stream", false),
    };
    let inline = inline && q.download.is_none();
    let (ascii, enc) = header_filename(&d);
    let disp = format!(
        "{}; filename=\"{ascii}\"; filename*=UTF-8''{enc}",
        if inline { "inline" } else { "attachment" }
    );
    let stream = futures_util::stream::unfold(file, |mut f| async move {
        use tokio::io::AsyncReadExt;
        let mut buf = vec![0u8; 256 * 1024];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, std::io::Error>(axum::body::Bytes::from(buf)), f))
            }
            Err(e) => Some((Err(e), f)),
        }
    });
    Ok((
        [
            (header::CONTENT_TYPE, ct.to_string()),
            (header::CONTENT_LENGTH, len.to_string()),
            (header::CONTENT_DISPOSITION, disp),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "private, max-age=300".to_string()),
        ],
        axum::body::Body::from_stream(stream),
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
impl Manuals {
    /// Testhilfe: PDF-Inhalt als hochgeladenes Dokument (ACME M1) ablegen.
    pub fn add_test_file(&self, content: &[u8]) -> i64 {
        use sha2::Digest;
        let sha: String = sha2::Sha256::digest(content)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let tmp = self.dir.join("x.tmp");
        fs::write(&tmp, content).unwrap();
        let n = NewDoc {
            vendor: "ACME".into(),
            model: "M1".into(),
            title: "Handbuch".into(),
            kind: "manual".into(),
            source: "upload".into(),
            url: String::new(),
            added_by: "admin".into(),
        };
        self.add_file(
            n,
            &tmp,
            content.len() as u64,
            &sha,
            "pdf",
            "application/pdf",
            "m1.pdf",
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// Nur für den Download-Test gegen einen lokalen Server (je Test-Thread).
        pub static ALLOW_LOCAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Minimaler HTTP-Server: liefert `body` mit Content-Type `ct` an jede Anfrage.
    async fn serve_once(body: Vec<u8>, ct: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let body = body.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let _ = s.read(&mut buf).await;
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(head.as_bytes()).await;
                    for c in body.chunks(4096) {
                        let _ = s.write_all(c).await;
                    }
                });
            }
        });
        format!("http://{addr}/docs/Datenblatt.pdf")
    }

    #[tokio::test]
    async fn download_throttled_and_stored() {
        ALLOW_LOCAL.with(|c| c.set(true));
        let d = tmpdir("dl");
        let m = Manuals::load(&d);
        m.set_settings(Settings {
            rate_kib: 16,
            ..Settings::default()
        })
        .unwrap();
        let mut body = b"%PDF-1.4\n".to_vec();
        body.resize(40 * 1024, b'x');
        let url = serve_once(body.clone(), "application/pdf").await;
        let mut n = nd("ACME", "M1", "url");
        n.url = url;
        let id = m.add(n).unwrap();
        let doc = m.get(id).unwrap().unwrap();
        let t0 = Instant::now();
        let r = download(&m, &client().unwrap(), &doc).await;
        assert!(r.is_ok());
        // 40 KiB bei 16 KiB/s: mindestens ~1,5 s (erster Block sofort)
        assert!(
            t0.elapsed() >= Duration::from_millis(1400),
            "{:?}",
            t0.elapsed()
        );
        let doc = m.get(id).unwrap().unwrap();
        assert_eq!(doc.status, "ok");
        assert_eq!(doc.ext, "pdf");
        assert_eq!(doc.size, 40 * 1024);
        assert_eq!(doc.filename, "Datenblatt.pdf");
        assert!(m.file_path(doc.file.as_deref().unwrap()).is_file());
        // Webseite statt Dokument → dauerhafter Fehler, nichts gespeichert
        let url = serve_once(b"<!doctype html><p>Support</p>".to_vec(), "text/html").await;
        let mut n = nd("ACME", "M1", "url");
        n.url = url;
        let id2 = m.add(n).unwrap();
        let doc2 = m.get(id2).unwrap().unwrap();
        assert!(matches!(
            download(&m, &client().unwrap(), &doc2).await,
            Err(DlErr::Perm(_))
        ));
        // zu groß → dauerhafter Fehler
        m.set_settings(Settings {
            max_file_mb: 1,
            ..Settings::default()
        })
        .unwrap();
        let mut big = b"%PDF-1.4\n".to_vec();
        big.resize(2 * 1024 * 1024, b'x');
        let url = serve_once(big, "application/pdf").await;
        let mut n = nd("ACME", "M1", "url");
        n.url = url;
        let id3 = m.add(n).unwrap();
        let doc3 = m.get(id3).unwrap().unwrap();
        assert!(matches!(
            download(&m, &client().unwrap(), &doc3).await,
            Err(DlErr::Perm(_))
        ));
        assert_eq!(
            fs::read_dir(d.join(DIR))
                .unwrap()
                .flatten()
                .filter(|e| e.path().is_file())
                .count(),
            0,
            "keine Reste"
        );
        let _ = fs::remove_dir_all(&d);
    }

    fn tmpdir(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("avp-man-{tag}-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn nd(vendor: &str, model: &str, source: &str) -> NewDoc {
        NewDoc {
            vendor: vendor.into(),
            model: model.into(),
            title: "Datenblatt".into(),
            kind: "datasheet".into(),
            source: source.into(),
            url: "https://example.com/a.pdf".into(),
            added_by: "admin".into(),
        }
    }

    #[test]
    fn resolver_drops_names_pointing_to_this_host() {
        use reqwest::dns::Resolve;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        // „localhost“ löst nur auf Loopback-Adressen auf: nichts bleibt übrig
        let name: reqwest::dns::Name = "localhost".parse().unwrap();
        let r = rt.block_on(GuardedResolver.resolve(name));
        let err = r.err().expect("Loopback-Name wurde aufgelöst").to_string();
        assert!(err.contains("nicht erlaubte Adresse"), "{err}");
    }

    #[test]
    fn url_rules() {
        assert!(check_url("https://example.com/x.pdf").is_ok());
        assert!(check_url("http://10.0.0.5/doc.pdf").is_ok());
        assert!(check_url("ftp://example.com/x.pdf").is_err());
        assert!(check_url("javascript:alert(1)").is_err());
        assert!(check_url("https://user:pw@example.com/x").is_err());
        assert!(check_url("http://127.0.0.1:8080/api").is_err());
        // andere Schreibweisen derselben Adresse
        assert!(check_url("http://2130706433/x.pdf").is_err());
        assert!(check_url("http://0x7f.1/x.pdf").is_err());
        assert!(check_url("http://[::ffff:127.0.0.1]/x.pdf").is_err());
        assert!(check_url("http://[::ffff:169.254.1.1]/x.pdf").is_err());
        assert!(check_url("http://[::ffff:10.0.0.5]/x.pdf").is_ok());
        assert!(ip_blocked("::1".parse().unwrap()));
        assert!(!ip_blocked("192.168.1.250".parse().unwrap()));
        assert!(check_url("http://localhost/x").is_err());
        assert!(check_url("http://169.254.169.254/latest").is_err());
        assert!(check_url("http://[::1]/x").is_err());
        assert!(check_url("http://[fe80::1]/x").is_err());
        assert!(check_url("").is_err());
    }

    #[test]
    fn classify_types() {
        assert_eq!(classify(b"%PDF-1.7", "", "x").unwrap().0, "pdf");
        assert_eq!(classify(b"%PDF-1.7", "text/html", "x").unwrap().0, "pdf");
        assert!(classify(b"<!DOCTYPE html><html>", "", "a.pdf").is_err());
        assert!(classify(b"", "text/html; charset=utf-8", "").is_err());
        assert_eq!(classify(b"PK\x03\x04", "", "spec.docx").unwrap().0, "docx");
        assert_eq!(classify(b"PK\x03\x04", "", "fw.zip").unwrap().0, "zip");
        assert_eq!(
            classify(b"MY-MIB DEFINITIONS", "", "MY-MIB.mib").unwrap().0,
            "mib"
        );
        assert_eq!(classify(b"hello", "text/plain", "readme").unwrap().0, "txt");
        assert_eq!(classify(b"\x00\x01", "", "data.exe").unwrap().0, "bin");
        assert_eq!(
            classify(b"\x00\x01", "", "data.exe").unwrap().1,
            "application/octet-stream"
        );
    }

    #[test]
    fn vendor_links_and_search() {
        assert_eq!(vendor_link("Crestron Electronics").unwrap().0, "Crestron");
        assert_eq!(vendor_link("NETGEAR").unwrap().0, "NETGEAR");
        assert_eq!(vendor_link("QSC / Q-SYS").unwrap().0, "Q-SYS (QSC)");
        assert!(vendor_link("Polaris Vision").is_none());
        // kein Treffer mitten im Wort
        assert!(vendor_link("Ajax Systems").is_none());
        let s = search_url("Polaris Vision", "PV-E400").unwrap();
        assert!(s.starts_with("https://duckduckgo.com/?q="));
        assert!(s.contains("Polaris"));
        assert!(search_url("", "").is_none());
    }

    #[test]
    fn throttle_math() {
        // 256 KiB in 0 s bei 256 KiB/s → 1 s warten
        let w = throttle_wait(Duration::ZERO, 256 * 1024, 256 * 1024);
        assert!((w.as_secs_f64() - 1.0).abs() < 0.01);
        // schon langsamer als erlaubt → nicht warten
        assert!(throttle_wait(Duration::from_secs(5), 1024, 1024).is_zero());
    }

    #[test]
    fn match_vendor_and_model() {
        let d = tmpdir("match");
        let m = Manuals::load(&d);
        m.add(nd("Polaris Vision", "PV-E400 IPMX", "url")).unwrap();
        m.add(nd("polaris  vision", "", "link")).unwrap();
        m.add(nd("Polaris Vision", "PV-D400", "url")).unwrap();
        m.add(nd("Other", "PV-E400 IPMX", "url")).unwrap();
        let v = m.list_for("POLARIS VISION", "pv-e400 ipmx").unwrap();
        assert_eq!(v.len(), 2);
        // modellbezogene zuerst
        assert_eq!(v[0].model, "PV-E400 IPMX");
        assert_eq!(v[1].status, "link");
        assert!(m.list_for("", "x").unwrap().is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    fn put_file(m: &Manuals, content: &[u8]) -> i64 {
        m.add_test_file(content)
    }

    #[test]
    fn dedupe_and_delete_keeps_shared_file() {
        let d = tmpdir("dedupe");
        let m = Manuals::load(&d);
        let a = put_file(&m, b"%PDF-1.4 same");
        let b = put_file(&m, b"%PDF-1.4 same");
        assert_eq!(m.used_bytes(), 13);
        let rel = m.get(a).unwrap().unwrap().file.unwrap();
        m.delete(a).unwrap();
        assert!(m.file_path(&rel).is_file(), "von b noch genutzt");
        m.delete(b).unwrap();
        assert!(!m.file_path(&rel).is_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn detach_then_relink_on_load() {
        let d = tmpdir("detach");
        let m = Manuals::load(&d);
        let id = put_file(&m, b"%PDF-1.4 doc");
        let link = m.add(nd("ACME", "M1", "link")).unwrap();
        drop(m);
        // Momentaufnahme ohne Handbücher: Verweise trennen
        let snap = d.join("snap.db");
        crate::backup::sqlite_snapshot_pub(&d.join(DB_FILE), &snap).unwrap();
        assert!(detach_files(&snap).unwrap() >= 1);
        let c = Connection::open(&snap).unwrap();
        let (file, status): (Option<String>, String) = c
            .query_row("SELECT file, status FROM docs WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert!(file.is_none());
        assert_eq!(status, "missing");
        let ls: String = c
            .query_row("SELECT status FROM docs WHERE id = ?1", [link], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(ls, "link");
        drop(c);
        // Wiederherstellung auf demselben Controller: Datei noch da → wieder verknüpft
        fs::rename(&snap, d.join(DB_FILE)).unwrap();
        let _ = fs::remove_file(d.join(format!("{DB_FILE}-wal")));
        let _ = fs::remove_file(d.join(format!("{DB_FILE}-shm")));
        let m = Manuals::load(&d);
        let doc = m.get(id).unwrap().unwrap();
        assert_eq!(doc.status, "ok");
        assert!(doc.has_file());
        drop(m);
        // Auf einem neuen Controller (Datei fehlt) bleibt der Eintrag „missing“
        let d2 = tmpdir("detach2");
        crate::backup::sqlite_snapshot_pub(&d.join(DB_FILE), &d2.join(DB_FILE)).unwrap();
        detach_files(&d2.join(DB_FILE)).unwrap();
        let m2 = Manuals::load(&d2);
        assert_eq!(m2.get(id).unwrap().unwrap().status, "missing");
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&d2);
    }

    #[test]
    fn orphans_and_tmp_removed_on_load() {
        let d = tmpdir("orphan");
        let m = Manuals::load(&d);
        let id = put_file(&m, b"%PDF-1.4 keep");
        drop(m);
        fs::write(d.join(DIR).join(FILES).join("deadbeef.pdf"), b"x").unwrap();
        fs::write(d.join(DIR).join(".dl-5.tmp"), b"x").unwrap();
        let m = Manuals::load(&d);
        assert!(!d.join(DIR).join(FILES).join("deadbeef.pdf").exists());
        assert!(!d.join(DIR).join(".dl-5.tmp").exists());
        assert!(m.get(id).unwrap().unwrap().has_file());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_clamped_and_persisted() {
        let d = tmpdir("settings");
        let m = Manuals::load(&d);
        let s = m
            .set_settings(Settings {
                paused: true,
                rate_kib: 1,
                max_file_mb: 99_999,
                max_total_mb: 1,
            })
            .unwrap();
        assert_eq!(s.rate_kib, 16);
        assert_eq!(s.max_file_mb, 2048);
        assert_eq!(s.max_total_mb, 16);
        drop(m);
        let m = Manuals::load(&d);
        assert!(m.settings().paused);
        // Speichergrenze greift
        assert!(m.check_space(17 * MB).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn filename_from_headers_and_url() {
        let u = reqwest::Url::parse("https://x.example/docs/Data%20Sheet.pdf?x=1").unwrap();
        assert_eq!(filename_of(None, &u), "Data Sheet.pdf");
        assert_eq!(
            filename_of(Some("attachment; filename=\"../evil.pdf\""), &u),
            "evil.pdf"
        );
    }
}
