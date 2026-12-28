//! Active-Active-Redundanz mit einem zweiten Align Controller (seit v1.40.0).
//!
//! Zwei AV-Pilot-Instanzen laufen gleichzeitig, jede fragt alle Geräte selbst ab, empfängt
//! Traps und führt ihre eigene Monitoring-Datenbank. Fällt eine aus, arbeitet die andere
//! ohne Umschalten weiter. Die Abstimmung läuft über HTTPS zwischen den beiden Knoten:
//!
//! - **Partner-Heartbeat** (alle 30 s, `POST /api/peer/heartbeat`): Version, Zustand,
//!   Konfigurationsstand. Bleibt er 90 s aus, gilt der Partner als ausgefallen; die
//!   Selbstüberwachung meldet das (Prüfung `peer`, Selbst-Alarm-Mail). Ein Knoten, der
//!   geordnet beendet wird, meldet sich vorher ab (geplante Wartung, 10 min ohne Alarm).
//! - **Mail-Zuständigkeit** ([`is_owner`]): Jedes Gerät gehört über einen festen Hash
//!   genau einem Knoten; nur dieser verschickt Alarm- und Trap-Benachrichtigungen. Ist der
//!   Partner nicht erreichbar oder abgemeldet, übernimmt der verbleibende Knoten alles.
//! - **Quittierungen** werden an den Partner weitergegeben (`POST /api/peer/ack`).
//! - **Konfigurationsabgleich**: Geräteliste, Einstellungen und Zugangsdaten. Jede
//!   gespeicherte Änderung erhöht einen Lamport-Zähler (keine Uhr nötig); der Knoten mit
//!   dem älteren Stand holt sich den neueren (`GET /api/peer/config`). Gleichzeitige
//!   Änderungen auf beiden Seiten werden als Konflikt gemeldet, der neuere Stand gewinnt.
//! - **Trap-Weiterleitung** (optional, PEER_TRAPS=relay): Traps, die nur an einem Knoten
//!   ankommen, werden an den Partner weitergereicht.
//!
//! Sicherheit: Beide Knoten teilen einen Schlüssel (PEER_KEY, mind. 32 Zeichen). Jede
//! Anfrage ist mit HMAC-SHA256 über Methode, Pfad, Zeit, Knoten und Inhalt signiert
//! (±15 min, Wiederholungen werden abgewiesen). Die Konfiguration samt Zugangsdaten wird
//! zusätzlich mit AES-256-GCM verschlüsselt übertragen. Das TLS-Zertifikat des Partners
//! wird geprüft, sobald beide Knoten Zertifikate derselben eigenen CA verwenden
//! (`PEER_TLS_VERIFY=auto`, seit v1.71.0; `on` erzwingt die Prüfung, `off` schaltet sie ab).
//! Vorher (meist selbstsigniert) schützen nur Signatur und Verschlüsselung.
//! - **CA-Abgleich** (seit v1.71.0): Zwischen-CA für den Partner unter derselben Root
//!   (`/api/peer/ca/csr`, `/api/peer/ca/install`), öffentliche CA-Daten (`/api/peer/ca`)
//!   und Sperren von Zertifikaten des Partners (`/api/peer/ca/revoke`), siehe ca.rs.
//!
//! Nicht abgeglichen: Benutzerkonten, Sitzungen, Verbindungs-Tresore, Messwerte und
//! Alarmverläufe (jeder Knoten misst selbst).

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::rng::OsRng;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::state::AppState;

/// Takt des Partner-Heartbeats
const BEAT: Duration = Duration::from_secs(30);
/// ohne Lebenszeichen so lange → Partner gilt als ausgefallen
const DOWN_AFTER: i64 = 90;
/// abgemeldeter Partner: so lange geplante Wartung ohne Warnung
const LEAVE_GRACE: i64 = 600;
/// Zeitfenster der Signatur (Sekunden)
const SIG_WINDOW: i64 = 900;
/// Mindestlänge des gemeinsamen Schlüssels
const KEY_MIN: usize = 32;

const H_NODE: &str = "x-avp-node";
const H_TS: &str = "x-avp-ts";
const H_SIG: &str = "x-avp-sig";

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Wie Traps zwischen den Knoten behandelt werden (PEER_TRAPS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TrapMode {
    /// Geräte senden Traps nur an einen Knoten: jeder benachrichtigt über seine eigenen
    Local,
    /// Geräte senden Traps an beide Knoten: nur der zuständige Knoten benachrichtigt
    Both,
    /// Traps werden an den Partner weitergereicht, nur der zuständige benachrichtigt
    Relay,
}

struct Cfg {
    url: String,
    key: Vec<u8>,
    enc: [u8; 32],
    traps: TrapMode,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PeerStatus {
    pub enabled: bool,
    pub node: String,
    pub peer_host: String,
    pub trap_mode: Option<TrapMode>,
    pub peer_node: Option<String>,
    pub peer_version: Option<String>,
    pub peer_health: Option<String>,
    /// letztes Lebenszeichen des Partners (eigener Heartbeat beantwortet oder seiner empfangen)
    pub last_seen: Option<i64>,
    pub last_error: Option<(i64, String)>,
    /// Partner hat sich abgemeldet (geordnetes Beenden)
    pub leaving_since: Option<i64>,
    /// Uhrabweichung Partner − eigene Uhr (Sekunden, grob)
    pub clock_offset_s: Option<i64>,
    pub cfg_rev: u64,
    pub cfg_origin: String,
    pub peer_rev: Option<u64>,
    pub last_sync: Option<i64>,
    pub last_sync_error: Option<(i64, String)>,
    pub syncs: u64,
    pub conflicts: u64,
    pub acks_sent: u64,
    pub traps_relayed: u64,
    /// beide Knoten haben dieselbe Knoten-ID (Datenverzeichnis kopiert)
    pub duplicate_node: bool,
    /// Abgleich angehalten (beide Knoten befüllt, verschiedene Versionen …)
    pub sync_blocked: Option<String>,
    /// Partner meldet hängende Benachrichtigungen: dieser Knoten stellt alles zu
    pub peer_notify_problem: bool,
    /// Fingerabdruck der Root-CA des Partners (leer = keine CA)
    pub peer_ca_root: String,
    pub peer_ca_rev: u64,
    /// Partner nutzt ein Zertifikat seiner CA für HTTPS
    pub peer_ca_tls: bool,
    /// TLS-Zertifikat des Partners wird gegen die eigene Root geprüft
    pub tls_verified: bool,
    /// PEER_TLS_VERIFY: auto | on | off
    pub tls_mode: String,
}

impl PeerStatus {
    /// Partner aktiv (Lebenszeichen innerhalb von 90 s, nicht abgemeldet)?
    pub fn peer_alive(&self) -> bool {
        peer_active(self, now()).is_some()
    }
}

pub struct Peer {
    cfg: Option<Cfg>,
    node: String,
    started: i64,
    status: Mutex<PeerStatus>,
    /// gesehene Signaturen (Schutz vor Wiederholung)
    seen: Mutex<HashMap<String, i64>>,
    /// Konfigurationsstand (Lamport-Zähler) und Herkunft
    rev: AtomicU64,
    origin: Mutex<String>,
    /// höchster vom Partner übernommener Stand, auf dem die eigene Konfiguration aufbaut
    base: AtomicU64,
    leaving: AtomicBool,
    /// HTTP-Client, je nach TLS-Prüfung (Fingerabdruck der Root oder leer)
    client: Mutex<Option<(String, reqwest::Client)>>,
    /// Abgleich der CA-Daten läuft
    ca_pull: AtomicBool,
}

static P: OnceLock<Peer> = OnceLock::new();

fn get() -> Option<&'static Peer> {
    P.get()
}

/// Liest die Konfiguration (PEER_URL, PEER_KEY, PEER_TRAPS) und den Konfigurationsstand.
/// Fehlerhafte Einstellungen schalten die Redundanz ab und werden laut gemeldet.
pub fn init(state: &AppState) {
    let node = node_id(&state.data_dir);
    let url = crate::appcfg::var("PEER_URL")
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_string();
    let key = crate::appcfg::var("PEER_KEY").unwrap_or_default();
    let traps = match crate::appcfg::var("PEER_TRAPS")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "both" | "beide" => TrapMode::Both,
        "relay" | "weiterleiten" => TrapMode::Relay,
        _ => TrapMode::Local,
    };
    let cfg = if url.is_empty() {
        None
    } else if !(url.starts_with("https://")
        || (url.starts_with("http://") && env_on("PEER_ALLOW_HTTP")))
    {
        warn_cfg(&format!(
            "PEER_URL muss mit https:// beginnen ({url}; http:// nur mit PEER_ALLOW_HTTP=on) – Redundanz abgeschaltet"
        ));
        None
    } else if key.trim().len() < KEY_MIN {
        warn_cfg(&format!(
            "PEER_KEY fehlt oder ist kürzer als {KEY_MIN} Zeichen – Redundanz abgeschaltet"
        ));
        None
    } else {
        let key = key.trim().as_bytes().to_vec();
        let mut h = Sha256::new();
        h.update(b"avp-peer-enc|");
        h.update(&key);
        let enc: [u8; 32] = h.finalize().into();
        Some(Cfg {
            url,
            key,
            enc,
            traps,
        })
    };
    let mut rev = state
        .devices
        .inv
        .meta("cfg_rev")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut origin = state.devices.inv.meta("cfg_origin").unwrap_or_default();
    // Erste Kopplung: ein Knoten mit Geräten beginnt bei Stand 1, ein leerer neuer Knoten
    // bleibt bei 0 und übernimmt dadurch die Konfiguration des Partners.
    if cfg.is_some() && rev == 0 && !state.devices.export_config().0.is_empty() {
        rev = 1;
        origin = node.clone();
        let _ = state.devices.inv.set_meta("cfg_rev", "1");
        let _ = state.devices.inv.set_meta("cfg_origin", &node);
    }
    let base = state
        .devices
        .inv
        .meta("cfg_base")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let status = PeerStatus {
        enabled: cfg.is_some(),
        node: node.clone(),
        peer_host: cfg.as_ref().map(|c| host_of(&c.url)).unwrap_or_default(),
        trap_mode: cfg.as_ref().map(|c| c.traps),
        cfg_rev: rev,
        cfg_origin: origin.clone(),
        ..Default::default()
    };
    if let Some(c) = &cfg {
        let msg = format!(
            "Active-Active-Redundanz aktiv: Knoten {node}, Partner {} (Traps: {:?})",
            host_of(&c.url),
            c.traps
        );
        tracing::info!("{msg}");
        crate::applog::app(
            crate::applog::Level::Info,
            "system",
            "peer.start",
            &msg,
            None,
        );
    }
    let _ = P.set(Peer {
        cfg,
        node,
        started: now(),
        status: Mutex::new(status),
        seen: Mutex::new(HashMap::new()),
        rev: AtomicU64::new(rev),
        origin: Mutex::new(origin),
        base: AtomicU64::new(base),
        leaving: AtomicBool::new(false),
        client: Mutex::new(None),
        ca_pull: AtomicBool::new(false),
    });
}

fn env_on(name: &str) -> bool {
    crate::appcfg::var(name)
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "on" | "1" | "true" | "ja"
            )
        })
        .unwrap_or(false)
}

/// Haupt- und Nebenversion („1.48“): Konfiguration wird nur zwischen gleichen
/// Ständen abgeglichen, sonst verwirft der ältere Knoten unbekannte Felder.
fn minor_of(v: &str) -> String {
    v.split('.').take(2).collect::<Vec<_>>().join(".")
}

fn warn_cfg(msg: &str) {
    tracing::error!("{msg}");
    crate::applog::app(
        crate::applog::Level::Error,
        "system",
        "peer.config",
        msg,
        None,
    );
}

/// Dauerhafte Knoten-ID (data/peer-node.id), beim ersten Start zufällig erzeugt.
fn node_id(data_dir: &Path) -> String {
    let path = data_dir.join("peer-node.id");
    if let Ok(s) = std::fs::read_to_string(&path) {
        let s = s.trim().to_string();
        if !s.is_empty()
            && s.len() <= 64
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return s;
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let _ = crate::fsutil::atomic_write(&path, id.as_bytes());
    id
}

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or("")
        .to_string()
}

pub fn enabled() -> bool {
    get().map(|p| p.cfg.is_some()).unwrap_or(false)
}

pub fn status() -> Option<PeerStatus> {
    get()
        .filter(|p| p.cfg.is_some())
        .map(|p| p.status.lk().clone())
}

/// Partner aktiv (Lebenszeichen innerhalb DOWN_AFTER, nicht abgemeldet, andere Knoten-ID)?
fn peer_active(st: &PeerStatus, t: i64) -> Option<String> {
    if st.duplicate_node || st.leaving_since.is_some() {
        return None;
    }
    match (st.last_seen, &st.peer_node) {
        (Some(seen), Some(n)) if t - seen <= DOWN_AFTER => Some(n.clone()),
        _ => None,
    }
}

/// FNV-1a (64 Bit): auf beiden Knoten gleich, unabhängig von Rust-Version und Plattform.
fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Zuständiger Knoten für einen Schlüssel (Geräte-ID bzw. Trap-Quelle) bei zwei Knoten.
fn owner_of<'a>(key: &str, a: &'a str, b: &'a str) -> &'a str {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    if fnv1a(key).is_multiple_of(2) {
        lo
    } else {
        hi
    }
}

/// Verschickt dieser Knoten Benachrichtigungen für `key`? Ohne Redundanz oder bei
/// ausgefallenem/abgemeldetem Partner immer ja (im Zweifel lieber doppelt als gar nicht).
pub fn is_owner(key: &str) -> bool {
    let Some(p) = get().filter(|p| p.cfg.is_some()) else {
        return true;
    };
    let st = p.status.lk();
    if st.peer_notify_problem {
        // Partner kann nicht zustellen: lieber doppelt als gar nicht melden
        return true;
    }
    match peer_active(&st, now()) {
        Some(other) => owner_of(key, &p.node, &other) == p.node,
        None => true,
    }
}

/// Trap-Benachrichtigung von dieser Quelle hier verschicken? Bei PEER_TRAPS=local
/// (Geräte senden nur an einen Knoten) immer der empfangende Knoten.
pub fn trap_owner(source: &str) -> bool {
    match get().and_then(|p| p.cfg.as_ref()).map(|c| c.traps) {
        None | Some(TrapMode::Local) => true,
        Some(_) => is_owner(source),
    }
}

/// Prüfung `peer` für die Selbstüberwachung (None ohne Redundanz).
pub fn health_check() -> Option<(&'static str, String, Vec<crate::health::Part>)> {
    use crate::health::part;
    use serde_json::json;
    let p = get().filter(|p| p.cfg.is_some())?;
    let st = p.status.lk().clone();
    let t = now();
    let host = st.peer_host.clone();
    let one = |lvl: &'static str, code: &'static str, vars: serde_json::Value, d: String| {
        Some((lvl, d, vec![part(code, vars)]))
    };
    if st.duplicate_node {
        return one("warn", "peer.duplicate", json!({}), "Partner hat dieselbe Knoten-ID – auf einem Knoten data/peer-node.id löschen und neu starten".into());
    }
    if let Some(since) = st.leaving_since {
        if t - since <= LEAVE_GRACE {
            return one("ok", "peer.leaving", json!({"host": host}), format!("Partner {host} geordnet beendet (Wartung) – dieser Knoten übernimmt alle Benachrichtigungen"));
        }
        let min = (t - since) / 60;
        return one(
            "warn",
            "peer.left",
            json!({"host": host, "min": min}),
            format!("Partner {host} seit {min} min abgemeldet – dieser Knoten arbeitet allein"),
        );
    }
    if let Some(m) = &st.sync_blocked {
        return one("warn", "raw", json!({"t": m}), m.clone());
    }
    if let Some(n) = peer_active(&st, t) {
        let v = st.peer_version.clone().unwrap_or_default();
        let h = st.peer_health.clone().unwrap_or_default();
        let mut d = format!("Partner {host} aktiv (v{v}, {h})");
        let mut parts = vec![part("peer.active", json!({"host": host, "v": v, "h": h}))];
        let _ = n;
        if let Some((at, e)) = &st.last_sync_error {
            if t - at < 900 {
                parts.push(part("peer.sync_error", json!({"e": e})));
                return Some((
                    "warn",
                    format!("{d}; Konfigurationsabgleich gestört: {e}"),
                    parts,
                ));
            }
        }
        if let Some(off) = st.clock_offset_s.filter(|o| o.abs() > 120) {
            d.push_str(&format!("; Uhr des Partners weicht {off:+} s ab"));
            parts.push(part("peer.clock", json!({"off": format!("{off:+}")})));
        }
        return Some(("ok", d, parts));
    }
    let err = st
        .last_error
        .as_ref()
        .map(|(_, e)| format!(": {e}"))
        .unwrap_or_default();
    match st.last_seen {
        None if t - p.started < 2 * DOWN_AFTER => one("ok", "peer.waiting", json!({"host": host}), format!("warte auf Partner {host}")),
        None => one("warn", "peer.never", json!({"host": host, "e": err}), format!("Partner {host} nie erreicht{err} – dieser Knoten arbeitet allein")),
        Some(seen) => one("warn", "peer.down", json!({"host": host, "s": t - seen, "e": err}), format!("Partner {host} ausgefallen, letztes Lebenszeichen vor {} s{err} – dieser Knoten übernimmt alle Benachrichtigungen", t - seen)),
    }
}

// ---------------------------------------------------------------------------
// Signatur und Verschlüsselung
// ---------------------------------------------------------------------------

fn sign(key: &[u8], method: &str, path: &str, ts: i64, node: &str, body: &[u8]) -> Vec<u8> {
    let digest = Sha256::digest(body);
    let mut mac = <Hmac<Sha256> as hmac::digest::KeyInit>::new_from_slice(key).expect("HMAC");
    mac.update(format!("{method}\n{path}\n{ts}\n{node}\n{}", hex(&digest)).as_bytes());
    mac.finalize().into_bytes().to_vec()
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

/// Prüft eine eingehende Anfrage; liefert die Knoten-ID des Absenders.
#[allow(clippy::result_large_err)] // Fehler ist direkt die HTTP-Antwort an den Partner
fn verify(
    p: &Peer,
    method: &str,
    path: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(String, String), Response> {
    let deny = |why: &str| (StatusCode::UNAUTHORIZED, Json(json!({"error": why}))).into_response();
    let Some(cfg) = &p.cfg else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({"error": "Redundanz nicht eingerichtet"})),
        )
            .into_response());
    };
    let h = |n: &str| {
        headers
            .get(n)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_string())
    };
    let (Some(node), Some(ts), Some(sig)) = (h(H_NODE), h(H_TS), h(H_SIG)) else {
        return Err(deny("Signatur fehlt"));
    };
    let ts: i64 = ts.parse().map_err(|_| deny("Zeitstempel ungültig"))?;
    let t = now();
    if (t - ts).abs() > SIG_WINDOW {
        return Err(deny(
            "Zeitstempel außerhalb des Fensters – Uhren der Knoten prüfen (NTP)",
        ));
    }
    let Some(sig_b) = unhex(&sig) else {
        return Err(deny("Signatur ungültig"));
    };
    let digest = Sha256::digest(body);
    let mut mac = <Hmac<Sha256> as hmac::digest::KeyInit>::new_from_slice(&cfg.key).expect("HMAC");
    mac.update(format!("{method}\n{path}\n{ts}\n{node}\n{}", hex(&digest)).as_bytes());
    if mac.verify_slice(&sig_b).is_err() {
        crate::applog::app(
            crate::applog::Level::Warn,
            "security",
            "peer.reject",
            &format!("Partner-Anfrage {path} mit falscher Signatur abgewiesen"),
            None,
        );
        return Err(deny(
            "Signatur falsch – PEER_KEY auf beiden Knoten gleich setzen",
        ));
    }
    {
        let mut seen = p.seen.lk();
        seen.retain(|_, at| t - *at <= SIG_WINDOW);
        if seen.insert(sig.clone(), t).is_some() {
            return Err(deny("Anfrage wiederholt"));
        }
    }
    // Eigene Anfragen, die zurückgespielt werden, nicht annehmen. Der Heartbeat bleibt
    // ausgenommen: er meldet eine doppelt vergebene Knoten-ID als Konfigurationsfehler.
    if node == p.node && path != "/api/peer/heartbeat" {
        return Err(deny("Anfrage trägt die eigene Knoten-ID"));
    }
    Ok((node, sig))
}

/// Signatur einer Antwort: bindet Status und Inhalt an die Signatur der Anfrage, damit
/// niemand auf dem Weg eine Antwort (z. B. „Partner lebt“) fälschen oder wiederverwenden kann.
fn sign_resp(key: &[u8], req_sig: &str, status: u16, body: &[u8]) -> Vec<u8> {
    let digest = Sha256::digest(body);
    let mut mac = <Hmac<Sha256> as hmac::digest::KeyInit>::new_from_slice(key).expect("HMAC");
    mac.update(format!("RESP\n{req_sig}\n{status}\n{}", hex(&digest)).as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn verify_resp(key: &[u8], req_sig: &str, status: u16, sig: Option<&str>, body: &[u8]) -> bool {
    let Some(sig_b) = sig.and_then(|s| unhex(s.trim())) else {
        return false;
    };
    let digest = Sha256::digest(body);
    let mut mac = <Hmac<Sha256> as hmac::digest::KeyInit>::new_from_slice(key).expect("HMAC");
    mac.update(format!("RESP\n{req_sig}\n{status}\n{}", hex(&digest)).as_bytes());
    mac.verify_slice(&sig_b).is_ok()
}

/// Signierte JSON-Antwort an den Partner.
fn signed(p: &Peer, req_sig: &str, status: StatusCode, v: &impl Serialize) -> Response {
    let Some(cfg) = &p.cfg else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let body = serde_json::to_vec(v).unwrap_or_default();
    let sig = hex(&sign_resp(&cfg.key, req_sig, status.as_u16(), &body));
    (
        status,
        [
            ("content-type", "application/json".to_string()),
            (H_SIG, sig),
        ],
        body,
    )
        .into_response()
}

#[allow(deprecated)]
fn seal(enc: &[u8; 32], aad: &str, plain: &[u8]) -> anyhow::Result<String> {
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let ct = Aes256Gcm::new(enc.into())
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|e| anyhow::anyhow!("Verschlüsselung: {e}"))?;
    Ok(format!("{}{}", hex(&nonce), hex(&ct)))
}

#[allow(deprecated)]
fn open(enc: &[u8; 32], aad: &str, sealed: &str) -> anyhow::Result<Vec<u8>> {
    let raw = unhex(sealed.trim()).ok_or_else(|| anyhow::anyhow!("Inhalt nicht lesbar"))?;
    if raw.len() < 28 {
        anyhow::bail!("Inhalt zu kurz");
    }
    let (nonce, ct) = raw.split_at(12);
    Aes256Gcm::new(enc.into())
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ct,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| {
            anyhow::anyhow!("Entschlüsselung fehlgeschlagen – PEER_KEY auf beiden Knoten gleich?")
        })
}

/// PEER_TLS_VERIFY: auto (Standard) | on | off
fn tls_mode() -> String {
    match crate::appcfg::var("PEER_TLS_VERIFY")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "on" | "1" | "true" | "yes" | "ja" | "an" => "on".into(),
        "off" | "0" | "false" | "no" | "nein" | "aus" => "off".into(),
        _ => "auto".into(),
    }
}

/// Soll das TLS-Zertifikat des Partners gegen diese Root geprüft werden?
/// auto: nur wenn der Partner (laut signiertem Heartbeat) ein Zertifikat derselben Root nutzt.
fn verify_root(
    mode: &str,
    trust: Option<(String, String)>,
    peer_root: &str,
    peer_tls: bool,
) -> anyhow::Result<Option<(String, String)>> {
    Ok(match mode {
        "off" => None,
        "on" => Some(trust.ok_or_else(|| {
            anyhow::anyhow!(
                "PEER_TLS_VERIFY=on, aber dieser Knoten hat keine eigene Zertifizierungsstelle"
            )
        })?),
        _ => trust.filter(|(fp, _)| peer_tls && peer_root == fp),
    })
}

fn client(p: &Peer) -> anyhow::Result<(reqwest::Client, bool)> {
    let mode = tls_mode();
    let (peer_root, peer_tls) = {
        let st = p.status.lk();
        (st.peer_ca_root.clone(), st.peer_ca_tls)
    };
    let trust = crate::ca::data_dir().and_then(crate::ca::trust_root);
    let root = verify_root(&mode, trust, &peer_root, peer_tls)?;
    let key = root.as_ref().map(|r| r.0.clone()).unwrap_or_default();
    {
        let mut st = p.status.lk();
        st.tls_verified = root.is_some();
        st.tls_mode = mode;
    }
    let mut g = p.client.lk();
    if let Some((k, c)) = g.as_ref() {
        if *k == key {
            return Ok((c.clone(), root.is_some()));
        }
    }
    let b = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(5))
        .user_agent(concat!("AV-Pilot-Peer/", env!("CARGO_PKG_VERSION")));
    let b = match &root {
        Some((_, pem)) => b.tls_certs_only([reqwest::Certificate::from_pem(pem.as_bytes())
            .map_err(|e| anyhow::anyhow!("Root-Zertifikat unlesbar: {e}"))?]),
        // Authentisierung über HMAC, Inhalte zusätzlich verschlüsselt (siehe Modulkopf)
        None => b.danger_accept_invalid_certs(true),
    };
    let c = b.build().map_err(|e| anyhow::anyhow!("{e}"))?;
    *g = Some((key, c.clone()));
    Ok((c, root.is_some()))
}

/// Fehlertext samt Ursachen (reqwest verschachtelt die TLS-Fehler).
fn err_chain(e: &(dyn std::error::Error + 'static)) -> String {
    let mut out = e.to_string();
    let mut src = e.source();
    while let Some(s) = src {
        let t = s.to_string();
        if !out.contains(&t) {
            out.push_str(": ");
            out.push_str(&t);
        }
        src = s.source();
    }
    out
}

/// Signierte Anfrage an den Partner.
async fn call(
    p: &Peer,
    method: reqwest::Method,
    path: &str,
    body: Vec<u8>,
) -> anyhow::Result<Vec<u8>> {
    let cfg = p
        .cfg
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Redundanz nicht eingerichtet"))?;
    let ts = now();
    let sig = hex(&sign(&cfg.key, method.as_str(), path, ts, &p.node, &body));
    let (client, verified) = client(p)?;
    let resp = client
        .request(method, format!("{}{path}", cfg.url))
        .header(H_NODE, &p.node)
        .header(H_TS, ts.to_string())
        .header(H_SIG, &sig)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|e| {
            let msg = err_chain(&e.without_url());
            if verified && msg.to_ascii_lowercase().contains("certificate") {
                anyhow::anyhow!("{msg} – TLS-Zertifikat des Partners passt nicht zur eigenen CA (Adresse in PEER_URL im App-Zertifikat des Partners? sonst PEER_TLS_VERIFY=off)")
            } else {
                anyhow::anyhow!("{msg}")
            }
        })?;
    let code = resp.status();
    let rsig = resp
        .headers()
        .get(H_SIG)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| anyhow::anyhow!("Antwort nicht lesbar: {}", e.without_url()))?;
    if !code.is_success() {
        let txt = String::from_utf8_lossy(&bytes).to_string();
        let msg = serde_json::from_str::<serde_json::Value>(&txt)
            .ok()
            .and_then(|v| v["error"].as_str().map(String::from))
            .unwrap_or(txt);
        anyhow::bail!(
            "HTTP {}: {}",
            code.as_u16(),
            msg.chars().take(200).collect::<String>()
        );
    }
    if !verify_resp(&cfg.key, &sig, code.as_u16(), rsig.as_deref(), &bytes) {
        anyhow::bail!("Antwort des Partners ohne gültige Signatur (gleiche Version und PEER_KEY auf beiden Knoten? Sonst: Verbindung umgeleitet)");
    }
    Ok(bytes.to_vec())
}

// ---------------------------------------------------------------------------
// Konfigurationsstand (Lamport-Zähler)
// ---------------------------------------------------------------------------

/// (Stand, Herkunft): größerer Stand gewinnt, bei Gleichstand die größere Knoten-ID.
fn newer(a: (u64, &str), b: (u64, &str)) -> bool {
    a.0 > b.0 || (a.0 == b.0 && a.1 > b.1)
}

/// Nach einer lokal gespeicherten Konfigurationsänderung aufrufen.
pub fn bump(inv: &crate::inventory::InventoryDb) {
    let Some(p) = get().filter(|p| p.cfg.is_some()) else {
        return;
    };
    let seen_peer = p.status.lk().peer_rev.unwrap_or(0);
    let rev = p.rev.load(Ordering::SeqCst).max(seen_peer) + 1;
    p.rev.store(rev, Ordering::SeqCst);
    *p.origin.lk() = p.node.clone();
    let _ = inv.set_meta("cfg_rev", &rev.to_string());
    let _ = inv.set_meta("cfg_origin", &p.node);
    let mut st = p.status.lk();
    st.cfg_rev = rev;
    st.cfg_origin = p.node.clone();
}

// ---------------------------------------------------------------------------
// Nachrichten
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Beat {
    node: String,
    version: String,
    health: String,
    rev: u64,
    origin: String,
    leaving: bool,
    time: i64,
    /// Stand des letzten übernommenen Partner-Abgleichs (0 = nie abgeglichen)
    base: u64,
    /// Zahl der Geräte im Inventar
    devices: usize,
    /// Benachrichtigungen hängen (älteste wartet > 10 min): Partner soll mit zustellen
    notify_problem: bool,
    /// eigene CA: Fingerabdruck der Root, Änderungsstand, Zertifikat für HTTPS
    ca_root: String,
    ca_rev: u64,
    ca_tls: bool,
}

fn my_beat(state: &AppState, p: &Peer) -> Beat {
    let checks = crate::health::evaluate(state);
    let (ca_root, ca_rev, ca_tls) = crate::ca::beat_info(&state.data_dir);
    Beat {
        ca_root,
        ca_rev,
        ca_tls,
        node: p.node.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        health: crate::health::overall_pub(&checks).into(),
        rev: p.rev.load(Ordering::SeqCst),
        origin: p.origin.lk().clone(),
        leaving: p.leaving.load(Ordering::SeqCst) || crate::health::shutting_down(),
        time: now(),
        base: p.base.load(Ordering::SeqCst),
        devices: state.devices.export_config().0.len(),
        notify_problem: state
            .devices
            .db
            .quick_stats()
            .0
            .oldest_pending
            .map(|t| now() - t > 600)
            .unwrap_or(false),
    }
}

/// Grund, den Abgleich anzuhalten (None = übernehmen erlaubt).
fn sync_block_reason(
    mine: &str,
    theirs: &str,
    my_base: u64,
    my_devices: usize,
    their_base: u64,
    their_devices: usize,
    adopt: bool,
) -> Option<String> {
    if minor_of(mine) != minor_of(theirs) {
        return Some(format!(
            "Konfigurationsabgleich angehalten: Partner läuft mit v{theirs}, dieser Knoten mit v{mine}. Beide Knoten auf dieselbe Version bringen; bis dahin arbeitet jeder mit seiner eigenen Konfiguration."
        ));
    }
    if !adopt && my_base == 0 && their_base == 0 && my_devices > 0 && their_devices > 0 {
        return Some(format!(
            "Konfigurationsabgleich angehalten: beide Knoten haben eigene Geräte ({my_devices} hier, {their_devices} beim Partner) und wurden noch nie abgeglichen. Auf dem Knoten, dessen Geräte samt Verlauf verworfen werden dürfen, PEER_ADOPT=on setzen (oder dort alle Geräte löschen)."
        ));
    }
    None
}

/// Verarbeitet die Angaben des Partners (aus seinem Heartbeat oder der Antwort darauf).
fn note_peer(p: &Peer, b: &Beat) {
    let t = now();
    let mut st = p.status.lk();
    let was_down = peer_active(&st, t).is_none() && st.last_seen.is_some();
    st.duplicate_node = b.node == p.node;
    st.peer_node = Some(b.node.clone());
    st.peer_version = Some(b.version.clone());
    st.peer_health = Some(b.health.clone());
    st.peer_rev = Some(b.rev);
    st.peer_notify_problem = b.notify_problem;
    st.clock_offset_s = Some(b.time - t);
    st.peer_ca_root = b.ca_root.clone();
    st.peer_ca_rev = b.ca_rev;
    st.peer_ca_tls = b.ca_tls;
    if b.leaving {
        if st.leaving_since.is_none() {
            st.leaving_since = Some(t);
            drop(st);
            crate::applog::app(crate::applog::Level::Info, "system", "peer.leave", "Partner meldet sich ab (geordnetes Beenden) – dieser Knoten übernimmt alle Benachrichtigungen", None);
        }
        return;
    }
    st.leaving_since = None;
    st.last_seen = Some(t);
    if was_down && !st.duplicate_node {
        let msg = format!(
            "Partner {} wieder erreichbar (v{})",
            st.peer_host, b.version
        );
        drop(st);
        crate::applog::app(crate::applog::Level::Info, "system", "peer.up", &msg, None);
    }
}

/// Startet den Partner-Heartbeat (nur mit PEER_URL/PEER_KEY).
pub fn spawn(state: Arc<AppState>) {
    if !enabled() {
        return;
    }
    crate::health::supervise("peer", Some(Duration::from_secs(180)), move || {
        let st = state.clone();
        async move {
            beat_loop(st).await;
            Ok(())
        }
    });
}

async fn beat_loop(state: Arc<AppState>) {
    let Some(p) = get() else { return };
    let mut was_ok: Option<bool> = None;
    loop {
        crate::health::beat("peer");
        let ok = beat_once(&state, p).await;
        if was_ok != Some(ok) && was_ok.is_some() {
            if let (false, Some((_, e))) = (ok, p.status.lk().last_error.clone()) {
                crate::applog::app(
                    crate::applog::Level::Warn,
                    "system",
                    "peer.down",
                    &format!("Partner nicht erreichbar: {e}"),
                    None,
                );
            }
        }
        was_ok = Some(ok);
        tokio::time::sleep(BEAT).await;
    }
}

async fn beat_once(state: &Arc<AppState>, p: &'static Peer) -> bool {
    let mine = my_beat(state, p);
    let body = serde_json::to_vec(&mine).unwrap_or_default();
    let reply = match call(p, reqwest::Method::POST, "/api/peer/heartbeat", body).await {
        Ok(b) => serde_json::from_slice::<Beat>(&b)
            .map_err(|e| anyhow::anyhow!("Antwort nicht lesbar: {e}")),
        Err(e) => Err(e),
    };
    let theirs = match reply {
        Ok(b) => b,
        Err(e) => {
            p.status.lk().last_error = Some((now(), e.to_string()));
            return false;
        }
    };
    note_peer(p, &theirs);
    if theirs.node == p.node {
        return true;
    }
    ca_sync(state, p, &theirs);
    // Konfigurationsabgleich: älterer Stand holt sich den neueren
    let local = (p.rev.load(Ordering::SeqCst), p.origin.lk().clone());
    let adopt = env_on("PEER_ADOPT");
    let want = newer((theirs.rev, &theirs.origin), (local.0, &local.1))
        || (adopt
            && p.base.load(Ordering::SeqCst) == 0
            && theirs.rev > 0
            && (theirs.rev, &theirs.origin) != (local.0, &local.1));
    let blocked = if !want {
        None
    } else {
        sync_block_reason(
            env!("CARGO_PKG_VERSION"),
            &theirs.version,
            p.base.load(Ordering::SeqCst),
            state.devices.export_config().0.len(),
            theirs.base,
            theirs.devices,
            adopt,
        )
    };
    {
        let mut st = p.status.lk();
        if st.sync_blocked != blocked {
            if let Some(m) = &blocked {
                tracing::warn!("{m}");
                crate::applog::app(
                    crate::applog::Level::Warn,
                    "system",
                    "peer.sync_blocked",
                    m,
                    None,
                );
            }
        }
        st.sync_blocked = blocked.clone();
    }
    if want && blocked.is_none() {
        if let Err(e) = pull_config(state, p).await {
            let msg = format!("Konfigurationsabgleich fehlgeschlagen: {e}");
            tracing::warn!("{msg}");
            crate::applog::app(
                crate::applog::Level::Warn,
                "system",
                "peer.sync_fail",
                &msg,
                None,
            );
            p.status.lk().last_sync_error = Some((now(), e.to_string()));
        }
    }
    true
}

/// Öffentliche CA-Daten des Partners holen, wenn er dieselbe Root hat und sich etwas
/// geändert hat (im Hintergrund, höchstens ein Abruf gleichzeitig).
fn ca_sync(state: &Arc<AppState>, p: &'static Peer, theirs: &Beat) {
    let dd = state.data_dir.clone();
    let mine = crate::ca::trust_root(&dd).map(|r| r.0).unwrap_or_default();
    if mine.is_empty() || theirs.ca_root != mine {
        if crate::ca::partner(&dd).is_some() {
            crate::ca::clear_partner(&dd);
        }
        return;
    }
    let have = crate::ca::partner(&dd);
    if have
        .as_ref()
        .is_some_and(|h| h.rev == theirs.ca_rev && h.node == theirs.node)
    {
        return;
    }
    if p.ca_pull.swap(true, Ordering::SeqCst) {
        return;
    }
    let node = theirs.node.clone();
    tokio::spawn(async move {
        let r = async {
            let b = call(p, reqwest::Method::GET, "/api/peer/ca", Vec::new()).await?;
            let v: serde_json::Value = serde_json::from_slice(&b)?;
            tokio::task::spawn_blocking(move || crate::ca::store_partner(&dd, &node, &v)).await??;
            anyhow::Ok(())
        }
        .await;
        if let Err(e) = r {
            tracing::warn!("CA-Daten des Partners nicht übernommen: {e:#}");
        }
        p.ca_pull.store(false, Ordering::SeqCst);
    });
}

/// Signierte Anfrage an den Partner (für ca.rs); Antwort als JSON.
pub async fn call_json(
    method: reqwest::Method,
    path: &str,
    body: &serde_json::Value,
) -> anyhow::Result<serde_json::Value> {
    let p = get().filter(|p| p.cfg.is_some()).ok_or_else(|| {
        anyhow::anyhow!("Active-Active-Redundanz ist nicht eingerichtet (PEER_URL)")
    })?;
    let body = if body.is_null() {
        Vec::new()
    } else {
        serde_json::to_vec(body)?
    };
    let b = call(p, method, path, body).await?;
    Ok(serde_json::from_slice(&b)?)
}

/// CA-Daten des Partners sofort neu holen (nach Ausstellen/Sperren).
pub async fn ca_refresh(state: &Arc<AppState>) {
    let Some(p) = get().filter(|p| p.cfg.is_some()) else {
        return;
    };
    let node = p.status.lk().peer_node.clone().unwrap_or_default();
    if let Ok(v) = call_json(
        reqwest::Method::GET,
        "/api/peer/ca",
        &serde_json::Value::Null,
    )
    .await
    {
        let dd = state.data_dir.clone();
        let _ = tokio::task::spawn_blocking(move || crate::ca::store_partner(&dd, &node, &v)).await;
    }
}

/// Geordnetes Beenden: Partner informieren, damit er sofort alles übernimmt.
pub async fn leave(state: &Arc<AppState>) {
    let Some(p) = get().filter(|p| p.cfg.is_some()) else {
        return;
    };
    p.leaving.store(true, Ordering::SeqCst);
    let body = serde_json::to_vec(&my_beat(state, p)).unwrap_or_default();
    let _ = tokio::time::timeout(
        Duration::from_secs(3),
        call(p, reqwest::Method::POST, "/api/peer/heartbeat", body),
    )
    .await;
}

// ---------------------------------------------------------------------------
// Konfiguration übertragen
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct ConfigEnvelope {
    rev: u64,
    origin: String,
    /// höchster Stand des Empfängers, den diese Konfiguration enthält (Konflikterkennung)
    #[serde(default)]
    base: u64,
    /// AES-256-GCM (AAD "avp-config|<rev>|<origin>") über [`ConfigPayload`]
    data: String,
}

#[derive(Serialize, Deserialize)]
struct ConfigPayload {
    devices: serde_json::Value,
    settings: serde_json::Value,
    /// Geräte- und globale Geheimnisse (Klartext innerhalb der Verschlüsselung)
    secrets: BTreeMap<String, String>,
}

/// IDs globaler Geheimnisse, die mit abgeglichen werden.
fn global_secret_ids() -> [&'static str; 3] {
    [
        crate::trapmail::SMTP_SECRET_ID,
        crate::notify::WEBHOOK_SECRET_ID,
        crate::devices::GLOBAL_TRAP_SECRET_ID,
    ]
}

fn build_config(state: &AppState, p: &Peer, cfg: &Cfg) -> anyhow::Result<ConfigEnvelope> {
    let (devices, settings) = state.devices.export_config();
    let mut secrets = BTreeMap::new();
    let ids: Vec<String> = devices
        .iter()
        .map(|d| d.id.clone())
        .chain(global_secret_ids().iter().map(|s| s.to_string()))
        .collect();
    for id in ids {
        if let Some(s) = crate::vault::device_secret_get(&state.data_dir, &id) {
            secrets.insert(id, s);
        }
    }
    let payload = ConfigPayload {
        devices: serde_json::to_value(&devices)?,
        settings: serde_json::to_value(&settings)?,
        secrets,
    };
    // Stand erst nach dem Export lesen: eine gleichzeitige Änderung erhöht ihn danach
    // erneut, der Partner holt dann einfach noch einmal.
    let rev = p.rev.load(Ordering::SeqCst);
    let origin = p.origin.lk().clone();
    let base = p.base.load(Ordering::SeqCst);
    let data = seal(
        &cfg.enc,
        &format!("avp-config|{rev}|{origin}"),
        &serde_json::to_vec(&payload)?,
    )?;
    Ok(ConfigEnvelope {
        rev,
        origin,
        base,
        data,
    })
}

async fn pull_config(state: &Arc<AppState>, p: &'static Peer) -> anyhow::Result<()> {
    let cfg = p
        .cfg
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Redundanz nicht eingerichtet"))?;
    let resp = call(p, reqwest::Method::GET, "/api/peer/config", Vec::new()).await?;
    let env: ConfigEnvelope =
        serde_json::from_slice(&resp).map_err(|e| anyhow::anyhow!("Antwort nicht lesbar: {e}"))?;
    let local = (p.rev.load(Ordering::SeqCst), p.origin.lk().clone());
    if !newer((env.rev, &env.origin), (local.0, &local.1)) {
        return Ok(());
    }
    let plain = open(
        &cfg.enc,
        &format!("avp-config|{}|{}", env.rev, env.origin),
        &env.data,
    )?;
    let payload: ConfigPayload = serde_json::from_slice(&plain)?;
    let devices: Vec<crate::devices::Device> = serde_json::from_value(payload.devices)?;
    let settings: crate::devices::GlobalSettings = serde_json::from_value(payload.settings)?;
    // eigener Stand, den der Partner noch nicht kannte, geht verloren → Konflikt melden
    let conflict = local.1 == p.node && env.base < local.0;
    let n = devices.len();
    let st2 = state.clone();
    let secrets = payload.secrets;
    tokio::task::spawn_blocking(move || {
        st2.devices
            .apply_remote(devices, settings, &secrets, &global_secret_ids())
    })
    .await??;
    p.rev.store(env.rev, Ordering::SeqCst);
    *p.origin.lk() = env.origin.clone();
    let _ = state.devices.inv.set_meta("cfg_rev", &env.rev.to_string());
    let _ = state.devices.inv.set_meta("cfg_origin", &env.origin);
    p.base.store(env.rev, Ordering::SeqCst);
    let _ = state.devices.inv.set_meta("cfg_base", &env.rev.to_string());
    {
        let mut st = p.status.lk();
        st.cfg_rev = env.rev;
        st.cfg_origin = env.origin.clone();
        st.last_sync = Some(now());
        st.last_sync_error = None;
        st.syncs += 1;
        if conflict {
            st.conflicts += 1;
        }
    }
    if conflict {
        let msg = format!(
            "Konfiguration auf beiden Knoten gleichzeitig geändert – Stand {} des Partners übernommen, eigene Änderungen nach Stand {} verworfen",
            env.rev, env.base
        );
        tracing::warn!("{msg}");
        crate::applog::app(
            crate::applog::Level::Warn,
            "system",
            "peer.conflict",
            &msg,
            None,
        );
    }
    let msg = format!(
        "Konfiguration vom Partner übernommen (Stand {}, {n} Geräte)",
        env.rev
    );
    tracing::info!("{msg}");
    crate::applog::app(
        crate::applog::Level::Info,
        "system",
        "peer.sync",
        &msg,
        None,
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Quittierungen und Traps an den Partner
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct AckMsg {
    akey: String,
    user: String,
    ts: i64,
}

/// Gibt eine lokale Quittierung an den Partner weiter (im Hintergrund).
pub fn forward_ack(akey: String, user: String) {
    let Some(p) = get().filter(|p| p.cfg.is_some()) else {
        return;
    };
    tokio::spawn(async move {
        let body = serde_json::to_vec(&AckMsg {
            akey: akey.clone(),
            user,
            ts: now(),
        })
        .unwrap_or_default();
        // zwei Versuche; schlägt beides fehl, bleibt der Alarm beim Partner offen
        for i in 0..2 {
            match call(p, reqwest::Method::POST, "/api/peer/ack", body.clone()).await {
                Ok(_) => {
                    p.status.lk().acks_sent += 1;
                    return;
                }
                Err(e) if i == 1 => {
                    crate::applog::app(
                        crate::applog::Level::Warn,
                        "system",
                        "peer.ack_fail",
                        &format!("Quittierung {akey} nicht an den Partner übertragen: {e}"),
                        None,
                    );
                }
                Err(_) => tokio::time::sleep(Duration::from_secs(10)).await,
            }
        }
    });
}

#[derive(Serialize, Deserialize)]
struct TrapMsg {
    src: String,
    pkt: String,
}

/// Obergrenze gleichzeitig laufender Trap-Weiterleitungen an den Partner.
const RELAY_MAX_PARALLEL: usize = 8;
static RELAY_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(RELAY_MAX_PARALLEL);

/// Reicht ein empfangenes Trap-Paket an den Partner weiter (PEER_TRAPS=relay).
pub fn relay_trap(pkt: &[u8], src: IpAddr) {
    let Some(p) = get().filter(|p| {
        p.cfg
            .as_ref()
            .map(|c| c.traps == TrapMode::Relay)
            .unwrap_or(false)
    }) else {
        return;
    };
    // nur an einen erreichbaren Partner (sonst stauen sich Aufgaben)
    if peer_active(&p.status.lk(), now()).is_none() {
        return;
    }
    // höchstens RELAY_MAX_PARALLEL Weiterleitungen gleichzeitig; was darüber
    // hinausgeht, entfällt (der Partner empfängt Traps in der Regel selbst)
    let Ok(permit) = RELAY_SLOTS.try_acquire() else {
        return;
    };
    let body = serde_json::to_vec(&TrapMsg {
        src: src.to_string(),
        pkt: hex(pkt),
    })
    .unwrap_or_default();
    tokio::spawn(async move {
        let _permit = permit;
        if call(p, reqwest::Method::POST, "/api/peer/trap", body)
            .await
            .is_ok()
        {
            p.status.lk().traps_relayed += 1;
        }
    });
}

// ---------------------------------------------------------------------------
// Endpunkte (ohne Sitzung, nur mit gültiger Signatur; siehe auth_middleware)
// ---------------------------------------------------------------------------

#[allow(clippy::result_large_err)] // Fehler ist direkt die HTTP-Antwort an den Partner
fn need() -> Result<&'static Peer, Response> {
    get().filter(|p| p.cfg.is_some()).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({"error": "Redundanz nicht eingerichtet"})),
        )
            .into_response()
    })
}

/// `POST /api/peer/heartbeat`
pub async fn api_heartbeat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let rsig = match verify(p, "POST", "/api/peer/heartbeat", &headers, &body) {
        Ok((_, sig)) => sig,
        Err(r) => return r,
    };
    let Ok(b) = serde_json::from_slice::<Beat>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "Inhalt ungültig"})),
        )
            .into_response();
    };
    note_peer(p, &b);
    signed(p, &rsig, StatusCode::OK, &my_beat(&state, p))
}

/// `GET /api/peer/config`
pub async fn api_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let rsig = match verify(p, "GET", "/api/peer/config", &headers, &body) {
        Ok((_, sig)) => sig,
        Err(r) => return r,
    };
    let Some(cfg) = &p.cfg else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match build_config(&state, p, cfg) {
        Ok(env) => signed(p, &rsig, StatusCode::OK, &env),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

/// `POST /api/peer/ack`
pub async fn api_ack(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let rsig = match verify(p, "POST", "/api/peer/ack", &headers, &body) {
        Ok((_, sig)) => sig,
        Err(r) => return r,
    };
    let Ok(m) = serde_json::from_slice::<AckMsg>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "Inhalt ungültig"})),
        )
            .into_response();
    };
    let user: String = m
        .user
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    let akey: String = m.akey.chars().take(512).collect();
    let st = state.clone();
    let (k, u) = (akey.clone(), user.clone());
    let ok = tokio::task::spawn_blocking(move || st.devices.db.alert_ack_key(&k, &u, now()))
        .await
        .unwrap_or(false);
    if ok {
        crate::applog::app(
            crate::applog::Level::Info,
            "monitoring",
            "alert.ack",
            &format!("Alarm {akey} vom Partner quittiert ({user})"),
            Some(&user),
        );
    }
    signed(p, &rsig, StatusCode::OK, &json!({"ok": true, "acked": ok}))
}

/// `POST /api/peer/trap`
pub async fn api_trap(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let rsig = match verify(p, "POST", "/api/peer/trap", &headers, &body) {
        Ok((_, sig)) => sig,
        Err(r) => return r,
    };
    let Some((src, pkt)) = serde_json::from_slice::<TrapMsg>(&body)
        .ok()
        .and_then(|m| Some((m.src.parse::<IpAddr>().ok()?, unhex(&m.pkt)?)))
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "Inhalt ungültig"})),
        )
            .into_response();
    };
    if pkt.len() > 65_535 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "Paket zu groß"})),
        )
            .into_response();
    }
    // weitergereichte Traps werden nicht erneut weitergereicht
    let _ = crate::devices::handle_trap(&state, &pkt, src);
    signed(p, &rsig, StatusCode::OK, &json!({"ok": true}))
}

/// Fehlerantwort an den Partner (signiert, damit der Text beim Partner ankommt).
fn peer_err(p: &Peer, rsig: &str, e: anyhow::Error) -> Response {
    signed(
        p,
        rsig,
        StatusCode::BAD_REQUEST,
        &json!({"error": format!("{e:#}")}),
    )
}

/// `GET /api/peer/ca`: öffentliche CA-Daten dieses Knotens.
pub async fn api_ca_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let rsig = match verify(p, "GET", "/api/peer/ca", &headers, &body) {
        Ok((_, sig)) => sig,
        Err(r) => return r,
    };
    let dd = state.data_dir.clone();
    match tokio::task::spawn_blocking(move || crate::ca::peer_state(&dd)).await {
        Ok(v) => signed(p, &rsig, StatusCode::OK, &v),
        Err(e) => peer_err(p, &rsig, anyhow::anyhow!("{e}")),
    }
}

/// `POST /api/peer/ca/csr`: Schlüssel + CSR für eine Zwischen-CA erzeugen.
pub async fn api_ca_csr(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (node, rsig) = match verify(p, "POST", "/api/peer/ca/csr", &headers, &body) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let name = v["name"].as_str().unwrap_or("").to_string();
    let dd = state.data_dir.clone();
    match tokio::task::spawn_blocking(move || crate::ca::peer_csr(&dd, &name)).await {
        Ok(Ok(csr)) => {
            crate::applog::app(
                crate::applog::Level::Info,
                "security",
                "ca.partner.csr",
                &format!("Partner {node} fordert eine Zwischen-CA an: Schlüssel erzeugt"),
                None,
            );
            signed(
                p,
                &rsig,
                StatusCode::OK,
                &json!({"csr": csr, "node": p.node}),
            )
        }
        Ok(Err(e)) => peer_err(p, &rsig, e),
        Err(e) => peer_err(p, &rsig, anyhow::anyhow!("{e}")),
    }
}

/// `POST /api/peer/ca/install`: vom Partner ausgestellte Zwischen-CA übernehmen.
pub async fn api_ca_install(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (node, rsig) = match verify(p, "POST", "/api/peer/ca/install", &headers, &body) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let b: crate::ca::InstallBody = match serde_json::from_slice(&body) {
        Ok(b) => b,
        Err(e) => return peer_err(p, &rsig, anyhow::anyhow!("Inhalt ungültig: {e}")),
    };
    let dd = state.data_dir.clone();
    let by = b.by.clone();
    match tokio::task::spawn_blocking(move || crate::ca::peer_install(&dd, &b)).await {
        Ok(Ok(m)) => {
            let fp = m
                .intermediate
                .as_ref()
                .map(|c| c.fingerprint.clone())
                .unwrap_or_default();
            crate::applog::app(
                crate::applog::Level::Info,
                "security",
                "ca.partner.install",
                &format!("Zwischen-CA vom Partner {node} übernommen (ausgestellt von {by}); {fp}"),
                None,
            );
            crate::ca::reload_tls(&state).await;
            signed(
                p,
                &rsig,
                StatusCode::OK,
                &json!({"ok": true, "fingerprint": fp}),
            )
        }
        Ok(Err(e)) => peer_err(p, &rsig, e),
        Err(e) => peer_err(p, &rsig, anyhow::anyhow!("{e}")),
    }
}

/// `POST /api/peer/ca/revoke`: Zertifikat dieses Knotens im Auftrag des Partners sperren.
pub async fn api_ca_revoke(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let p = match need() {
        Ok(p) => p,
        Err(r) => return r,
    };
    let (node, rsig) = match verify(p, "POST", "/api/peer/ca/revoke", &headers, &body) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let serial = v["serial"].as_str().unwrap_or("").to_string();
    let reason = v["reason"].as_str().unwrap_or("").to_string();
    let user = format!("{} (Partner)", v["user"].as_str().unwrap_or("?"));
    let dd = state.data_dir.clone();
    let s2 = serial.clone();
    let u2 = user.clone();
    match tokio::task::spawn_blocking(move || crate::ca::revoke(&dd, &s2, &reason, &u2)).await {
        Ok(Ok(i)) => {
            crate::applog::app(
                crate::applog::Level::Info,
                "security",
                "ca.revoke",
                &format!(
                    "{} Serien-Nr. {serial} gesperrt durch {user} über Partner {node}",
                    i.common_name
                ),
                None,
            );
            if i.source == "app" {
                crate::ca::reload_tls(&state).await;
            }
            signed(p, &rsig, StatusCode::OK, &json!({"ok": true}))
        }
        Ok(Err(e)) => peer_err(p, &rsig, e),
        Err(e) => peer_err(p, &rsig, anyhow::anyhow!("{e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_verify_decision() {
        let t = Some(("FP".to_string(), "PEM".to_string()));
        assert!(verify_root("off", t.clone(), "FP", true).unwrap().is_none());
        assert!(verify_root("auto", t.clone(), "FP", true)
            .unwrap()
            .is_some());
        // Partner nutzt kein CA-Zertifikat oder hat eine andere Root → (noch) nicht prüfen
        assert!(verify_root("auto", t.clone(), "FP", false)
            .unwrap()
            .is_none());
        assert!(verify_root("auto", t.clone(), "ANDERE", true)
            .unwrap()
            .is_none());
        assert!(verify_root("auto", None, "FP", true).unwrap().is_none());
        // on erzwingt die Prüfung, ohne eigene CA ist das ein Fehler
        assert!(verify_root("on", t, "", false).unwrap().is_some());
        assert!(verify_root("on", None, "", false).is_err());
    }

    #[test]
    fn owner_is_stable_and_splits() {
        let (a, b) = ("node-a", "node-b");
        let mut on_a = 0;
        for i in 0..200 {
            let key = format!("dev-{i}");
            // beide Knoten kommen zum selben Ergebnis, egal in welcher Reihenfolge
            assert_eq!(owner_of(&key, a, b), owner_of(&key, b, a));
            if owner_of(&key, a, b) == a {
                on_a += 1;
            }
        }
        assert!(on_a > 60 && on_a < 140, "ungleiche Verteilung: {on_a}");
        // FNV-1a-Referenzwert: unabhängig von Plattform/Version
        assert_eq!(fnv1a("a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn newer_ordering() {
        assert!(newer((5, "a"), (4, "z")));
        assert!(newer((5, "b"), (5, "a")));
        assert!(!newer((5, "a"), (5, "a")));
        assert!(!newer((4, "z"), (5, "a")));
    }

    #[test]
    fn seal_roundtrip_and_aad() {
        let k = [7u8; 32];
        let s = seal(&k, "avp-config|3|x", b"geheim").unwrap();
        assert!(!s.contains("geheim"));
        assert_eq!(open(&k, "avp-config|3|x", &s).unwrap(), b"geheim");
        // anderer Stand/Herkunft → nicht lesbar (kein Vertauschen alter Stände)
        assert!(open(&k, "avp-config|4|x", &s).is_err());
        assert!(open(&[8u8; 32], "avp-config|3|x", &s).is_err());
    }

    fn test_peer(key: &str) -> Peer {
        Peer {
            cfg: Some(Cfg {
                url: "https://127.0.0.1:1".into(),
                key: key.as_bytes().to_vec(),
                enc: [0; 32],
                traps: TrapMode::Local,
            }),
            node: "me".into(),
            started: now(),
            status: Mutex::new(PeerStatus::default()),
            seen: Mutex::new(HashMap::new()),
            rev: AtomicU64::new(0),
            origin: Mutex::new(String::new()),
            base: AtomicU64::new(0),
            leaving: AtomicBool::new(false),
            client: Mutex::new(None),
            ca_pull: AtomicBool::new(false),
        }
    }

    fn headers(node: &str, ts: i64, sig: &[u8]) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(H_NODE, node.parse().unwrap());
        h.insert(H_TS, ts.to_string().parse().unwrap());
        h.insert(H_SIG, hex(sig).parse().unwrap());
        h
    }

    #[test]
    fn signature_checks() {
        let key = "0123456789abcdef0123456789abcdef";
        let p = test_peer(key);
        let t = now();
        let body = br#"{"x":1}"#;
        let sig = sign(key.as_bytes(), "POST", "/api/peer/ack", t, "other", body);
        assert_eq!(
            verify(
                &p,
                "POST",
                "/api/peer/ack",
                &headers("other", t, &sig),
                body
            )
            .ok()
            .map(|x| x.0)
            .as_deref(),
            Some("other")
        );
        // Wiederholung abgewiesen
        assert!(verify(
            &p,
            "POST",
            "/api/peer/ack",
            &headers("other", t, &sig),
            body
        )
        .is_err());
        // anderer Pfad, anderer Inhalt, falscher Schlüssel, alte Zeit
        let sig2 = sign(key.as_bytes(), "POST", "/api/peer/ack", t, "other", body);
        assert!(verify(
            &p,
            "POST",
            "/api/peer/trap",
            &headers("other", t, &sig2),
            body
        )
        .is_err());
        let sig3 = sign(
            key.as_bytes(),
            "POST",
            "/api/peer/ack",
            t + 1,
            "other",
            body,
        );
        assert!(verify(
            &p,
            "POST",
            "/api/peer/ack",
            &headers("other", t + 1, &sig3),
            b"{}"
        )
        .is_err());
        let sig4 = sign(
            b"falscher-schluessel-falscher-schluessel",
            "POST",
            "/api/peer/ack",
            t,
            "other",
            body,
        );
        assert!(verify(
            &p,
            "POST",
            "/api/peer/ack",
            &headers("other", t, &sig4),
            body
        )
        .is_err());
        let old = t - SIG_WINDOW - 5;
        let sig5 = sign(key.as_bytes(), "POST", "/api/peer/ack", old, "other", body);
        assert!(verify(
            &p,
            "POST",
            "/api/peer/ack",
            &headers("other", old, &sig5),
            body
        )
        .is_err());
        // Knoten-ID ist Teil der Signatur
        let sig6 = sign(
            key.as_bytes(),
            "POST",
            "/api/peer/ack",
            t + 2,
            "other",
            body,
        );
        assert!(verify(
            &p,
            "POST",
            "/api/peer/ack",
            &headers("evil", t + 2, &sig6),
            body
        )
        .is_err());
    }

    #[test]
    fn peer_activity_rules() {
        let t = now();
        let mut st = PeerStatus {
            last_seen: Some(t - 10),
            peer_node: Some("b".into()),
            ..Default::default()
        };
        assert_eq!(peer_active(&st, t).as_deref(), Some("b"));
        st.last_seen = Some(t - DOWN_AFTER - 1);
        assert!(peer_active(&st, t).is_none());
        st.last_seen = Some(t);
        st.leaving_since = Some(t);
        assert!(peer_active(&st, t).is_none());
        st.leaving_since = None;
        st.duplicate_node = true;
        assert!(peer_active(&st, t).is_none());
    }

    #[test]
    fn response_signature_checks() {
        let key = b"0123456789abcdef0123456789abcdef";
        let body = br#"{"ok":true}"#;
        let sig = hex(&sign_resp(key, "reqsig", 200, body));
        assert!(verify_resp(key, "reqsig", 200, Some(&sig), body));
        // fehlende Signatur, andere Anfrage, anderer Status, veränderter Inhalt, falscher Schlüssel
        assert!(!verify_resp(key, "reqsig", 200, None, body));
        assert!(!verify_resp(key, "andere", 200, Some(&sig), body));
        assert!(!verify_resp(key, "reqsig", 500, Some(&sig), body));
        assert!(!verify_resp(
            key,
            "reqsig",
            200,
            Some(&sig),
            br#"{"ok":false}"#
        ));
        assert!(!verify_resp(
            b"falscher-schluessel-falscher-schluessel",
            "reqsig",
            200,
            Some(&sig),
            body
        ));
    }

    #[test]
    fn sync_guard_blocks_risky_merges() {
        // gleiche Version, einer leer → Abgleich erlaubt
        assert!(sync_block_reason("1.48.2", "1.48.1", 0, 5, 0, 0, false).is_none());
        // andere Minor-Version → angehalten
        assert!(sync_block_reason("1.49.0", "1.48.1", 3, 5, 3, 5, false)
            .unwrap()
            .contains("v1.48.1"));
        // beide befüllt, nie abgeglichen → angehalten, außer PEER_ADOPT
        assert!(sync_block_reason("1.49.0", "1.49.0", 0, 5, 0, 7, false)
            .unwrap()
            .contains("PEER_ADOPT"));
        assert!(sync_block_reason("1.49.0", "1.49.0", 0, 5, 0, 7, true).is_none());
        // schon einmal abgeglichen → normaler Abgleich
        assert!(sync_block_reason("1.49.0", "1.49.0", 4, 5, 4, 7, false).is_none());
    }
}
