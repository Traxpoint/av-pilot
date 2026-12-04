//! Geräte-Inventar für die Überwachung: entdeckte Geräte (Discovery/SNMP/mDNS) werden
//! in `data/devices/devices.json` (0600) gespeichert, in einem Baum (Gruppen) angezeigt
//! und optional per SNMP abgefragt. Zusätzlich: SNMP-Trap-Empfänger (UDP).
//!
//! Sicherheit:
//! - Nur Admins (wie die Discovery).
//! - Geheimnisse (Community, v3-Passwörter, Geräte-Login) liegen ausschließlich
//!   verschlüsselt in `data/devices/secrets.json` (vault::device_secret_*); die API
//!   liefert nur `has_*`-Flags, Eingabefelder sind write-only.
//! - Keine Geheimnisse in Logs/Audit; Traps werden ohne Community gespeichert.
//! - Trap-Empfänger: Größen-/Ratenbegrenzung, Informs nur bei verifiziertem Absender.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use axum::extract::{Path as AxPath, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::av::{AvStandard, Evidence};
use crate::snmp::{self, AuthProto, Credentials, PrivProto, V3Creds};
use crate::state::AppState;

const MAX_DEVICES: usize = 4096;
const MAX_TRAPS: usize = 1000;
const TRAP_RATE_PER_SRC: u32 = 20; // pro Sekunde
const TRAP_RATE_GLOBAL: u32 = 500;
const POLL_TICK: Duration = Duration::from_secs(10);
const POLL_CONCURRENCY: usize = 16;
const GLOBAL_TRAP_SECRET_ID: &str = "_trap";

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Datenmodell
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SnmpVersion {
    V1,
    #[default]
    V2c,
    V3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SnmpSettings {
    pub enabled: bool,
    pub version: SnmpVersion,
    pub port: u16,
    pub v3_user: String,
    pub auth: AuthProto,
    pub privp: PrivProto,
    pub context: String,
    /// Abfrageintervall in Sekunden (0 = keine automatische Abfrage)
    pub poll_interval: u32,
}

impl Default for SnmpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            version: SnmpVersion::V2c,
            port: 161,
            v3_user: String::new(),
            auth: AuthProto::Sha256,
            privp: PrivProto::Aes,
            context: String::new(),
            poll_interval: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AccessSettings {
    /// Benutzername für SSH/Telnet/Web des Geräts
    pub username: String,
    /// bevorzugtes Protokoll (ssh, telnet, rdp, vnc, http, https)
    pub protocol: String,
    pub port: Option<u16>,
    /// Weboberfläche (http/https-URL)
    pub web_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MonitorSettings {
    /// TCP-Erreichbarkeitsprüfung (Port), zusätzlich zu SNMP
    pub tcp_port: Option<u16>,
    /// Traps dieses Geräts hervorheben/zählen
    pub traps: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServiceHit {
    pub port: u16,
    pub banner: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub host: String,
    /// Gruppe/Ordnerpfad im Baum, z. B. "Halle 1/FOH" (leer = „Ohne Gruppe“)
    pub group: String,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub location: Option<String>,
    pub notes: String,
    /// Schnittstelle des Controllers (Multi-LAN, SO_BINDTODEVICE)
    pub interface: Option<String>,
    /// automatisch erkannte Hinweise (Discovery, SNMP, mDNS, OUI)
    pub evidence: Vec<Evidence>,
    /// manuell hinzugefügte bzw. ausgeschlossene Standards
    pub standards_manual: Vec<AvStandard>,
    pub standards_excluded: Vec<AvStandard>,
    pub services: Vec<ServiceHit>,
    pub mdns_names: Vec<String>,
    pub sap_sessions: Vec<String>,
    pub sys_descr: Option<String>,
    pub sys_object_id: Option<String>,
    pub sys_name: Option<String>,
    pub snmp: SnmpSettings,
    pub access: AccessSettings,
    pub monitor: MonitorSettings,
    pub created: i64,
    pub updated: i64,
    pub last_seen: Option<i64>,
}

impl Device {
    /// Effektive Standards: (automatisch ∪ manuell) − ausgeschlossen.
    pub fn standards(&self) -> Vec<AvStandard> {
        let mut s = crate::av::standards_of(&self.evidence);
        for m in &self.standards_manual {
            if !s.contains(m) {
                s.push(*m);
            }
        }
        s.retain(|x| !self.standards_excluded.contains(x));
        s.sort();
        s
    }

    fn add_evidence(&mut self, ev: impl IntoIterator<Item = Evidence>) {
        for e in ev {
            if !self.evidence.contains(&e) && self.evidence.len() < 64 {
                self.evidence.push(e);
            }
        }
        self.evidence.sort();
    }

    fn snmp_address(&self) -> Option<SocketAddr> {
        let ip: IpAddr = self.host.parse().ok()?;
        Some(SocketAddr::new(ip, if self.snmp.port == 0 { 161 } else { self.snmp.port }))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct DeviceSecrets {
    community: Option<String>,
    auth_pass: Option<String>,
    priv_pass: Option<String>,
    login_password: Option<String>,
}

impl DeviceSecrets {
    fn load(data_dir: &Path, id: &str) -> Self {
        crate::vault::device_secret_get(data_dir, id)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    fn save(&self, data_dir: &Path, id: &str) -> std::io::Result<()> {
        let empty = self.community.is_none() && self.auth_pass.is_none() && self.priv_pass.is_none() && self.login_password.is_none();
        if empty {
            crate::vault::device_secret_set(data_dir, id, None)
        } else {
            let text = serde_json::to_string(self).map_err(std::io::Error::other)?;
            crate::vault::device_secret_set(data_dir, id, Some(&text))
        }
    }
}

/// SNMP-Zugangsdaten eines Geräts (aus Einstellungen + Geheimnissen).
fn device_creds(d: &Device, s: &DeviceSecrets) -> Option<Credentials> {
    match d.snmp.version {
        SnmpVersion::V1 => s.community.clone().map(Credentials::V1),
        SnmpVersion::V2c => s.community.clone().map(Credentials::V2c),
        SnmpVersion::V3 => {
            if d.snmp.v3_user.is_empty() {
                return None;
            }
            Some(Credentials::V3(V3Creds {
                user: d.snmp.v3_user.clone(),
                auth: d.snmp.auth,
                auth_pass: s.auth_pass.clone().unwrap_or_default(),
                privp: if d.snmp.auth == AuthProto::None { PrivProto::None } else { d.snmp.privp },
                priv_pass: s.priv_pass.clone().unwrap_or_default(),
                context: d.snmp.context.clone(),
            }))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GlobalSettings {
    /// Traps ohne passende Community / v3-Authentifizierung trotzdem speichern
    pub accept_unverified_traps: bool,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct DeviceStore {
    devices: Vec<Device>,
    settings: GlobalSettings,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct DeviceStatus {
    /// up | down | unknown
    pub state: String,
    pub checked_at: i64,
    pub error: Option<String>,
    pub uptime: Option<String>,
    pub ifs_up: Option<u32>,
    pub ifs_down: Option<u32>,
    pub tcp_ok: Option<bool>,
    pub snmp_ok: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrapRecord {
    pub id: u64,
    pub ts: i64,
    pub source: String,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub verified: bool,
    pub version: String,
    pub kind: String,
    pub trap_oid: String,
    pub trap_name: Option<String>,
    pub uptime: Option<String>,
    pub user: Option<String>,
    pub varbinds: Vec<(String, String)>,
}

#[derive(Default)]
struct TrapLog {
    records: VecDeque<TrapRecord>,
    next_id: u64,
    dropped_unverified: u64,
    dropped_rate: u64,
    rejected: u64,
    last_dropped_source: Option<String>,
}

#[derive(Default)]
struct RateLimiter {
    window: Option<Instant>,
    global: u32,
    per_src: HashMap<IpAddr, u32>,
}

impl RateLimiter {
    fn allow(&mut self, ip: IpAddr) -> bool {
        let now = Instant::now();
        if self.window.map(|w| now.duration_since(w) >= Duration::from_secs(1)).unwrap_or(true) {
            self.window = Some(now);
            self.global = 0;
            self.per_src.clear();
        }
        self.global += 1;
        let c = self.per_src.entry(ip).or_insert(0);
        *c += 1;
        self.global <= TRAP_RATE_GLOBAL && *c <= TRAP_RATE_PER_SRC
    }
}

/// Laufzeitzustand des Inventars (Teil von AppState).
pub struct Devices {
    dir: PathBuf,
    store: RwLock<DeviceStore>,
    status: Mutex<HashMap<String, DeviceStatus>>,
    last_poll: Mutex<HashMap<String, Instant>>,
    traps: Mutex<TrapLog>,
    rate: Mutex<RateLimiter>,
    /// Trap-Empfänger: Adressen, auf denen gelauscht wird (oder Fehlermeldung)
    pub trap_listeners: Mutex<Vec<String>>,
    pub trap_error: Mutex<Option<String>>,
}

impl Devices {
    pub fn load(data_dir: &Path) -> Self {
        let dir = data_dir.join("devices");
        let store: DeviceStore = fs::read_to_string(dir.join("devices.json"))
            .ok()
            .and_then(|c| serde_json::from_str(&c).ok())
            .unwrap_or_default();
        let mut log = TrapLog::default();
        if let Ok(text) = fs::read_to_string(dir.join("traps.jsonl")) {
            for line in text.lines() {
                if let Ok(r) = serde_json::from_str::<TrapRecord>(line) {
                    log.next_id = log.next_id.max(r.id + 1);
                    log.records.push_back(r);
                    if log.records.len() > MAX_TRAPS {
                        log.records.pop_front();
                    }
                }
            }
        }
        Self {
            dir,
            store: RwLock::new(store),
            status: Mutex::new(HashMap::new()),
            last_poll: Mutex::new(HashMap::new()),
            traps: Mutex::new(log),
            rate: Mutex::new(RateLimiter::default()),
            trap_listeners: Mutex::new(Vec::new()),
            trap_error: Mutex::new(None),
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let json = {
            let st = self.store.read().unwrap();
            serde_json::to_string_pretty(&*st).map_err(std::io::Error::other)?
        };
        fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join("devices.json.tmp");
        let path = self.dir.join("devices.json");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    fn get(&self, id: &str) -> Option<Device> {
        self.store.read().unwrap().devices.iter().find(|d| d.id == id).cloned()
    }

    fn settings(&self) -> GlobalSettings {
        self.store.read().unwrap().settings.clone()
    }

    fn append_trap(&self, rec: TrapRecord) {
        let path = self.dir.join("traps.jsonl");
        let mut log = self.traps.lock().unwrap();
        log.records.push_back(rec.clone());
        let rotate = log.records.len() > MAX_TRAPS;
        if rotate {
            log.records.pop_front();
        }
        let _ = fs::create_dir_all(&self.dir);
        // Datei gelegentlich auf den Speicherstand kürzen, sonst anhängen
        let res = if rotate && rec.id % 100 == 0 {
            let text: String = log.records.iter().filter_map(|r| serde_json::to_string(r).ok()).map(|l| l + "\n").collect();
            fs::write(&path, text)
        } else {
            serde_json::to_string(&rec)
                .map_err(std::io::Error::other)
                .and_then(|l| fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all((l + "\n").as_bytes())))
        };
        if let Err(e) = res {
            tracing::warn!("Trap-Log schreiben fehlgeschlagen: {e}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
    }
}

/// Host → Geräte-ID aller Geräte (für „bereits im Inventar“ in der Discovery).
pub fn list_hosts(state: &AppState) -> HashMap<String, String> {
    state.devices.store.read().unwrap().devices.iter().map(|d| (d.host.clone(), d.id.clone())).collect()
}

// ---------------------------------------------------------------------------
// Polling
// ---------------------------------------------------------------------------

async fn tcp_check(ip: IpAddr, port: u16, iface: Option<&str>) -> bool {
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    };
    let Ok(sock) = sock else { return false };
    if let Some(dev) = iface {
        if sock.bind_device(Some(dev.as_bytes())).is_err() {
            return false;
        }
    }
    matches!(tokio::time::timeout(Duration::from_secs(2), sock.connect(SocketAddr::new(ip, port))).await, Ok(Ok(_)))
}

/// Fragt ein Gerät ab (SNMP-Systemgruppe + Schnittstellenstatus, optional TCP).
pub async fn poll_device(state: &Arc<AppState>, id: &str) -> Result<DeviceStatus, ApiError> {
    let dev = state.devices.get(id).ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let secrets = DeviceSecrets::load(&state.data_dir, id);
    let mut st = DeviceStatus { state: "unknown".into(), checked_at: now(), ..Default::default() };
    let ip: Option<IpAddr> = dev.host.parse().ok();
    if let (Some(ip), Some(port)) = (ip, dev.monitor.tcp_port) {
        st.tcp_ok = Some(tcp_check(ip, port, dev.interface.as_deref()).await);
    }
    let mut sys = None;
    if dev.snmp.enabled {
        match (dev.snmp_address(), device_creds(&dev, &secrets)) {
            (Some(addr), Some(creds)) => {
                let opts = snmp::ClientOpts { iface: dev.interface.clone(), ..Default::default() };
                match snmp::get_sysinfo(addr, &creds, &opts).await {
                    Ok(si) => {
                        st.snmp_ok = Some(true);
                        st.uptime = si.uptime.map(snmp::format_ticks);
                        if let Ok(ifs) = snmp::walk(addr, &creds, snmp::OID_IF_OPER_STATUS, 256, &opts).await {
                            let up = ifs.iter().filter(|(_, v)| *v == snmp::Value::Int(1)).count() as u32;
                            let down = ifs.iter().filter(|(_, v)| *v == snmp::Value::Int(2)).count() as u32;
                            st.ifs_up = Some(up);
                            st.ifs_down = Some(down);
                        }
                        sys = Some(si);
                    }
                    Err(e) => {
                        st.snmp_ok = Some(false);
                        st.error = Some(format!("{e:#}"));
                    }
                }
            }
            (None, _) => st.error = Some("SNMP benötigt eine IP-Adresse als Host".into()),
            (_, None) => st.error = Some("SNMP-Zugangsdaten fehlen".into()),
        }
    }
    let ok = st.snmp_ok.unwrap_or(false) || st.tcp_ok.unwrap_or(false);
    let failed = st.snmp_ok == Some(false) || st.tcp_ok == Some(false);
    st.state = if ok { "up" } else if failed { "down" } else { "unknown" }.into();
    // Systemdaten übernehmen (persistiert, verbessert die Klassifizierung)
    if let Some(si) = sys {
        {
            let mut store = state.devices.store.write().unwrap();
            if let Some(d) = store.devices.iter_mut().find(|d| d.id == id) {
                d.sys_descr = si.descr.clone().or(d.sys_descr.take());
                d.sys_object_id = si.object_id.clone().or(d.sys_object_id.take());
                d.sys_name = si.name.clone().or(d.sys_name.take());
                if d.location.as_deref().unwrap_or("").is_empty() {
                    d.location = si.location.clone().filter(|s| !s.is_empty());
                }
                d.add_evidence(crate::av::snmp_hints(si.descr.as_deref(), si.object_id.as_deref()));
                d.last_seen = Some(now());
            }
        }
        let _ = state.devices.save();
    } else if ok {
        let mut store = state.devices.store.write().unwrap();
        if let Some(d) = store.devices.iter_mut().find(|d| d.id == id) {
            d.last_seen = Some(now());
        }
    }
    state.devices.status.lock().unwrap().insert(id.to_string(), st.clone());
    state.devices.last_poll.lock().unwrap().insert(id.to_string(), Instant::now());
    Ok(st)
}

/// Hintergrund-Abfrage aller Geräte mit Intervall > 0.
pub fn spawn_poller(state: Arc<AppState>) {
    tokio::spawn(async move {
        let sem = Arc::new(tokio::sync::Semaphore::new(POLL_CONCURRENCY));
        loop {
            tokio::time::sleep(POLL_TICK).await;
            let due: Vec<String> = {
                let store = state.devices.store.read().unwrap();
                let last = state.devices.last_poll.lock().unwrap();
                store
                    .devices
                    .iter()
                    .filter(|d| (d.snmp.enabled || d.monitor.tcp_port.is_some()) && d.snmp.poll_interval > 0)
                    .filter(|d| {
                        let iv = Duration::from_secs(d.snmp.poll_interval.max(30) as u64);
                        last.get(&d.id).map(|t| t.elapsed() >= iv).unwrap_or(true)
                    })
                    .map(|d| d.id.clone())
                    .collect()
            };
            for id in due {
                let st = state.clone();
                let sem = sem.clone();
                // als „in Arbeit“ markieren, damit langsame Geräte nicht doppelt laufen
                state.devices.last_poll.lock().unwrap().insert(id.clone(), Instant::now());
                tokio::spawn(async move {
                    let _p = sem.acquire().await;
                    let _ = poll_device(&st, &id).await;
                });
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Trap-Empfänger
// ---------------------------------------------------------------------------

/// Lauscht auf SNMP-Traps/Informs (UDP) und legt sie im Trap-Log ab.
pub async fn serve_traps(state: Arc<AppState>, addr: SocketAddr) -> anyhow::Result<()> {
    let sock = tokio::net::UdpSocket::bind(addr).await?;
    state.devices.trap_listeners.lock().unwrap().push(addr.to_string());
    tracing::info!("SNMP-Trap-Empfänger lauscht auf udp/{addr}");
    let mut buf = vec![0u8; 65535];
    loop {
        let (n, from) = match sock.recv_from(&mut buf).await {
            Ok(x) => x,
            Err(e) => {
                tracing::warn!("Trap-Empfang: {e}");
                continue;
            }
        };
        if let Some(resp) = handle_trap(&state, &buf[..n], from.ip()) {
            let _ = sock.send_to(&resp, from).await;
        }
    }
}

/// Verarbeitet ein Trap-Paket; liefert ggf. die Inform-Bestätigung.
fn handle_trap(state: &AppState, pkt: &[u8], src: IpAddr) -> Option<Vec<u8>> {
    let devs = &state.devices;
    if !snmp::plausible_source(src) {
        return None;
    }
    if !devs.rate.lock().unwrap().allow(src) {
        let mut log = devs.traps.lock().unwrap();
        log.dropped_rate += 1;
        return None;
    }
    let src_s = src.to_string();
    // Geräte mit dieser Adresse
    let candidates: Vec<Device> = devs.store.read().unwrap().devices.iter().filter(|d| d.host == src_s).cloned().collect();
    let data_dir = state.data_dir.clone();
    let cands = candidates.clone();
    let lookup = move |user: &str| -> Option<V3Creds> {
        cands.iter().filter(|d| d.snmp.version == SnmpVersion::V3 && d.snmp.v3_user == user).find_map(|d| {
            match device_creds(d, &DeviceSecrets::load(&data_dir, &d.id)) {
                Some(Credentials::V3(c)) => Some(c),
                _ => None,
            }
        })
    };
    let parsed = match snmp::parse_trap(pkt, &lookup) {
        Ok(p) => p,
        Err(_) => {
            let mut log = devs.traps.lock().unwrap();
            log.rejected += 1;
            log.last_dropped_source = Some(src_s);
            return None;
        }
    };
    let verified = if let Some(comm) = &parsed.community {
        let matches = |c: &Option<String>| c.as_deref().map(|s| ct_eq(s.as_bytes(), comm)).unwrap_or(false);
        candidates.iter().any(|d| matches(&DeviceSecrets::load(&state.data_dir, &d.id).community))
            || matches(&DeviceSecrets::load(&state.data_dir, GLOBAL_TRAP_SECRET_ID).community)
    } else {
        parsed.v3_verified
    };
    if !verified && !devs.settings().accept_unverified_traps {
        let mut log = devs.traps.lock().unwrap();
        log.dropped_unverified += 1;
        log.last_dropped_source = Some(src_s);
        return None;
    }
    let dev = candidates.first();
    let info = parsed.info;
    let id = {
        let mut log = devs.traps.lock().unwrap();
        let id = log.next_id;
        log.next_id += 1;
        id
    };
    devs.append_trap(TrapRecord {
        id,
        ts: now(),
        source: src_s,
        device_id: dev.map(|d| d.id.clone()),
        device_name: dev.map(|d| d.name.clone()),
        verified,
        version: info.version.into(),
        kind: info.kind.into(),
        trap_oid: info.trap_oid,
        trap_name: info.trap_name,
        uptime: info.uptime.map(snmp::format_ticks),
        user: info.user,
        varbinds: info.varbinds,
    });
    if let Some(d) = dev {
        let mut store = devs.store.write().unwrap();
        if let Some(x) = store.devices.iter_mut().find(|x| x.id == d.id) {
            x.last_seen = Some(now());
        }
    }
    // Informs nur verifizierten Absendern bestätigen (kein Reflektor für Fremde)
    if verified {
        parsed.response
    } else {
        None
    }
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ---------------------------------------------------------------------------
// API (nur Admins)
// ---------------------------------------------------------------------------

/// Gerät für die API (ohne Geheimnisse, mit Flags und Status).
fn device_json(state: &AppState, d: &Device) -> serde_json::Value {
    let s = DeviceSecrets::load(&state.data_dir, &d.id);
    let status = state.devices.status.lock().unwrap().get(&d.id).cloned();
    let mut v = serde_json::to_value(d).unwrap_or_default();
    v["standards"] = json!(d.standards());
    v["has_community"] = json!(s.community.is_some());
    v["has_auth_pass"] = json!(s.auth_pass.is_some());
    v["has_priv_pass"] = json!(s.priv_pass.is_some());
    v["has_login_password"] = json!(s.login_password.is_some());
    v["status"] = json!(status);
    v
}

pub async fn list_devices(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let devices: Vec<serde_json::Value> = {
        let store = state.devices.store.read().unwrap();
        store.devices.iter().map(|d| device_json(&state, d)).collect()
    };
    let settings = state.devices.settings();
    let has_trap_community = DeviceSecrets::load(&state.data_dir, GLOBAL_TRAP_SECRET_ID).community.is_some();
    Ok(Json(json!({
        "devices": devices,
        "settings": settings,
        "has_trap_community": has_trap_community,
        "trap_listeners": *state.devices.trap_listeners.lock().unwrap(),
        "trap_error": *state.devices.trap_error.lock().unwrap(),
    })))
}

/// Eingabe für Anlegen/Bearbeiten. Geheimnisfelder: None = unverändert,
/// "" = löschen, sonst setzen.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DeviceInput {
    pub name: Option<String>,
    pub host: Option<String>,
    pub group: Option<String>,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub interface: Option<String>,
    pub standards_manual: Option<Vec<AvStandard>>,
    pub standards_excluded: Option<Vec<AvStandard>>,
    pub snmp: Option<SnmpSettings>,
    pub access: Option<AccessSettings>,
    pub monitor: Option<MonitorSettings>,
    // Discovery-Übernahme
    pub evidence: Option<Vec<Evidence>>,
    pub services: Option<Vec<ServiceHit>>,
    pub mdns_names: Option<Vec<String>>,
    pub sap_sessions: Option<Vec<String>>,
    pub sys_descr: Option<String>,
    pub sys_object_id: Option<String>,
    pub sys_name: Option<String>,
    // Geheimnisse (write-only)
    pub community: Option<String>,
    pub auth_pass: Option<String>,
    pub priv_pass: Option<String>,
    pub login_password: Option<String>,
}

fn clip(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string()
}

fn opt_clip(s: Option<String>, n: usize) -> Option<String> {
    s.map(|x| clip(&x, n)).filter(|x| !x.is_empty())
}

fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && (h.parse::<IpAddr>().is_ok() || h.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)))
}

/// Eingabe auf ein Gerät anwenden (mit Validierung) und Geheimnisse aktualisieren.
fn apply_input(d: &mut Device, inp: DeviceInput, secrets: &mut DeviceSecrets) -> Result<(), ApiError> {
    if let Some(v) = inp.name {
        d.name = clip(&v, 120);
    }
    if let Some(v) = inp.host {
        let h = clip(&v, 253);
        if !valid_host(&h) {
            return Err(ApiError::bad_request("Ungültiger Host"));
        }
        d.host = h;
    }
    if let Some(v) = inp.group {
        // Pfad normalisieren: "a / b//c" → "a/b/c"
        d.group = v.split('/').map(|p| clip(p, 60)).filter(|p| !p.is_empty()).take(8).collect::<Vec<_>>().join("/");
    }
    if let Some(v) = inp.mac {
        let m = clip(&v, 17).to_ascii_lowercase().replace('-', ":");
        if !m.is_empty() && !(m.len() == 17 && m.split(':').all(|p| p.len() == 2 && u8::from_str_radix(p, 16).is_ok())) {
            return Err(ApiError::bad_request("Ungültige MAC-Adresse"));
        }
        d.mac = if m.is_empty() { None } else { Some(m) };
        if let Some((vendor, std)) = d.mac.as_deref().and_then(crate::av::oui_vendor) {
            if d.vendor.is_none() {
                d.vendor = Some(vendor.to_string());
            }
            if let Some(s) = std {
                d.add_evidence([Evidence { standard: s, source: format!("MAC-OUI ({vendor})") }]);
            }
        }
    }
    if inp.vendor.is_some() {
        d.vendor = opt_clip(inp.vendor, 80);
    }
    if inp.model.is_some() {
        d.model = opt_clip(inp.model, 80);
    }
    if inp.location.is_some() {
        d.location = opt_clip(inp.location, 120);
    }
    if let Some(v) = inp.notes {
        d.notes = v.chars().take(4000).collect();
    }
    if let Some(v) = inp.interface {
        let v = clip(&v, 32);
        if !v.is_empty() && !crate::netif::exists(&v) {
            return Err(ApiError::bad_request(format!("Unbekannte Schnittstelle: {v}")));
        }
        d.interface = if v.is_empty() { None } else { Some(v) };
    }
    if let Some(v) = inp.standards_manual {
        d.standards_manual = v.into_iter().take(16).collect();
    }
    if let Some(v) = inp.standards_excluded {
        d.standards_excluded = v.into_iter().take(16).collect();
    }
    if let Some(mut s) = inp.snmp {
        s.v3_user = clip(&s.v3_user, 32);
        s.context = clip(&s.context, 32);
        if s.port == 0 {
            s.port = 161;
        }
        if s.poll_interval != 0 {
            s.poll_interval = s.poll_interval.clamp(30, 86400);
        }
        if s.auth == AuthProto::None {
            s.privp = PrivProto::None;
        }
        d.snmp = s;
    }
    if let Some(mut a) = inp.access {
        a.username = clip(&a.username, 64);
        a.protocol = clip(&a.protocol, 8).to_ascii_lowercase();
        a.web_url = clip(&a.web_url, 300);
        if !a.web_url.is_empty() && !(a.web_url.starts_with("http://") || a.web_url.starts_with("https://")) {
            return Err(ApiError::bad_request("Web-URL muss mit http:// oder https:// beginnen"));
        }
        d.access = a;
    }
    if let Some(m) = inp.monitor {
        d.monitor = m;
    }
    if let Some(ev) = inp.evidence {
        d.add_evidence(ev.into_iter().map(|e| Evidence { standard: e.standard, source: clip(&e.source, 120) }));
    }
    if let Some(sv) = inp.services {
        for s in sv.into_iter().take(32) {
            if let Some(x) = d.services.iter_mut().find(|x| x.port == s.port) {
                x.banner = opt_clip(s.banner, 120).or(x.banner.take());
            } else if d.services.len() < 32 {
                d.services.push(ServiceHit { port: s.port, banner: opt_clip(s.banner, 120) });
            }
        }
        d.services.sort_by_key(|s| s.port);
    }
    for (src, dst) in [(inp.mdns_names, &mut d.mdns_names), (inp.sap_sessions, &mut d.sap_sessions)] {
        if let Some(list) = src {
            for n in list {
                let n = clip(&n, 120);
                if !n.is_empty() && !dst.contains(&n) && dst.len() < 32 {
                    dst.push(n);
                }
            }
        }
    }
    if inp.sys_descr.is_some() {
        d.sys_descr = opt_clip(inp.sys_descr, 512);
    }
    if inp.sys_object_id.is_some() {
        d.sys_object_id = opt_clip(inp.sys_object_id, 128);
    }
    if inp.sys_name.is_some() {
        d.sys_name = opt_clip(inp.sys_name, 120);
    }
    if d.sys_descr.is_some() || d.sys_object_id.is_some() {
        let ev = crate::av::snmp_hints(d.sys_descr.as_deref(), d.sys_object_id.as_deref());
        d.add_evidence(ev);
    }
    // Geheimnisse: None = unverändert, "" = löschen
    for (src, dst, max) in [
        (inp.community, &mut secrets.community, 64usize),
        (inp.auth_pass, &mut secrets.auth_pass, 128),
        (inp.priv_pass, &mut secrets.priv_pass, 128),
        (inp.login_password, &mut secrets.login_password, 256),
    ] {
        if let Some(v) = src {
            if v.chars().count() > max {
                return Err(ApiError::bad_request(format!("Geheimnis zu lang (max. {max} Zeichen)")));
            }
            *dst = if v.is_empty() { None } else { Some(v) };
        }
    }
    if d.name.is_empty() {
        d.name = d.sys_name.clone().or_else(|| d.mdns_names.first().cloned()).unwrap_or_else(|| d.host.clone());
    }
    // SNMP-Zugangsdaten prüfen, wenn aktiviert
    if d.snmp.enabled {
        if let Some(c) = device_creds(d, secrets) {
            c.validate().map_err(|e| ApiError::bad_request(e.to_string()))?;
        }
    }
    d.updated = now();
    Ok(())
}

pub async fn create_device(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<DeviceInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut d = Device { id: uuid::Uuid::new_v4().to_string(), created: now(), ..Default::default() };
    let mut secrets = DeviceSecrets::default();
    apply_input(&mut d, inp, &mut secrets)?;
    if d.host.is_empty() {
        return Err(ApiError::bad_request("Host fehlt"));
    }
    {
        let mut store = state.devices.store.write().unwrap();
        if store.devices.len() >= MAX_DEVICES {
            return Err(ApiError::bad_request("Zu viele Geräte"));
        }
        store.devices.push(d.clone());
    }
    secrets.save(&state.data_dir, &d.id).map_err(|e| ApiError::internal(e.into()))?;
    state.devices.save().map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(&state, &headers, "device.create", &format!("{} ({})", d.name, d.host));
    Ok(Json(device_json(&state, &d)))
}

pub async fn update_device(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(inp): Json<DeviceInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut d = state.devices.get(&id).ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let mut secrets = DeviceSecrets::load(&state.data_dir, &id);
    let secrets_touched = inp.community.is_some() || inp.auth_pass.is_some() || inp.priv_pass.is_some() || inp.login_password.is_some();
    apply_input(&mut d, inp, &mut secrets)?;
    {
        let mut store = state.devices.store.write().unwrap();
        if let Some(x) = store.devices.iter_mut().find(|x| x.id == id) {
            *x = d.clone();
        }
    }
    if secrets_touched {
        secrets.save(&state.data_dir, &id).map_err(|e| ApiError::internal(e.into()))?;
    }
    state.devices.save().map_err(|e| ApiError::internal(e.into()))?;
    let extra = if secrets_touched { " [Zugangsdaten geändert]" } else { "" };
    crate::api::audit_pub(&state, &headers, "device.update", &format!("{} ({}){extra}", d.name, d.host));
    Ok(Json(device_json(&state, &d)))
}

pub async fn delete_device(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let removed = {
        let mut store = state.devices.store.write().unwrap();
        let pos = store.devices.iter().position(|d| d.id == id).ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
        store.devices.remove(pos)
    };
    let _ = crate::vault::device_secret_set(&state.data_dir, &id, None);
    state.devices.status.lock().unwrap().remove(&id);
    state.devices.save().map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(&state, &headers, "device.delete", &format!("{} ({})", removed.name, removed.host));
    Ok(Json(json!({"ok": true})))
}

/// Übernahme aus der Discovery: pro Host zusammenführen (bestehende Geräte gleicher
/// Adresse werden ergänzt statt doppelt angelegt).
pub async fn import_devices(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(items): Json<Vec<DeviceInput>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    if items.len() > 1024 {
        return Err(ApiError::bad_request("Zu viele Einträge"));
    }
    let (mut created, mut updated) = (0, 0);
    for inp in items {
        let host = inp.host.clone().map(|h| clip(&h, 253)).unwrap_or_default();
        if !valid_host(&host) {
            continue;
        }
        let existing = state.devices.store.read().unwrap().devices.iter().find(|d| d.host == host).cloned();
        let is_new = existing.is_none();
        let mut d = existing.unwrap_or_else(|| Device { id: uuid::Uuid::new_v4().to_string(), created: now(), ..Default::default() });
        let mut secrets = DeviceSecrets::load(&state.data_dir, &d.id);
        // Bei bestehenden Geräten Namen/Gruppe/SNMP-Einstellungen des Benutzers behalten
        let mut inp = inp;
        if !is_new {
            inp.name = None;
            inp.group = None;
            if d.snmp.enabled {
                inp.snmp = None;
                inp.community = None;
                inp.auth_pass = None;
                inp.priv_pass = None;
            }
        }
        let touched = inp.community.is_some() || inp.auth_pass.is_some() || inp.priv_pass.is_some();
        if apply_input(&mut d, inp, &mut secrets).is_err() {
            continue;
        }
        d.last_seen = Some(now());
        {
            let mut store = state.devices.store.write().unwrap();
            if is_new {
                if store.devices.len() >= MAX_DEVICES {
                    break;
                }
                store.devices.push(d.clone());
                created += 1;
            } else if let Some(x) = store.devices.iter_mut().find(|x| x.id == d.id) {
                *x = d.clone();
                updated += 1;
            }
        }
        if touched {
            let _ = secrets.save(&state.data_dir, &d.id);
        }
    }
    state.devices.save().map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(&state, &headers, "device.import", &format!("{created} neu, {updated} aktualisiert"));
    Ok(Json(json!({"created": created, "updated": updated})))
}

pub async fn poll_device_now(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let st = poll_device(&state, &id).await?;
    let d = state.devices.get(&id).ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let mut v = device_json(&state, &d);
    v["status"] = json!(st);
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct TrapQuery {
    pub limit: Option<usize>,
    pub device: Option<String>,
}

pub async fn list_traps(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<TrapQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let limit = q.limit.unwrap_or(200).min(MAX_TRAPS);
    let log = state.devices.traps.lock().unwrap();
    let traps: Vec<&TrapRecord> = log
        .records
        .iter()
        .rev()
        .filter(|r| q.device.as_ref().map(|d| r.device_id.as_ref() == Some(d)).unwrap_or(true))
        .take(limit)
        .collect();
    Ok(Json(json!({
        "traps": traps,
        "dropped_unverified": log.dropped_unverified,
        "dropped_rate": log.dropped_rate,
        "rejected": log.rejected,
        "last_dropped_source": log.last_dropped_source,
        "listeners": *state.devices.trap_listeners.lock().unwrap(),
        "error": *state.devices.trap_error.lock().unwrap(),
    })))
}

pub async fn clear_traps(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    {
        let mut log = state.devices.traps.lock().unwrap();
        log.records.clear();
        log.dropped_unverified = 0;
        log.dropped_rate = 0;
        log.rejected = 0;
        log.last_dropped_source = None;
    }
    let _ = fs::write(state.devices.dir.join("traps.jsonl"), "");
    crate::api::audit_pub(&state, &headers, "snmp.traps.clear", "");
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct SettingsInput {
    pub accept_unverified_traps: Option<bool>,
    /// globale Trap-Community (write-only; "" = löschen)
    pub trap_community: Option<String>,
}

pub async fn update_settings(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<SettingsInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    if let Some(a) = inp.accept_unverified_traps {
        state.devices.store.write().unwrap().settings.accept_unverified_traps = a;
    }
    if let Some(c) = inp.trap_community {
        if c.len() > 64 {
            return Err(ApiError::bad_request("Community zu lang (max. 64 Zeichen)"));
        }
        let s = DeviceSecrets { community: if c.is_empty() { None } else { Some(c) }, ..Default::default() };
        s.save(&state.data_dir, GLOBAL_TRAP_SECRET_ID).map_err(|e| ApiError::internal(e.into()))?;
    }
    state.devices.save().map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(&state, &headers, "snmp.settings", "Trap-Einstellungen geändert");
    Ok(Json(json!({"ok": true, "settings": state.devices.settings()})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> (Arc<AppState>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("devices-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        (AppState::load(dir.clone()).unwrap(), dir)
    }

    fn v2c_trap(community: &str) -> Vec<u8> {
        // v2c-Trap linkUp (vorkodiert über den SNMP-Testhelfer nicht öffentlich → hier minimal von Hand)
        fn tlv(t: u8, c: &[u8]) -> Vec<u8> {
            let mut v = vec![t, c.len() as u8];
            v.extend_from_slice(c);
            v
        }
        let oid_trap = [0x2b, 6, 1, 6, 3, 1, 1, 4, 1, 0];
        let oid_linkup = [0x2b, 6, 1, 6, 3, 1, 1, 5, 4];
        let vb = tlv(0x30, &[tlv(0x06, &oid_trap), tlv(0x06, &oid_linkup)].concat());
        let pdu = tlv(0xA7, &[tlv(0x02, &[1]), tlv(0x02, &[0]), tlv(0x02, &[0]), tlv(0x30, &vb)].concat());
        tlv(0x30, &[tlv(0x02, &[1]), tlv(0x04, community.as_bytes()), pdu].concat())
    }

    #[test]
    fn trap_verification_and_storage() {
        let (state, dir) = test_state();
        let mut d = Device { id: "dev1".into(), name: "Stagebox".into(), host: "10.1.2.3".into(), ..Default::default() };
        let mut s = DeviceSecrets::default();
        assert!(apply_input(&mut d, DeviceInput { community: Some("geheim".into()), ..Default::default() }, &mut s).is_ok());
        s.save(&state.data_dir, "dev1").unwrap();
        state.devices.store.write().unwrap().devices.push(d);
        let src: IpAddr = "10.1.2.3".parse().unwrap();
        // falsche Community → verworfen (Standard: nur verifizierte)
        assert!(handle_trap(&state, &v2c_trap("public"), src).is_none());
        assert_eq!(state.devices.traps.lock().unwrap().records.len(), 0);
        assert_eq!(state.devices.traps.lock().unwrap().dropped_unverified, 1);
        // richtige Community → gespeichert und dem Gerät zugeordnet
        handle_trap(&state, &v2c_trap("geheim"), src);
        {
            let log = state.devices.traps.lock().unwrap();
            assert_eq!(log.records.len(), 1);
            let r = &log.records[0];
            assert!(r.verified);
            assert_eq!(r.device_name.as_deref(), Some("Stagebox"));
            assert_eq!(r.trap_name.as_deref(), Some("linkUp"));
        }
        // Community steht weder im Trap-Log noch in devices.json
        let raw = std::fs::read_to_string(dir.join("devices").join("traps.jsonl")).unwrap();
        assert!(!raw.contains("geheim"));
        state.devices.save().unwrap();
        let raw = std::fs::read_to_string(dir.join("devices").join("devices.json")).unwrap();
        assert!(!raw.contains("geheim"));
        // Ratenbegrenzung
        for _ in 0..50 {
            handle_trap(&state, &v2c_trap("geheim"), src);
        }
        assert!(state.devices.traps.lock().unwrap().dropped_rate > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn standards_manual_and_excluded() {
        let mut d = Device::default();
        d.add_evidence([Evidence { standard: AvStandard::Dante, source: "mDNS".into() }]);
        d.standards_manual = vec![AvStandard::Aes67];
        assert_eq!(d.standards(), vec![AvStandard::Dante, AvStandard::Aes67]);
        d.standards_excluded = vec![AvStandard::Dante];
        assert_eq!(d.standards(), vec![AvStandard::Aes67]);
    }

    #[test]
    fn input_validation() {
        let mut d = Device::default();
        let mut s = DeviceSecrets::default();
        assert!(apply_input(&mut d, DeviceInput { host: Some("bad host;rm".into()), ..Default::default() }, &mut s).is_err());
        assert!(apply_input(&mut d, DeviceInput { mac: Some("zz:00".into()), ..Default::default() }, &mut s).is_err());
        apply_input(
            &mut d,
            DeviceInput { host: Some("10.0.0.1".into()), group: Some(" Halle 1 // FOH ".into()), mac: Some("00-1D-C1-AA-BB-CC".into()), ..Default::default() },
            &mut s,
        )
        .ok()
        .expect("gültige Eingabe");
        assert_eq!(d.group, "Halle 1/FOH");
        assert_eq!(d.vendor.as_deref(), Some("Audinate"));
        assert!(d.standards().contains(&AvStandard::Dante));
        // v3 mit zu kurzem Passwort wird abgelehnt
        let snmp = SnmpSettings { enabled: true, version: SnmpVersion::V3, v3_user: "mon".into(), ..Default::default() };
        let r = apply_input(&mut d, DeviceInput { snmp: Some(snmp), auth_pass: Some("kurz".into()), priv_pass: Some("auchkurz".into()), ..Default::default() }, &mut s);
        assert!(r.is_err());
    }
}
