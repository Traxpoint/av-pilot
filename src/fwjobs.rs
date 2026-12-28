//! Firmware-Installation an Geräten (seit v1.54.0).
//!
//! - **Befehlsvorlagen** (Admin): wie ein Gerät eine Firmware holt und installiert –
//!   per SSH-Befehl (Gerätezugang aus dem Inventar: Benutzer + Login-Passwort) oder
//!   per HTTP(S)-Aufruf einer Hersteller-API. Platzhalter wie `{url}`, `{file}`,
//!   `{version}` werden beim Ausführen ersetzt. Die App rät keine herstellerspezifischen
//!   Befehle: Beispiele sind nur Ausgangspunkte.
//! - **Aufträge**: Firmware (eine der bis zu 5 Versionen je Gerätetyp) + Gerät(e) +
//!   Vorlage + Zeitpunkt (sofort oder geplant). Ein Planer startet fällige Aufträge
//!   (max. 4 gleichzeitig, je Gerät einer). Die Vorlage wird beim Planen in den
//!   Auftrag kopiert (spätere Änderungen ändern geplante Aufträge nicht).
//! - **Server-Adresse**: automatisch die Adresse des Controllers, über die das Gerät
//!   erreicht wird (Routing bzw. Geräte-Schnittstelle, auch WLAN), oder eine gewählte
//!   Schnittstelle. Läuft TFTP/SFTP dort nicht, wird der Dienst auf dieser
//!   Schnittstelle gestartet. HTTP-Downloads laufen über einen Einmal-Link
//!   (`/fwdl/<token>/<datei>`), gültig bis 2 h nach Auftragsende.
//! - **Protokoll**: jeder Schritt (Planung, Adresse, Dienst, Befehl, Ausgabe,
//!   Downloads des Geräts per TFTP/SFTP/HTTP, Ergebnis) steht im Auftrag und als
//!   Kurzfassung im App-Log (Kategorie firmware). Export als .log, CSV oder JSONL.
//! - Datei: `data/firmware_install.json` (max. 1000 Aufträge, 365 Tage).
//!   Aufträge laufen auf dem Knoten, auf dem sie geplant wurden.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::{Path as AxPath, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::applog::Level;
use crate::fwsvc::Svc;
use crate::models::{new_id, now_epoch, FirmwareFile};
use crate::state::AppState;

/// Höchstens so viele Versionen je Gerätetyp in der Firmware-Ablage.
pub const MAX_VERSIONS_PER_TYPE: usize = 5;
/// Gleichzeitig laufende Installationen.
const MAX_PARALLEL: usize = 4;
/// Aufbewahrung
const MAX_JOBS: usize = 1000;
const MAX_AGE_SECS: i64 = 365 * 86400;
const MAX_LOG_LINES: usize = 600;
const MAX_LINE_CHARS: usize = 2000;
const MAX_OUTPUT_BYTES: usize = 256 * 1024;
const MAX_TEMPLATES: usize = 50;
/// Geplante Aufträge, die mehr als so lange überfällig sind (App war aus), laufen nicht mehr
const MISSED_AFTER_SECS: i64 = 3600;
/// HTTP-Einmal-Link gilt noch so lange nach Auftragsende (Geräte laden oft asynchron)
const TOKEN_GRACE_SECS: i64 = 2 * 3600;

// ---------------------------------------------------------------------------
// Datenmodell
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    #[default]
    Ssh,
    Http,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Transfer {
    #[default]
    Tftp,
    Sftp,
    Http,
}

impl Transfer {
    fn svc(self) -> Option<Svc> {
        match self {
            Transfer::Tftp => Some(Svc::Tftp),
            Transfer::Sftp => Some(Svc::Sftp),
            Transfer::Http => None,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Transfer::Tftp => "TFTP",
            Transfer::Sftp => "SFTP",
            Transfer::Http => "HTTP",
        }
    }
}

/// Befehlsvorlage: wie ein Gerät die Firmware holt und installiert.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub method: Method,
    /// Über welchen Weg das Gerät die Datei lädt ({url})
    pub transfer: Transfer,
    /// SSH: Befehle (eine Zeile je Befehl, werden in einer Sitzung ausgeführt)
    pub command: String,
    /// HTTP: Methode (GET/POST/PUT), Adresse, Inhalt, Content-Type
    pub http_method: String,
    pub http_url: String,
    pub http_body: String,
    pub http_content_type: String,
    /// HTTP: Basic-Auth mit Benutzer/Login-Passwort des Geräts
    pub http_auth: bool,
    /// HTTP: selbstsignierte Gerätezertifikate akzeptieren
    pub insecure_tls: bool,
    /// Zeitlimit für den Befehl bzw. Aufruf (Sekunden, 10–3600)
    pub timeout_s: u32,
    /// Erfolg nur, wenn die Ausgabe diesen Text enthält (leer = egal)
    pub ok_text: String,
    /// Fehlschlag, wenn die Ausgabe diesen Text enthält (leer = egal)
    pub fail_text: String,
    pub notes: String,
    pub updated: i64,
    pub updated_by: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Scheduled,
    Running,
    Ok,
    Failed,
    Cancelled,
    Missed,
}

impl Status {
    fn done(self) -> bool {
        !matches!(self, Status::Scheduled | Status::Running)
    }
    fn as_str(self) -> &'static str {
        match self {
            Status::Scheduled => "scheduled",
            Status::Running => "running",
            Status::Ok => "ok",
            Status::Failed => "failed",
            Status::Cancelled => "cancelled",
            Status::Missed => "missed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LogLine {
    /// Zeit in ms seit 1970
    pub ts: i64,
    /// info | warn | error | out (Geräteausgabe)
    pub lvl: String,
    pub msg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Job {
    pub id: String,
    pub created: i64,
    pub created_by: String,
    pub device_id: String,
    pub device_name: String,
    pub host: String,
    pub firmware_id: String,
    pub fw_type: String,
    pub fw_version: String,
    pub fw_file: String,
    pub fw_sha256: String,
    /// Kopie der Vorlage zum Zeitpunkt der Planung
    pub template: Template,
    /// gewünschte Server-Schnittstelle (None = automatisch)
    pub iface: Option<String>,
    /// geplanter Start (Unix-Zeit)
    pub at: i64,
    pub status: Status,
    pub started: Option<i64>,
    pub finished: Option<i64>,
    pub server_iface: Option<String>,
    /// LAN | WLAN | sonstige
    pub server_kind: Option<String>,
    pub server_addr: Option<String>,
    pub url: Option<String>,
    pub exit_code: Option<i32>,
    pub http_status: Option<u16>,
    pub error: Option<String>,
    /// Anzahl Downloads der Datei durch das Gerät (TFTP/SFTP/HTTP)
    pub downloads: u32,
    pub cancelled_by: Option<String>,
    pub log: Vec<LogLine>,
    /// Einmal-Link für HTTP-Downloads (nie an die Oberfläche)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dl_token: Option<String>,
}

impl Job {
    fn push(&mut self, lvl: &str, msg: impl Into<String>) {
        let msg: String = msg.into();
        let msg: String = if msg.chars().count() > MAX_LINE_CHARS {
            let mut m: String = msg.chars().take(MAX_LINE_CHARS).collect();
            m.push('…');
            m
        } else {
            msg
        };
        if self.log.len() >= MAX_LOG_LINES {
            if self.log.len() == MAX_LOG_LINES {
                self.log.push(LogLine {
                    ts: now_ms(),
                    lvl: "warn".into(),
                    msg: format!("… Protokoll gekürzt (max. {MAX_LOG_LINES} Zeilen)"),
                });
            }
            // Ergebniszeilen am Ende trotzdem behalten
            if lvl == "out" {
                return;
            }
        }
        self.log.push(LogLine {
            ts: now_ms(),
            lvl: lvl.to_string(),
            msg,
        });
    }

    fn title(&self) -> String {
        format!(
            "{} ({}): {} {}",
            self.device_name, self.host, self.fw_type, self.fw_version
        )
    }

    /// Zusammenfassung ohne Protokollzeilen (Liste)
    fn summary(&self) -> serde_json::Value {
        let mut v = json!(self);
        if let Some(o) = v.as_object_mut() {
            o.remove("log");
            o.remove("dl_token");
            o.insert("lines".into(), json!(self.log.len()));
            o.insert("template_name".into(), json!(self.template.name.clone()));
            o.insert("method".into(), json!(self.template.method));
            o.insert("transfer".into(), json!(self.template.transfer));
            o.remove("template");
        }
        v
    }

    fn public(&self) -> serde_json::Value {
        let mut v = json!(self);
        if let Some(o) = v.as_object_mut() {
            o.remove("dl_token");
        }
        v
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct FileData {
    templates: Vec<Template>,
    jobs: Vec<Job>,
}

struct Inner {
    path: PathBuf,
    data: Mutex<FileData>,
    /// Aufträge, die gerade laufen (Abbruch nicht möglich)
    running: Mutex<Vec<String>>,
    /// Zeitpunkt (ms) des letzten Speicherns; Protokollzeilen speichern gebremst
    last_save_ms: std::sync::atomic::AtomicI64,
}

static INNER: OnceLock<Inner> = OnceLock::new();

fn inner() -> Result<&'static Inner, ApiError> {
    INNER
        .get()
        .ok_or_else(|| ApiError::bad_request("Firmware-Installation nicht initialisiert"))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn save(i: &Inner, d: &FileData) {
    i.last_save_ms
        .store(now_ms(), std::sync::atomic::Ordering::Relaxed);
    match serde_json::to_vec_pretty(d) {
        Ok(bytes) => {
            if let Err(e) = crate::fsutil::atomic_write(&i.path, &bytes) {
                tracing::error!("firmware_install.json nicht speicherbar: {e}");
            }
        }
        Err(e) => tracing::error!("firmware_install.json: {e}"),
    }
}

fn applog(lvl: Level, ev: &str, msg: &str, user: Option<&str>) {
    crate::applog::record(lvl, "firmware", ev, msg, user, None, Some("fwjobs"));
}

/// Laden, unterbrochene Aufträge abschließen, Planer starten.
pub fn init(state: Arc<AppState>) {
    let path = state.data_dir.join("firmware_install.json");
    let mut data = match crate::fsutil::load_json(&path, |t| {
        serde_json::from_str::<FileData>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(d)) => d,
        Ok(crate::fsutil::Loaded::Missing) => FileData::default(),
        Err(e) => {
            tracing::error!("firmware_install.json unlesbar: {e} – Installationen deaktiviert");
            return;
        }
    };
    let mut changed = false;
    for j in data.jobs.iter_mut().filter(|j| j.status == Status::Running) {
        j.status = Status::Failed;
        j.finished = Some(now_epoch());
        j.error = Some("durch Neustart der App unterbrochen".into());
        j.push(
            "error",
            "Installation durch Neustart der App unterbrochen – Ergebnis am Gerät prüfen",
        );
        changed = true;
    }
    let inner = Inner {
        path,
        data: Mutex::new(data),
        running: Mutex::new(Vec::new()),
        last_save_ms: std::sync::atomic::AtomicI64::new(0),
    };
    if changed {
        save(&inner, &inner.data.lk());
    }
    if INNER.set(inner).is_err() {
        return;
    }
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(5));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            scheduler_tick(&state);
        }
    });
}

/// Fällige Aufträge starten, alte aufräumen.
fn scheduler_tick(state: &Arc<AppState>) {
    let Ok(i) = inner() else { return };
    let now = now_epoch();
    let mut to_start = Vec::new();
    {
        let mut d = i.data.lk();
        let mut running = i.running.lk();
        let mut changed = false;
        let busy_devices: Vec<String> = d
            .jobs
            .iter()
            .filter(|j| j.status == Status::Running)
            .map(|j| j.device_id.clone())
            .collect();
        let mut busy = busy_devices;
        // älteste zuerst
        let mut due: Vec<usize> = d
            .jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| j.status == Status::Scheduled && j.at <= now)
            .map(|(n, _)| n)
            .collect();
        due.sort_by_key(|n| d.jobs[*n].at);
        for n in due {
            let j = &mut d.jobs[n];
            if now - j.at > MISSED_AFTER_SECS {
                j.status = Status::Missed;
                j.finished = Some(now);
                j.error = Some("Zeitpunkt verpasst (App war nicht in Betrieb)".into());
                j.push(
                    "warn",
                    format!(
                        "Geplanter Zeitpunkt um mehr als {} min verpasst – nicht ausgeführt",
                        MISSED_AFTER_SECS / 60
                    ),
                );
                applog(Level::Warn, "firmware.install.missed", &j.title(), None);
                changed = true;
                continue;
            }
            if running.len() >= MAX_PARALLEL || busy.contains(&j.device_id) {
                continue;
            }
            j.status = Status::Running;
            j.started = Some(now);
            busy.push(j.device_id.clone());
            running.push(j.id.clone());
            to_start.push(j.id.clone());
            changed = true;
        }
        // Aufbewahrung: abgeschlossene Aufträge > 365 Tage bzw. über 1000 entfernen
        let before = d.jobs.len();
        d.jobs
            .retain(|j| !(j.status.done() && now - j.created > MAX_AGE_SECS));
        if d.jobs.len() > MAX_JOBS {
            let mut excess = d.jobs.len() - MAX_JOBS;
            d.jobs.retain(|j| {
                if excess > 0 && j.status.done() {
                    excess -= 1;
                    false
                } else {
                    true
                }
            });
        }
        changed |= d.jobs.len() != before;
        if changed {
            save(i, &d);
        }
    }
    for id in to_start {
        let state = state.clone();
        tokio::spawn(async move {
            // In eigener Task ausführen: Bricht der Auftrag mit einem Panic ab, bliebe
            // er sonst bis zum Neustart „läuft“ und belegte einen der Plätze.
            let (st, jid) = (state.clone(), id.clone());
            let run = tokio::spawn(async move { run_job(&st, &jid).await });
            if run.await.is_err() {
                job_update(&id, |j| {
                    if !j.status.done() {
                        j.status = Status::Failed;
                        j.finished = Some(now_epoch());
                        j.error = Some("Interner Fehler".into());
                        j.push("error", "Ergebnis: fehlgeschlagen – interner Fehler");
                    }
                });
                applog(Level::Error, "firmware.install.panic", &id, None);
            }
            if let Ok(i) = inner() {
                i.running.lk().retain(|x| x != &id);
            }
        });
    }
}

/// Demo-Szenarien: Vorlagen und Aufträge (IDs mit Präfix `prefix`) ersetzen.
pub fn demo_replace(prefix: &str, templates: Vec<Template>, jobs: Vec<Job>) -> usize {
    let Ok(i) = inner() else { return 0 };
    let mut d = i.data.lk();
    d.templates.retain(|t| !t.id.starts_with(prefix));
    d.jobs.retain(|j| !j.id.starts_with(prefix));
    let n = jobs.len();
    for t in templates {
        if d.templates.len() < MAX_TEMPLATES {
            d.templates.push(t);
        }
    }
    d.jobs.extend(jobs);
    save(i, &d);
    n
}

/// Abstand, in dem reine Protokollzeilen höchstens auf die Platte gehen.
const LOG_SAVE_EVERY_MS: i64 = 1000;

/// Protokollzeile an einen Auftrag anhängen. Gespeichert wird höchstens einmal
/// pro Sekunde: Ein Befehl mit vielen Ausgabezeilen schrieb sonst je Zeile die
/// ganze Datei samt fsync, während alle anderen Aufträge auf die Sperre warteten.
/// Jeder Statuswechsel (`job_update`) speichert sofort und nimmt die Zeilen mit.
fn job_log(id: &str, lvl: &str, msg: impl Into<String>) {
    let Ok(i) = inner() else { return };
    let mut d = i.data.lk();
    if let Some(j) = d.jobs.iter_mut().find(|j| j.id == id) {
        j.push(lvl, msg);
    }
    let last = i.last_save_ms.load(std::sync::atomic::Ordering::Relaxed);
    if (now_ms() - last).abs() >= LOG_SAVE_EVERY_MS {
        save(i, &d);
    }
}

fn job_update(id: &str, f: impl FnOnce(&mut Job)) -> Option<Job> {
    let i = inner().ok()?;
    let mut d = i.data.lk();
    let j = d.jobs.iter_mut().find(|j| j.id == id)?;
    f(j);
    let out = j.clone();
    save(i, &d);
    Some(out)
}

// ---------------------------------------------------------------------------
// Ausführung
// ---------------------------------------------------------------------------

/// Gewählte Server-Adresse des Controllers für ein Gerät.
#[derive(Debug, Clone)]
struct ServerAddr {
    iface: String,
    kind: String,
    ip: IpAddr,
}

fn kind_label(k: crate::netif::IfKind) -> &'static str {
    match k {
        crate::netif::IfKind::Wired => "LAN",
        crate::netif::IfKind::Wireless => "WLAN",
        crate::netif::IfKind::Loopback => "Loopback",
        _ => "sonstige",
    }
}

/// Lokale Adresse, über die der Controller das Ziel erreicht (Routing-Tabelle,
/// optional über eine feste Schnittstelle).
fn route_source(target: IpAddr, device: Option<&str>) -> Option<IpAddr> {
    let domain = socket2::Domain::for_address(SocketAddr::new(target, 9));
    let sock = socket2::Socket::new(domain, socket2::Type::DGRAM, None).ok()?;
    if let Some(d) = device {
        let _ = crate::netif::bind_socket(&sock, d, target.is_ipv6(), false);
    }
    sock.connect(&SocketAddr::new(target, 9).into()).ok()?;
    sock.local_addr().ok()?.as_socket().map(|a| a.ip())
}

fn resolve_host(host: &str) -> Option<IpAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Some(ip);
    }
    use std::net::ToSocketAddrs;
    (host, 0u16)
        .to_socket_addrs()
        .ok()?
        .find(|a| a.is_ipv4())
        .map(|a| a.ip())
}

fn choose_server(
    host: &str,
    dev_iface: Option<&str>,
    wanted: Option<&str>,
) -> Result<ServerAddr, String> {
    let ifs = crate::fwsvc::interfaces();
    if let Some(w) = wanted {
        let i = ifs
            .iter()
            .find(|i| i.name == w)
            .ok_or_else(|| format!("Schnittstelle {w} nicht gefunden"))?;
        let ip = i
            .ipv4
            .first()
            .ok_or_else(|| format!("Schnittstelle {w} hat keine IPv4-Adresse"))?;
        return Ok(ServerAddr {
            iface: i.name.clone(),
            kind: kind_label(i.kind).into(),
            ip: IpAddr::V4(*ip),
        });
    }
    let target = resolve_host(host).ok_or_else(|| format!("Adresse {host} nicht auflösbar"))?;
    let src = route_source(target, dev_iface)
        .ok_or_else(|| format!("Kein Weg zu {target} (Routing-Tabelle)"))?;
    if let Some(i) = ifs
        .iter()
        .find(|i| i.ipv4.iter().any(|a| IpAddr::V4(*a) == src))
    {
        return Ok(ServerAddr {
            iface: i.name.clone(),
            kind: kind_label(i.kind).into(),
            ip: src,
        });
    }
    // Adresse gehört zu einer ausgeblendeten Schnittstelle (z. B. Docker-Brücke)
    let name = crate::netif::list()
        .into_iter()
        .find(|n| n.addr == src.to_string())
        .map(|n| n.name)
        .unwrap_or_default();
    Err(format!(
        "Das Gerät wird über {src}{} erreicht – keine für Firmware-Dienste nutzbare Schnittstelle. \
         Schnittstelle im Auftrag fest wählen oder PUBLIC_HOSTS/Netzwerkmodus prüfen.",
        if name.is_empty() {
            String::new()
        } else {
            format!(" ({name})")
        }
    ))
}

/// Web-Adresse (Schema + Port) für HTTP-Downloads der Geräte.
fn web_base(ip: IpAddr) -> String {
    let port: u16 = crate::appcfg::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let mode = crate::appcfg::var("TLS_MODE")
        .unwrap_or_else(|_| "https".into())
        .to_ascii_lowercase();
    let scheme = if mode == "off" || mode == "both" {
        "http"
    } else {
        "https"
    };
    let host = match ip {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    format!("{scheme}://{host}:{port}")
}

/// Pfadteile für URLs kodieren (Leerzeichen, Klammern).
fn url_enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Platzhalter einer Vorlage ersetzen.
pub fn substitute(text: &str, vars: &HashMap<&'static str, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if vars.contains_key(&after[..end]) => {
                out.push_str(&vars[&after[..end]]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Bekannte Platzhalter (für Oberfläche und Prüfung).
pub const PLACEHOLDERS: &[&str] = &[
    "url",
    "tftp_url",
    "sftp_url",
    "http_url",
    "server",
    "tftp_port",
    "sftp_port",
    "path",
    "file",
    "version",
    "type",
    "sha256",
    "size",
    "host",
    "device",
    "user",
];

fn build_vars(
    job: &Job,
    fw: &FirmwareFile,
    srv: &ServerAddr,
    user: &str,
) -> HashMap<&'static str, String> {
    let path = format!("{}/{}/{}", fw.device_type, fw.version, fw.filename);
    let srv_host = match srv.ip {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    let tport = Svc::Tftp.port();
    let sport = Svc::Sftp.port();
    let tftp_url = format!("tftp://{srv_host}:{tport}/{}", url_enc(&path));
    let sftp_url = format!("sftp://{srv_host}:{sport}/{}", url_enc(&path));
    let http_url = job
        .dl_token
        .as_ref()
        .map(|t| format!("{}/fwdl/{t}/{}", web_base(srv.ip), url_enc(&fw.filename)))
        .unwrap_or_default();
    let url = match job.template.transfer {
        Transfer::Tftp => tftp_url.clone(),
        Transfer::Sftp => sftp_url.clone(),
        Transfer::Http => http_url.clone(),
    };
    let mut v = HashMap::new();
    v.insert("url", url);
    v.insert("tftp_url", tftp_url);
    v.insert("sftp_url", sftp_url);
    v.insert("http_url", http_url);
    v.insert("server", srv.ip.to_string());
    v.insert("tftp_port", tport.to_string());
    v.insert("sftp_port", sport.to_string());
    v.insert("path", path);
    v.insert("file", fw.filename.clone());
    v.insert("version", fw.version.clone());
    v.insert("type", fw.device_type.clone());
    v.insert("sha256", fw.sha256.clone());
    v.insert("size", fw.size.to_string());
    v.insert("host", job.host.clone());
    v.insert("device", job.device_name.clone());
    v.insert("user", user.to_string());
    v
}

async fn run_job(state: &Arc<AppState>, id: &str) {
    let Some(job) = job_update(id, |j| {
        j.push("info", "Installation gestartet");
    }) else {
        return;
    };
    applog(Level::Info, "firmware.install.start", &job.title(), None);
    let result = execute(state, &job).await;
    let (status, err) = match result {
        Ok(()) => (Status::Ok, None),
        Err(e) => (Status::Failed, Some(e)),
    };
    let fin = job_update(id, |j| {
        j.status = status;
        j.finished = Some(now_epoch());
        let dur = j.finished.unwrap_or(0) - j.started.unwrap_or(0);
        match &err {
            None => j.push("info", format!("Ergebnis: erfolgreich (Dauer {dur} s)")),
            Some(e) => {
                j.error = Some(e.clone());
                j.push(
                    "error",
                    format!("Ergebnis: fehlgeschlagen – {e} (Dauer {dur} s)"),
                );
            }
        }
    });
    if let Some(j) = fin {
        match &err {
            None => applog(Level::Info, "firmware.install.ok", &j.title(), None),
            Some(e) => applog(
                Level::Error,
                "firmware.install.fail",
                &format!("{}: {e}", j.title()),
                None,
            ),
        }
    }
}

async fn execute(state: &Arc<AppState>, job: &Job) -> Result<(), String> {
    let id = job.id.clone();
    let dev = state
        .devices
        .device(&job.device_id)
        .ok_or("Gerät nicht mehr im Inventar")?;
    let fw = state
        .store
        .rd()
        .firmware
        .iter()
        .find(|f| f.id == job.firmware_id)
        .cloned()
        .ok_or("Firmware nicht mehr in der Ablage")?;
    // Demo-Geräte (demo.rs) werden nie angesprochen: Ablauf simulieren
    if crate::demo::is_demo(&dev.id) {
        let (lines, result) = crate::demo::install_steps(job, &dev, &fw, true);
        for (lvl, msg) in lines {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            job_log(&id, lvl, msg);
        }
        let sim = crate::demo::install_fields(job, &dev, &fw, true);
        job_update(&id, |j| {
            j.server_iface = sim.server_iface;
            j.server_kind = sim.server_kind;
            j.server_addr = sim.server_addr;
            j.url = sim.url;
            j.exit_code = sim.exit_code;
            j.http_status = sim.http_status;
            j.downloads = sim.downloads;
        });
        return result;
    }
    if fw.sha256 != job.fw_sha256 {
        job_log(
            &id,
            "warn",
            "Firmware-Datei wurde seit der Planung ersetzt (andere Prüfsumme) – neue Datei wird verteilt",
        );
    }
    job_log(
        &id,
        "info",
        format!(
            "Gerät {} ({}), Firmware {}/{} – {} ({} Byte, sha256 {})",
            dev.name, dev.host, fw.device_type, fw.version, fw.filename, fw.size, fw.sha256
        ),
    );
    // Server-Adresse wählen (LAN/WLAN)
    let host = dev.host.clone();
    let dev_if = dev.interface.clone();
    let wanted = job.iface.clone();
    let srv = tokio::task::spawn_blocking(move || {
        choose_server(&host, dev_if.as_deref(), wanted.as_deref())
    })
    .await
    .map_err(|e| e.to_string())??;
    job_log(
        &id,
        "info",
        format!(
            "Server-Adresse {} auf {} ({}){}",
            srv.ip,
            srv.iface,
            srv.kind,
            if job.iface.is_some() {
                " – fest gewählt"
            } else {
                " – automatisch (Weg zum Gerät)"
            }
        ),
    );
    job_update(&id, |j| {
        j.server_iface = Some(srv.iface.clone());
        j.server_kind = Some(srv.kind.clone());
        j.server_addr = Some(srv.ip.to_string());
    });
    // Download-Dienst sicherstellen
    let transfer = job.template.transfer;
    let mut job = job.clone();
    if let Some(svc) = transfer.svc() {
        if crate::fwsvc::serves_addr(svc, &srv.iface, &srv.ip.to_string()) {
            job_log(
                &id,
                "info",
                format!(
                    "{} läuft auf {} (Port {})",
                    svc.name(),
                    srv.iface,
                    svc.port()
                ),
            );
        } else if svc.forced() {
            return Err(format!(
                "{} ist per Umgebungsvariable fest eingestellt, erreicht {} aber nicht",
                svc.name(),
                srv.ip
            ));
        } else {
            crate::fwsvc::set_iface(state, svc, &srv.iface, true)
                .await
                .map_err(|e| format!("{} auf {} nicht startbar: {e}", svc.name(), srv.iface))?;
            // kurz warten, bis die Instanz gebunden ist
            for _ in 0..20 {
                if crate::fwsvc::serves_addr(svc, &srv.iface, &srv.ip.to_string()) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            }
            if !crate::fwsvc::serves_addr(svc, &srv.iface, &srv.ip.to_string()) {
                return Err(format!(
                    "{} auf {} gestartet, aber noch nicht bereit (Adresse/Port prüfen)",
                    svc.name(),
                    srv.iface
                ));
            }
            job_log(
                &id,
                "info",
                format!(
                    "{} auf {} ({}) für diese Installation gestartet (Port {})",
                    svc.name(),
                    srv.iface,
                    srv.kind,
                    svc.port()
                ),
            );
            crate::audit::log(
                &state.data_dir,
                "fwjobs",
                "firmware.service.start",
                &format!("{}@{}", svc.name(), srv.iface),
                None,
            );
        }
    } else {
        let token = uuid::Uuid::new_v4().simple().to_string();
        job_update(&id, |j| j.dl_token = Some(token.clone()));
        job.dl_token = Some(token);
        job_log(
            &id,
            "info",
            "HTTP-Einmal-Link für dieses Gerät erzeugt (gültig bis 2 h nach Auftragsende)",
        );
    }
    let secrets_pw = crate::devices::login_password(&state.data_dir, &dev.id);
    let user = dev.access.username.clone();
    let vars = build_vars(&job, &fw, &srv, &user);
    let url = vars["url"].clone();
    job_update(&id, |j| j.url = Some(url.clone()));
    job_log(
        &id,
        "info",
        format!("Download-Adresse ({}): {url}", transfer.label()),
    );
    let t = job.template.clone();
    let timeout = t.timeout_s.clamp(10, 3600);
    let output = match t.method {
        Method::Ssh => {
            if user.is_empty() {
                return Err("Kein Benutzername im Gerätezugang (Gerät → Zugang)".into());
            }
            let Some(pw) = secrets_pw else {
                return Err(
                    "Kein Login-Passwort im Gerätezugang hinterlegt (Gerät → Zugang)".into(),
                );
            };
            let cmd = substitute(&t.command, &vars);
            let port = dev.access.port.unwrap_or(22);
            job_log(
                &id,
                "info",
                format!(
                    "SSH {user}@{}:{port}{} – Zeitlimit {timeout} s",
                    dev.host,
                    dev.interface
                        .as_deref()
                        .map(|i| format!(" über {i}"))
                        .unwrap_or_default()
                ),
            );
            for line in cmd.lines().filter(|l| !l.trim().is_empty()) {
                job_log(&id, "info", format!("$ {line}"));
            }
            let conn: crate::models::Connection = serde_json::from_value(json!({
                "id": format!("fwjob-{id}"),
                "name": dev.name,
                "host": dev.host,
                "port": port,
                "username": user,
                "auth_method": "password",
                "password": pw,
                "bind_device": dev.interface,
            }))
            .map_err(|e| format!("interner Fehler: {e}"))?;
            let data_dir = state.data_dir.clone();
            let jid = id.clone();
            let (out, code) = tokio::task::spawn_blocking(move || {
                ssh_exec(&conn, &data_dir, &cmd, timeout, &jid)
            })
            .await
            .map_err(|e| e.to_string())??;
            job_update(&id, |j| j.exit_code = Some(code));
            job_log(&id, "info", format!("Exit-Code {code}"));
            if code != 0 {
                return Err(format!("Befehl endete mit Exit-Code {code}"));
            }
            out
        }
        Method::Http => {
            let url_t = substitute(&t.http_url, &vars);
            let body = substitute(&t.http_body, &vars);
            let method = if t.http_method.is_empty() {
                "POST".to_string()
            } else {
                t.http_method.to_ascii_uppercase()
            };
            job_log(
                &id,
                "info",
                format!("HTTP {method} {url_t} – Zeitlimit {timeout} s"),
            );
            if !body.is_empty() {
                job_log(&id, "info", format!("Inhalt: {body}"));
            }
            let b = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(timeout as u64))
                .danger_accept_invalid_certs(t.insecure_tls);
            #[cfg(target_os = "linux")]
            let b = match dev.interface.as_deref() {
                Some(i) => b.interface(i),
                None => b,
            };
            let client = b.build().map_err(|e| e.to_string())?;
            let m = reqwest::Method::from_bytes(method.as_bytes())
                .map_err(|_| format!("Ungültige HTTP-Methode {method}"))?;
            let mut req = client.request(m, &url_t);
            if !body.is_empty() {
                let ct = if t.http_content_type.is_empty() {
                    "application/json"
                } else {
                    t.http_content_type.as_str()
                };
                req = req.header(header::CONTENT_TYPE, ct).body(body);
            }
            if t.http_auth {
                let pw = secrets_pw.unwrap_or_default();
                if user.is_empty() {
                    return Err("Basic-Auth gewählt, aber kein Benutzername im Gerätezugang".into());
                }
                req = req.basic_auth(user.clone(), Some(pw));
            }
            let resp = req.send().await.map_err(|e| format!("HTTP-Fehler: {e}"))?;
            let code = resp.status();
            job_update(&id, |j| j.http_status = Some(code.as_u16()));
            let text = read_text_limited(resp, MAX_OUTPUT_BYTES).await;
            for l in text.lines().take(200) {
                job_log(&id, "out", l.to_string());
            }
            job_log(&id, "info", format!("HTTP-Status {code}"));
            if !code.is_success() {
                return Err(format!("HTTP-Status {code}"));
            }
            text
        }
    };
    if !t.fail_text.is_empty() && output.contains(&t.fail_text) {
        return Err(format!("Ausgabe enthält Fehlertext „{}“", t.fail_text));
    }
    if !t.ok_text.is_empty() && !output.contains(&t.ok_text) {
        return Err(format!(
            "Ausgabe enthält nicht den Erfolgstext „{}“",
            t.ok_text
        ));
    }
    Ok(())
}

/// Antwort eines Geräts lesen, höchstens `max` Bytes (der Rest wird nicht geladen).
pub(crate) async fn read_text_limited(mut resp: reqwest::Response, max: usize) -> String {
    let mut buf: Vec<u8> = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        let room = max.saturating_sub(buf.len());
        buf.extend_from_slice(&chunk[..chunk.len().min(room)]);
        if buf.len() >= max {
            break;
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// SSH-Befehl ausführen, Ausgabe zeilenweise ins Protokoll (stdout + stderr).
fn ssh_exec(
    conn: &crate::models::Connection,
    data_dir: &std::path::Path,
    cmd: &str,
    timeout_s: u32,
    job_id: &str,
) -> Result<(String, i32), String> {
    let sess = crate::ssh_client::open_session(conn, data_dir).map_err(|e| format!("{e:#}"))?;
    job_log(job_id, "info", "SSH-Anmeldung erfolgreich");
    sess.set_timeout(timeout_s.saturating_mul(1000));
    let mut ch = sess
        .channel_session()
        .map_err(|e| format!("SSH-Kanal: {e}"))?;
    // stderr in denselben Strom mischen: Getrennt gelesen blieb ein Befehl hängen,
    // sobald er mehr auf stderr schrieb, als das SSH-Fenster fasst, und die
    // Fehlerzeilen erschienen erst nach dem Ende statt an ihrer Stelle.
    ch.handle_extended_data(ssh2::ExtendedData::Merge)
        .map_err(|e| format!("SSH-Kanal: {e}"))?;
    ch.exec(cmd).map_err(|e| format!("SSH-Befehl: {e}"))?;
    let mut all = String::new();
    let mut pending = String::new();
    let mut buf = [0u8; 4096];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_s as u64);
    loop {
        if std::time::Instant::now() > deadline {
            let _ = ch.close();
            return Err(format!("Zeitlimit von {timeout_s} s überschritten"));
        }
        let n = match ch.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
                return Err(format!("Zeitlimit von {timeout_s} s überschritten"));
            }
            Err(e) => return Err(format!("SSH-Lesefehler: {e}")),
        };
        if n == 0 {
            break;
        }
        let s = String::from_utf8_lossy(&buf[..n]);
        if all.len() < MAX_OUTPUT_BYTES {
            all.push_str(&s);
        }
        pending.push_str(&s);
        while let Some(p) = pending.find('\n') {
            let line: String = pending[..p].trim_end_matches('\r').to_string();
            job_log(job_id, "out", line);
            pending.drain(..=p);
        }
    }
    if !pending.trim().is_empty() {
        job_log(job_id, "out", pending.trim_end().to_string());
    }
    let _ = ch.wait_close();
    let code = ch.exit_status().unwrap_or(-1);
    let _ = sess.disconnect(None, "", None);
    Ok((all, code))
}

/// Download einer Firmware durch ein Gerät (TFTP/SFTP) einem laufenden Auftrag
/// zuordnen (gleiche Geräteadresse + Firmware) und protokollieren.
pub fn note_download(peer: IpAddr, fw: &FirmwareFile, via: &str, what: &str) {
    let Ok(i) = inner() else { return };
    let now = now_epoch();
    // laufend oder kürzlich beendet (Geräte laden oft erst nach dem Befehl);
    // abgebrochene/verpasste Aufträge haben nie begonnen
    let candidate = |j: &Job| {
        let active = j.status == Status::Running
            || (matches!(j.status, Status::Ok | Status::Failed)
                && j.finished.is_some_and(|f| now - f < TOKEN_GRACE_SECS));
        active && j.fw_type == fw.device_type && j.fw_file == fw.filename
    };
    // Namensauflösung ohne die Sperre: Ein langsamer DNS-Server hielt sonst alle
    // Aufträge und die Firmware-Ansicht an.
    let hosts: Vec<(String, String)> = i
        .data
        .lk()
        .jobs
        .iter()
        .filter(|j| candidate(j))
        .map(|j| (j.id.clone(), j.host.clone()))
        .collect();
    let ids: Vec<String> = hosts
        .into_iter()
        .filter(|(_, host)| resolve_host(host).is_some_and(|ip| ip == peer))
        .map(|(id, _)| id)
        .collect();
    if ids.is_empty() {
        return;
    }
    let mut d = i.data.lk();
    let mut hit = false;
    for j in d.jobs.iter_mut().filter(|j| ids.contains(&j.id)) {
        if !candidate(j) {
            continue;
        }
        if what == "start" {
            j.downloads += 1;
        }
        j.push(
            "info",
            match what {
                "start" => format!("Gerät {peer} lädt {} per {via}", fw.filename),
                "done" => format!("{via}-Download an {peer} abgeschlossen"),
                other => format!("{via}-Download an {peer}: {other}"),
            },
        );
        hit = true;
    }
    if hit {
        save(i, &d);
    }
}

// ---------------------------------------------------------------------------
// Schnittstellen für api.rs (Ablage)
// ---------------------------------------------------------------------------

/// Darf die Firmware gelöscht werden? (nicht, solange Aufträge sie verwenden)
pub fn firmware_in_use(id: &str) -> usize {
    let Ok(i) = inner() else { return 0 };
    i.data
        .lk()
        .jobs
        .iter()
        .filter(|j| j.firmware_id == id && !j.status.done())
        .count()
}

// ---------------------------------------------------------------------------
// HTTP-API (nur Admins)
// ---------------------------------------------------------------------------

/// GET /api/firmware/install – Vorlagen, Aufträge (ohne Protokollzeilen), Hinweise.
pub async fn api_overview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let d = i.data.lk();
    let mut jobs: Vec<serde_json::Value> = d.jobs.iter().rev().map(|j| j.summary()).collect();
    jobs.truncate(MAX_JOBS);
    Ok(Json(json!({
        "templates": d.templates,
        "jobs": jobs,
        "placeholders": PLACEHOLDERS,
        "max_versions": MAX_VERSIONS_PER_TYPE,
        "max_parallel": MAX_PARALLEL,
        "web_base_example": web_base("192.0.2.1".parse().unwrap()),
        "now": now_epoch(),
    })))
}

/// Aufträge für das Widget der Statusanzeige: laufende, in `ahead` Sekunden geplante und
/// in den letzten 24 h fehlgeschlagene/verpasste (ohne Protokoll und Download-Link).
pub fn board_jobs(now: i64, ahead: i64) -> Vec<serde_json::Value> {
    let Some(i) = INNER.get() else {
        return Vec::new();
    };
    let d = i.data.lk();
    let mut out: Vec<&Job> = d
        .jobs
        .iter()
        .filter(|j| match j.status {
            Status::Running => true,
            Status::Scheduled => j.at <= now + ahead,
            Status::Failed | Status::Missed => j.finished.unwrap_or(j.at) >= now - 86_400,
            _ => false,
        })
        .collect();
    out.sort_by_key(|j| (j.status != Status::Running, j.at));
    out.iter()
        .take(50)
        .map(|j| {
            json!({
                "id": j.id, "device_id": j.device_id, "device_name": j.device_name,
                "fw_type": j.fw_type, "fw_version": j.fw_version, "at": j.at,
                "status": j.status.as_str(), "started": j.started, "finished": j.finished,
                "downloads": j.downloads,
            })
        })
        .collect()
}

#[derive(Deserialize)]
pub struct TemplateBody {
    #[serde(flatten)]
    pub t: Template,
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// POST /api/firmware/templates – Vorlage anlegen oder ändern (id gesetzt).
pub async fn api_save_template(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<TemplateBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let mut t = body.t;
    t.name = clip(t.name.trim(), 80);
    if t.name.is_empty() {
        return Err(ApiError::bad_request("Name der Vorlage fehlt"));
    }
    t.command = clip(&t.command, 4000);
    t.http_url = clip(t.http_url.trim(), 1000);
    t.http_body = clip(&t.http_body, 4000);
    t.http_content_type = clip(t.http_content_type.trim(), 100);
    t.http_method = clip(t.http_method.trim(), 10).to_ascii_uppercase();
    t.ok_text = clip(&t.ok_text, 200);
    t.fail_text = clip(&t.fail_text, 200);
    t.notes = clip(&t.notes, 500);
    t.timeout_s = if t.timeout_s == 0 {
        600
    } else {
        t.timeout_s.clamp(10, 3600)
    };
    match t.method {
        Method::Ssh if t.command.trim().is_empty() => {
            return Err(ApiError::bad_request("SSH-Vorlage ohne Befehl"))
        }
        Method::Http => {
            if !(t.http_url.starts_with("http://") || t.http_url.starts_with("https://")) {
                return Err(ApiError::bad_request(
                    "HTTP-Adresse muss mit http:// oder https:// beginnen",
                ));
            }
            if !["GET", "POST", "PUT", "PATCH", ""].contains(&t.http_method.as_str()) {
                return Err(ApiError::bad_request(
                    "HTTP-Methode: GET, POST, PUT oder PATCH",
                ));
            }
        }
        _ => {}
    }
    t.updated = now_epoch();
    t.updated_by = user.clone();
    let mut d = i.data.lk();
    let created = if let Some(pos) = d
        .templates
        .iter()
        .position(|x| !t.id.is_empty() && x.id == t.id)
    {
        d.templates[pos] = t.clone();
        false
    } else {
        if d.templates.len() >= MAX_TEMPLATES {
            return Err(ApiError::bad_request(format!(
                "Höchstens {MAX_TEMPLATES} Vorlagen"
            )));
        }
        t.id = new_id();
        d.templates.push(t.clone());
        true
    };
    save(i, &d);
    drop(d);
    crate::api::audit_pub(
        &state,
        &headers,
        if created {
            "firmware.template.create"
        } else {
            "firmware.template.update"
        },
        &t.name,
    );
    Ok(Json(json!(t)))
}

/// DELETE /api/firmware/templates/{id}
pub async fn api_delete_template(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let mut d = i.data.lk();
    let Some(pos) = d.templates.iter().position(|t| t.id == id) else {
        return Err(ApiError::not_found("Vorlage nicht gefunden"));
    };
    let t = d.templates.remove(pos);
    save(i, &d);
    drop(d);
    crate::api::audit_pub(&state, &headers, "firmware.template.delete", &t.name);
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct PlanBody {
    pub firmware_id: String,
    pub device_ids: Vec<String>,
    pub template_id: String,
    /// Server-Schnittstelle (leer = automatisch)
    #[serde(default)]
    pub iface: Option<String>,
    /// Startzeit (Unix-Zeit); leer/vergangen = sofort
    #[serde(default)]
    pub at: Option<i64>,
}

/// POST /api/firmware/install – Installation planen (je Gerät ein Auftrag).
pub async fn api_plan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<PlanBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let user = if user.is_empty() {
        "admin".to_string()
    } else {
        user
    };
    let i = inner()?;
    if b.device_ids.is_empty() || b.device_ids.len() > 50 {
        return Err(ApiError::bad_request("1–50 Geräte auswählen"));
    }
    let fw = state
        .store
        .rd()
        .firmware
        .iter()
        .find(|f| f.id == b.firmware_id)
        .cloned()
        .ok_or_else(|| ApiError::not_found("Firmware nicht gefunden"))?;
    let iface = b
        .iface
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(n) = &iface {
        if !crate::fwsvc::valid_iface_name(n) {
            return Err(ApiError::bad_request("Ungültiger Schnittstellenname"));
        }
    }
    let now = now_epoch();
    let at = b.at.filter(|t| *t > now).unwrap_or(now);
    if at > now + 366 * 86400 {
        return Err(ApiError::bad_request(
            "Zeitpunkt höchstens ein Jahr im Voraus",
        ));
    }
    let template = {
        let d = i.data.lk();
        d.templates
            .iter()
            .find(|t| t.id == b.template_id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("Vorlage nicht gefunden"))?
    };
    let mut devs = Vec::new();
    for id in &b.device_ids {
        let d = state
            .devices
            .device(id)
            .ok_or_else(|| ApiError::not_found(format!("Gerät {id} nicht gefunden")))?;
        devs.push(d);
    }
    let mut created = Vec::new();
    {
        let mut d = i.data.lk();
        for dev in devs {
            let mut j = Job {
                id: new_id(),
                created: now,
                created_by: user.clone(),
                device_id: dev.id.clone(),
                device_name: dev.name.clone(),
                host: dev.host.clone(),
                firmware_id: fw.id.clone(),
                fw_type: fw.device_type.clone(),
                fw_version: fw.version.clone(),
                fw_file: fw.filename.clone(),
                fw_sha256: fw.sha256.clone(),
                template: template.clone(),
                iface: iface.clone(),
                at,
                ..Default::default()
            };
            let when = if at > now {
                format!("geplant für {}", fmt_time(at))
            } else {
                "sofort".to_string()
            };
            j.push(
                "info",
                format!(
                    "Auftrag angelegt von {user}: {} {} → {} ({}), Vorlage „{}“ ({} / {}), Server-Schnittstelle {}, {when}",
                    fw.device_type,
                    fw.version,
                    dev.name,
                    dev.host,
                    template.name,
                    match template.method {
                        Method::Ssh => "SSH",
                        Method::Http => "HTTP-API",
                    },
                    template.transfer.label(),
                    iface.as_deref().unwrap_or("automatisch"),
                ),
            );
            applog(
                Level::Info,
                "firmware.install.plan",
                &format!("{} – {when}", j.title()),
                Some(&user),
            );
            created.push(j.summary());
            d.jobs.push(j);
        }
        save(i, &d);
    }
    crate::api::audit_pub(
        &state,
        &headers,
        "firmware.install.plan",
        &format!(
            "{}/{} auf {} Gerät(en), {}",
            fw.device_type,
            fw.version,
            created.len(),
            fmt_time(at)
        ),
    );
    // sofort fällige gleich anstoßen
    scheduler_tick(&state);
    Ok(Json(json!({"jobs": created})))
}

pub(crate) fn fmt_time(t: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(t)
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| t.to_string())
}

fn fmt_ms(ms: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp_nanos(ms as i128 * 1_000_000)
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_default()
}

/// GET /api/firmware/install/{id} – Auftrag mit Protokoll.
pub async fn api_job(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let d = i.data.lk();
    let j = d
        .jobs
        .iter()
        .find(|j| j.id == id)
        .ok_or_else(|| ApiError::not_found("Auftrag nicht gefunden"))?;
    Ok(Json(j.public()))
}

/// POST /api/firmware/install/{id}/cancel – geplanten Auftrag abbrechen.
pub async fn api_cancel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let title = {
        let mut d = i.data.lk();
        let j = d
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .ok_or_else(|| ApiError::not_found("Auftrag nicht gefunden"))?;
        if j.status != Status::Scheduled {
            return Err(ApiError::bad_request(
                "Nur geplante Aufträge können abgebrochen werden (laufende Installationen nicht)",
            ));
        }
        j.status = Status::Cancelled;
        j.finished = Some(now_epoch());
        j.cancelled_by = Some(user.clone());
        j.push("warn", format!("Abgebrochen von {user}"));
        let t = j.title();
        save(i, &d);
        t
    };
    applog(Level::Info, "firmware.install.cancel", &title, Some(&user));
    crate::api::audit_pub(&state, &headers, "firmware.install.cancel", &title);
    Ok(Json(json!({"ok": true})))
}

/// POST /api/firmware/install/{id}/retry – Auftrag mit gleicher Vorlage sofort neu anlegen.
pub async fn api_retry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let user = if user.is_empty() {
        "admin".to_string()
    } else {
        user
    };
    let i = inner()?;
    let new = {
        let mut d = i.data.lk();
        let old = d
            .jobs
            .iter()
            .find(|j| j.id == id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("Auftrag nicht gefunden"))?;
        if !old.status.done() {
            return Err(ApiError::bad_request(
                "Auftrag ist noch nicht abgeschlossen",
            ));
        }
        let now = now_epoch();
        let mut j = Job {
            id: new_id(),
            created: now,
            created_by: user.clone(),
            device_id: old.device_id,
            device_name: old.device_name,
            host: old.host,
            firmware_id: old.firmware_id,
            fw_type: old.fw_type,
            fw_version: old.fw_version,
            fw_file: old.fw_file,
            fw_sha256: old.fw_sha256,
            template: old.template,
            iface: old.iface,
            at: now,
            ..Default::default()
        };
        j.push(
            "info",
            format!(
                "Erneuter Versuch von {user} (aus Auftrag {}), sofort",
                old.id
            ),
        );
        let s = j.summary();
        applog(
            Level::Info,
            "firmware.install.plan",
            &format!("{} – erneut", j.title()),
            Some(&user),
        );
        d.jobs.push(j);
        save(i, &d);
        s
    };
    crate::api::audit_pub(&state, &headers, "firmware.install.retry", &id);
    scheduler_tick(&state);
    Ok(Json(new))
}

/// Protokoll eines Auftrags als Textdatei.
fn job_text(j: &Job) -> String {
    let mut s = String::new();
    s.push_str(&format!("AV Pilot – Firmware-Installation {}\n", j.id));
    s.push_str(&format!("Gerät:      {} ({})\n", j.device_name, j.host));
    s.push_str(&format!(
        "Firmware:   {} {} – {} (sha256 {})\n",
        j.fw_type, j.fw_version, j.fw_file, j.fw_sha256
    ));
    s.push_str(&format!(
        "Vorlage:    {} ({:?}, {})\n",
        j.template.name,
        j.template.method,
        j.template.transfer.label()
    ));
    s.push_str(&format!(
        "Geplant:    {} von {}\n",
        fmt_time(j.at),
        j.created_by
    ));
    if let Some(t) = j.started {
        s.push_str(&format!("Gestartet:  {}\n", fmt_time(t)));
    }
    if let Some(t) = j.finished {
        s.push_str(&format!("Beendet:    {}\n", fmt_time(t)));
    }
    if let (Some(a), Some(i)) = (&j.server_addr, &j.server_iface) {
        s.push_str(&format!(
            "Server:     {a} auf {i} ({})\n",
            j.server_kind.as_deref().unwrap_or("-")
        ));
    }
    s.push_str(&format!("Status:     {}\n", j.status.as_str()));
    if let Some(e) = &j.error {
        s.push_str(&format!("Fehler:     {e}\n"));
    }
    s.push('\n');
    for l in &j.log {
        s.push_str(&format!(
            "{} {:<5} {}\n",
            fmt_ms(l.ts),
            l.lvl.to_uppercase(),
            l.msg
        ));
    }
    s
}

/// GET /api/firmware/install/{id}/log – Protokoll als .log-Datei.
pub async fn api_job_log(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let j = i
        .data
        .lk()
        .jobs
        .iter()
        .find(|j| j.id == id)
        .cloned()
        .ok_or_else(|| ApiError::not_found("Auftrag nicht gefunden"))?;
    let name = format!(
        "firmware-install-{}-{}.log",
        safe_name(&j.device_name),
        fmt_time(j.created).replace(':', "-")
    );
    crate::api::audit_pub(&state, &headers, "firmware.install.export", &j.title());
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/plain; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        job_text(&j),
    )
        .into_response())
}

fn safe_name(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    if s.is_empty() {
        "geraet".into()
    } else {
        s
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ExportQuery {
    /// csv | jsonl | log
    pub format: Option<String>,
    pub status: Option<String>,
    pub q: Option<String>,
    /// Unix-Zeit (Planung) von/bis
    pub from: Option<i64>,
    pub to: Option<i64>,
}

fn csv_field(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Filter wie in der Oberfläche (Status, Suchtext, Zeitraum).
fn matches(j: &Job, q: &ExportQuery) -> bool {
    if let Some(s) = q.status.as_deref().filter(|s| !s.is_empty()) {
        if j.status.as_str() != s {
            return false;
        }
    }
    if let Some(f) = q.from {
        if j.created < f {
            return false;
        }
    }
    if let Some(t) = q.to {
        if j.created > t {
            return false;
        }
    }
    if let Some(text) =
        q.q.as_deref()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
    {
        let hay = format!(
            "{} {} {} {} {} {} {}",
            j.device_name,
            j.host,
            j.fw_type,
            j.fw_version,
            j.fw_file,
            j.template.name,
            j.server_iface.as_deref().unwrap_or("")
        )
        .to_lowercase();
        if !hay.contains(&text) {
            return false;
        }
    }
    true
}

/// GET /api/firmware/install/export?format=csv|jsonl|log&status=&q=&from=&to=
/// – alle Protokollzeilen der gefilterten Aufträge (wie Menü Log).
pub async fn api_export(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let jobs: Vec<Job> = i
        .data
        .lk()
        .jobs
        .iter()
        .filter(|j| matches(j, &q))
        .cloned()
        .collect();
    let fmt = q.format.clone().unwrap_or_else(|| "csv".into());
    let mut out = String::new();
    let (ctype, ext) = match fmt.as_str() {
        "jsonl" => {
            for j in &jobs {
                for l in &j.log {
                    out.push_str(
                        &json!({
                            "ts": l.ts, "time_utc": fmt_ms(l.ts), "level": l.lvl, "msg": l.msg,
                            "job": j.id, "device": j.device_name, "host": j.host,
                            "fw_type": j.fw_type, "fw_version": j.fw_version, "file": j.fw_file,
                            "template": j.template.name, "status": j.status.as_str(),
                            "server_iface": j.server_iface, "server_kind": j.server_kind,
                        })
                        .to_string(),
                    );
                    out.push('\n');
                }
            }
            ("application/x-ndjson", "jsonl")
        }
        "log" => {
            for j in &jobs {
                out.push_str(&job_text(j));
                out.push_str(
                    "\n----------------------------------------------------------------\n\n",
                );
            }
            ("text/plain; charset=utf-8", "log")
        }
        _ => {
            out.push_str("time_utc;level;job;device;host;fw_type;fw_version;file;template;server_iface;server_kind;status;message\n");
            for j in &jobs {
                for l in &j.log {
                    out.push_str(
                        &[
                            csv_field(&fmt_ms(l.ts)),
                            csv_field(&l.lvl),
                            csv_field(&j.id),
                            csv_field(&j.device_name),
                            csv_field(&j.host),
                            csv_field(&j.fw_type),
                            csv_field(&j.fw_version),
                            csv_field(&j.fw_file),
                            csv_field(&j.template.name),
                            csv_field(j.server_iface.as_deref().unwrap_or("")),
                            csv_field(j.server_kind.as_deref().unwrap_or("")),
                            csv_field(j.status.as_str()),
                            csv_field(&l.msg),
                        ]
                        .join(";"),
                    );
                    out.push('\n');
                }
            }
            ("text/csv; charset=utf-8", "csv")
        }
    };
    crate::api::audit_pub(
        &state,
        &headers,
        "firmware.install.export",
        &format!("{} Aufträge ({ext})", jobs.len()),
    );
    let name = format!(
        "firmware-install-{}.{ext}",
        fmt_time(now_epoch()).replace(':', "-")
    );
    Ok((
        [
            (header::CONTENT_TYPE, ctype.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        out,
    )
        .into_response())
}

/// GET /fwdl/{token}/{file} – HTTP-Download für Geräte (Einmal-Link eines Auftrags,
/// ohne Anmeldung; gültig solange der Auftrag läuft und 2 h danach).
pub async fn public_download(
    State(state): State<Arc<AppState>>,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<SocketAddr>,
    AxPath((token, _file)): AxPath<(String, String)>,
) -> Response {
    let not_found = || (StatusCode::NOT_FOUND, "not found").into_response();
    if token.len() != 32 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return not_found();
    }
    let Ok(i) = inner() else { return not_found() };
    let now = now_epoch();
    let (job_id, fw_id) = {
        let d = i.data.lk();
        let Some(j) = d.jobs.iter().find(|j| {
            j.dl_token.as_deref() == Some(token.as_str())
                && (j.status == Status::Running
                    || j.finished.is_some_and(|f| now - f < TOKEN_GRACE_SECS))
        }) else {
            return not_found();
        };
        (j.id.clone(), j.firmware_id.clone())
    };
    let Some(fw) = state
        .store
        .rd()
        .firmware
        .iter()
        .find(|f| f.id == fw_id)
        .cloned()
    else {
        return not_found();
    };
    let path = state
        .data_dir
        .join("firmware")
        .join(&fw.device_type)
        .join(&fw.version)
        .join(&fw.filename);
    let file = match tokio::fs::File::open(&path).await {
        Ok(f) => f,
        Err(_) => return not_found(),
    };
    job_update(&job_id, |j| {
        j.downloads += 1;
        j.push(
            "info",
            format!("Gerät {} lädt {} per HTTP", peer.ip(), fw.filename),
        );
    });
    crate::audit::log(
        &state.data_dir,
        "http",
        "firmware.download",
        &format!("{}/{}: {}", fw.device_type, fw.version, fw.filename),
        Some(&peer.ip().to_string()),
    );
    let stream = tokio_util_stream(file);
    (
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_LENGTH, fw.size.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", fw.filename),
            ),
        ],
        axum::body::Body::from_stream(stream),
    )
        .into_response()
}

/// Datei blockweise als Stream (ohne zusätzliche Abhängigkeit).
fn tokio_util_stream(
    file: tokio::fs::File,
) -> impl futures_util::Stream<Item = Result<Vec<u8>, std::io::Error>> {
    futures_util::stream::unfold(file, |mut f| async move {
        use tokio::io::AsyncReadExt;
        let mut buf = vec![0u8; 64 * 1024];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(buf), f))
            }
            Err(e) => Some((Err(e), f)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_substituted() {
        let mut v = HashMap::new();
        v.insert("url", "tftp://10.0.0.1:69/a/1.0/f.bin".to_string());
        v.insert("file", "f.bin".to_string());
        let s = substitute("fetch {url} -o /tmp/{file} {unknown} {", &v);
        assert_eq!(
            s,
            "fetch tftp://10.0.0.1:69/a/1.0/f.bin -o /tmp/f.bin {unknown} {"
        );
    }

    #[test]
    fn url_encoding() {
        assert_eq!(
            url_enc("dec x/1.0 (b)/f.bin"),
            "dec%20x/1.0%20%28b%29/f.bin"
        );
    }

    #[test]
    fn job_log_is_capped() {
        let mut j = Job::default();
        for n in 0..(MAX_LOG_LINES + 50) {
            j.push("out", format!("line {n}"));
        }
        assert_eq!(j.log.len(), MAX_LOG_LINES + 1);
        j.push("error", "Ergebnis");
        assert_eq!(j.log.last().unwrap().msg, "Ergebnis");
    }

    #[test]
    fn route_source_loopback() {
        let ip = route_source("127.0.0.1".parse().unwrap(), None).unwrap();
        assert!(ip.is_loopback());
    }

    #[test]
    fn summary_hides_token_and_log() {
        let j = Job {
            dl_token: Some("abc".into()),
            log: vec![LogLine::default()],
            ..Default::default()
        };
        let s = j.summary();
        assert!(s.get("dl_token").is_none() && s.get("log").is_none());
        assert!(j.public().get("dl_token").is_none());
    }
}
