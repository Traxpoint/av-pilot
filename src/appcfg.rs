//! App-Einstellungen (Admin-Menü „Einstellungen“, seit v1.59).
//!
//! Alle Parameter, die bisher nur als Umgebungsvariable gesetzt werden konnten, lassen
//! sich hier von Admins in der Oberfläche setzen. Gespeichert wird in
//! `DATA_DIR/app-settings.json` (0600). Vorrang: **Admin-Menü > Umgebungsvariable >
//! Standardwert** – auf dem NETGEAR Align Controller sind Umgebungsvariablen nur mühsam
//! änderbar, deshalb ist das Admin-Menü der Hauptweg. Notbremse: `SETTINGS_OVERRIDE=off`
//! lässt die gespeicherten Werte unbeachtet (nur Umgebung + Standard).
//!
//! Alle Module lesen Parameter über [`var`] statt `std::env::var`. Die Werte werden beim
//! Start einmal geladen und gelten bis zum nächsten Start (Änderungen = Neustart, den das
//! Menü auslöst). So sieht jeder Prozess einen festen, widerspruchsfreien Stand.
//!
//! Schutz vor Aussperren: Änderungen an Netzwerkzugang (Port, TLS, Adressen, Allowlist)
//! müssen nach dem Neustart innerhalb von [`GUARD_SECS`] in der Oberfläche bestätigt
//! werden, sonst stellt AV Pilot die alten Werte wieder her und startet erneut. Startet
//! die App mit den neuen Werten mehrfach nicht, gilt dasselbe sofort beim Start.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axum::extract::{ConnectInfo, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::state::AppState;
use crate::sync::RwLockExt;

/// Dateiname in DATA_DIR.
pub const FILE: &str = "app-settings.json";
/// Bestätigungsfrist nach Änderungen am Netzwerkzugang (Sekunden).
pub const GUARD_SECS: u64 = 600;
/// So viele Starts ohne Bestätigung, dann sofort zurück auf die alten Werte.
const GUARD_MAX_STARTS: u32 = 3;

// ---------------------------------------------------------------------------
// Katalog
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// on/off
    Bool,
    /// Ganzzahl in [min, max]; `zero_ok` = 0 ist zusätzlich erlaubt (z. B. „nie“)
    Int { min: i64, max: i64, zero_ok: bool },
    /// Wert aus fester Liste
    Choice(&'static [&'static str]),
    /// TCP/UDP-Port
    Port,
    /// Kommagetrennte IP-Adressen
    IpList,
    /// Kommagetrennte CIDR-Netze bzw. einzelne Adressen
    CidrList,
    /// Absoluter Dateipfad
    Path,
    /// Kommagetrennte absolute Pfade
    PathList,
    /// http(s)-URL
    Url,
    /// Freitext (eine Zeile)
    Text,
    /// Geheimnis (wird nie ausgegeben), Mindestlänge
    Secret { min_len: usize },
}

impl Kind {
    fn name(&self) -> &'static str {
        match self {
            Kind::Bool => "bool",
            Kind::Int { .. } => "int",
            Kind::Choice(_) => "choice",
            Kind::Port => "port",
            Kind::IpList => "iplist",
            Kind::CidrList => "cidrlist",
            Kind::Path => "path",
            Kind::PathList => "pathlist",
            Kind::Url => "url",
            Kind::Text => "text",
            Kind::Secret { .. } => "secret",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub key: &'static str,
    pub group: &'static str,
    pub kind: Kind,
    /// Standardwert, wie ihn der Code ohne Angabe verwendet ("" = leer/automatisch)
    pub default: &'static str,
    /// In der Oberfläche änderbar
    pub editable: bool,
    /// Netzwerkzugang: Änderung muss nach dem Neustart bestätigt werden
    pub critical: bool,
}

const fn d(key: &'static str, group: &'static str, kind: Kind, default: &'static str) -> Def {
    Def {
        key,
        group,
        kind,
        default,
        editable: true,
        critical: false,
    }
}

const fn crit(key: &'static str, kind: Kind, default: &'static str) -> Def {
    Def {
        key,
        group: "web",
        kind,
        default,
        editable: true,
        critical: true,
    }
}

const fn ro(key: &'static str, group: &'static str, kind: Kind, default: &'static str) -> Def {
    Def {
        key,
        group,
        kind,
        default,
        editable: false,
        critical: false,
    }
}

const ON_OFF: Kind = Kind::Bool;
const fn int(min: i64, max: i64) -> Kind {
    Kind::Int {
        min,
        max,
        zero_ok: false,
    }
}
const fn int0(min: i64, max: i64) -> Kind {
    Kind::Int {
        min,
        max,
        zero_ok: true,
    }
}

/// Gruppen in Anzeigereihenfolge.
pub const GROUPS: &[&str] = &[
    "web",
    "security",
    "forward",
    "firmware",
    "snmp",
    "logging",
    "retention",
    "health",
    "siem",
    "peer",
    "backup",
    "system",
];

/// Alle Parameter (Reihenfolge = Anzeige innerhalb der Gruppe).
pub const CATALOG: &[Def] = &[
    // Weboberfläche & TLS (Netzwerkzugang → Bestätigung nach Neustart)
    crit("PORT", Kind::Port, "8080"),
    // Automatische Portwahl bei Portkonflikten für alle Dienste (ports.rs)
    crit("PORT_AUTO", ON_OFF, "on"),
    crit("TLS_MODE", Kind::Choice(&["https", "both", "off"]), "https"),
    crit("TLS_PORT", Kind::Port, "8443"),
    crit("HTTPS_REDIRECT", ON_OFF, "on"),
    crit("TLS_CERT", Kind::Path, ""),
    crit("TLS_KEY", Kind::Path, ""),
    crit("WEB_LISTEN_ADDRS", Kind::IpList, "0.0.0.0"),
    crit("WEB_ALLOW", Kind::CidrList, ""),
    crit("TRUSTED_PROXIES", Kind::CidrList, ""),
    crit("BASE_PATH", Kind::Text, ""),
    // Anmeldung & Rechte
    d("SESSION_IDLE_HOURS", "security", int0(1, 720), "8"),
    d("SESSION_MAX_DAYS", "security", int(1, 90), "7"),
    d("USER_IFACES", "security", Kind::Text, ""),
    // Port-Weiterleitungen
    d(
        "FORWARD_PUBLIC",
        "forward",
        Kind::Choice(&["admin", "all", "off"]),
        "admin",
    ),
    d("FORWARD_ALLOW", "forward", Kind::CidrList, ""),
    // Firmware-Server
    d("TFTP_SERVER", "firmware", ON_OFF, "off"),
    d("TFTP_SERVER_PORT", "firmware", Kind::Port, "1069"),
    d(
        "TFTP_ALLOW",
        "firmware",
        Kind::CidrList,
        "192.168.0.0/16,10.0.0.0/8,172.16.0.0/12",
    ),
    d("TFTP_LISTEN_ADDR", "firmware", Kind::IpList, "0.0.0.0"),
    d("SFTP_SERVER", "firmware", ON_OFF, "off"),
    d("SFTP_SERVER_PORT", "firmware", Kind::Port, "2222"),
    d("SFTP_LISTEN_ADDR", "firmware", Kind::IpList, "0.0.0.0"),
    d("FW_SERVICE_MAX_IFACES", "firmware", int(1, 64), "6"),
    d("PUBLIC_HOSTS", "firmware", Kind::Text, ""),
    d("NETIF_KINDS", "firmware", Kind::Text, ""),
    // SNMP
    d("SNMP_TRAP", "snmp", ON_OFF, "on"),
    d("SNMP_TRAP_PORT", "snmp", Kind::Port, "1162"),
    d("SNMP_TRAP_LISTEN_ADDR", "snmp", Kind::IpList, "0.0.0.0"),
    // App-Log (Startwerte; danach gilt Logging → Einstellungen)
    d("LOG_RETENTION_DAYS", "logging", int(1, 30), "30"),
    d("LOG_MAX_MB", "logging", int(10, 1024), "1024"),
    d(
        "LOG_LEVEL",
        "logging",
        Kind::Choice(&["debug", "info", "warn", "error"]),
        "info",
    ),
    d("LOG_ARCHIVE_DIRS", "logging", Kind::PathList, "/archive"),
    d("RUST_LOG", "logging", Kind::Text, "info"),
    // Aufbewahrung & Datenbank
    d("AUDIT_RETENTION_DAYS", "retention", int0(1, 3650), "90"),
    d("MONITORING_RAW_DAYS", "retention", int(1, 365), "7"),
    d(
        "MONITORING_RETENTION_DAYS",
        "retention",
        int0(1, 3650),
        "365",
    ),
    d("TRAP_RETENTION_DAYS", "retention", int0(1, 3650), "90"),
    d("ALERT_RETENTION_DAYS", "retention", int0(1, 3650), "365"),
    d(
        "MONITORING_MAX_MB",
        "retention",
        int0(100, 1_048_576),
        "5120",
    ),
    // Selbstüberwachung
    d("HEARTBEAT_URL", "health", Kind::Secret { min_len: 0 }, ""),
    d("HEARTBEAT_INTERVAL", "health", int(30, 3600), "60"),
    d("HEARTBEAT_MAIL_HOUR", "health", int0(1, 23), ""),
    d("CLOCK_NTP_SERVER", "health", Kind::Text, ""),
    // SIEM
    d(
        "SIEM_MODE",
        "siem",
        Kind::Choice(&["off", "syslog_udp", "syslog_tcp", "webhook"]),
        "off",
    ),
    d("SIEM_TARGET", "siem", Kind::Text, "127.0.0.1:514"),
    // Active-Active
    d("PEER_URL", "peer", Kind::Url, ""),
    d("PEER_KEY", "peer", Kind::Secret { min_len: 32 }, ""),
    d(
        "PEER_TRAPS",
        "peer",
        Kind::Choice(&["local", "both", "relay"]),
        "local",
    ),
    d("PEER_ADOPT", "peer", ON_OFF, "off"),
    d("PEER_ALLOW_HTTP", "peer", ON_OFF, "off"),
    d(
        "PEER_TLS_VERIFY",
        "peer",
        Kind::Choice(&["auto", "on", "off"]),
        "auto",
    ),
    // Sicherung
    d("BACKUP_AUTO", "backup", ON_OFF, "on"),
    d("BACKUP_KEEP", "backup", int(1, 20), "3"),
    // System
    d("HOSTNAME", "system", Kind::Text, ""),
    d("MULTIEXEC_TIMEOUT", "system", int(5, 3600), "60"),
    d(
        "NETWORK_MODE",
        "system",
        Kind::Choice(&["auto", "host", "bridge"]),
        "auto",
    ),
    ro("DATA_DIR", "system", Kind::Path, "./data"),
    ro("AVPILOT_TOKEN", "system", Kind::Secret { min_len: 0 }, ""),
    ro("SETTINGS_OVERRIDE", "system", ON_OFF, "on"),
];

pub fn def(key: &str) -> Option<&'static Def> {
    CATALOG.iter().find(|d| d.key == key)
}

// ---------------------------------------------------------------------------
// Datei + laufende Werte
// ---------------------------------------------------------------------------

/// Bestätigung ausstehender Änderungen am Netzwerkzugang.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Guard {
    /// Geänderte kritische Schlüssel
    pub keys: Vec<String>,
    /// Vorherige Admin-Menü-Werte (None = vorher kein Eintrag)
    pub previous: BTreeMap<String, Option<String>>,
    /// Starts mit den neuen Werten ohne Bestätigung
    #[serde(default)]
    pub starts: u32,
    #[serde(default)]
    pub by: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct FileData {
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub updated_by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<Guard>,
}

struct Active {
    /// Beim Start geladene Werte (gelten bis zum nächsten Start)
    values: HashMap<String, String>,
    /// Gespeicherte Werte wurden wegen SETTINGS_OVERRIDE=off ignoriert
    disabled: bool,
    /// Bestätigungsfrist läuft bis (Unix-Sekunden), sonst None
    guard_until: Option<u64>,
}

static ACTIVE: RwLock<Option<Active>> = RwLock::new(None);

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Ersatz für `std::env::var`: Wert aus dem Admin-Menü (beim Start geladen), sonst
/// Umgebungsvariable. Gleiche Signatur, damit Aufrufer unverändert bleiben.
pub fn var(key: &str) -> Result<String, std::env::VarError> {
    if let Some(a) = ACTIVE.rd().as_ref() {
        if let Some(v) = a.values.get(key) {
            return Ok(v.clone());
        }
    }
    std::env::var(key).or_else(|e| platform_default(key).map(str::to_string).ok_or(e))
}

/// Standardwerte, die von der Plattform abhängen: Als App (`APP_ID` gesetzt)
/// übernimmt der vorgeschaltete Proxy HTTPS, daher dort `TLS_MODE=off`.
pub fn platform_default(key: &str) -> Option<&'static str> {
    match key {
        "TLS_MODE" if crate::apphub::apphub() => Some("off"),
        _ => None,
    }
}

/// Notbremse `SETTINGS_OVERRIDE=off`: gespeicherte Werte ignorieren.
fn override_disabled() -> bool {
    std::env::var("SETTINGS_OVERRIDE")
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "off" | "0" | "false" | "no"
            )
        })
        .unwrap_or(false)
}

pub fn file_path(dd: &Path) -> PathBuf {
    dd.join(FILE)
}

/// Datei lesen (fehlt = leer). Kaputte Datei: Sicherung/leer, laut gemeldet von fsutil.
pub fn read_file(dd: &Path) -> FileData {
    match crate::fsutil::load_json(&file_path(dd), |t| {
        serde_json::from_str::<FileData>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(f)) => f,
        Ok(crate::fsutil::Loaded::Missing) => FileData::default(),
        Err(e) => {
            tracing::error!("{FILE}: {e} – Admin-Menü-Werte werden nicht verwendet");
            FileData::default()
        }
    }
}

fn write_file(dd: &Path, f: &FileData) -> std::io::Result<()> {
    let data = serde_json::to_vec_pretty(f).map_err(std::io::Error::other)?;
    crate::fsutil::atomic_write(&file_path(dd), &data)
}

/// Nur gültige, änderbare Schlüssel übernehmen.
fn usable(values: &BTreeMap<String, String>) -> HashMap<String, String> {
    values
        .iter()
        .filter(|(k, _)| def(k).is_some_and(|d| d.editable))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Beim Start (vor allen anderen Modulen) laden. Mehrfacher Aufruf lädt neu
/// (z. B. nach einer eingespielten Wiederherstellung).
pub fn init(dd: &Path) {
    let disabled = override_disabled();
    let f = read_file(dd);
    let values = if disabled {
        HashMap::new()
    } else {
        usable(&f.values)
    };
    let mut g = ACTIVE.wr();
    let guard_until = g.as_ref().and_then(|a| a.guard_until);
    *g = Some(Active {
        values,
        disabled,
        guard_until,
    });
}

/// Ausstehende Änderungen am Netzwerkzugang in Datei `f` zurücknehmen.
fn revert(f: &mut FileData) -> Vec<String> {
    let Some(g) = f.guard.take() else {
        return vec![];
    };
    for (k, prev) in &g.previous {
        match prev {
            Some(v) => {
                f.values.insert(k.clone(), v.clone());
            }
            None => {
                f.values.remove(k);
            }
        }
    }
    g.keys
}

/// Einmal beim Start nach [`init`]: Bestätigungsfrist scharf schalten. Liefert eine
/// Meldung für das App-Log.
pub fn arm_guard(dd: &Path) -> Option<String> {
    if override_disabled() {
        return None;
    }
    let mut f = read_file(dd);
    let g = f.guard.as_mut()?;
    g.starts += 1;
    if g.starts > GUARD_MAX_STARTS {
        let keys = revert(&mut f);
        f.updated_at = now();
        f.updated_by = "system".into();
        let _ = write_file(dd, &f);
        init(dd);
        return Some(format!(
            "Netzwerk-Einstellungen ({}) nach {} Starts ohne Bestätigung zurückgesetzt",
            keys.join(", "),
            GUARD_MAX_STARTS
        ));
    }
    let starts = g.starts;
    let keys = g.keys.join(", ");
    let _ = write_file(dd, &f);
    if let Some(a) = ACTIVE.wr().as_mut() {
        a.guard_until = Some(now() + GUARD_SECS);
    }
    Some(format!(
        "Geänderte Netzwerk-Einstellungen ({keys}) aktiv (Start {starts}) – Bestätigung im Admin-Menü innerhalb von {} min nötig, sonst Rücksetzung",
        GUARD_SECS / 60
    ))
}

fn guard_until() -> Option<u64> {
    ACTIVE.rd().as_ref().and_then(|a| a.guard_until)
}

/// Bestätigungsfrist überwachen: abgelaufen → alte Werte zurück + Neustart.
pub fn spawn_guard(state: Arc<AppState>) {
    if guard_until().is_none() {
        return;
    }
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            let Some(until) = guard_until() else { return };
            if now() < until {
                continue;
            }
            let dd = state.data_dir.clone();
            let keys = tokio::task::spawn_blocking(move || {
                let mut f = read_file(&dd);
                let keys = revert(&mut f);
                if !keys.is_empty() {
                    f.updated_at = now();
                    f.updated_by = "system".into();
                    let _ = write_file(&dd, &f);
                }
                keys
            })
            .await
            .unwrap_or_default();
            if let Some(a) = ACTIVE.wr().as_mut() {
                a.guard_until = None;
            }
            if keys.is_empty() {
                return;
            }
            let msg = format!(
                "Netzwerk-Einstellungen ({}) nicht bestätigt – alte Werte wiederhergestellt, App startet neu",
                keys.join(", ")
            );
            tracing::warn!("{msg}");
            crate::applog::app(
                crate::applog::Level::Warn,
                "system",
                "appconfig.revert",
                &msg,
                None,
            );
            crate::audit::log(&state.data_dir, "system", "appconfig.revert", &msg, None);
            crate::backup::restart_soon(state.clone());
            return;
        }
    });
}

/// Startfehler des Webservers (z. B. Port belegt): Bei ausstehender Bestätigung sofort
/// die alten Werte zurückholen. Liefert true, wenn etwas zurückgesetzt wurde.
pub fn revert_on_start_failure(dd: &Path) -> bool {
    if guard_until().is_none() {
        return false;
    }
    let mut f = read_file(dd);
    let keys = revert(&mut f);
    if keys.is_empty() {
        return false;
    }
    f.updated_at = now();
    f.updated_by = "system".into();
    let ok = write_file(dd, &f).is_ok();
    tracing::error!(
        "Webserver startet nicht mit den geänderten Netzwerk-Einstellungen ({}) – alte Werte wiederhergestellt",
        keys.join(", ")
    );
    ok
}

// ---------------------------------------------------------------------------
// Prüfung
// ---------------------------------------------------------------------------

fn on_off(v: &str) -> Option<&'static str> {
    match v.trim().to_ascii_lowercase().as_str() {
        "on" | "1" | "true" | "yes" | "ja" => Some("on"),
        "off" | "0" | "false" | "no" | "nein" => Some("off"),
        _ => None,
    }
}

fn split_list(v: &str) -> Vec<&str> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Wert prüfen und normalisieren. Fehlertext ohne Schlüssel (deutsch).
pub fn validate(d: &Def, raw: &str) -> Result<String, String> {
    let v = raw.trim();
    if v.chars().any(|c| c.is_control()) {
        return Err("Steuerzeichen sind nicht erlaubt".into());
    }
    if v.len() > 1024 {
        return Err("Wert zu lang (max. 1024 Zeichen)".into());
    }
    match d.kind {
        Kind::Bool => on_off(v)
            .map(str::to_string)
            .ok_or_else(|| "erwartet on oder off".into()),
        Kind::Int { min, max, zero_ok } => {
            if v.is_empty() && d.default.is_empty() {
                return Ok(String::new());
            }
            let n: i64 = v.parse().map_err(|_| "keine ganze Zahl".to_string())?;
            if (zero_ok && n == 0) || (min..=max).contains(&n) {
                Ok(n.to_string())
            } else if zero_ok {
                Err(format!("erlaubt: 0 oder {min}–{max}"))
            } else {
                Err(format!("erlaubt: {min}–{max}"))
            }
        }
        Kind::Port => {
            let n: u16 = v.parse().map_err(|_| "kein gültiger Port".to_string())?;
            if n == 0 {
                return Err("Port 0 ist nicht erlaubt".into());
            }
            Ok(n.to_string())
        }
        Kind::Choice(opts) => {
            let l = v.to_ascii_lowercase();
            if opts.contains(&l.as_str()) {
                Ok(l)
            } else {
                Err(format!("erlaubt: {}", opts.join(", ")))
            }
        }
        Kind::IpList => {
            let items = split_list(v);
            for s in &items {
                s.parse::<std::net::IpAddr>()
                    .map_err(|_| format!("„{s}“ ist keine IP-Adresse"))?;
            }
            Ok(items.join(","))
        }
        Kind::CidrList => {
            let items = split_list(v);
            for s in &items {
                if crate::forward::parse_cidr_list(s).is_empty() {
                    return Err(format!("„{s}“ ist kein Netz (z. B. 192.168.1.0/24)"));
                }
                if let Some((_, p)) = s.split_once('/') {
                    let bits: u8 = p.trim().parse().unwrap_or(255);
                    let v6 = s.contains(':');
                    if bits > if v6 { 128 } else { 32 } {
                        return Err(format!("„{s}“: Präfixlänge zu groß"));
                    }
                }
            }
            Ok(items.join(","))
        }
        Kind::Path => {
            if v.is_empty() || v.starts_with('/') {
                Ok(v.to_string())
            } else {
                Err("absoluter Pfad erwartet (beginnt mit /)".into())
            }
        }
        Kind::PathList => {
            let items = split_list(v);
            for s in &items {
                if !s.starts_with('/') {
                    return Err(format!("„{s}“ ist kein absoluter Pfad"));
                }
            }
            Ok(items.join(","))
        }
        Kind::Url => {
            if v.is_empty() {
                return Ok(String::new());
            }
            let u = reqwest::Url::parse(v).map_err(|_| "keine gültige URL".to_string())?;
            if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() {
                return Err("URL mit http:// oder https:// erwartet".into());
            }
            Ok(v.to_string())
        }
        Kind::Text => Ok(v.to_string()),
        Kind::Secret { min_len } => {
            if !v.is_empty() && v.chars().count() < min_len {
                return Err(format!("mindestens {min_len} Zeichen"));
            }
            if d.key == "HEARTBEAT_URL" && !v.is_empty() {
                let u = reqwest::Url::parse(v).map_err(|_| "keine gültige URL".to_string())?;
                if !matches!(u.scheme(), "http" | "https") {
                    return Err("URL mit http:// oder https:// erwartet".into());
                }
            }
            Ok(v.to_string())
        }
    }
}

// ---------------------------------------------------------------------------
// Sicht für die Oberfläche
// ---------------------------------------------------------------------------

fn env_value(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// Wirksamer Wert aus Admin-Menü-Werten `ui`, Umgebung und Standard.
fn effective(d: &Def, ui: Option<&String>) -> (String, &'static str) {
    if let Some(v) = ui {
        return (v.clone(), "ui");
    }
    if let Some(v) = env_value(d.key) {
        return (v, "env");
    }
    let default = platform_default(d.key).unwrap_or(d.default);
    (default.to_string(), "default")
}

fn mask(d: &Def, v: &str) -> Option<String> {
    if matches!(d.kind, Kind::Secret { .. }) {
        None
    } else {
        Some(v.to_string())
    }
}

fn view(dd: &Path) -> serde_json::Value {
    let f = read_file(dd);
    let (active_vals, disabled, guard_until) = {
        let g = ACTIVE.rd();
        match g.as_ref() {
            Some(a) => (a.values.clone(), a.disabled, a.guard_until),
            None => (HashMap::new(), override_disabled(), None),
        }
    };
    let saved = if disabled {
        HashMap::new()
    } else {
        usable(&f.values)
    };
    let mut items = Vec::new();
    let mut restart_needed = false;
    for d in CATALOG {
        let (act, act_src) = effective(d, active_vals.get(d.key));
        let (sav, sav_src) = effective(d, saved.get(d.key));
        let pending = d.editable && (act != sav || act_src != sav_src);
        restart_needed |= pending && act != sav;
        let (min, max, zero_ok) = match d.kind {
            Kind::Int { min, max, zero_ok } => (Some(min), Some(max), zero_ok),
            Kind::Port => (Some(1), Some(65535), false),
            _ => (None, None, false),
        };
        let options: Vec<&str> = match d.kind {
            Kind::Choice(o) => o.to_vec(),
            Kind::Bool => vec!["on", "off"],
            _ => vec![],
        };
        let env = env_value(d.key);
        items.push(json!({
            "key": d.key,
            "group": d.group,
            "kind": d.kind.name(),
            "options": options,
            "min": min,
            "max": max,
            "zero_ok": zero_ok,
            "default": d.default,
            "editable": d.editable,
            "critical": d.critical,
            "secret": matches!(d.kind, Kind::Secret { .. }),
            "env": env.as_deref().and_then(|v| mask(d, v)),
            "env_set": env.is_some(),
            "ui": saved.get(d.key).and_then(|v| mask(d, v)),
            "ui_set": saved.contains_key(d.key),
            "active": mask(d, &act),
            "active_set": !act.is_empty(),
            "active_source": act_src,
            "saved": mask(d, &sav),
            "saved_source": sav_src,
            "pending": pending && act != sav,
        }));
    }
    let remaining = guard_until.map(|u| u.saturating_sub(now()));
    // Adresse nach dem Neustart (für die Weiterleitung im Browser)
    let get = |k: &str| {
        let d = def(k).expect("Katalog");
        effective(d, saved.get(k)).0
    };
    let mode = get("TLS_MODE").to_ascii_lowercase();
    let (scheme, port) = match mode.as_str() {
        "off" => ("http", get("PORT")),
        "both" => ("https", get("TLS_PORT")),
        _ => ("https", get("PORT")),
    };
    json!({
        "groups": GROUPS,
        "items": items,
        "restart_needed": restart_needed,
        "disabled": disabled,
        "updated_at": f.updated_at,
        "updated_by": f.updated_by,
        "guard": f.guard.as_ref().map(|g| json!({
            "keys": g.keys,
            "active": remaining.is_some(),
            "remaining_s": remaining,
            "starts": g.starts,
        })),
        "next": {"scheme": scheme, "port": port},
        "guard_secs": GUARD_SECS,
    })
}

// ---------------------------------------------------------------------------
// HTTP-API (nur Admins)
// ---------------------------------------------------------------------------

fn bad(e: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(e.to_string())
}

/// Nur angemeldete Mitglieder einer Admin-Gruppe dürfen das Admin-Menü nutzen.
/// Anders als `require_admin` gilt das auch ohne Benutzerverwaltung (offener
/// Zugang): dort gibt es keine Admin-Gruppe, also auch kein Admin-Menü.
fn require_admin_member(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<String, ApiError> {
    if state.auth.open_access() {
        return Err(ApiError::forbidden("not_authorized"));
    }
    crate::api::require_admin_pub(state, headers)
}

fn admin_name(state: &AppState, headers: &axum::http::HeaderMap) -> String {
    crate::api::session_user_pub(state, headers).unwrap_or_else(|| "-".into())
}

/// GET /api/appconfig – alle Parameter mit Quelle und Werten (Geheimnisse maskiert).
pub async fn api_get(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin_member(&state, &headers)?;
    let dd = state.data_dir.clone();
    let v = tokio::task::spawn_blocking(move || view(&dd))
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct PutBody {
    /// Schlüssel → neuer Wert; null = Admin-Menü-Wert entfernen (Umgebung/Standard gilt)
    pub values: BTreeMap<String, Option<String>>,
}

/// Neue Werte auf `f` anwenden (prüft alles, ändert bei Fehler nichts).
/// Liefert (geänderte Schlüssel, Audit-Text) oder Fehlertext.
pub fn apply_changes(
    f: &mut FileData,
    changes: &BTreeMap<String, Option<String>>,
    client_ip: Option<std::net::IpAddr>,
    user: &str,
) -> Result<(Vec<String>, String), String> {
    if changes.len() > CATALOG.len() {
        return Err("zu viele Werte".into());
    }
    let mut next = f.values.clone();
    let mut errors = Vec::new();
    for (k, v) in changes {
        let Some(d) = def(k) else {
            errors.push(format!("{k}: unbekannter Parameter"));
            continue;
        };
        if !d.editable {
            errors.push(format!("{k}: nur über die Umgebungsvariable änderbar"));
            continue;
        }
        match v {
            None => {
                next.remove(k);
            }
            Some(raw) => match validate(d, raw) {
                Ok(n) => {
                    next.insert(k.clone(), n);
                }
                Err(e) => errors.push(format!("{k}: {e}")),
            },
        }
    }
    // Zusammenhänge auf dem künftigen Stand prüfen
    let eff = |k: &str| {
        let d = def(k).expect("Katalog");
        effective(d, next.get(k)).0
    };
    let cert = eff("TLS_CERT");
    let key = eff("TLS_KEY");
    if cert.is_empty() != key.is_empty() {
        errors.push("TLS_CERT/TLS_KEY: beide oder keinen angeben".into());
    }
    for (k, p) in [("TLS_CERT", &cert), ("TLS_KEY", &key)] {
        if !p.is_empty() && changes.contains_key(k) && std::fs::File::open(p).is_err() {
            errors.push(format!("{k}: Datei {p} nicht lesbar"));
        }
    }
    let mode = eff("TLS_MODE").to_ascii_lowercase();
    if mode == "both" && eff("PORT") == eff("TLS_PORT") {
        errors.push("PORT/TLS_PORT: im Modus both verschiedene Ports nötig".into());
    }
    let peer = eff("PEER_URL");
    if peer.starts_with("http://") && on_off(&eff("PEER_ALLOW_HTTP")) != Some("on") {
        errors.push("PEER_URL: http:// nur mit PEER_ALLOW_HTTP=on".into());
    }
    if !peer.is_empty() && eff("PEER_KEY").chars().count() < 32 {
        errors.push("PEER_KEY: für PEER_URL nötig (mindestens 32 Zeichen)".into());
    }
    // Nicht selbst aussperren: eigene Adresse muss in WEB_ALLOW liegen
    if let Some(ip) = client_ip {
        let allow = crate::forward::parse_cidr_list(&eff("WEB_ALLOW"));
        if changes.contains_key("WEB_ALLOW")
            && !allow.is_empty()
            && !crate::forward::source_allowed(ip.to_canonical(), &allow)
        {
            errors.push(format!(
                "WEB_ALLOW: Ihre Adresse {ip} wäre danach ausgesperrt"
            ));
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    // Änderungen ermitteln
    let mut changed = Vec::new();
    let mut detail = Vec::new();
    let mut crit_prev: BTreeMap<String, Option<String>> = BTreeMap::new();
    for k in changes.keys() {
        let before = f.values.get(k);
        let after = next.get(k);
        if before == after {
            continue;
        }
        let d = def(k).expect("geprüft");
        changed.push(k.clone());
        let show = |v: Option<&String>| match v {
            None => "(Umgebung/Standard)".to_string(),
            Some(_) if matches!(d.kind, Kind::Secret { .. }) => "(geheim)".into(),
            Some(v) if v.is_empty() => "(leer)".into(),
            Some(v) => v.clone(),
        };
        detail.push(format!("{k}: {} → {}", show(before), show(after)));
        if d.critical {
            crit_prev.insert(k.clone(), before.cloned());
        }
    }
    if changed.is_empty() {
        return Ok((changed, String::new()));
    }
    // Bestätigungspflicht: vorherige Werte nur beim ersten Mal merken (der
    // bestätigte Stand bleibt die Rückfallebene, auch bei mehreren Änderungen)
    if !crit_prev.is_empty() {
        let g = f.guard.get_or_insert_with(Guard::default);
        for (k, prev) in crit_prev {
            if !g.previous.contains_key(&k) {
                g.previous.insert(k.clone(), prev);
            }
            if !g.keys.contains(&k) {
                g.keys.push(k);
            }
        }
        g.starts = 0;
        g.by = user.to_string();
        // Werte, die wieder auf dem Ausgangsstand sind, brauchen keine Bestätigung
        let prev = g.previous.clone();
        g.keys
            .retain(|k| prev.get(k).map(|p| p.as_ref()) != Some(next.get(k)));
        g.previous.retain(|k, _| g.keys.contains(k));
        if g.keys.is_empty() {
            f.guard = None;
        }
    }
    f.values = next;
    f.updated_at = now();
    f.updated_by = user.to_string();
    Ok((changed, detail.join("; ")))
}

/// PUT /api/appconfig – Werte speichern (wirksam nach Neustart).
pub async fn api_put(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    Json(body): Json<PutBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin_member(&state, &headers)?;
    let user = admin_name(&state, &headers);
    let ip: Option<std::net::IpAddr> = crate::api::client_ip(&headers, &peer).parse().ok();
    let dd = state.data_dir.clone();
    let u2 = user.clone();
    let (changed, detail) = tokio::task::spawn_blocking(move || {
        let mut f = read_file(&dd);
        let r = apply_changes(&mut f, &body.values, ip, &u2)?;
        if !r.0.is_empty() {
            write_file(&dd, &f).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
        }
        Ok::<_, String>(r)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(bad)?;
    if !changed.is_empty() {
        crate::api::audit_pub(&state, &headers, "appconfig.change", &detail);
    }
    let dd = state.data_dir.clone();
    let v = tokio::task::spawn_blocking(move || view(&dd))
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true, "changed": changed, "config": v})))
}

/// POST /api/appconfig/restart – App neu starten, damit gespeicherte Werte gelten.
pub async fn api_restart(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin_member(&state, &headers)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "appconfig.restart",
        "Neustart über das Admin-Menü",
    );
    crate::applog::app(
        crate::applog::Level::Warn,
        "system",
        "appconfig.restart",
        &format!(
            "Neustart über das Admin-Menü ({})",
            admin_name(&state, &headers)
        ),
        None,
    );
    crate::backup::restart_soon(state.clone());
    Ok(Json(json!({"ok": true, "restarting": true})))
}

/// POST /api/appconfig/confirm – geänderte Netzwerk-Einstellungen bestätigen.
pub async fn api_confirm(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin_member(&state, &headers)?;
    if guard_until().is_none() {
        return Err(bad(
            "Keine Bestätigung ausstehend (Änderungen am Netzwerkzugang gelten erst nach dem Neustart)",
        ));
    }
    let dd = state.data_dir.clone();
    let keys = tokio::task::spawn_blocking(move || {
        let mut f = read_file(&dd);
        let keys = f.guard.take().map(|g| g.keys).unwrap_or_default();
        write_file(&dd, &f).map(|_| keys)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(|e| ApiError::internal(e.into()))?;
    if let Some(a) = ACTIVE.wr().as_mut() {
        a.guard_until = None;
    }
    crate::api::audit_pub(&state, &headers, "appconfig.confirm", &keys.join(", "));
    Ok(Json(json!({"ok": true})))
}

/// POST /api/appconfig/revert – geänderte Netzwerk-Einstellungen sofort zurücknehmen
/// (vor dem Neustart: nur verwerfen; nach dem Neustart: zurück + Neustart).
pub async fn api_revert(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin_member(&state, &headers)?;
    let dd = state.data_dir.clone();
    let keys = tokio::task::spawn_blocking(move || {
        let mut f = read_file(&dd);
        let keys = revert(&mut f);
        if !keys.is_empty() {
            f.updated_at = now();
            write_file(&dd, &f)?;
        }
        Ok::<_, std::io::Error>(keys)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(|e| ApiError::internal(e.into()))?;
    let restart = guard_until().is_some() && !keys.is_empty();
    if !keys.is_empty() {
        crate::api::audit_pub(&state, &headers, "appconfig.revert", &keys.join(", "));
    }
    if restart {
        if let Some(a) = ACTIVE.wr().as_mut() {
            a.guard_until = None;
        }
        crate::backup::restart_soon(state.clone());
    }
    Ok(Json(
        json!({"ok": true, "keys": keys, "restarting": restart}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(pairs: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<String>> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.map(str::to_string)))
            .collect()
    }

    #[test]
    fn catalog_covers_app_json() {
        let app: serde_json::Value =
            serde_json::from_str(include_str!("../app.json")).expect("app.json");
        for e in app["environment"].as_array().expect("environment") {
            let name = e["name"].as_str().unwrap();
            assert!(def(name).is_some(), "{name} fehlt im Katalog");
        }
        // Gruppen gültig, Schlüssel eindeutig
        let mut seen = std::collections::HashSet::new();
        for d in CATALOG {
            assert!(GROUPS.contains(&d.group), "{}: Gruppe {}", d.key, d.group);
            assert!(seen.insert(d.key), "{} doppelt", d.key);
            if !d.default.is_empty() && d.editable {
                assert!(
                    validate(d, d.default).is_ok(),
                    "Standard von {} ungültig",
                    d.key
                );
            }
        }
    }

    #[test]
    fn validate_kinds() {
        let g = |k: &str, v: &str| validate(def(k).unwrap(), v);
        assert_eq!(g("TLS_MODE", "BOTH").unwrap(), "both");
        assert!(g("TLS_MODE", "ssl").is_err());
        assert_eq!(g("SNMP_TRAP", "1").unwrap(), "on");
        assert!(g("PORT", "0").is_err());
        assert!(g("PORT", "70000").is_err());
        assert_eq!(g("PORT", " 9443 ").unwrap(), "9443");
        assert!(g("BACKUP_KEEP", "21").is_err());
        assert_eq!(g("AUDIT_RETENTION_DAYS", "0").unwrap(), "0");
        assert!(g("MONITORING_MAX_MB", "50").is_err());
        assert_eq!(g("HEARTBEAT_MAIL_HOUR", "").unwrap(), "");
        assert_eq!(
            g("WEB_ALLOW", "192.168.1.0/24, 10.0.0.5").unwrap(),
            "192.168.1.0/24,10.0.0.5"
        );
        assert!(g("WEB_ALLOW", "192.168.1.0/33").is_err());
        assert!(g("WEB_ALLOW", "nix").is_err());
        assert!(g("WEB_LISTEN_ADDRS", "10.0.0.1,abc").is_err());
        assert!(g("LOG_ARCHIVE_DIRS", "/archive,usb").is_err());
        assert!(g("PEER_KEY", "kurz").is_err());
        assert!(g("PEER_URL", "ftp://x").is_err());
        assert!(g("RUST_LOG", "a\nb").is_err());
    }

    #[test]
    fn readonly_and_unknown_rejected() {
        let mut f = FileData::default();
        let e = apply_changes(&mut f, &ch(&[("DATA_DIR", Some("/x"))]), None, "a").unwrap_err();
        assert!(e.contains("DATA_DIR"));
        let e = apply_changes(&mut f, &ch(&[("FOO", Some("1"))]), None, "a").unwrap_err();
        assert!(e.contains("unbekannt"));
        assert!(f.values.is_empty());
    }

    #[test]
    fn web_allow_must_keep_admin() {
        let mut f = FileData::default();
        let ip: std::net::IpAddr = "192.168.5.9".parse().unwrap();
        let e = apply_changes(
            &mut f,
            &ch(&[("WEB_ALLOW", Some("10.0.0.0/8"))]),
            Some(ip),
            "a",
        )
        .unwrap_err();
        assert!(e.contains("ausgesperrt"));
        let ok = apply_changes(
            &mut f,
            &ch(&[("WEB_ALLOW", Some("192.168.0.0/16"))]),
            Some(ip),
            "a",
        )
        .unwrap();
        assert_eq!(ok.0, vec!["WEB_ALLOW".to_string()]);
    }

    #[test]
    fn guard_remembers_first_state_and_reverts() {
        let mut f = FileData::default();
        f.values.insert("PORT".into(), "8080".into());
        apply_changes(&mut f, &ch(&[("PORT", Some("9000"))]), None, "a").unwrap();
        apply_changes(&mut f, &ch(&[("PORT", Some("9100"))]), None, "a").unwrap();
        let g = f.guard.clone().expect("Bestätigung nötig");
        assert_eq!(g.keys, vec!["PORT".to_string()]);
        assert_eq!(g.previous["PORT"], Some("8080".into()));
        // unkritische Änderung braucht keine Bestätigung
        apply_changes(&mut f, &ch(&[("BACKUP_KEEP", Some("5"))]), None, "a").unwrap();
        assert_eq!(f.guard.as_ref().unwrap().keys.len(), 1);
        let keys = revert(&mut f);
        assert_eq!(keys, vec!["PORT".to_string()]);
        assert_eq!(f.values["PORT"], "8080");
        assert_eq!(f.values["BACKUP_KEEP"], "5");
        assert!(f.guard.is_none());
        // Zurück auf den Ausgangswert = keine Bestätigung mehr nötig
        apply_changes(&mut f, &ch(&[("PORT", Some("9000"))]), None, "a").unwrap();
        apply_changes(&mut f, &ch(&[("PORT", Some("8080"))]), None, "a").unwrap();
        assert!(f.guard.is_none());
        // Entfernen (null) = Umgebung/Standard
        apply_changes(&mut f, &ch(&[("BACKUP_KEEP", None)]), None, "a").unwrap();
        assert!(!f.values.contains_key("BACKUP_KEEP"));
    }

    #[test]
    fn cross_checks() {
        let mut f = FileData::default();
        let e = apply_changes(
            &mut f,
            &ch(&[
                ("TLS_MODE", Some("both")),
                ("TLS_PORT", Some("8080")),
                ("PORT", Some("8080")),
            ]),
            None,
            "a",
        )
        .unwrap_err();
        assert!(e.contains("verschiedene Ports"));
        let e = apply_changes(
            &mut f,
            &ch(&[("PEER_URL", Some("https://10.0.0.2:8080"))]),
            None,
            "a",
        )
        .unwrap_err();
        assert!(e.contains("PEER_KEY"));
        let e = apply_changes(
            &mut f,
            &ch(&[("TLS_CERT", Some("/nicht/da.pem"))]),
            None,
            "a",
        )
        .unwrap_err();
        assert!(e.contains("TLS_KEY") || e.contains("nicht lesbar"));
    }

    #[test]
    fn audit_text_hides_secrets() {
        let mut f = FileData::default();
        let key = "k".repeat(40);
        let (_, detail) = apply_changes(
            &mut f,
            &ch(&[
                ("PEER_URL", Some("https://10.0.0.2:8080")),
                ("PEER_KEY", Some(key.as_str())),
            ]),
            None,
            "a",
        )
        .unwrap();
        assert!(!detail.contains(&key));
        assert!(detail.contains("(geheim)"));
    }

    #[test]
    fn file_roundtrip_and_overlay() {
        let dd = std::env::temp_dir().join(format!("appcfg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dd);
        std::fs::create_dir_all(&dd).unwrap();
        let mut f = FileData::default();
        f.values.insert("APPCFG_TEST_UNKNOWN".into(), "x".into());
        f.values.insert("FORWARD_PUBLIC".into(), "off".into());
        write_file(&dd, &f).unwrap();
        let back = read_file(&dd);
        assert_eq!(back, f);
        assert_eq!(usable(&back.values).len(), 1);
        let _ = std::fs::remove_dir_all(&dd);
    }
}
