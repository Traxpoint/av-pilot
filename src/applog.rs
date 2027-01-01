//! App-Log: alle Aktivitäten der App (Anmeldungen, Sitzungen, Geräte, Traps,
//! Konfiguration, Systemmeldungen) als JSON-Lines in `data/logs/`.
//!
//! - Ein Eintrag pro Zeile: {ts (ms), lvl, cat, ev, msg, user?, ip?, src?}
//! - Dateien pro Tag (UTC) und Teil: `app-YYYY-MM-DD-NNN.jsonl`; ein neuer Teil
//!   beginnt ab `PART_BYTES`, damit Viewer und Archivierung handliche Stücke haben.
//! - Schreiben über einen eigenen Thread (Kanal mit Obergrenze): Aufrufer
//!   blockieren nie und halten keine Locks; bei Überlauf wird gezählt statt gewartet.
//! - Aufbewahrung: höchstens `retention_days` (max. 30) Tage UND höchstens
//!   `max_mb` (max. 1024 MB) Gesamtgröße – was zuerst erreicht ist. Die ältesten
//!   Teile werden gelöscht, vorher optional gzip-komprimiert auf ein externes
//!   Archivziel (USB-Laufwerk, zusätzliche SSD) kopiert.
//! - Archivziele sind nur die per `LOG_ARCHIVE_DIRS` freigegebenen Verzeichnisse
//!   (im Container eingebundene Volumes) – nie frei wählbare Pfade aus der UI.
//! - Quellen: jedes Audit-Ereignis (audit::log), Meldungen aus `tracing`
//!   (Layer, Warnungen/Fehler aller Module, Info aus der App) und gezielte
//!   Ereignisse (Sitzungsende, Gerätestatus, Traps, Wartung).
//! - Keine Geheimnisse: Aufrufer übergeben nur Namen/Hosts/Ergebnisse, nie
//!   Passwörter, Communities oder Schlüssel (siehe AGENTS.md).
//! - Lesen nur für Admins (GET /api/logs …), siehe `api_*`-Funktionen unten.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::state::AppState;

/// Harte Obergrenzen (Vorgabe: höchstens 30 Tage oder 1 GB).
pub const MAX_RETENTION_DAYS: u32 = 30;
pub const MAX_TOTAL_MB: u64 = 1024;
const MIN_TOTAL_MB: u64 = 10;
/// Größe eines Datei-Teils, ab der ein neuer Teil begonnen wird.
const PART_BYTES: u64 = 16 * 1024 * 1024;
/// Kanalgröße zum Schreib-Thread.
const QUEUE: usize = 20_000;
/// Pro Viewer-Anfrage höchstens so viele Bytes durchsuchen (danach „weiter laden“).
const SCAN_BUDGET: u64 = 96 * 1024 * 1024;
const MAX_MSG_CHARS: usize = 2048;
const ARCHIVE_SUBDIR: &str = "av-pilot-logs";

// ---------------------------------------------------------------------------
// Datenmodell
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn parse(s: &str) -> Option<Level> {
        match s.trim().to_ascii_lowercase().as_str() {
            "debug" | "trace" => Some(Level::Debug),
            "info" => Some(Level::Info),
            "warn" | "warning" => Some(Level::Warn),
            "error" | "err" => Some(Level::Error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    /// Zeitstempel in Millisekunden seit 1970 (UTC).
    pub ts: i64,
    pub lvl: Level,
    /// Kategorie (auth, session, connection, device, snmp, monitoring, firmware,
    /// users, data, discovery, logging, system).
    pub cat: String,
    /// Ereignistyp (z. B. login.ok, session.end, device.state) – Grundlage für
    /// „nur gleichartige Einträge“ im Viewer.
    pub ev: String,
    #[serde(default)]
    pub msg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// Herkunft: audit, app oder Modul (bei tracing-Meldungen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
}

/// Bekannte Kategorien (Reihenfolge = Anzeige im Viewer).
pub const CATEGORIES: &[&str] = &[
    "auth",
    "session",
    "connection",
    "device",
    "snmp",
    "monitoring",
    "firmware",
    "discovery",
    "users",
    "data",
    "logging",
    "system",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Aufbewahrung in Tagen (1–30).
    pub retention_days: u32,
    /// Maximale Gesamtgröße der Log-Dateien in MB (10–1024).
    pub max_mb: u64,
    /// Mindest-Level, das gespeichert wird.
    pub min_level: Level,
    /// Vor dem Löschen (Aufbewahrung/Größe) automatisch komprimiert archivieren.
    pub archive_auto: bool,
    /// Archivziel (Pfad aus LOG_ARCHIVE_DIRS).
    pub archive_target: String,
}

impl Default for Settings {
    fn default() -> Self {
        let env_num = |k: &str| {
            crate::appcfg::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
        };
        Settings {
            retention_days: env_num("LOG_RETENTION_DAYS").unwrap_or(MAX_RETENTION_DAYS as u64)
                as u32,
            max_mb: env_num("LOG_MAX_MB").unwrap_or(MAX_TOTAL_MB),
            min_level: crate::appcfg::var("LOG_LEVEL")
                .ok()
                .and_then(|v| Level::parse(&v))
                .unwrap_or(Level::Info),
            archive_auto: false,
            archive_target: String::new(),
        }
        .clamped()
    }
}

impl Settings {
    fn clamped(mut self) -> Self {
        self.retention_days = self.retention_days.clamp(1, MAX_RETENTION_DAYS);
        self.max_mb = self.max_mb.clamp(MIN_TOTAL_MB, MAX_TOTAL_MB);
        self
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ArchiveResult {
    pub ts: i64,
    pub target: String,
    pub archived: usize,
    pub deleted: usize,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub errors: Vec<String>,
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct MaintResult {
    pub ts: i64,
    pub deleted_age: usize,
    pub deleted_size: usize,
    pub freed_bytes: u64,
    pub archived: usize,
    pub errors: Vec<String>,
}

// ---------------------------------------------------------------------------
// Globale Instanz
// ---------------------------------------------------------------------------

struct Inner {
    dir: PathBuf,
    data_dir: PathBuf,
    tx: SyncSender<Entry>,
    settings: RwLock<Settings>,
    /// Bekannte Ereignistypen → Kategorie (für die Filterauswahl).
    events: Mutex<BTreeMap<String, String>>,
    /// Schreib-/Wartungs-Sperre: Schreib-Thread, Wartung, Archiv und
    /// Pseudonymisierung arbeiten nie gleichzeitig auf den Dateien.
    files: Mutex<()>,
    dropped: Mutex<u64>,
    last_maint: Mutex<Option<MaintResult>>,
    last_archive: Mutex<Option<ArchiveResult>>,
    targets: Vec<PathBuf>,
    /// Einträge in der Warteschlange, noch nicht geschrieben (für flush beim Beenden)
    pending: std::sync::atomic::AtomicUsize,
}

static LOG: OnceLock<Arc<Inner>> = OnceLock::new();

fn inner() -> Option<&'static Arc<Inner>> {
    LOG.get()
}

/// Archivziele aus LOG_ARCHIVE_DIRS (kommagetrennt, Standard `/archive`).
pub fn targets_from_env() -> Vec<PathBuf> {
    let raw = crate::appcfg::var("LOG_ARCHIVE_DIRS").unwrap_or_else(|_| "/archive".to_string());
    let mut out: Vec<PathBuf> = Vec::new();
    for p in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let pb = PathBuf::from(p);
        if pb.is_absolute() && !out.contains(&pb) {
            out.push(pb);
        }
    }
    out
}

/// App-Log starten (einmal beim Programmstart). Weitere Aufrufe werden ignoriert.
pub fn init(data_dir: &Path) {
    init_with(data_dir, targets_from_env());
}

fn init_with(data_dir: &Path, targets: Vec<PathBuf>) {
    if LOG.get().is_some() {
        return;
    }
    let dir = data_dir.join("logs");
    let _ = fs::create_dir_all(&dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let settings = fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(Settings::clamped)
        .unwrap_or_default();
    let events = fs::read_to_string(dir.join("events.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<BTreeMap<String, String>>(&s).ok())
        .unwrap_or_default();
    let (tx, rx) = mpsc::sync_channel::<Entry>(QUEUE);
    let inner = Arc::new(Inner {
        dir,
        data_dir: data_dir.to_path_buf(),
        tx,
        settings: RwLock::new(settings),
        events: Mutex::new(events),
        files: Mutex::new(()),
        dropped: Mutex::new(0),
        last_maint: Mutex::new(None),
        last_archive: Mutex::new(None),
        targets,
        pending: std::sync::atomic::AtomicUsize::new(0),
    });
    if LOG.set(inner.clone()).is_err() {
        return;
    }
    let w = inner.clone();
    let _ = std::thread::Builder::new()
        .name("applog-writer".into())
        .spawn(move || writer_loop(w, rx));
}

/// Wartet (höchstens `max`), bis alle eingereihten Einträge geschrieben sind –
/// beim Herunterfahren, damit die letzten Meldungen nicht verloren gehen.
pub fn flush(max: Duration) {
    let Some(i) = LOG.get() else { return };
    let until = std::time::Instant::now() + max;
    while i.pending.load(std::sync::atomic::Ordering::SeqCst) > 0
        && std::time::Instant::now() < until
    {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Hintergrund-Wartung (stündlich, plus einmal nach dem Start).
pub fn spawn_maintenance() {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let _ = tokio::task::spawn_blocking(|| maintain(false)).await;
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
}

// ---------------------------------------------------------------------------
// Schreiben
// ---------------------------------------------------------------------------

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Aktuelles Mindest-Level (für den tracing-Layer).
pub fn min_level() -> Level {
    inner()
        .map(|i| i.settings.rd().min_level)
        .unwrap_or(Level::Info)
}

/// Eintrag protokollieren (nicht blockierend). Ohne `init` passiert nichts.
pub fn record(
    lvl: Level,
    cat: &str,
    ev: &str,
    msg: &str,
    user: Option<&str>,
    ip: Option<&str>,
    src: Option<&str>,
) {
    let Some(i) = inner() else { return };
    if lvl < i.settings.rd().min_level {
        return;
    }
    let e = Entry {
        ts: now_ms(),
        lvl,
        cat: clip(cat, 32),
        ev: clip(ev, 64),
        msg: clip(msg, MAX_MSG_CHARS),
        user: user
            .filter(|u| !u.is_empty() && *u != "-")
            .map(|u| clip(u, 128)),
        ip: ip.filter(|s| !s.is_empty()).map(|s| clip(s, 64)),
        src: src.map(|s| clip(s, 48)),
    };
    i.pending.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let res = i.tx.try_send(e);
    if res.is_err() {
        i.pending.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
    match res {
        Ok(()) => {}
        Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => *i.dropped.lk() += 1,
    }
}

/// Kurzform für App-Ereignisse.
pub fn app(lvl: Level, cat: &str, ev: &str, msg: &str, user: Option<&str>) {
    record(lvl, cat, ev, msg, user, None, Some("app"));
}

/// Sitzungsende (SSH/Telnet/RDP/VNC) mit Dauer.
pub fn session_end(kind: &str, user: &str, label: &str, started: std::time::Instant) {
    let secs = started.elapsed().as_secs();
    let dur = format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    );
    app(
        Level::Info,
        "session",
        "session.end",
        &format!("{kind}: {label} beendet nach {dur}"),
        Some(user),
    );
}

/// Kategorie eines Audit-Ereignisses aus dem Aktionspräfix.
pub fn category_for_action(action: &str) -> &'static str {
    let head = action.split('.').next().unwrap_or("");
    match head {
        "login" | "logout" | "password" | "totp" | "unlock" => "auth",
        "sftp" if action.starts_with("sftp.login") => "auth",
        "session" => "session",
        "conn" | "snippet" | "key" | "forward" | "hostkey" | "group" => "connection",
        "device" | "demo" => "device",
        "snmp" | "trap" => "snmp",
        "monitoring" | "alert" => "monitoring",
        "firmware" | "tftp" | "sftp" => "firmware",
        "user" | "usergroup" | "ldap" | "oidc" => "users",
        "archive" | "export" | "import" => "data",
        "discovery" => "discovery",
        "log" => "logging",
        _ => "system",
    }
}

/// Audit-Ereignis ins App-Log übernehmen (aus audit::log).
pub fn from_audit(user: &str, action: &str, detail: &str, ip: Option<&str>) {
    let lvl = if action.ends_with(".fail") || action.contains(".fail.") {
        Level::Warn
    } else {
        Level::Info
    };
    record(
        lvl,
        category_for_action(action),
        action,
        detail,
        Some(user),
        ip,
        Some("audit"),
    );
}

/// Tagesdatum (UTC) eines Zeitstempels in ms → "YYYY-MM-DD".
fn day_of(ts_ms: i64) -> String {
    let t = time::OffsetDateTime::from_unix_timestamp(ts_ms.div_euclid(1000))
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!("{:04}-{:02}-{:02}", t.year(), u8::from(t.month()), t.day())
}

/// Dateiname prüfen/zerlegen: app-YYYY-MM-DD-NNN.jsonl[.gz] → (Tag, Teil).
fn parse_name(name: &str) -> Option<(String, u32)> {
    let base = name.strip_suffix(".gz").unwrap_or(name);
    let rest = base.strip_prefix("app-")?.strip_suffix(".jsonl")?;
    // nur ASCII: sonst träfe das Teilen an festen Positionen mitten in ein Zeichen
    if rest.len() != 14 || !rest.is_ascii() {
        return None;
    }
    let (day, part) = (&rest[..10], &rest[11..]);
    let b = day.as_bytes();
    let ok_day = b.iter().enumerate().all(|(i, c)| {
        if i == 4 || i == 7 {
            *c == b'-'
        } else {
            c.is_ascii_digit()
        }
    });
    if !ok_day || rest.as_bytes()[10] != b'-' || !part.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((day.to_string(), part.parse().ok()?))
}

fn part_name(day: &str, part: u32) -> String {
    format!("app-{day}-{part:03}.jsonl")
}

/// Alle Log-Teile, aufsteigend (älteste zuerst).
fn list_parts(dir: &Path) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.ends_with(".gz") || parse_name(&name).is_none() {
                        return None;
                    }
                    let len = e.metadata().ok()?.len();
                    Some((name, len))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Aktueller (neuester) Teil für einen Tag, ggf. neuer Teil wenn voll.
fn current_part(dir: &Path, day: &str) -> String {
    let parts: Vec<(String, u64)> = list_parts(dir)
        .into_iter()
        .filter(|(n, _)| parse_name(n).map(|(d, _)| d == day).unwrap_or(false))
        .collect();
    match parts.last() {
        None => part_name(day, 0),
        Some((name, len)) => {
            let (_, p) = parse_name(name).unwrap_or_default();
            if *len >= PART_BYTES {
                part_name(day, p + 1)
            } else {
                name.clone()
            }
        }
    }
}

fn writer_loop(i: Arc<Inner>, rx: Receiver<Entry>) {
    let mut since_check: u64 = 0;
    let mut new_events = false;
    loop {
        let first = match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(e) => e,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if new_events {
                    save_events(&i);
                    new_events = false;
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        let mut batch = vec![first];
        while batch.len() < 2000 {
            match rx.try_recv() {
                Ok(e) => batch.push(e),
                Err(_) => break,
            }
        }
        {
            let mut ev = i.events.lk();
            for e in &batch {
                if !ev.contains_key(&e.ev) && ev.len() < 2000 {
                    ev.insert(e.ev.clone(), e.cat.clone());
                    new_events = true;
                }
            }
        }
        // Nach Tag gruppieren (Mitternacht innerhalb eines Batches)
        let mut by_day: BTreeMap<String, String> = BTreeMap::new();
        for e in &batch {
            if let Ok(line) = serde_json::to_string(e) {
                let s = by_day.entry(day_of(e.ts)).or_default();
                s.push_str(&line);
                s.push('\n');
            }
        }
        {
            let _g = i.files.lk();
            for (day, text) in by_day {
                let path = i.dir.join(current_part(&i.dir, &day));
                let res = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .and_then(|mut f| f.write_all(text.as_bytes()));
                match res {
                    Ok(()) => since_check += text.len() as u64,
                    Err(e) => {
                        eprintln!("App-Log schreiben fehlgeschlagen ({}): {e}", path.display())
                    }
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
                }
            }
        }
        i.pending
            .fetch_sub(batch.len(), std::sync::atomic::Ordering::SeqCst);
        // Größenlimit zeitnah prüfen (nicht erst bei der stündlichen Wartung)
        if since_check >= PART_BYTES {
            since_check = 0;
            maintain_inner(&i, false);
        }
    }
}

fn save_events(i: &Inner) {
    let text = serde_json::to_string(&*i.events.lk()).unwrap_or_default();
    let _ = crate::fsutil::atomic_write(&i.dir.join("events.json"), text.as_bytes());
}

// ---------------------------------------------------------------------------
// Wartung (Aufbewahrung + Größe) und Archivierung
// ---------------------------------------------------------------------------

/// Aufbewahrung/Größe durchsetzen. `manual` = vom Admin angestoßen.
pub fn maintain(manual: bool) -> MaintResult {
    match inner() {
        Some(i) => maintain_inner(i, manual),
        None => MaintResult::default(),
    }
}

fn maintain_inner(i: &Inner, manual: bool) -> MaintResult {
    let s = i.settings.rd().clone();
    let mut res = MaintResult {
        ts: now_ms(),
        ..Default::default()
    };
    let cutoff_day = day_of(now_ms() - (s.retention_days as i64) * 86_400_000);
    let max_bytes = s.max_mb * 1024 * 1024;
    let target = if s.archive_auto {
        valid_target(i, &s.archive_target)
    } else {
        None
    };

    let _g = i.files.lk();
    let parts = list_parts(&i.dir);
    let active = parts.last().map(|(n, _)| n.clone());
    let mut total: u64 = parts.iter().map(|(_, l)| l).sum();
    let mut victims: Vec<(String, u64, bool)> = Vec::new(); // (Name, Größe, wegen Alter)
    for (name, len) in &parts {
        let Some((day, _)) = parse_name(name) else {
            continue;
        };
        // Tag älter als die Aufbewahrung (cutoff_day selbst bleibt erhalten)
        if day < cutoff_day {
            victims.push((name.clone(), *len, true));
            total -= len;
        }
    }
    for (name, len) in &parts {
        if total <= max_bytes {
            break;
        }
        if victims.iter().any(|(n, _, _)| n == name) || Some(name) == active.as_ref() {
            continue;
        }
        victims.push((name.clone(), *len, false));
        total -= len;
    }
    let mut arch = ArchiveResult {
        ts: now_ms(),
        target: target
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        auto: true,
        ..Default::default()
    };
    for (name, len, by_age) in &victims {
        let src = i.dir.join(name);
        if let Some(t) = &target {
            match archive_file(&src, t) {
                Ok(out) => {
                    arch.archived += 1;
                    arch.bytes_in += len;
                    arch.bytes_out += out;
                }
                // Grenzen sind hart: trotzdem löschen, Fehler melden
                Err(e) => arch.errors.push(format!("{name}: {e}")),
            }
        }
        match fs::remove_file(&src) {
            Ok(()) => {
                res.freed_bytes += len;
                if *by_age {
                    res.deleted_age += 1;
                } else {
                    res.deleted_size += 1;
                }
            }
            Err(e) => res.errors.push(format!("{name}: {e}")),
        }
    }
    res.archived = arch.archived;
    res.errors.extend(arch.errors.iter().cloned());
    drop(_g);
    let deleted = res.deleted_age + res.deleted_size;
    if deleted > 0 || manual {
        let lvl = if res.errors.is_empty() {
            Level::Info
        } else {
            Level::Warn
        };
        let msg = format!(
            "{} Datei(en) gelöscht ({} Alter, {} Größe), {} frei, {} archiviert{}",
            deleted,
            res.deleted_age,
            res.deleted_size,
            human_bytes(res.freed_bytes),
            res.archived,
            if res.errors.is_empty() {
                String::new()
            } else {
                format!(", Fehler: {}", res.errors.join("; "))
            }
        );
        app(lvl, "logging", "log.maintain", &msg, None);
    }
    if target.is_some() && !victims.is_empty() {
        arch.deleted = deleted;
        *i.last_archive.lk() = Some(arch);
    }
    *i.last_maint.lk() = Some(res.clone());
    res
}

fn human_bytes(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < U.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", U[u])
    }
}

/// Archivziel nur, wenn es in LOG_ARCHIVE_DIRS freigegeben ist.
fn valid_target(i: &Inner, t: &str) -> Option<PathBuf> {
    if t.is_empty() {
        return None;
    }
    i.targets.iter().find(|p| p.to_string_lossy() == t).cloned()
}

/// Datei gzip-komprimiert ins Archivziel schreiben (atomar über .tmp + rename).
/// Liefert die Größe der komprimierten Datei.
fn archive_file(src: &Path, target: &Path) -> anyhow::Result<u64> {
    let name = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow::anyhow!("ungültiger Name"))?;
    if !target.is_dir() {
        anyhow::bail!(
            "Archivziel {} nicht vorhanden/nicht eingebunden",
            target.display()
        );
    }
    let dir = target.join(ARCHIVE_SUBDIR);
    fs::create_dir_all(&dir)?;
    let mut out_name = format!("{name}.gz");
    // Gleichnamiges Archiv (z. B. erneutes Archivieren des aktiven Teils) nicht überschreiben
    let mut n = 1;
    while dir.join(&out_name).exists() {
        out_name = format!("{}.{n}.gz", name);
        n += 1;
        if n > 999 {
            anyhow::bail!("zu viele gleichnamige Archive");
        }
    }
    let tmp = dir.join(format!(".{out_name}.tmp"));
    let res = (|| -> anyhow::Result<u64> {
        let mut input = fs::File::open(src)?;
        let out = fs::File::create(&tmp)?;
        let mut gz = flate2::write::GzEncoder::new(out, flate2::Compression::default());
        std::io::copy(&mut input, &mut gz)?;
        let f = gz.finish()?;
        f.sync_all()?;
        let len = f.metadata()?.len();
        fs::rename(&tmp, dir.join(&out_name))?;
        Ok(len)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Archivnamen prüfen: app-…jsonl.gz oder app-…jsonl.N.gz
fn valid_archive_name(name: &str) -> bool {
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return false;
    }
    let Some(base) = name.strip_suffix(".gz") else {
        return false;
    };
    if parse_name(base).is_some() {
        return true;
    }
    // Variante mit Zähler: app-…-NNN.jsonl.N
    match base.rsplit_once('.') {
        Some((b, n)) => {
            n.bytes().all(|c| c.is_ascii_digit()) && !n.is_empty() && parse_name(b).is_some()
        }
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Lesen / Filtern
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone)]
pub struct Filter {
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub min_lvl: Option<Level>,
    pub cats: BTreeSet<String>,
    pub evs: BTreeSet<String>,
    pub user: Option<String>,
    pub ip: Option<String>,
    pub q: Option<String>,
}

impl Filter {
    fn matches(&self, e: &Entry) -> bool {
        if self.from.map(|f| e.ts < f).unwrap_or(false)
            || self.to.map(|t| e.ts > t).unwrap_or(false)
        {
            return false;
        }
        if self.min_lvl.map(|l| e.lvl < l).unwrap_or(false) {
            return false;
        }
        if !self.cats.is_empty() && !self.cats.contains(&e.cat) {
            return false;
        }
        if !self.evs.is_empty() && !self.evs.contains(&e.ev) {
            return false;
        }
        if let Some(u) = &self.user {
            if !e
                .user
                .as_deref()
                .map(|x| x.eq_ignore_ascii_case(u))
                .unwrap_or(false)
            {
                return false;
            }
        }
        if let Some(ip) = &self.ip {
            if e.ip.as_deref() != Some(ip.as_str()) {
                return false;
            }
        }
        if let Some(q) = &self.q {
            let hay = format!(
                "{} {} {} {} {}",
                e.msg,
                e.ev,
                e.user.as_deref().unwrap_or(""),
                e.ip.as_deref().unwrap_or(""),
                e.src.as_deref().unwrap_or("")
            )
            .to_lowercase();
            if !hay.contains(q) {
                return false;
            }
        }
        true
    }

    /// Tag-Bereich, in dem überhaupt Treffer liegen können.
    fn day_range(&self) -> (Option<String>, Option<String>) {
        (self.from.map(day_of), self.to.map(day_of))
    }
}

#[derive(Debug, Serialize, Default)]
pub struct QueryResult {
    pub entries: Vec<Entry>,
    /// Fortsetzung („ältere laden“): Datei + Byte-Offset.
    pub next: Option<String>,
    pub scanned_bytes: u64,
    /// Treffer je Kategorie/Ereignis/Level unter den gelieferten Einträgen.
    pub facets: Facets,
}

#[derive(Debug, Serialize, Default)]
pub struct Facets {
    pub cat: BTreeMap<String, usize>,
    pub ev: BTreeMap<String, usize>,
    pub lvl: BTreeMap<String, usize>,
}

/// Datei-Inhalt lesen (gz transparent entpacken).
fn read_text(path: &Path) -> std::io::Result<String> {
    let mut s = String::new();
    if path.extension().map(|e| e == "gz").unwrap_or(false) {
        let f = fs::File::open(path)?;
        // Obergrenze gegen „Zip-Bomben“ auf dem Archivmedium
        flate2::read::MultiGzDecoder::new(f)
            .take(512 * 1024 * 1024)
            .read_to_string(&mut s)?;
    } else {
        s = fs::read_to_string(path)?;
    }
    Ok(s)
}

/// Einträge aus `sources` (neueste Datei zuerst) rückwärts lesen.
/// `cursor` = "Dateiname:Offset" (nur Zeilen vor dem Offset in dieser Datei).
fn query_files(
    sources: &[(String, PathBuf)],
    f: &Filter,
    limit: usize,
    cursor: Option<&str>,
) -> QueryResult {
    let mut res = QueryResult::default();
    let limit = limit.clamp(1, 5000);
    let (cur_file, cur_off) = match cursor.and_then(|c| c.rsplit_once(':')) {
        Some((n, o)) => (Some(n.to_string()), o.parse::<usize>().ok()),
        None => (None, None),
    };
    let (day_from, day_to) = f.day_range();
    let mut started = cur_file.is_none();
    for (name, path) in sources {
        if !started {
            if Some(name) == cur_file.as_ref() {
                started = true;
            } else {
                continue;
            }
        }
        if let Some((day, _)) = parse_name(name) {
            if day_to.as_ref().map(|d| &day > d).unwrap_or(false) {
                continue;
            }
            if day_from.as_ref().map(|d| &day < d).unwrap_or(false) {
                break; // Quellen sind absteigend sortiert
            }
        }
        let Ok(text) = read_text(path) else { continue };
        let mut end = text.len();
        if Some(name) == cur_file.as_ref() {
            if let Some(o) = cur_off {
                end = o.min(text.len());
            }
        }
        res.scanned_bytes += end as u64;
        let bytes = text.as_bytes();
        while end > 0 {
            // Zeile [start, end) – end zeigt hinter das Zeilenende
            let mut line_end = end;
            if bytes[line_end - 1] == b'\n' {
                line_end -= 1;
            }
            let start = text[..line_end].rfind('\n').map(|p| p + 1).unwrap_or(0);
            let line = &text[start..line_end];
            end = start;
            if line.is_empty() {
                continue;
            }
            if let Ok(e) = serde_json::from_str::<Entry>(line) {
                if f.matches(&e) {
                    *res.facets.cat.entry(e.cat.clone()).or_default() += 1;
                    *res.facets.ev.entry(e.ev.clone()).or_default() += 1;
                    *res.facets
                        .lvl
                        .entry(format!("{:?}", e.lvl).to_lowercase())
                        .or_default() += 1;
                    res.entries.push(e);
                    if res.entries.len() >= limit {
                        if end > 0 {
                            res.next = Some(format!("{name}:{end}"));
                        } else {
                            res.next = next_source(sources, name);
                        }
                        return res;
                    }
                }
            }
        }
        if res.scanned_bytes >= SCAN_BUDGET {
            res.next = next_source(sources, name);
            return res;
        }
    }
    res
}

fn next_source(sources: &[(String, PathBuf)], name: &str) -> Option<String> {
    let pos = sources.iter().position(|(n, _)| n == name)?;
    sources.get(pos + 1).map(|(n, p)| {
        format!(
            "{n}:{}",
            fs::metadata(p).map(|m| m.len()).unwrap_or(u64::MAX)
        )
    })
}

fn live_sources(i: &Inner) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = list_parts(&i.dir)
        .into_iter()
        .map(|(n, _)| (n.clone(), i.dir.join(n)))
        .collect();
    v.reverse();
    v
}

/// Neueste Einträge eines Benutzers (Datenauskunft Art. 15).
pub fn entries_for_user(username: &str, limit: usize) -> Vec<Entry> {
    let Some(i) = inner() else { return Vec::new() };
    let f = Filter {
        user: Some(username.to_string()),
        ..Default::default()
    };
    query_files(&live_sources(i), &f, limit, None).entries
}

/// Betroffenenrecht (Art. 17): Benutzer in den Logs pseudonymisieren (wie audit.rs),
/// in den aktuellen Dateien und – soweit eingebunden – in den Archiven.
pub fn anonymize_user(username: &str) {
    use sha2::Digest;
    let Some(i) = inner() else { return };
    let pseudo = format!(
        "anon-{}",
        sha2::Sha256::digest(username.to_lowercase().as_bytes())
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let needle = format!(
        "\"user\":{}",
        serde_json::to_string(username).unwrap_or_default()
    );
    let rewrite = |text: &str| -> Option<String> {
        if !text.to_lowercase().contains(&needle.to_lowercase()) {
            return None;
        }
        let mut out = String::with_capacity(text.len());
        for line in text.lines() {
            match serde_json::from_str::<Entry>(line) {
                Ok(mut e)
                    if e.user
                        .as_deref()
                        .map(|u| u.eq_ignore_ascii_case(username))
                        .unwrap_or(false) =>
                {
                    e.user = Some(pseudo.clone());
                    e.ip = None;
                    out.push_str(&serde_json::to_string(&e).unwrap_or_default());
                }
                _ => out.push_str(line),
            }
            out.push('\n');
        }
        Some(out)
    };
    let _g = i.files.lk();
    for (name, _) in list_parts(&i.dir) {
        let path = i.dir.join(&name);
        if let Ok(text) = fs::read_to_string(&path) {
            if let Some(out) = rewrite(&text) {
                let tmp = i.dir.join(format!(".{name}.tmp"));
                if fs::write(&tmp, out).is_ok() {
                    let _ = fs::rename(&tmp, &path);
                }
            }
        }
    }
    for t in &i.targets {
        let dir = t.join(ARCHIVE_SUBDIR);
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !valid_archive_name(&name) {
                continue;
            }
            let path = dir.join(&name);
            let Ok(text) = read_text(&path) else { continue };
            if let Some(out) = rewrite(&text) {
                let tmp = dir.join(format!(".{name}.tmp"));
                let ok = (|| -> std::io::Result<()> {
                    let mut gz = flate2::write::GzEncoder::new(
                        fs::File::create(&tmp)?,
                        flate2::Compression::default(),
                    );
                    gz.write_all(out.as_bytes())?;
                    gz.finish()?.sync_all()?;
                    fs::rename(&tmp, &path)
                })();
                if ok.is_err() {
                    let _ = fs::remove_file(&tmp);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Archivziele
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct TargetInfo {
    pub path: String,
    pub available: bool,
    pub writable: bool,
    /// Eigener Datenträger (Mount) – sonst landet das Archiv auf derselben Platte.
    pub separate_device: bool,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub archives: usize,
    pub archive_bytes: u64,
}

#[cfg(unix)]
fn dev_of(p: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(p).ok().map(|m| m.dev())
}
#[cfg(not(unix))]
fn dev_of(_p: &Path) -> Option<u64> {
    None
}

#[cfg(unix)]
fn space_of(p: &Path) -> (Option<u64>, Option<u64>) {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
        return (None, None);
    };
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: gültiger, nullterminierter Pfad und Zeiger auf initialisierte Struktur
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return (None, None);
    }
    let bs = st.f_frsize as u64;
    (Some(st.f_blocks as u64 * bs), Some(st.f_bavail as u64 * bs))
}
#[cfg(not(unix))]
fn space_of(p: &Path) -> (Option<u64>, Option<u64>) {
    match crate::monitoring::disk_space(p) {
        Some((free, total)) => (Some(total), Some(free)),
        None => (None, None),
    }
}

fn target_info(i: &Inner, p: &Path) -> TargetInfo {
    let available = p.is_dir();
    let writable = available && {
        let probe = p.join(format!(".avpilot-probe-{}", uuid::Uuid::new_v4()));
        let ok = fs::write(&probe, b"x").is_ok();
        let _ = fs::remove_file(&probe);
        ok
    };
    let separate_device = available && dev_of(p).is_some() && dev_of(p) != dev_of(&i.data_dir);
    let (total, free) = if available { space_of(p) } else { (None, None) };
    let (archives, archive_bytes) = list_archives(p)
        .iter()
        .fold((0, 0), |(n, b), a| (n + 1, b + a.bytes));
    TargetInfo {
        path: p.display().to_string(),
        available,
        writable,
        separate_device,
        total_bytes: total,
        free_bytes: free,
        archives,
        archive_bytes,
    }
}

#[derive(Debug, Serialize)]
pub struct ArchiveFile {
    pub name: String,
    pub bytes: u64,
    pub modified: i64,
    pub day: String,
}

fn list_archives(target: &Path) -> Vec<ArchiveFile> {
    let dir = target.join(ARCHIVE_SUBDIR);
    let mut v: Vec<ArchiveFile> = fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    if !valid_archive_name(&name) {
                        return None;
                    }
                    let m = e.metadata().ok()?;
                    let modified = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    Some(ArchiveFile {
                        day: name[4..14].to_string(),
                        name,
                        bytes: m.len(),
                        modified,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

// ---------------------------------------------------------------------------
// tracing-Layer: Warnungen/Fehler (und Infos der App) ins App-Log
// ---------------------------------------------------------------------------

pub struct TracingLayer;

struct MsgVisitor(String);

impl tracing::field::Visit for MsgVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let s = format!("{value:?}");
            if self.0.is_empty() {
                self.0 = s;
            } else {
                self.0 = format!("{s} {}", self.0);
            }
        } else if !field.name().starts_with("log.") {
            if !self.0.is_empty() {
                self.0.push(' ');
            }
            self.0.push_str(&format!("{}={value:?}", field.name()));
        }
    }
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.0 = if self.0.is_empty() {
                value.to_string()
            } else {
                format!("{value} {}", self.0)
            };
        } else {
            self.record_debug(field, &value);
        }
    }
}

/// Kategorie einer tracing-Meldung aus dem Modulpfad.
fn category_for_target(target: &str) -> &'static str {
    let module = target.strip_prefix("av_pilot::").unwrap_or("");
    match module.split("::").next().unwrap_or("") {
        "auth" | "oidc" | "vault" => "auth",
        "terminal" | "telnet" | "rdp" | "vnc" | "ws_desktop" | "desktop" | "ssh_client" => {
            "session"
        }
        "forward" | "hostkeys" | "sftp_ops" => "connection",
        "devices" | "av" => "device",
        "snmp" | "trapmail" => "snmp",
        "monitoring" | "alerts" | "metrics" => "monitoring",
        "tftp" | "sftp_server" => "firmware",
        "discovery" | "netif" => "discovery",
        "audit" | "siem" | "applog" => "logging",
        _ => "system",
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for TracingLayer {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let meta = event.metadata();
        let target = meta.target();
        let own = target == "av_pilot" || target.starts_with("av_pilot::");
        let lvl = match *meta.level() {
            tracing::Level::ERROR => Level::Error,
            tracing::Level::WARN => Level::Warn,
            tracing::Level::INFO => Level::Info,
            _ => Level::Debug,
        };
        // Fremde Bibliotheken nur ab Warnung, damit das Log lesbar bleibt
        if (!own && lvl < Level::Warn) || target.starts_with("av_pilot::applog") {
            return;
        }
        if lvl < min_level() {
            return;
        }
        let mut v = MsgVisitor(String::new());
        event.record(&mut v);
        let module = target.strip_prefix("av_pilot::").unwrap_or(target);
        let module = module.split("::").next().unwrap_or(module);
        let cat = if own {
            category_for_target(target)
        } else {
            "system"
        };
        let ev = if own {
            format!("sys.{module}")
        } else {
            "sys.lib".to_string()
        };
        record(lvl, cat, &ev, &v.0, None, None, Some(target));
    }
}

// ---------------------------------------------------------------------------
// HTTP-API (nur Admins)
// ---------------------------------------------------------------------------

fn ie(e: impl std::fmt::Display) -> ApiError {
    ApiError::internal(anyhow::anyhow!("{e}"))
}

fn need() -> Result<&'static Arc<Inner>, ApiError> {
    inner().ok_or_else(|| ApiError::internal(anyhow::anyhow!("App-Log nicht initialisiert")))
}

#[derive(Debug, Deserialize, Default)]
pub struct LogQuery {
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub lvl: Option<String>,
    /// Kommagetrennte Kategorien
    pub cat: Option<String>,
    /// Kommagetrennte Ereignistypen
    pub ev: Option<String>,
    pub user: Option<String>,
    pub ip: Option<String>,
    pub q: Option<String>,
    pub limit: Option<usize>,
    pub cursor: Option<String>,
    /// Archivdatei statt aktueller Logs: Ziel + Name
    pub target: Option<String>,
    pub archive: Option<String>,
    /// Export: csv | jsonl
    pub format: Option<String>,
}

fn set_of(s: &Option<String>) -> BTreeSet<String> {
    s.as_deref()
        .unwrap_or("")
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

impl LogQuery {
    fn filter(&self) -> Filter {
        Filter {
            from: self.from,
            to: self.to,
            min_lvl: self.lvl.as_deref().and_then(Level::parse),
            cats: set_of(&self.cat),
            evs: set_of(&self.ev),
            user: self
                .user
                .clone()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string()),
            ip: self
                .ip
                .clone()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string()),
            q: self
                .q
                .clone()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_lowercase()),
        }
    }

    fn sources(&self, i: &Inner) -> Result<Vec<(String, PathBuf)>, ApiError> {
        match (&self.target, &self.archive) {
            (Some(t), Some(a)) if !a.is_empty() => {
                let tp = valid_target(i, t)
                    .ok_or_else(|| ApiError::bad_request("Unbekanntes Archivziel"))?;
                if !valid_archive_name(a) {
                    return Err(ApiError::bad_request("Ungültiger Archivname"));
                }
                let p = tp.join(ARCHIVE_SUBDIR).join(a);
                if !p.is_file() {
                    return Err(ApiError::not_found("Archiv nicht gefunden"));
                }
                Ok(vec![(a.clone(), p)])
            }
            _ => Ok(live_sources(i)),
        }
    }
}

/// GET /api/logs – gefilterte Einträge, neueste zuerst.
pub async fn api_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<LogQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let sources = q.sources(i)?;
    let f = q.filter();
    let limit = q.limit.unwrap_or(300);
    let cursor = q.cursor.clone();
    let res =
        tokio::task::spawn_blocking(move || query_files(&sources, &f, limit, cursor.as_deref()))
            .await
            .map_err(ie)?;
    // Ereignistypen aus gelesenen Einträgen nachtragen (z. B. aus Archiven)
    {
        let mut ev = i.events.lk();
        for e in &res.entries {
            if !ev.contains_key(&e.ev) && ev.len() < 2000 {
                ev.insert(e.ev.clone(), e.cat.clone());
            }
        }
    }
    Ok(Json(serde_json::to_value(res).unwrap_or_default()))
}

/// GET /api/logs/status – Größe, Dateien, Einstellungen, Archivziele.
pub async fn api_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let v = tokio::task::spawn_blocking(move || {
        let parts = list_parts(&i.dir);
        let total: u64 = parts.iter().map(|(_, l)| l).sum();
        let active = parts.last().map(|(n, _)| n.clone());
        let files: Vec<serde_json::Value> = parts
            .iter()
            .rev()
            .map(|(n, l)| json!({"name": n, "bytes": l, "day": parse_name(n).map(|x| x.0), "active": Some(n) == active.as_ref()}))
            .collect();
        let mut days: BTreeMap<String, u64> = BTreeMap::new();
        for (n, l) in &parts {
            if let Some((d, _)) = parse_name(n) {
                *days.entry(d).or_default() += l;
            }
        }
        let targets: Vec<TargetInfo> = i.targets.iter().map(|p| target_info(i, p)).collect();
        let events: Vec<serde_json::Value> =
            i.events.lk().iter().map(|(e, c)| json!({"ev": e, "cat": c})).collect();
        json!({
            "settings": *i.settings.rd(),
            "limits": {"max_retention_days": MAX_RETENTION_DAYS, "max_mb": MAX_TOTAL_MB, "min_mb": MIN_TOTAL_MB},
            "total_bytes": total,
            "files": files,
            "days": days,
            "oldest_day": parts.first().and_then(|(n, _)| parse_name(n)).map(|x| x.0),
            "newest_day": parts.last().and_then(|(n, _)| parse_name(n)).map(|x| x.0),
            "categories": CATEGORIES,
            "events": events,
            "targets": targets,
            "dropped": *i.dropped.lk(),
            "last_maintenance": *i.last_maint.lk(),
            "last_archive": *i.last_archive.lk(),
            "data_free_bytes": space_of(&i.dir).1,
        })
    })
    .await
    .map_err(ie)?;
    Ok(Json(v))
}

/// PUT /api/logs/settings
pub async fn api_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Settings>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let s = body.clamped();
    if !s.archive_target.is_empty() && valid_target(i, &s.archive_target).is_none() {
        return Err(ApiError::bad_request(
            "Archivziel ist nicht in LOG_ARCHIVE_DIRS freigegeben",
        ));
    }
    if s.archive_auto && s.archive_target.is_empty() {
        return Err(ApiError::bad_request(
            "Für die automatische Archivierung ein Archivziel wählen",
        ));
    }
    let text = serde_json::to_string_pretty(&s).map_err(ie)?;
    crate::fsutil::atomic_write(&i.dir.join("settings.json"), text.as_bytes()).map_err(ie)?;
    *i.settings.wr() = s.clone();
    crate::api::audit_pub(
        &state,
        &headers,
        "log.settings",
        &format!(
            "Aufbewahrung {} Tage, max. {} MB, Level {:?}, Auto-Archiv {}{}",
            s.retention_days,
            s.max_mb,
            s.min_level,
            if s.archive_auto { "an" } else { "aus" },
            if s.archive_target.is_empty() {
                String::new()
            } else {
                format!(" → {}", s.archive_target)
            }
        ),
    );
    // Neue Grenzen sofort anwenden
    let _ = tokio::task::spawn_blocking(|| maintain(false)).await;
    Ok(Json(json!({"ok": true, "settings": s})))
}

/// POST /api/logs/maintain – Aufbewahrung/Größe jetzt durchsetzen.
pub async fn api_maintain(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    need()?;
    let res = tokio::task::spawn_blocking(|| maintain(true))
        .await
        .map_err(ie)?;
    crate::api::audit_pub(&state, &headers, "log.maintain", "manuell");
    Ok(Json(serde_json::to_value(res).unwrap_or_default()))
}

#[derive(Debug, Deserialize)]
pub struct ArchiveReq {
    pub target: String,
    /// Bestimmte Dateien (Namen aus /api/logs/status) …
    #[serde(default)]
    pub files: Vec<String>,
    /// … oder alle Tage vor diesem Datum (YYYY-MM-DD).
    #[serde(default)]
    pub before_day: Option<String>,
    /// Nach erfolgreicher Archivierung lokal löschen (aktiver Teil nie).
    #[serde(default)]
    pub delete_source: bool,
}

/// POST /api/logs/archive – Log-Teile komprimiert ins Archivziel kopieren.
pub async fn api_archive(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ArchiveReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let target = valid_target(i, &req.target)
        .ok_or_else(|| ApiError::bad_request("Unbekanntes Archivziel"))?;
    if !target.is_dir() {
        return Err(ApiError::bad_request(
            "Archivziel nicht vorhanden – ist das Laufwerk eingebunden?",
        ));
    }
    for f in &req.files {
        if parse_name(f).is_none() || f.ends_with(".gz") {
            return Err(ApiError::bad_request("Ungültiger Dateiname"));
        }
    }
    let res = tokio::task::spawn_blocking(move || {
        let _g = i.files.lk();
        let parts = list_parts(&i.dir);
        let active = parts.last().map(|(n, _)| n.clone());
        let chosen: Vec<(String, u64)> = parts
            .into_iter()
            .filter(|(n, _)| {
                req.files.contains(n)
                    || req
                        .before_day
                        .as_ref()
                        .map(|b| parse_name(n).map(|(d, _)| &d < b).unwrap_or(false))
                        .unwrap_or(false)
            })
            .collect();
        let mut r = ArchiveResult {
            ts: now_ms(),
            target: target.display().to_string(),
            ..Default::default()
        };
        for (name, len) in chosen {
            let src = i.dir.join(&name);
            match archive_file(&src, &target) {
                Ok(out) => {
                    r.archived += 1;
                    r.bytes_in += len;
                    r.bytes_out += out;
                    if req.delete_source
                        && Some(&name) != active.as_ref()
                        && fs::remove_file(&src).is_ok()
                    {
                        r.deleted += 1;
                    }
                }
                Err(e) => r.errors.push(format!("{name}: {e}")),
            }
        }
        *i.last_archive.lk() = Some(r.clone());
        r
    })
    .await
    .map_err(ie)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "log.archive",
        &format!(
            "{} Datei(en) → {} ({} → {}), {} lokal gelöscht{}",
            res.archived,
            res.target,
            human_bytes(res.bytes_in),
            human_bytes(res.bytes_out),
            res.deleted,
            if res.errors.is_empty() {
                String::new()
            } else {
                format!(", {} Fehler", res.errors.len())
            }
        ),
    );
    Ok(Json(serde_json::to_value(res).unwrap_or_default()))
}

#[derive(Debug, Deserialize)]
pub struct TargetQuery {
    pub target: String,
    pub name: Option<String>,
}

/// GET /api/logs/archives?target= – Archive auf einem Ziel.
pub async fn api_archives(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<TargetQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let t = valid_target(i, &q.target)
        .ok_or_else(|| ApiError::bad_request("Unbekanntes Archivziel"))?;
    let list = tokio::task::spawn_blocking(move || list_archives(&t))
        .await
        .map_err(ie)?;
    Ok(Json(json!({"archives": list})))
}

fn archive_path(i: &Inner, q: &TargetQuery) -> Result<PathBuf, ApiError> {
    let t = valid_target(i, &q.target)
        .ok_or_else(|| ApiError::bad_request("Unbekanntes Archivziel"))?;
    let name = q.name.as_deref().unwrap_or("");
    if !valid_archive_name(name) {
        return Err(ApiError::bad_request("Ungültiger Archivname"));
    }
    let p = t.join(ARCHIVE_SUBDIR).join(name);
    if !p.is_file() {
        return Err(ApiError::not_found("Archiv nicht gefunden"));
    }
    Ok(p)
}

/// DELETE /api/logs/archives?target=&name=
pub async fn api_archive_delete(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<TargetQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let p = archive_path(i, &q)?;
    fs::remove_file(&p).map_err(ie)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "log.archive.delete",
        &format!("{} ({})", q.name.as_deref().unwrap_or(""), q.target),
    );
    Ok(Json(json!({"ok": true})))
}

/// GET /api/logs/archives/download?target=&name= (per Einmal-Ticket)
pub async fn api_archive_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<TargetQuery>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let p = archive_path(i, &q)?;
    let data = tokio::fs::read(&p).await.map_err(ie)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "log.archive.download",
        q.name.as_deref().unwrap_or(""),
    );
    let name = q.name.unwrap_or_default();
    Ok((
        [
            (header::CONTENT_TYPE, "application/gzip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        data,
    )
        .into_response())
}

fn csv_field(s: &str) -> String {
    // Formel-Injektion in Tabellenkalkulationen verhindern
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// GET /api/logs/export?format=csv|jsonl&… – gefilterte Einträge herunterladen.
pub async fn api_export(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<LogQuery>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = need()?;
    let sources = q.sources(i)?;
    let f = q.filter();
    let csv = q.format.as_deref() != Some("jsonl");
    let mut entries: Vec<Entry> = Vec::new();
    let mut cursor: Option<String> = None;
    // in Etappen bis max. 100 000 Einträge
    while entries.len() < 100_000 {
        let (s2, f2, c2) = (sources.clone(), f.clone(), cursor.clone());
        let r = tokio::task::spawn_blocking(move || query_files(&s2, &f2, 5000, c2.as_deref()))
            .await
            .map_err(ie)?;
        entries.extend(r.entries);
        match r.next {
            Some(n) => cursor = Some(n),
            None => break,
        }
    }
    let mut out = String::new();
    if csv {
        out.push_str("time_utc;level;category;event;user;ip;source;message\n");
    }
    for e in &entries {
        if csv {
            let t = time::OffsetDateTime::from_unix_timestamp_nanos(e.ts as i128 * 1_000_000)
                .ok()
                .and_then(|t| {
                    t.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                })
                .unwrap_or_default();
            out.push_str(
                &[
                    csv_field(&t),
                    csv_field(&format!("{:?}", e.lvl).to_lowercase()),
                    csv_field(&e.cat),
                    csv_field(&e.ev),
                    csv_field(e.user.as_deref().unwrap_or("")),
                    csv_field(e.ip.as_deref().unwrap_or("")),
                    csv_field(e.src.as_deref().unwrap_or("")),
                    csv_field(&e.msg),
                ]
                .join(";"),
            );
        } else {
            out.push_str(&serde_json::to_string(e).unwrap_or_default());
        }
        out.push('\n');
    }
    crate::api::audit_pub(
        &state,
        &headers,
        "log.export",
        &format!(
            "{} Einträge ({})",
            entries.len(),
            if csv { "CSV" } else { "JSONL" }
        ),
    );
    let (ct, ext) = if csv {
        ("text/csv; charset=utf-8", "csv")
    } else {
        ("application/x-ndjson", "jsonl")
    };
    Ok((
        [
            (header::CONTENT_TYPE, ct.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"av-pilot-log-{}.{ext}\"",
                    day_of(now_ms())
                ),
            ),
        ],
        out,
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("applog-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn entry(ts: i64, lvl: Level, cat: &str, ev: &str, msg: &str) -> Entry {
        Entry {
            ts,
            lvl,
            cat: cat.into(),
            ev: ev.into(),
            msg: msg.into(),
            user: Some("admin".into()),
            ip: None,
            src: None,
        }
    }

    fn write_part(dir: &Path, name: &str, entries: &[Entry]) {
        let text: String = entries
            .iter()
            .map(|e| serde_json::to_string(e).unwrap() + "\n")
            .collect();
        fs::write(dir.join(name), text).unwrap();
    }

    #[test]
    fn names_parse_and_validate() {
        assert_eq!(
            parse_name("app-2026-12-06-003.jsonl"),
            Some(("2026-12-06".into(), 3))
        );
        assert_eq!(
            parse_name("app-2026-12-06-003.jsonl.gz"),
            Some(("2026-12-06".into(), 3))
        );
        assert!(parse_name("app-2026-12-6-003.jsonl").is_none());
        assert!(parse_name("../app-2026-12-06-003.jsonl").is_none());
        assert!(parse_name("settings.json").is_none());
        assert!(valid_archive_name("app-2026-12-06-003.jsonl.gz"));
        assert!(valid_archive_name("app-2026-12-06-003.jsonl.2.gz"));
        assert!(!valid_archive_name("../app-2026-12-06-003.jsonl.gz"));
        assert!(!valid_archive_name("app-2026-12-06-003.jsonl"));
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(day_of(1_765_000_000_000), "2025-12-06");
    }

    #[test]
    fn categories_from_actions() {
        assert_eq!(category_for_action("login.fail"), "auth");
        assert_eq!(category_for_action("sftp.login.ok"), "auth");
        assert_eq!(category_for_action("firmware.upload"), "firmware");
        assert_eq!(category_for_action("session.ssh"), "session");
        assert_eq!(category_for_action("device.create"), "device");
        assert_eq!(category_for_action("snmp.settings"), "snmp");
        assert_eq!(category_for_action("user.delete"), "users");
        assert_eq!(category_for_action("whatever"), "system");
        assert_eq!(category_for_target("av_pilot::devices"), "device");
        assert_eq!(category_for_target("av_pilot::rdp"), "session");
        assert_eq!(category_for_target("hyper::proto"), "system");
    }

    #[test]
    fn query_filters_and_paging() {
        let d = tmp();
        let day1 = 1_765_000_000_000; // 2025-12-06
        let day0 = day1 - 86_400_000;
        write_part(
            &d,
            &part_name(&day_of(day0), 0),
            &[
                entry(day0, Level::Info, "auth", "login.ok", "a"),
                entry(day0 + 1, Level::Warn, "auth", "login.fail", "b"),
            ],
        );
        write_part(
            &d,
            &part_name(&day_of(day1), 0),
            &[
                entry(day1, Level::Info, "device", "device.state", "Gerät up"),
                entry(day1 + 1, Level::Error, "system", "sys.main", "Fehler X"),
                entry(day1 + 2, Level::Info, "auth", "login.ok", "c"),
            ],
        );
        let mut src: Vec<(String, PathBuf)> = list_parts(&d)
            .into_iter()
            .map(|(n, _)| (n.clone(), d.join(n)))
            .collect();
        src.reverse();
        // Alle, neueste zuerst
        let r = query_files(&src, &Filter::default(), 100, None);
        assert_eq!(
            r.entries.iter().map(|e| e.msg.as_str()).collect::<Vec<_>>(),
            ["c", "Fehler X", "Gerät up", "b", "a"]
        );
        assert!(r.next.is_none());
        // Gleichartige: nur login.ok
        let f = Filter {
            evs: ["login.ok".to_string()].into(),
            ..Default::default()
        };
        let r = query_files(&src, &f, 100, None);
        assert_eq!(r.entries.len(), 2);
        assert_eq!(r.facets.ev.get("login.ok"), Some(&2));
        // Level ab Warnung
        let f = Filter {
            min_lvl: Some(Level::Warn),
            ..Default::default()
        };
        assert_eq!(query_files(&src, &f, 100, None).entries.len(), 2);
        // Volltext (Groß/klein egal)
        let f = Filter {
            q: Some("gerät".into()),
            ..Default::default()
        };
        assert_eq!(query_files(&src, &f, 100, None).entries.len(), 1);
        // Zeitraum: nur Tag 0
        let f = Filter {
            to: Some(day0 + 10),
            ..Default::default()
        };
        assert_eq!(query_files(&src, &f, 100, None).entries.len(), 2);
        // Seitenweise über Dateigrenzen hinweg
        let mut seen = Vec::new();
        let mut cur: Option<String> = None;
        loop {
            let r = query_files(&src, &Filter::default(), 2, cur.as_deref());
            seen.extend(r.entries.into_iter().map(|e| e.msg));
            match r.next {
                Some(n) => cur = Some(n),
                None => break,
            }
        }
        assert_eq!(seen, ["c", "Fehler X", "Gerät up", "b", "a"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn archive_roundtrip_gz() {
        let d = tmp();
        let target = tmp();
        let name = part_name("2025-12-01", 0);
        write_part(
            &d,
            &name,
            &[entry(
                1_764_547_200_000,
                Level::Info,
                "auth",
                "login.ok",
                "archiviert",
            )],
        );
        let out = archive_file(&d.join(&name), &target).unwrap();
        assert!(out > 0);
        let gz = target.join(ARCHIVE_SUBDIR).join(format!("{name}.gz"));
        assert!(gz.is_file());
        // zweites Archivieren überschreibt nicht
        archive_file(&d.join(&name), &target).unwrap();
        assert!(target
            .join(ARCHIVE_SUBDIR)
            .join(format!("{name}.1.gz"))
            .is_file());
        let r = query_files(&[(format!("{name}.gz"), gz)], &Filter::default(), 10, None);
        assert_eq!(r.entries.len(), 1);
        assert_eq!(r.entries[0].msg, "archiviert");
        assert_eq!(list_archives(&target).len(), 2);
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&target);
    }

    /// Ganzer Ablauf mit globaler Instanz: schreiben, Aufbewahrung, Größe,
    /// Auto-Archiv, Pseudonymisierung (ein Test, da die Instanz global ist).
    #[test]
    fn global_lifecycle() {
        let data = tmp();
        let target = tmp();
        init_with(&data, vec![target.clone()]);
        let i = inner().unwrap().clone();
        let dir = i.dir.clone();
        // 40 Tage alter Teil + gestern
        let old_day = day_of(now_ms() - 40 * 86_400_000);
        let y_day = day_of(now_ms() - 86_400_000);
        write_part(
            &dir,
            &part_name(&old_day, 0),
            &[entry(
                now_ms() - 40 * 86_400_000,
                Level::Info,
                "auth",
                "login.ok",
                "alt",
            )],
        );
        write_part(
            &dir,
            &part_name(&y_day, 0),
            &[entry(
                now_ms() - 86_400_000,
                Level::Info,
                "auth",
                "login.ok",
                "gestern",
            )],
        );
        from_audit("bob", "login.fail", "falsches Passwort", Some("192.0.2.7"));
        app(
            Level::Debug,
            "system",
            "x.debug",
            "unter Mindest-Level",
            None,
        );
        // Schreib-Thread abwarten
        let mut ok = false;
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if entries_for_user("bob", 50)
                .iter()
                .any(|e| e.ev == "login.fail" && e.msg == "falsches Passwort")
            {
                ok = true;
                break;
            }
        }
        assert!(ok, "Eintrag nicht geschrieben");
        // (andere Tests im selben Prozess schreiben über audit::log ebenfalls hierher)
        let all = entries_for_user("bob", 50);
        let e = all.iter().find(|e| e.msg == "falsches Passwort").unwrap();
        assert_eq!(e.lvl, Level::Warn);
        assert_eq!(e.cat, "auth");
        assert_eq!(e.ip.as_deref(), Some("192.0.2.7"));
        // Auto-Archiv an, dann Wartung: 40-Tage-Teil wird archiviert und gelöscht
        {
            let mut s = i.settings.wr();
            s.archive_auto = true;
            s.archive_target = target.to_string_lossy().to_string();
        }
        let r = maintain(false);
        assert_eq!(r.deleted_age, 1);
        assert_eq!(r.archived, 1);
        assert!(!dir.join(part_name(&old_day, 0)).exists());
        assert!(target
            .join(ARCHIVE_SUBDIR)
            .join(format!("{}.gz", part_name(&old_day, 0)))
            .exists());
        assert!(dir.join(part_name(&y_day, 0)).exists());
        // Größenlimit: kleinste Grenze erzwingen mit großem gestrigem Teil
        {
            let mut s = i.settings.wr();
            s.max_mb = MIN_TOTAL_MB;
            s.archive_auto = false;
        }
        let big = "x".repeat((MIN_TOTAL_MB * 1024 * 1024) as usize + 10);
        fs::write(dir.join(part_name(&y_day, 1)), big).unwrap();
        let r = maintain(false);
        assert!(r.deleted_size >= 1);
        let total: u64 = list_parts(&dir).iter().map(|(_, l)| l).sum();
        assert!(total <= MIN_TOTAL_MB * 1024 * 1024);
        // Pseudonymisierung
        anonymize_user("bob");
        assert!(entries_for_user("bob", 10).is_empty());
        let _ = fs::remove_dir_all(&data);
        let _ = fs::remove_dir_all(&target);
    }
}
