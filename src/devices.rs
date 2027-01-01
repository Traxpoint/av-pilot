//! Geräte-Inventar für die Überwachung: entdeckte Geräte (Discovery/SNMP/mDNS) werden
//! in der SQLite-Datenbank `data/devices/inventory.db` (0600, siehe `inventory.rs`;
//! bis v1.37 `devices.json`) gespeichert, in einem Baum (Gruppen) angezeigt
//! und optional per SNMP abgefragt. Zusätzlich: SNMP-Trap-Empfänger (UDP).
//!
//! Sicherheit:
//! - Nur Admins (wie die Discovery).
//! - Geheimnisse (Community, v3-Passwörter, Geräte-Login) liegen ausschließlich
//!   verschlüsselt in `data/devices/secrets.json` (vault::device_secret_*); die API
//!   liefert nur `has_*`-Flags, Eingabefelder sind write-only.
//! - Keine Geheimnisse in Logs/Audit; Traps werden ohne Community gespeichert.
//! - Trap-Empfänger: Größen-/Ratenbegrenzung, Informs nur bei verifiziertem Absender.
//!
//! Periodisch erfasste Daten (Abfrageergebnisse, Traps) liegen in der
//! SQLite-Datenbank `data/monitoring.db` (siehe `monitoring.rs`).

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{HashMap, HashSet};
use std::fs;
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

/// Feste Obergrenze für das Geräte-Inventar (Entscheidung des Inhabers 2026-12-17, nach der
/// Lastmessung: ab ~1000–2000 SNMP-Geräten werden Align/Oberfläche knapp). Absichtlich NICHT
/// konfigurierbar (keine Umgebungsvariable, keine Admin-Einstellung). Gilt für jedes neue Gerät
/// (manuell, Discovery-Übernahme/Import, Demo-Szenarien). Bestehende Inventare über der Grenze
/// (Altbestand, Wiederherstellung, Partner-Abgleich) werden nie gekürzt: dann sind nur neue
/// Geräte gesperrt, bis die Anzahl wieder unter der Grenze liegt.
pub const MAX_DEVICES: usize = 500;
/// Fehlercode, wenn die Obergrenze erreicht ist (Frontend: err.device_limit)
pub const ERR_DEVICE_LIMIT: &str = "device_limit";
const MAX_TRAPS: usize = 1000; // max. Einträge pro API-Abfrage
const TRAP_RATE_PER_SRC: u32 = 20; // pro Sekunde
const TRAP_RATE_GLOBAL: u32 = 500;
const POLL_TICK: Duration = Duration::from_secs(5);
const POLL_CONCURRENCY: usize = 16;
/// Höchstdauer einer einzelnen Geräteabfrage (alle SNMP-Walks zusammen)
const POLL_MAX: Duration = Duration::from_secs(120);
pub const GLOBAL_TRAP_SECRET_ID: &str = "_trap";

/// Freie Plätze bis zur festen Obergrenze (0, wenn sie erreicht oder überschritten ist)
pub fn room_left(count: usize) -> usize {
    MAX_DEVICES.saturating_sub(count)
}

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
    /// Intervall der Gruppe bzw. globales Standard-Intervall verwenden (alerts.rs)
    pub poll_inherit: bool,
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
            poll_inherit: false,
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
    /// Wartungsmodus: bis zu diesem Zeitpunkt (Unix-Zeit) keine Alarme
    pub mute_until: Option<i64>,
    /// Hersteller-API abfragen (Crestron CIP, SVSI-API, AMX ICSP, Lightware LW3);
    /// None = automatisch (an, sobald eine Plattform erkannt ist)
    pub vendor_api: Option<bool>,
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
    /// Streams zum Ansehen (SAP/SDP, NMOS, ONVIF, NDI, von Hand; siehe streams.rs)
    pub streams: Vec<crate::streams::Stream>,
    /// Lichtsteuerung aus der Discovery (sACN-Quelle/Universen, Art-Net-Knoten/Ports)
    pub lighting: Vec<String>,
    /// Hersteller-Daten (Crestron/AMX/Matrox/Lightware): Modell, Firmware, Rolle …
    pub platform: Option<crate::platforms::PlatformInfo>,
    /// Versionen/Varianten der Standards aus der Discovery (NDI 5, Milan, IS-05 v1.1 …)
    pub variants: Vec<crate::avvar::Variant>,
    pub sys_descr: Option<String>,
    pub sys_object_id: Option<String>,
    pub sys_name: Option<String>,
    pub snmp: SnmpSettings,
    pub access: AccessSettings,
    pub monitor: MonitorSettings,
    /// Gerätetyp für Alarm-Vorlagen (leer = automatisch, siehe alerts::auto_kind)
    pub kind: String,
    /// Hersteller-API für Multi-Exec (Art, Port, TLS; leer = automatisch)
    pub api: crate::devapi::ApiSettings,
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
        Some(SocketAddr::new(
            ip,
            if self.snmp.port == 0 {
                161
            } else {
                self.snmp.port
            },
        ))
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

/// Login-Passwort des Gerätezugangs (Firmware-Installationen fwjobs.rs, Geräte-APIs devapi.rs).
pub fn login_password(data_dir: &Path, id: &str) -> Option<String> {
    DeviceSecrets::load(data_dir, id).login_password
}

impl DeviceSecrets {
    fn load(data_dir: &Path, id: &str) -> Self {
        crate::vault::device_secret_get(data_dir, id)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    fn save(&self, data_dir: &Path, id: &str) -> std::io::Result<()> {
        let empty = self.community.is_none()
            && self.auth_pass.is_none()
            && self.priv_pass.is_none()
            && self.login_password.is_none();
        if empty {
            crate::vault::device_secret_set(data_dir, id, None)
        } else {
            let text = serde_json::to_string(self).map_err(std::io::Error::other)?;
            crate::vault::device_secret_set(data_dir, id, Some(&text))
        }
    }
}

/// API-Einstellungen (und optional Anmeldedaten) eines Geräts speichern.
/// `password`: None = unverändert, Some("") = löschen.
pub fn set_device_api(
    state: &AppState,
    id: &str,
    api: crate::devapi::ApiSettings,
    username: Option<String>,
    password: Option<String>,
) -> Result<Device, ApiError> {
    let d = {
        let mut store = state.devices.store.wr();
        let d = store
            .devices
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
        d.api = api;
        if let Some(u) = username {
            d.access.username = clip(&u, 64);
        }
        d.updated = now();
        d.clone()
    };
    if let Some(p) = password {
        let mut s = DeviceSecrets::load(&state.data_dir, id);
        s.login_password = (!p.is_empty()).then_some(p);
        s.save(&state.data_dir, id)
            .map_err(|e| ApiError::internal(e.into()))?;
    }
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok(d)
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
                privp: if d.snmp.auth == AuthProto::None {
                    PrivProto::None
                } else {
                    d.snmp.privp
                },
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
    /// E-Mail-Benachrichtigung bei Traps (SMTP-Passwort im Tresor)
    pub mail: crate::trapmail::MailSettings,
    /// Schwellwerte, Alarme und Abfrageintervalle
    pub alerts: crate::alerts::AlertSettings,
    /// zusätzliche Alarmkanäle (Webhook, Syslog) und Wiederholung
    pub notify: crate::notify::NotifySettings,
    /// eigene AV-Standards (Name, Merkmale; siehe customstd.rs)
    pub custom_standards: Vec<crate::customstd::CustomStandard>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct DeviceStore {
    pub(crate) devices: Vec<Device>,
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
    /// Hersteller-API (CIP/SVSI/ICSP/LW3) antwortet
    pub api_ok: Option<bool>,
    /// Nur Erreichbarkeit geprüft (Gerät ohne eigene Überwachung): antwortet auf TCP
    pub reach_ok: Option<bool>,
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

/// Zähler des Trap-Empfängers (die Traps selbst liegen in der Monitoring-Datenbank)
#[derive(Default)]
struct TrapLog {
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
        if self
            .window
            .map(|w| now.duration_since(w) >= Duration::from_secs(1))
            .unwrap_or(true)
        {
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
    pub(crate) store: RwLock<DeviceStore>,
    status: Mutex<HashMap<String, DeviceStatus>>,
    last_poll: Mutex<HashMap<String, Instant>>,
    traps: Mutex<TrapLog>,
    rate: Mutex<RateLimiter>,
    /// Trap-Empfänger: Adressen, auf denen gelauscht wird (oder Fehlermeldung)
    pub trap_listeners: Mutex<Vec<String>>,
    pub trap_error: Mutex<Option<String>>,
    /// SQLite-Datenbank für Abfrageverlauf und Traps
    pub db: crate::monitoring::MonitorDb,
    /// Aufbewahrungsfristen der Monitoring-Daten
    pub retention: crate::monitoring::Retention,
    /// Trap-Mails: Drosselung und letzter Versand/Fehler
    pub mail: Mutex<crate::trapmail::MailState>,
    /// Alarm-Auswertung (Entprellung, Mail-Drosselung)
    pub alerts: Mutex<crate::alerts::Engine>,
    /// Messwert-Collector je Gerät (Zählerstände, aktuelle Werte)
    pub metrics: Mutex<HashMap<String, crate::metrics::DevState>>,
    /// Geräte-Inventar und Einstellungen (SQLite, seit v1.38.0)
    pub inv: crate::inventory::InventoryDb,
}

/// Lädt das Inventar aus SQLite; übernimmt beim ersten Start einmalig `devices.json`.
///
/// Eine nicht lesbare `devices.json` wird nie überschrieben, sondern als
/// `devices.json.unlesbar-<Zeit>` zur Seite gelegt und laut gemeldet.
fn load_inventory(dir: &Path, inv: &crate::inventory::InventoryDb) -> DeviceStore {
    let json_path = dir.join("devices.json");
    if inv.in_memory() {
        // Notbetrieb: letzte JSON-Sicherung bzw. migrierte Datei lesen, nichts umbenennen
        for p in [json_path.clone(), dir.join("devices.json.migriert")] {
            if let Some(st) = fs::read_to_string(&p)
                .ok()
                .and_then(|c| serde_json::from_str::<DeviceStore>(&c).ok())
            {
                let _ = inv.save_with(|| (st.devices.clone(), Some(st.settings.clone())));
                return st;
            }
        }
        return DeviceStore::default();
    }
    if inv.meta("migrated_json").is_none() {
        match fs::read_to_string(&json_path) {
            Ok(text) => match serde_json::from_str::<DeviceStore>(&text) {
                Ok(st) => match inv.save_with(|| (st.devices.clone(), Some(st.settings.clone()))) {
                    Ok(_) => {
                        let _ = inv.set_meta("migrated_json", &now().to_string());
                        let _ = fs::rename(&json_path, dir.join("devices.json.migriert"));
                        let msg = format!("Geräteliste aus devices.json übernommen ({} Geräte) – Datei als devices.json.migriert aufbewahrt", st.devices.len());
                        tracing::info!("{msg}");
                        crate::applog::app(
                            crate::applog::Level::Info,
                            "monitoring",
                            "inventory.migrate",
                            &msg,
                            None,
                        );
                    }
                    Err(e) => tracing::error!(
                        "Übernahme von devices.json fehlgeschlagen: {e} – Datei bleibt unverändert"
                    ),
                },
                Err(e) => {
                    let aside = dir.join(format!("devices.json.unlesbar-{}", now()));
                    let _ = fs::rename(&json_path, &aside);
                    let msg = format!(
                        "devices.json nicht lesbar ({e}) – als {} aufbewahrt, nicht überschrieben",
                        aside.file_name().and_then(|n| n.to_str()).unwrap_or("")
                    );
                    tracing::error!("{msg}");
                    crate::applog::app(
                        crate::applog::Level::Error,
                        "monitoring",
                        "inventory.corrupt",
                        &msg,
                        None,
                    );
                    let _ = inv.set_meta("migrated_json", &now().to_string());
                }
            },
            // neue Installation
            Err(_) => {
                let _ = inv.set_meta("migrated_json", "0");
            }
        }
    }
    let loaded = inv.load();
    if !loaded.skipped.is_empty() {
        crate::applog::app(
            crate::applog::Level::Error,
            "monitoring",
            "inventory.corrupt",
            &format!(
                "{} Gerät(e) in der Inventar-Datenbank nicht lesbar und übersprungen: {}",
                loaded.skipped.len(),
                loaded.skipped.join(", ")
            ),
            None,
        );
    }
    DeviceStore {
        devices: loaded.devices,
        settings: loaded.settings.unwrap_or_default(),
    }
}

impl Devices {
    pub fn load(data_dir: &Path) -> Self {
        let dir = data_dir.join("devices");
        let inv = crate::inventory::InventoryDb::open(&dir);
        let mut store = load_inventory(&dir, &inv);
        if store.devices.len() > MAX_DEVICES {
            tracing::warn!(
                "Inventar enthält {} Geräte, mehr als die feste Obergrenze {MAX_DEVICES}: \
                 nichts wird gelöscht, aber neue Geräte sind gesperrt",
                store.devices.len()
            );
        }
        // Alarm-Vorlagen beim ersten Start anlegen
        let seeded = crate::alerts::ensure_defaults(&mut store.settings.alerts)
            | crate::alerts::add_new_templates(&mut store.settings.alerts);
        crate::customstd::install(&store.settings.custom_standards);
        // übernimmt beim ersten Start auch ein altes traps.jsonl
        let db = crate::monitoring::MonitorDb::open(data_dir);
        // letzten bekannten Status wiederherstellen (nur für vorhandene Geräte)
        let status: HashMap<String, DeviceStatus> = db
            .last_status()
            .into_iter()
            .filter(|(id, _)| store.devices.iter().any(|d| &d.id == id))
            .collect();
        let mut engine = crate::alerts::Engine::default();
        engine.restore(&db.list_alerts(true, None, 10_000));
        let me = Self {
            dir,
            store: RwLock::new(store),
            status: Mutex::new(status),
            last_poll: Mutex::new(HashMap::new()),
            traps: Mutex::new(TrapLog::default()),
            rate: Mutex::new(RateLimiter::default()),
            trap_listeners: Mutex::new(Vec::new()),
            trap_error: Mutex::new(None),
            db,
            retention: crate::monitoring::Retention::from_env(),
            mail: Mutex::new(crate::trapmail::MailState::default()),
            alerts: Mutex::new(engine),
            metrics: Mutex::new(HashMap::new()),
            inv,
        };
        if seeded {
            let _ = me.save();
        }
        me
    }

    /// Gerät per ID (Kopie)
    pub fn device(&self, id: &str) -> Option<Device> {
        self.get(id)
    }

    /// alle Gruppenpfade inkl. übergeordneter Ebenen
    /// Zustand laut letzter Prüfung: "up" | "down" | "unknown".
    /// Kopie aller Geräte.
    pub fn all(&self) -> Vec<Device> {
        self.store.rd().devices.clone()
    }

    /// Letzter Prüfstatus eines Geräts (Kopie).
    pub fn status_of(&self, id: &str) -> Option<DeviceStatus> {
        self.status.lk().get(id).cloned()
    }

    pub fn status_online(&self, id: &str) -> String {
        self.status
            .lk()
            .get(id)
            .map(|s| s.state.clone())
            .unwrap_or_else(|| "unknown".into())
    }

    pub fn list_groups(&self) -> Vec<String> {
        let mut set = std::collections::BTreeSet::new();
        for d in &self.store.rd().devices {
            let mut acc = String::new();
            for part in d.group.split('/').filter(|p| !p.is_empty()) {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(part);
                set.insert(acc.clone());
            }
        }
        set.into_iter().collect()
    }

    /// aktuelle Messwerte eines Geräts (Werte, Zeitpunkt, unterstützte MIB-Gruppen)
    pub fn current_metrics(
        &self,
        id: &str,
    ) -> (Vec<crate::metrics::MetricValue>, i64, Vec<&'static str>) {
        self.metrics
            .lk()
            .get(id)
            .map(|m| (m.current.clone(), m.current_at, m.groups.clone()))
            .unwrap_or_default()
    }

    pub fn set_notify_settings(&self, n: crate::notify::NotifySettings) -> std::io::Result<()> {
        self.store.wr().settings.notify = n;
        self.save()
    }

    /// Eigene Standards ersetzen. Geräte werden neu bewertet: Hinweise geänderter bzw.
    /// gelöschter Standards fallen weg, Treffer aus gespeicherten Daten kommen dazu.
    pub fn set_custom_standards(
        &self,
        list: Vec<crate::customstd::CustomStandard>,
    ) -> std::io::Result<()> {
        {
            let mut st = self.store.wr();
            let old = std::mem::take(&mut st.settings.custom_standards);
            let changed: Vec<crate::customstd::CustomStandard> = list
                .iter()
                .filter(|c| !old.iter().any(|o| o == *c))
                .cloned()
                .collect();
            let stale: Vec<String> = old
                .iter()
                .filter(|o| !list.iter().any(|c| c == *o))
                .map(|o| o.id.clone())
                .collect();
            for d in st.devices.iter_mut() {
                d.evidence.retain(|e| {
                    !e.standard
                        .custom_id()
                        .is_some_and(|id| stale.iter().any(|s| s == id.as_str()))
                });
                d.standards_manual.retain(|s| {
                    !s.custom_id()
                        .is_some_and(|id| !list.iter().any(|c| c.id == id.as_str()))
                });
                d.standards_excluded.retain(|s| {
                    !s.custom_id()
                        .is_some_and(|id| !list.iter().any(|c| c.id == id.as_str()))
                });
                let ev = crate::customstd::offline_evidence(d, &changed);
                d.add_evidence(ev);
            }
            crate::customstd::install(&list);
            st.settings.custom_standards = list;
        }
        self.save()
    }

    /// Demo-Szenarien (demo.rs): alle Geräte mit diesem ID-Präfix durch `new` ersetzen.
    /// `new` wird auf den freien Platz bis zur Obergrenze gekürzt (der Aufrufer sieht danach,
    /// welche Geräte wirklich geladen wurden). Liefert die IDs entfernter Geräte
    /// (Status/Messwerte/Alarmzustände sind dann vergessen).
    pub fn demo_replace(
        &self,
        prefix: &str,
        new: &mut Vec<Device>,
    ) -> std::io::Result<Vec<String>> {
        let removed: Vec<String> = {
            let mut st = self.store.wr();
            let removed = st
                .devices
                .iter()
                .filter(|d| d.id.starts_with(prefix))
                .map(|d| d.id.clone())
                .collect();
            st.devices.retain(|d| !d.id.starts_with(prefix));
            new.truncate(room_left(st.devices.len()));
            st.devices.extend(new.iter().cloned());
            removed
        };
        for id in &removed {
            self.status.lk().remove(id);
            self.metrics.lk().remove(id);
            self.last_poll.lk().remove(id);
            self.alerts.lk().forget_device(id);
        }
        self.save()?;
        Ok(removed)
    }

    /// Anzahl Geräte im Inventar
    pub fn count(&self) -> usize {
        self.store.rd().devices.len()
    }

    /// IDs aller Geräte mit diesem Präfix
    pub fn ids_with_prefix(&self, prefix: &str) -> Vec<String> {
        self.store
            .rd()
            .devices
            .iter()
            .filter(|d| d.id.starts_with(prefix))
            .map(|d| d.id.clone())
            .collect()
    }

    /// Status simulierter Geräte setzen (Anzeige sofort nach dem Laden)
    pub fn demo_status(&self, list: Vec<(String, DeviceStatus)>) {
        let mut st = self.status.lk();
        for (id, s) in list {
            st.insert(id, s);
        }
    }

    pub fn set_alert_settings(&self, a: crate::alerts::AlertSettings) -> std::io::Result<()> {
        self.store.wr().settings.alerts = a;
        self.save()
    }

    /// Speichert alle Änderungen am Inventar (transaktional, nur geänderte Geräte).
    /// Eine echte Änderung erhöht den Konfigurationsstand für den Partner-Abgleich.
    pub(crate) fn save(&self) -> std::io::Result<()> {
        if self.save_inner()? {
            crate::peer::bump(&self.inv);
        }
        Ok(())
    }

    fn save_inner(&self) -> std::io::Result<bool> {
        let r = self
            .inv
            .save_with(|| {
                let st = self.store.rd();
                (st.devices.clone(), Some(st.settings.clone()))
            })
            .and_then(|n| {
                let ids: Vec<String> = self
                    .store
                    .rd()
                    .devices
                    .iter()
                    .map(|d| d.id.clone())
                    .collect();
                self.inv.delete_missing(&ids).map(|m| n + m > 0)
            });
        let changed = match r {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("Inventar speichern fehlgeschlagen: {e}");
                return Err(std::io::Error::other(e));
            }
        };
        if self.inv.in_memory() {
            // Notbetrieb: zusätzlich als JSON sichern, damit Änderungen einen Neustart überstehen
            self.save_json_fallback()?;
        }
        Ok(changed)
    }

    /// Konfiguration für den Partner-Abgleich (Geräte ohne Laufzeitwerte, Einstellungen).
    pub fn export_config(&self) -> (Vec<Device>, GlobalSettings) {
        let st = self.store.rd();
        (st.devices.clone(), st.settings.clone())
    }

    /// Übernimmt die Konfiguration des Partners (Active-Active): Geräte, Einstellungen und
    /// Geheimnisse werden ersetzt; `last_seen` bleibt lokal (jeder Knoten misst selbst).
    /// Erhöht den Konfigurationsstand nicht (das übernimmt peer.rs).
    pub fn apply_remote(
        &self,
        mut devices: Vec<Device>,
        settings: GlobalSettings,
        secrets: &std::collections::BTreeMap<String, String>,
        globals: &[&str],
    ) -> anyhow::Result<()> {
        let removed: Vec<String> = {
            let mut st = self.store.wr();
            let local_seen: HashMap<String, Option<i64>> = st
                .devices
                .iter()
                .map(|d| (d.id.clone(), d.last_seen))
                .collect();
            for d in devices.iter_mut() {
                if let Some(seen) = local_seen.get(&d.id) {
                    d.last_seen = *seen;
                }
            }
            let keep: std::collections::HashSet<&str> =
                devices.iter().map(|d| d.id.as_str()).collect();
            let removed = st
                .devices
                .iter()
                .filter(|d| !keep.contains(d.id.as_str()))
                .map(|d| d.id.clone())
                .collect();
            st.devices = devices;
            crate::customstd::install(&settings.custom_standards);
            st.settings = settings;
            removed
        };
        // Geheimnisse spiegeln (fehlt eins beim Partner, wird es auch hier gelöscht)
        let ids: Vec<String> = self
            .store
            .rd()
            .devices
            .iter()
            .map(|d| d.id.clone())
            .chain(globals.iter().map(|g| g.to_string()))
            .collect();
        let data_dir = self
            .dir
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default();
        for id in &ids {
            let want = secrets.get(id).map(|s| s.as_str());
            if crate::vault::device_secret_get(&data_dir, id).as_deref() != want {
                crate::vault::device_secret_set(&data_dir, id, want)?;
            }
        }
        for id in &removed {
            let _ = crate::vault::device_secret_set(&data_dir, id, None);
            self.status.lk().remove(id);
            self.metrics.lk().remove(id);
            self.alerts.lk().forget_device(id);
            self.db.delete_device(id);
        }
        self.save_inner()?;
        Ok(())
    }

    /// Schneller Pfad nach einer Abfrage: nur dieses Gerät vergleichen/schreiben
    /// (`last_seen` allein gedrosselt, siehe inventory::LAST_SEEN_PERSIST).
    fn save_device(&self, id: &str) {
        if self.inv.in_memory() {
            let _ = self.save();
            return;
        }
        let r = self.inv.save_with(|| {
            let st = self.store.rd();
            (
                st.devices.iter().filter(|d| d.id == id).cloned().collect(),
                None,
            )
        });
        if let Err(e) = r {
            tracing::error!("Inventar speichern fehlgeschlagen ({id}): {e}");
        }
    }

    /// Nur im Notbetrieb (Inventar-Datenbank nicht nutzbar): JSON-Sicherung.
    fn save_json_fallback(&self) -> std::io::Result<()> {
        static LOCK: Mutex<()> = Mutex::new(());
        let _g = LOCK.lk();
        let json = {
            let st = self.store.rd();
            serde_json::to_string_pretty(&*st).map_err(std::io::Error::other)?
        };
        fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join("devices.json.tmp");
        let path = self.dir.join("devices.json");
        {
            use std::io::Write;
            let mut f = fs::File::create(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub(crate) fn get(&self, id: &str) -> Option<Device> {
        self.store.rd().devices.iter().find(|d| d.id == id).cloned()
    }

    pub fn settings(&self) -> GlobalSettings {
        self.store.rd().settings.clone()
    }

    /// Speichert einen Trap in der Datenbank und liefert die vergebene ID.
    fn append_trap(&self, rec: &TrapRecord) -> Option<u64> {
        self.db.insert_trap(rec)
    }
}

/// Host → Geräte-ID aller Geräte (für „bereits im Inventar“ in der Discovery).
pub fn list_hosts(state: &AppState) -> HashMap<String, String> {
    state
        .devices
        .store
        .rd()
        .devices
        .iter()
        .map(|d| (d.host.clone(), d.id.clone()))
        .collect()
}

// ---------------------------------------------------------------------------
// Polling
// ---------------------------------------------------------------------------

/// TCP-Verbindungsversuch: Some(true) = Port offen, Some(false) = Host antwortet mit
/// „Verbindung abgelehnt“ (RST, Gerät also erreichbar), None = keine Antwort/Fehler.
async fn tcp_probe(ip: IpAddr, port: u16, iface: Option<&str>) -> Option<bool> {
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    };
    let sock = sock.ok()?;
    if let Some(dev) = iface {
        crate::netif::bind_tcp(&sock, dev, ip.is_ipv6()).ok()?;
    }
    match tokio::time::timeout(
        Duration::from_secs(2),
        sock.connect(SocketAddr::new(ip, port)),
    )
    .await
    {
        Ok(Ok(_)) => Some(true),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => Some(false),
        _ => None,
    }
}

async fn tcp_check(ip: IpAddr, port: u16, iface: Option<&str>) -> bool {
    tcp_probe(ip, port, iface).await == Some(true)
}

/// Ports für die reine Erreichbarkeitsprüfung: Zugangsport, in der Discovery gefundene
/// Dienste, dann gängige Verwaltungsports (höchstens REACH_MAX_PORTS).
const REACH_DEFAULT_PORTS: [u16; 4] = [80, 443, 22, 23];
const REACH_MAX_PORTS: usize = 6;
/// Geräte ohne eigene Überwachung (kein SNMP, kein TCP-Port, keine Hersteller-API) werden
/// höchstens so lange nicht geprüft (Sekunden), damit der Status-Punkt aktuell bleibt.
pub const REACH_INTERVAL: u32 = 60;

fn reach_ports(dev: &Device) -> Vec<u16> {
    let mut ports: Vec<u16> = Vec::new();
    let cand = dev
        .access
        .port
        .into_iter()
        .chain(dev.services.iter().map(|s| s.port))
        .chain(REACH_DEFAULT_PORTS);
    for p in cand {
        if p != 0 && !ports.contains(&p) {
            ports.push(p);
        }
        if ports.len() >= REACH_MAX_PORTS {
            break;
        }
    }
    ports
}

/// Erreichbarkeit ohne Zugangsdaten: Das Gerät gilt als erreichbar, sobald es auf einem der
/// Ports antwortet – auch mit „Verbindung abgelehnt“. Ohne Root-Rechte gibt es kein ICMP-Ping.
async fn reach_check(dev: &Device) -> Result<bool, String> {
    let host = dev.host.trim();
    if host.is_empty() {
        return Err("Keine Adresse eingetragen".into());
    }
    let ip: IpAddr = match host.trim_start_matches('[').trim_end_matches(']').parse() {
        Ok(ip) => ip,
        Err(_) => {
            let res = tokio::time::timeout(
                Duration::from_secs(3),
                tokio::net::lookup_host((host, 0u16)),
            )
            .await;
            match res {
                Ok(Ok(mut it)) => match it.next() {
                    Some(sa) => sa.ip(),
                    None => return Err(format!("Name {host} nicht auflösbar")),
                },
                _ => return Err(format!("Name {host} nicht auflösbar")),
            }
        }
    };
    let iface = dev.interface.as_deref();
    let mut set = tokio::task::JoinSet::new();
    for port in reach_ports(dev) {
        let iface = iface.map(str::to_string);
        set.spawn(async move { tcp_probe(ip, port, iface.as_deref()).await.is_some() });
    }
    while let Some(r) = set.join_next().await {
        if r.unwrap_or(false) {
            set.abort_all();
            return Ok(true);
        }
    }
    Ok(false)
}

/// Tatsächliches Prüfintervall in Sekunden (0 = aus): überwachte Geräte und Demo-Geräte nach
/// ihrem Abfrageintervall, alle übrigen werden spätestens alle REACH_INTERVAL Sekunden auf
/// Erreichbarkeit geprüft (auch wenn für sie kein Intervall eingetragen ist).
pub fn check_interval(d: &Device, alerts: &crate::alerts::AlertSettings) -> u32 {
    let iv = crate::alerts::effective_interval(d, alerts);
    if is_monitored(d) || crate::demo::is_demo(&d.id) {
        return iv;
    }
    if iv == 0 {
        REACH_INTERVAL
    } else {
        iv.min(REACH_INTERVAL)
    }
}

/// Hat das Gerät eine eigene Überwachung (SNMP, TCP-Port oder Hersteller-API)?
/// Ohne sie wird nur die Erreichbarkeit geprüft (Status-Punkt), ohne Alarme.
pub fn is_monitored(d: &Device) -> bool {
    d.snmp.enabled
        || d.monitor.tcp_port.is_some()
        || (crate::platforms::platform_of(&d.standards()).is_some()
            && d.monitor.vendor_api.unwrap_or(true))
}

/// Fragt ein Gerät ab (SNMP-Systemgruppe + Schnittstellenstatus, optional TCP).
pub async fn poll_device(state: &Arc<AppState>, id: &str) -> Result<DeviceStatus, ApiError> {
    let dev = state
        .devices
        .get(id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let secrets = DeviceSecrets::load(&state.data_dir, id);
    let mut st = DeviceStatus {
        state: "unknown".into(),
        checked_at: now(),
        ..Default::default()
    };
    let started = Instant::now();
    let ip: Option<IpAddr> = dev.host.parse().ok();
    let mut sys = None;
    let mut values: Vec<crate::metrics::MetricValue> = Vec::new();
    let mut plat_poll = None;
    // Demo-Geräte (demo.rs) werden nie über das Netz abgefragt, sondern simuliert
    let sim = crate::demo::simulate(&dev, now());
    let demo_rtt = sim.as_ref().and_then(|s| s.rtt_ms);
    if let Some(sim) = sim {
        let prev = state
            .devices
            .status
            .lk()
            .get(id)
            .map(|s| s.checked_at)
            .unwrap_or(0);
        let from = if prev > 0 { prev } else { now() - 60 };
        let traps = crate::demo::traps_between(&dev, from, now());
        if !traps.is_empty() {
            let stc = state.clone();
            let _ = tokio::task::spawn_blocking(move || {
                for t in &traps {
                    stc.devices.db.insert_trap(t);
                }
            })
            .await;
        }
        st = sim.status;
        values = sim.values;
    } else {
        if let (Some(ip), Some(port)) = (ip, dev.monitor.tcp_port) {
            st.tcp_ok = Some(tcp_check(ip, port, dev.interface.as_deref()).await);
        }
        if dev.snmp.enabled {
            match (dev.snmp_address(), device_creds(&dev, &secrets)) {
                (Some(addr), Some(creds)) => {
                    let opts = snmp::ClientOpts {
                        iface: dev.interface.clone(),
                        ..Default::default()
                    };
                    match snmp::get_sysinfo(addr, &creds, &opts).await {
                        Ok(si) => {
                            st.snmp_ok = Some(true);
                            st.uptime = si.uptime.map(snmp::format_ticks);
                            if let Ok(ifs) =
                                snmp::walk_bulk(addr, &creds, snmp::OID_IF_OPER_STATUS, 512, &opts)
                                    .await
                            {
                                let up = ifs
                                    .iter()
                                    .filter(|(_, v)| *v == snmp::Value::Int(1))
                                    .count() as u32;
                                let down = ifs
                                    .iter()
                                    .filter(|(_, v)| *v == snmp::Value::Int(2))
                                    .count() as u32;
                                st.ifs_up = Some(up);
                                st.ifs_down = Some(down);
                            }
                            // Messwerte für Schwellwerte (CPU, RAM, Temperatur, Schnittstellen …)
                            let mut ms = state.devices.metrics.lk().remove(id).unwrap_or_default();
                            values =
                                crate::metrics::collect(addr, &creds, &opts, &mut ms, si.uptime)
                                    .await;
                            let custom_oids: std::collections::HashSet<String> = {
                                let gs = state.devices.settings();
                                let kind = crate::alerts::device_kind(&dev);
                                crate::alerts::applicable(&gs.alerts.rules, &dev, &kind)
                                    .into_iter()
                                    .filter(|r| r.metric == "custom" && !r.oid.is_empty())
                                    .map(|r| r.oid.clone())
                                    .collect()
                            };
                            if !custom_oids.is_empty() {
                                let raw = crate::metrics::collect_custom(
                                    addr,
                                    &creds,
                                    &opts,
                                    &custom_oids,
                                )
                                .await;
                                let gs = state.devices.settings();
                                let kind = crate::alerts::device_kind(&dev);
                                let rules =
                                    crate::alerts::applicable(&gs.alerts.rules, &dev, &kind);
                                let cv = state.devices.alerts.lk().custom_values(id, &rules, &raw);
                                values.extend(cv);
                            }
                            state.devices.metrics.lk().insert(id.to_string(), ms);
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
        // Hersteller-API (Crestron, AMX/SVSI, Lightware): Erreichbarkeit, Firmware, Temperatur
        if let (Some(ip), Some(pl), true) = (
            ip,
            crate::platforms::platform_of(&dev.standards()),
            dev.monitor.vendor_api.unwrap_or(true),
        ) {
            if let Some(r) =
                crate::platforms::poll(ip, pl, dev.platform.as_ref(), dev.interface.as_deref())
                    .await
            {
                st.api_ok = Some(r.ok);
                if !r.ok && st.error.is_none() {
                    st.error = Some(format!("{} antwortet nicht", r.api));
                }
                plat_poll = Some(r);
            }
        }
        // Keine eigene Überwachung: nur Erreichbarkeit (grüner/roter Punkt), keine Alarme
        if st.snmp_ok.is_none() && st.tcp_ok.is_none() && st.api_ok.is_none() && st.error.is_none()
        {
            match reach_check(&dev).await {
                Ok(r) => st.reach_ok = Some(r),
                Err(e) => {
                    st.reach_ok = Some(false);
                    st.error = Some(e);
                }
            }
            if st.reach_ok == Some(false) && st.error.is_none() {
                let ports = reach_ports(&dev)
                    .iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                st.error = Some(format!("Keine Antwort auf TCP (Ports: {ports})"));
            }
        }
    }
    let reach_only = st.reach_ok.is_some();
    let ok = st.snmp_ok.unwrap_or(false)
        || st.tcp_ok.unwrap_or(false)
        || st.api_ok.unwrap_or(false)
        || st.reach_ok.unwrap_or(false);
    let failed = st.snmp_ok == Some(false)
        || st.tcp_ok == Some(false)
        || st.api_ok == Some(false)
        || st.reach_ok == Some(false);
    st.state = if ok {
        "up"
    } else if failed {
        "down"
    } else {
        "unknown"
    }
    .into();
    // Systemdaten übernehmen (persistiert, verbessert die Klassifizierung)
    if let Some(si) = sys {
        {
            let mut store = state.devices.store.wr();
            if let Some(d) = store.devices.iter_mut().find(|d| d.id == id) {
                d.sys_descr = si.descr.clone().or(d.sys_descr.take());
                d.sys_object_id = si.object_id.clone().or(d.sys_object_id.take());
                d.sys_name = si.name.clone().or(d.sys_name.take());
                if d.location.as_deref().unwrap_or("").is_empty() {
                    d.location = si.location.clone().filter(|s| !s.is_empty());
                }
                d.add_evidence(crate::av::snmp_hints(
                    si.descr.as_deref(),
                    si.object_id.as_deref(),
                ));
                d.last_seen = Some(now());
            }
        }
        state.devices.save_device(id);
    } else if ok {
        let mut store = state.devices.store.wr();
        if let Some(d) = store.devices.iter_mut().find(|d| d.id == id) {
            d.last_seen = Some(now());
        }
    }
    // Herstellerdaten übernehmen; Firmware-Wechsel ins App-Log
    if let Some(info) = plat_poll.as_ref().and_then(|r| r.info.clone()) {
        let mut changed = None;
        let mut save = false;
        {
            let mut store = state.devices.store.wr();
            if let Some(d) = store.devices.iter_mut().find(|d| d.id == id) {
                let old = d.platform.clone();
                let mut p = info.clipped();
                if let Some(o) = old.clone() {
                    if !o.firmware.is_empty() && !p.firmware.is_empty() && o.firmware != p.firmware
                    {
                        changed = Some((o.firmware.clone(), p.firmware.clone()));
                    }
                    p.merge(o);
                }
                if old.as_ref() != Some(&p) {
                    if let Some(std) = p.platform {
                        d.add_evidence([Evidence {
                            standard: std,
                            source: p.source.clone(),
                        }]);
                    }
                    d.platform = Some(p);
                    save = true;
                }
            }
        }
        if save {
            state.devices.save_device(id);
        }
        if let Some((a, b)) = changed {
            crate::applog::app(
                crate::applog::Level::Info,
                "device",
                "device.firmware",
                &format!("{} ({}): Firmware {a} → {b}", dev.name, dev.host),
                None,
            );
        }
    }
    // Verlauf in der Monitoring-Datenbank (blockierend → eigener Thread)
    if st.state != "unknown" {
        let rtt = match demo_rtt {
            Some(r) => Some(r.round() as u32),
            None => u32::try_from(started.elapsed().as_millis()).ok(),
        };
        let (stc, sample, did) = (state.clone(), st.clone(), id.to_string());
        let _ =
            tokio::task::spawn_blocking(move || stc.devices.db.insert_sample(&did, &sample, rtt))
                .await;
    }
    // Statuswechsel ins App-Log (erste Abfrage nach dem Start nur, wenn „down“)
    let prev = state.devices.status.lk().get(id).map(|s| s.state.clone());
    if st.state != "unknown"
        && prev.as_deref() != Some(st.state.as_str())
        && (prev.is_some() || st.state == "down")
    {
        let (lvl, word) = if st.state == "up" {
            (crate::applog::Level::Info, "erreichbar")
        } else if reach_only {
            // nicht überwachtes Gerät: nur Hinweis, keine Warnung
            (crate::applog::Level::Info, "nicht erreichbar")
        } else {
            (crate::applog::Level::Warn, "nicht erreichbar")
        };
        let why = st
            .error
            .as_deref()
            .map(|e| format!(" – {e}"))
            .unwrap_or_default();
        crate::applog::app(
            lvl,
            "device",
            "device.state",
            &format!("{} ({}) {word}{why}", dev.name, dev.host),
            None,
        );
    }
    // Erreichbarkeit und Antwortzeit, dann Schwellwerte auswerten
    // (nur für überwachte Geräte; reine Erreichbarkeitsprüfungen lösen keine Alarme aus)
    if st.state != "unknown" && !reach_only {
        let down = st.state == "down";
        values.push(crate::metrics::MetricValue::new(
            "down",
            "",
            "",
            if down { 1.0 } else { 0.0 },
        ));
        if !down {
            values.push(crate::metrics::MetricValue::new(
                "rtt",
                "",
                "",
                demo_rtt.unwrap_or_else(|| started.elapsed().as_secs_f64() * 1000.0),
            ));
        }
        if let Some(r) = &plat_poll {
            values.push(crate::metrics::MetricValue::new(
                "api_down",
                "",
                r.api,
                if r.ok { 0.0 } else { 1.0 },
            ));
            if let Some(t) = r.temp {
                values.push(crate::metrics::MetricValue::new(
                    "temp",
                    "lw3",
                    "CPU (LW3)",
                    t,
                ));
            }
        }
        let reachable = !down && st.snmp_ok != Some(false);
        {
            let mut m = state.devices.metrics.lk();
            let ms = m.entry(id.to_string()).or_default();
            ms.current = values.clone();
            ms.current_at = st.checked_at;
        }
        let dev_now = state.devices.get(id).unwrap_or(dev);
        crate::alerts::process(state, &dev_now, values, reachable).await;
    }
    state.devices.status.lk().insert(id.to_string(), st.clone());
    state
        .devices
        .last_poll
        .lk()
        .insert(id.to_string(), Instant::now());
    Ok(st)
}

/// Hintergrund-Abfrage aller Geräte mit Intervall > 0.
/// Läuft unter dem Supervisor (health::supervise): Neustart nach Panic und wenn der
/// Takt länger als 60 s keinen Herzschlag meldet.
pub fn spawn_poller(state: Arc<AppState>) {
    crate::health::supervise("poller", Some(Duration::from_secs(60)), move || {
        let state = state.clone();
        async move {
            poller_loop(state).await;
            Ok(())
        }
    });
}

/// Schreibt die gepufferten Abfrage-Ergebnisse jede Sekunde in einer Transaktion
/// (MonitorDb::flush), statt je Gerät einzeln zu schreiben. Schont den Speicher des
/// Align Controllers und hält die Schreibsperre kurz.
pub fn spawn_db_flush(state: Arc<AppState>) {
    state.devices.db.enable_batching();
    crate::health::supervise("db-flush", None, move || {
        let state = state.clone();
        async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let st = state.clone();
                let _ = tokio::task::spawn_blocking(move || st.devices.db.flush()).await;
            }
        }
    });
}

/// Geräte, deren Abfrage gerade läuft oder in der Warteschlange steht. Ein Gerät wird
/// erst wieder eingeplant, wenn seine vorige Abfrage beendet ist (sonst wächst bei
/// langsamen Geräten die Warteschlange, und eine manuelle Abfrage läuft parallel zur
/// automatischen und verfälscht die Messwert-Zustände).
static IN_FLIGHT: std::sync::Mutex<Option<HashSet<String>>> = std::sync::Mutex::new(None);

struct PollClaim(String);

impl Drop for PollClaim {
    fn drop(&mut self) {
        if let Some(s) = IN_FLIGHT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            s.remove(&self.0);
        }
    }
}

/// Gemeinsame Plätze für Geräteabfragen: der Abfragetakt und die erneute Prüfung nach
/// dem Quittieren teilen sich dieselbe Obergrenze.
static POLL_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(POLL_CONCURRENCY);

/// Eine Geräteabfrage mit Platz- und Zeitgrenze ausführen. `None` = nach `max`
/// abgebrochen (ein hängendes Gerät blockiert weder Platz noch Anspruch dauerhaft).
async fn limited_poll<F: std::future::Future>(
    slots: &tokio::sync::Semaphore,
    max: Duration,
    poll: F,
) -> Option<F::Output> {
    let _slot = slots.acquire().await.ok()?;
    tokio::time::timeout(max, poll).await.ok()
}

fn claim_poll(id: &str) -> Option<PollClaim> {
    let mut g = IN_FLIGHT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    g.get_or_insert_with(HashSet::new)
        .insert(id.to_string())
        .then(|| PollClaim(id.to_string()))
}

async fn poller_loop(state: Arc<AppState>) {
    {
        loop {
            tokio::time::sleep(POLL_TICK).await;
            crate::health::beat("poller");
            let due: Vec<String> = {
                let store = state.devices.store.rd();
                let last = state.devices.last_poll.lk();
                let alerts = &store.settings.alerts;
                store
                    .devices
                    .iter()
                    // alle Geräte: überwachte voll, die übrigen nur auf Erreichbarkeit
                    .filter(|d| {
                        let iv = check_interval(d, alerts);
                        if iv == 0 {
                            return false;
                        }
                        let iv = Duration::from_secs(iv.max(crate::alerts::MIN_INTERVAL) as u64);
                        last.get(&d.id).map(|t| t.elapsed() >= iv).unwrap_or(true)
                    })
                    .map(|d| d.id.clone())
                    .collect()
            };
            for id in due {
                // läuft noch (oder wartet auf einen freien Platz): nicht erneut einplanen
                let Some(claim) = claim_poll(&id) else {
                    continue;
                };
                let st = state.clone();
                state
                    .devices
                    .last_poll
                    .lk()
                    .insert(id.clone(), Instant::now());
                tokio::spawn(async move {
                    let _claim = claim;
                    // Obergrenze je Abfrage: ein hängendes Gerät blockiert keinen Platz dauerhaft
                    if limited_poll(&POLL_SLOTS, POLL_MAX, poll_device(&st, &id))
                        .await
                        .is_none()
                    {
                        tracing::warn!(
                            "Abfrage von Gerät {id} nach {} s abgebrochen",
                            POLL_MAX.as_secs()
                        );
                    }
                });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Trap-Empfänger
// ---------------------------------------------------------------------------

/// Lauscht auf SNMP-Traps/Informs (UDP) und legt sie im Trap-Log ab.
/// Scheitert das Binden (Port belegt, Adresse/Schnittstelle noch nicht vorhanden),
/// wird es alle 30 s erneut versucht; der Fehler steht bis dahin in `trap_error`.
pub async fn serve_traps(state: Arc<AppState>, addr: SocketAddr) -> anyhow::Result<()> {
    let mut reported = false;
    let sock = loop {
        match tokio::net::UdpSocket::bind(addr).await {
            Ok(s) => break s,
            Err(e) => {
                if !reported {
                    tracing::error!(
                        "SNMP-Trap-Empfänger udp/{addr}: {e} – neuer Versuch alle 30 s"
                    );
                    crate::applog::app(
                        crate::applog::Level::Error,
                        "snmp",
                        "trap.bind_fail",
                        &format!("Trap-Empfänger udp/{addr}: {e}"),
                        None,
                    );
                    reported = true;
                }
                *state.devices.trap_error.lk() = Some(format!("udp/{addr}: {e}"));
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        }
    };
    struct Listening(Arc<AppState>, String);
    impl Drop for Listening {
        fn drop(&mut self) {
            self.0.devices.trap_listeners.lk().retain(|a| a != &self.1);
        }
    }
    {
        let mut l = state.devices.trap_listeners.lk();
        if !l.contains(&addr.to_string()) {
            l.push(addr.to_string());
        }
    }
    let _listening = Listening(state.clone(), addr.to_string());
    if reported {
        crate::applog::app(
            crate::applog::Level::Info,
            "snmp",
            "trap.bind_ok",
            &format!("Trap-Empfänger udp/{addr} jetzt aktiv"),
            None,
        );
    }
    {
        let mut err = state.devices.trap_error.lk();
        if err
            .as_deref()
            .map(|e| e.starts_with(&format!("udp/{addr}:")))
            .unwrap_or(false)
        {
            *err = None;
        }
    }
    tracing::info!("SNMP-Trap-Empfänger lauscht auf udp/{addr}");
    let mut buf = vec![0u8; 65535];
    loop {
        let (n, from) = match sock.recv_from(&mut buf).await {
            Ok(x) => x,
            Err(e) => {
                tracing::warn!("Trap-Empfang: {e}");
                // bei dauerhaftem Fehler nicht ohne Pause weiterdrehen
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        // Auswertung (Entschlüsselung, Datenbank) nicht auf dem Async-Thread des Empfängers;
        // Reihenfolge bleibt erhalten, weil auf das Ergebnis gewartet wird
        if !trap_admit(&state, from.ip()) {
            continue;
        }
        let (st, pkt, ip) = (state.clone(), buf[..n].to_vec(), from.ip());
        if let Ok(Some(resp)) =
            tokio::task::spawn_blocking(move || handle_admitted_trap(&st, &pkt, ip)).await
        {
            let _ = sock.send_to(&resp, from).await;
        }
        // Active-Active: Trap an den Partner weiterreichen (PEER_TRAPS=relay)
        crate::peer::relay_trap(&buf[..n], from.ip());
    }
}

/// Abgewiesene Traps höchstens einmal je Quelle und Art in 10 Minuten protokollieren
/// (ein falsch eingestelltes Gerät oder ein Angreifer füllt sonst das App-Log und
/// verdrängt durch die Größengrenze ältere Einträge). Liefert den Zusatztext mit der
/// Zahl der seitdem nicht protokollierten Pakete oder `None` (diesmal nicht loggen).
fn reject_log_due(kind: &str, src: &str) -> Option<String> {
    type Seen = HashMap<(String, String), (Instant, u64)>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    const EVERY: Duration = Duration::from_secs(600);
    let mut g = SEEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let m = g.get_or_insert_with(HashMap::new);
    let key = (kind.to_string(), src.to_string());
    if let Some((last, skipped)) = m.get_mut(&key) {
        if last.elapsed() < EVERY {
            *skipped += 1;
            return None;
        }
        let more = if *skipped > 0 {
            format!(" (dazu {} weitere seit der letzten Meldung)", skipped)
        } else {
            String::new()
        };
        *last = Instant::now();
        *skipped = 0;
        return Some(more);
    }
    if m.len() >= 4096 {
        m.retain(|_, (t, _)| t.elapsed() < EVERY);
    }
    m.insert(key, (Instant::now(), 0));
    Some(String::new())
}

/// Verarbeitet ein Trap-Paket; liefert ggf. die Inform-Bestätigung.
pub(crate) fn handle_trap(state: &Arc<AppState>, pkt: &[u8], src: IpAddr) -> Option<Vec<u8>> {
    if !trap_admit(state, src) {
        return None;
    }
    handle_admitted_trap(state, pkt, src)
}

/// Eingangsprüfung eines Traps: plausible Quelle und Mengenbegrenzung je Quelle.
/// Nur zugelassene Pakete werden ausgewertet oder an den Partner weitergereicht.
pub(crate) fn trap_admit(state: &Arc<AppState>, src: IpAddr) -> bool {
    let devs = &state.devices;
    if !snmp::plausible_source(src) {
        return false;
    }
    if !devs.rate.lk().allow(src) {
        let mut log = devs.traps.lk();
        log.dropped_rate += 1;
        return false;
    }
    true
}

/// Auswertung eines bereits zugelassenen Traps (siehe [`trap_admit`]).
fn handle_admitted_trap(state: &Arc<AppState>, pkt: &[u8], src: IpAddr) -> Option<Vec<u8>> {
    let devs = &state.devices;
    let src_s = src.to_string();
    // Geräte mit dieser Adresse
    let candidates: Vec<Device> = devs
        .store
        .rd()
        .devices
        .iter()
        .filter(|d| d.host == src_s)
        .cloned()
        .collect();
    let data_dir = state.data_dir.clone();
    let cands = candidates.clone();
    let lookup = move |user: &str| -> Option<V3Creds> {
        cands
            .iter()
            .filter(|d| d.snmp.version == SnmpVersion::V3 && d.snmp.v3_user == user)
            .find_map(
                |d| match device_creds(d, &DeviceSecrets::load(&data_dir, &d.id)) {
                    Some(Credentials::V3(c)) => Some(c),
                    _ => None,
                },
            )
    };
    let parsed = match snmp::parse_trap(pkt, &lookup) {
        Ok(p) => p,
        Err(_) => {
            if let Some(more) = reject_log_due("reject", &src_s) {
                crate::applog::record(
                    crate::applog::Level::Warn,
                    "snmp",
                    "trap.reject",
                    &format!("Ungültiger/unbekannter Trap von {src_s}{more}"),
                    None,
                    Some(&src_s),
                    Some("app"),
                );
            }
            let mut log = devs.traps.lk();
            log.rejected += 1;
            log.last_dropped_source = Some(src_s);
            return None;
        }
    };
    let verified = if let Some(comm) = &parsed.community {
        let matches = |c: &Option<String>| {
            c.as_deref()
                .map(|s| ct_eq(s.as_bytes(), comm))
                .unwrap_or(false)
        };
        candidates
            .iter()
            .any(|d| matches(&DeviceSecrets::load(&state.data_dir, &d.id).community))
            || matches(&DeviceSecrets::load(&state.data_dir, GLOBAL_TRAP_SECRET_ID).community)
    } else {
        parsed.v3_verified
    };
    if !verified && !devs.settings().accept_unverified_traps {
        if let Some(more) = reject_log_due("unverified", &src_s) {
            crate::applog::record(
                crate::applog::Level::Warn,
                "snmp",
                "trap.unverified",
                &format!("Nicht verifizierter Trap von {src_s} verworfen{more}"),
                None,
                Some(&src_s),
                Some("app"),
            );
        }
        let mut log = devs.traps.lk();
        log.dropped_unverified += 1;
        log.last_dropped_source = Some(src_s);
        return None;
    }
    let dev = candidates.first();
    let info = parsed.info;
    let mut rec = TrapRecord {
        id: 0,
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
    };
    crate::applog::record(
        crate::applog::Level::Info,
        "snmp",
        "trap.recv",
        &format!(
            "{} von {}{}{}",
            rec.trap_name
                .clone()
                .unwrap_or_else(|| rec.trap_oid.clone()),
            rec.source,
            rec.device_name
                .as_deref()
                .map(|n| format!(" ({n})"))
                .unwrap_or_default(),
            if verified {
                ""
            } else {
                " – nicht verifiziert"
            }
        ),
        None,
        Some(&rec.source),
        Some("app"),
    );
    if let Some(id) = devs.append_trap(&rec) {
        rec.id = id;
        // E-Mail-Benachrichtigung (gefiltert, gedrosselt, asynchron)
        if tokio::runtime::Handle::try_current().is_ok() {
            crate::trapmail::on_trap(state, &rec);
        }
    }
    if let Some(d) = dev {
        let mut store = devs.store.wr();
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

/// Lesezugriff auf die Geräteverwaltung: jeder angemeldete Benutzer (Admins
/// zusätzlich schreibend). Liefert, ob der Aufrufer Admin ist.
pub(crate) fn require_viewer(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<bool, ApiError> {
    let u = crate::api::auth_user(state, headers);
    if u.username.is_none() && !state.auth.open_access() {
        return Err(ApiError::unauthorized("not_authorized"));
    }
    Ok(u.is_admin)
}

/// Für Nicht-Admins (nur lesen) alles entfernen, was Zugangsdaten betrifft:
/// has_*-Flags, SNMPv3-Benutzer/Kontext, Login-Benutzer.
fn redact_for_viewer(v: &mut serde_json::Value) {
    if let Some(o) = v.as_object_mut() {
        for k in [
            "has_community",
            "has_auth_pass",
            "has_priv_pass",
            "has_login_password",
        ] {
            o.remove(k);
        }
    }
    if let Some(sn) = v.get_mut("snmp").and_then(|x| x.as_object_mut()) {
        for k in ["v3_user", "context", "auth", "privp"] {
            sn.remove(k);
        }
    }
    if let Some(ac) = v.get_mut("access").and_then(|x| x.as_object_mut()) {
        ac.remove("username");
    }
}

/// Gerät für die API (ohne Geheimnisse, mit Flags und Status).
fn device_json(state: &AppState, d: &Device) -> serde_json::Value {
    device_json_with(state, d, &state.devices.settings().alerts)
}

/// Wie `device_json`, mit bereits gelesenen Alarm-Einstellungen. Nie aufrufen, während
/// eine Sperre auf `devices.store` gehalten wird (liest Dateien, sperrt Status).
fn device_json_with(
    state: &AppState,
    d: &Device,
    alerts: &crate::alerts::AlertSettings,
) -> serde_json::Value {
    let s = DeviceSecrets::load(&state.data_dir, &d.id);
    let status = state.devices.status.lk().get(&d.id).cloned();
    let mut v = serde_json::to_value(d).unwrap_or_default();
    // Streams (mit SDP-Texten) liefert nur /api/devices/{id}/streams, hier nur die Anzahl
    if let Some(o) = v.as_object_mut() {
        o.remove("streams");
    }
    v["stream_count"] = json!(d.streams.len());
    v["standards"] = json!(d.standards());
    v["has_community"] = json!(s.community.is_some());
    v["has_auth_pass"] = json!(s.auth_pass.is_some());
    v["has_priv_pass"] = json!(s.priv_pass.is_some());
    v["has_login_password"] = json!(s.login_password.is_some());
    v["status"] = json!(status);
    v["kind_auto"] = json!(crate::alerts::auto_kind(d));
    v["kind_effective"] = json!(crate::alerts::device_kind(d));
    v["poll_effective"] = json!(crate::alerts::effective_interval(d, alerts));
    v["check_interval"] = json!(check_interval(d, alerts));
    v["monitored"] = json!(is_monitored(d));
    v["demo"] = json!(crate::demo::is_demo(&d.id));
    v
}

pub async fn list_devices(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let admin = require_viewer(&state, &headers)?;
    // Geräte und Einstellungen kurz kopieren und die Sperre sofort freigeben: device_json
    // liest Dateien und weitere Sperren. Ein zweites rd() bei gehaltener Lesesperre
    // verklemmt die App, sobald ein Schreiber wartet (v1.70.0 auf dem Align beim Demo-Laden).
    let (list, settings) = {
        let store = state.devices.store.rd();
        (store.devices.clone(), store.settings.clone())
    };
    // je Gerät eine Datei (Geheimnis-Flags): außerhalb der Tokio-Worker lesen
    let (st, alerts) = (state.clone(), settings.alerts.clone());
    let devices: Vec<serde_json::Value> = tokio::task::spawn_blocking(move || {
        // offene Alarme je Gerät (eine Abfrage für alle): Baum, Inventar und Geräteansicht
        // zeigen neben der Erreichbarkeit auch offene bzw. quittierte Alarme
        let alarms = st.devices.db.open_alarms_by_device();
        list.iter()
            .map(|d| {
                let mut v = device_json_with(&st, d, &alerts);
                v["alarm"] = alarms.get(&d.id).copied().unwrap_or_default().to_json();
                if !admin {
                    redact_for_viewer(&mut v);
                }
                v
            })
            .collect()
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?;
    let intervals = json!({ "default": settings.alerts.poll_default, "groups": settings.alerts.group_intervals });
    let custom = custom_json(&state, admin)["standards"].take();
    if !admin {
        return Ok(Json(
            json!({ "devices": devices, "device_limit": MAX_DEVICES, "read_only": true, "mail_recipients": mail_recipients(&state), "intervals": intervals, "custom_standards": custom }),
        ));
    }
    let has_trap_community = DeviceSecrets::load(&state.data_dir, GLOBAL_TRAP_SECRET_ID)
        .community
        .is_some();
    let has_smtp_password =
        crate::vault::device_secret_get(&state.data_dir, crate::trapmail::SMTP_SECRET_ID).is_some();
    let mail_status = state.devices.mail.lk().status();
    Ok(Json(json!({
        "read_only": false,
        "device_limit": MAX_DEVICES,
        "intervals": intervals,
        "custom_standards": custom,
        "has_smtp_password": has_smtp_password,
        "mail_status": mail_status,
        "mail_recipients": mail_recipients(&state),
        "devices": devices,
        "settings": settings,
        "has_trap_community": has_trap_community,
        "trap_listeners": *state.devices.trap_listeners.lk(),
        "trap_error": *state.devices.trap_error.lk(),
        "trap_retention_days": state.devices.retention.trap_days,
        "smtp_configured": !settings.mail.host.is_empty() && !settings.mail.from.is_empty(),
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
    pub kind: Option<String>,
    // Discovery-Übernahme
    pub evidence: Option<Vec<Evidence>>,
    pub services: Option<Vec<ServiceHit>>,
    pub mdns_names: Option<Vec<String>>,
    pub sap_sessions: Option<Vec<String>>,
    /// SDP-Texte der SAP-Ankündigungen (Discovery) → Streams
    pub sap_sdp: Option<Vec<String>>,
    pub lighting: Option<Vec<String>>,
    pub platform: Option<crate::platforms::PlatformInfo>,
    pub variants: Option<Vec<crate::avvar::Variant>>,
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
    s.chars()
        .filter(|c| !c.is_control())
        .take(n)
        .collect::<String>()
        .trim()
        .to_string()
}

fn opt_clip(s: Option<String>, n: usize) -> Option<String> {
    s.map(|x| clip(&x, n)).filter(|x| !x.is_empty())
}

fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && (h.parse::<IpAddr>().is_ok()
            || h.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)))
}

/// Eingabe auf ein Gerät anwenden (mit Validierung) und Geheimnisse aktualisieren.
fn apply_input(
    d: &mut Device,
    inp: DeviceInput,
    secrets: &mut DeviceSecrets,
) -> Result<(), ApiError> {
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
        d.group = v
            .split('/')
            .map(|p| clip(p, 60))
            .filter(|p| !p.is_empty())
            .take(8)
            .collect::<Vec<_>>()
            .join("/");
    }
    if let Some(v) = inp.mac {
        let m = clip(&v, 17).to_ascii_lowercase().replace('-', ":");
        if !m.is_empty()
            && !(m.len() == 17
                && m.split(':')
                    .all(|p| p.len() == 2 && u8::from_str_radix(p, 16).is_ok()))
        {
            return Err(ApiError::bad_request("Ungültige MAC-Adresse"));
        }
        d.mac = if m.is_empty() { None } else { Some(m) };
        if let Some((vendor, std)) = d.mac.as_deref().and_then(crate::av::oui_vendor) {
            if d.vendor.is_none() {
                d.vendor = Some(vendor.to_string());
            }
            if let Some(s) = std {
                d.add_evidence([Evidence {
                    standard: s,
                    source: format!("MAC-OUI ({vendor})"),
                }]);
            }
        }
        if let Some(m) = d.mac.clone() {
            d.add_evidence(crate::customstd::oui_matches(&m));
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
            return Err(ApiError::bad_request(format!(
                "Unbekannte Schnittstelle: {v}"
            )));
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
            s.poll_interval = s.poll_interval.clamp(crate::alerts::MIN_INTERVAL, 86400);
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
        if !a.web_url.is_empty()
            && !(a.web_url.starts_with("http://") || a.web_url.starts_with("https://"))
        {
            return Err(ApiError::bad_request(
                "Web-URL muss mit http:// oder https:// beginnen",
            ));
        }
        d.access = a;
    }
    if let Some(mut m) = inp.monitor {
        // Wartungsmodus höchstens 30 Tage im Voraus, abgelaufen = aus
        m.mute_until = m
            .mute_until
            .filter(|t| *t > now())
            .map(|t| t.min(now() + 30 * 86_400));
        d.monitor = m;
    }
    if let Some(k) = inp.kind {
        let k = clip(&k, 16);
        if !k.is_empty() && !crate::alerts::KINDS.contains(&k.as_str()) {
            return Err(ApiError::bad_request("Unbekannter Gerätetyp"));
        }
        d.kind = k;
    }
    if let Some(ev) = inp.evidence {
        d.add_evidence(ev.into_iter().map(|e| Evidence {
            standard: e.standard,
            source: clip(&e.source, 120),
        }));
    }
    if let Some(sv) = inp.services {
        for s in sv.into_iter().take(32) {
            if let Some(x) = d.services.iter_mut().find(|x| x.port == s.port) {
                x.banner = opt_clip(s.banner, 120).or(x.banner.take());
            } else if d.services.len() < 32 {
                d.services.push(ServiceHit {
                    port: s.port,
                    banner: opt_clip(s.banner, 120),
                });
            }
        }
        d.services.sort_by_key(|s| s.port);
    }
    // Licht-Zeilen beschreiben den aktuellen Zustand: neue ersetzen alte
    if let Some(list) = inp.lighting {
        d.lighting = list
            .iter()
            .map(|n| clip(n, 200))
            .filter(|n| !n.is_empty())
            .take(8)
            .collect();
    }
    // Varianten: je Standard ersetzt die neue Erkennung die alte, andere Standards bleiben
    if let Some(list) = inp.variants {
        let new = crate::avvar::clipped(list);
        let stds: std::collections::BTreeSet<AvStandard> = new.iter().map(|v| v.standard).collect();
        d.variants.retain(|v| !stds.contains(&v.standard));
        crate::avvar::extend(&mut d.variants, new);
        d.variants
            .sort_by(|a, b| a.standard.cmp(&b.standard).then(a.label.cmp(&b.label)));
    }
    if let Some(list) = inp.sap_sdp {
        crate::streams::add_sap(&mut d.streams, &list);
    }
    // Hersteller-Daten: neue Werte ergänzen/ersetzen die alten
    if let Some(p) = inp.platform {
        let mut p = p.clipped();
        if let Some(old) = d.platform.take() {
            p.merge(old);
        }
        d.platform = Some(p);
    }
    for (src, dst) in [
        (inp.mdns_names, &mut d.mdns_names),
        (inp.sap_sessions, &mut d.sap_sessions),
    ] {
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
                return Err(ApiError::bad_request(format!(
                    "Geheimnis zu lang (max. {max} Zeichen)"
                )));
            }
            *dst = if v.is_empty() { None } else { Some(v) };
        }
    }
    if d.name.is_empty() {
        d.name = d
            .sys_name
            .clone()
            .or_else(|| d.mdns_names.first().cloned())
            .unwrap_or_else(|| d.host.clone());
    }
    // SNMP-Zugangsdaten prüfen, wenn aktiviert
    if d.snmp.enabled {
        if let Some(c) = device_creds(d, secrets) {
            c.validate()
                .map_err(|e| ApiError::bad_request(e.to_string()))?;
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
    let mut d = Device {
        id: uuid::Uuid::new_v4().to_string(),
        created: now(),
        ..Default::default()
    };
    let mut secrets = DeviceSecrets::default();
    apply_input(&mut d, inp, &mut secrets)?;
    if d.host.is_empty() {
        return Err(ApiError::bad_request("Host fehlt"));
    }
    {
        let mut store = state.devices.store.wr();
        if room_left(store.devices.len()) == 0 {
            return Err(ApiError::bad_request(ERR_DEVICE_LIMIT));
        }
        store.devices.push(d.clone());
    }
    secrets
        .save(&state.data_dir, &d.id)
        .map_err(|e| ApiError::internal(e.into()))?;
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "device.create",
        &format!("{} ({})", d.name, d.host),
    );
    Ok(Json(device_json(&state, &d)))
}

pub async fn update_device(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(inp): Json<DeviceInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut d = state
        .devices
        .get(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let mut secrets = DeviceSecrets::load(&state.data_dir, &id);
    let secrets_touched = inp.community.is_some()
        || inp.auth_pass.is_some()
        || inp.priv_pass.is_some()
        || inp.login_password.is_some();
    apply_input(&mut d, inp, &mut secrets)?;
    {
        let mut store = state.devices.store.wr();
        if let Some(x) = store.devices.iter_mut().find(|x| x.id == id) {
            *x = d.clone();
        }
    }
    if secrets_touched {
        secrets
            .save(&state.data_dir, &id)
            .map_err(|e| ApiError::internal(e.into()))?;
    }
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    let extra = if secrets_touched {
        " [Zugangsdaten geändert]"
    } else {
        ""
    };
    crate::api::audit_pub(
        &state,
        &headers,
        "device.update",
        &format!("{} ({}){extra}", d.name, d.host),
    );
    Ok(Json(device_json(&state, &d)))
}

pub async fn delete_device(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let removed = {
        let mut store = state.devices.store.wr();
        let pos = store
            .devices
            .iter()
            .position(|d| d.id == id)
            .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
        store.devices.remove(pos)
    };
    let _ = crate::vault::device_secret_set(&state.data_dir, &id, None);
    state.devices.status.lk().remove(&id);
    state.devices.metrics.lk().remove(&id);
    state.devices.alerts.lk().forget_device(&id);
    {
        let (st, id) = (state.clone(), id.clone());
        let _ = tokio::task::spawn_blocking(move || st.devices.db.delete_device(&id)).await;
    }
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "device.delete",
        &format!("{} ({})", removed.name, removed.host),
    );
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Eigene AV-Standards (Verwaltung nur Admins, Anzeige für alle Angemeldeten)
// ---------------------------------------------------------------------------

fn custom_json(state: &AppState, admin: bool) -> serde_json::Value {
    let list = state.devices.settings().custom_standards;
    let store = state.devices.store.rd();
    let items: Vec<serde_json::Value> = list
        .iter()
        .map(|c| {
            let n = c.std().map(|s| store.devices.iter().filter(|d| d.standards().contains(&s)).count()).unwrap_or(0);
            let mut v = if admin {
                serde_json::to_value(c).unwrap_or_default()
            } else {
                json!({"id": c.id, "name": c.name, "description": c.description, "icon": c.icon, "color": c.color, "enabled": c.enabled})
            };
            v["key"] = json!(format!("{}{}", crate::av::CUSTOM_PREFIX, c.id));
            v["devices"] = json!(n);
            v
        })
        .collect();
    json!({
        "standards": items,
        "icons": crate::customstd::ICONS,
        "colors": crate::customstd::COLORS,
        "kinds": crate::alerts::KINDS,
        "limits": {
            "standards": crate::customstd::MAX_STANDARDS, "ports": crate::customstd::MAX_PORTS,
            "ports_total": crate::customstd::MAX_PORTS_TOTAL, "mdns": crate::customstd::MAX_MDNS,
            "mdns_total": crate::customstd::MAX_MDNS_TOTAL, "ouis": crate::customstd::MAX_OUIS,
            "keywords": crate::customstd::MAX_KEYWORDS, "oids": crate::customstd::MAX_OIDS, "http": crate::customstd::MAX_HTTP,
        },
    })
}

pub async fn list_custom_standards(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let admin = require_viewer(&state, &headers)?;
    Ok(Json(custom_json(&state, admin)))
}

fn save_custom(
    state: &AppState,
    list: Vec<crate::customstd::CustomStandard>,
) -> Result<(), ApiError> {
    crate::customstd::validate_list(&list).map_err(|e| ApiError::bad_request(e.to_string()))?;
    state
        .devices
        .set_custom_standards(list)
        .map_err(|e| ApiError::internal(e.into()))
}

pub async fn create_custom_standard(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<crate::customstd::CustomStandard>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut c =
        crate::customstd::validate(&inp).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let mut list = state.devices.settings().custom_standards;
    let taken: Vec<String> = list.iter().map(|x| x.id.clone()).collect();
    c.id = crate::customstd::slug_for(&c.name, &taken);
    c.created = now();
    c.updated = c.created;
    let (id, name) = (c.id.clone(), c.name.clone());
    list.push(c);
    save_custom(&state, list)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "avstd.create",
        &format!("Eigener AV-Standard „{name}“ ({id}) angelegt"),
    );
    let mut v = custom_json(&state, true);
    v["id"] = json!(id);
    Ok(Json(v))
}

pub async fn update_custom_standard(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(inp): Json<crate::customstd::CustomStandard>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut list = state.devices.settings().custom_standards;
    let pos = list
        .iter()
        .position(|x| x.id == id)
        .ok_or_else(|| ApiError::not_found("Standard nicht gefunden"))?;
    let mut c =
        crate::customstd::validate(&inp).map_err(|e| ApiError::bad_request(e.to_string()))?;
    c.id = id.clone();
    c.created = list[pos].created;
    c.updated = now();
    let name = c.name.clone();
    list[pos] = c;
    save_custom(&state, list)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "avstd.update",
        &format!("Eigener AV-Standard „{name}“ ({id}) geändert"),
    );
    Ok(Json(custom_json(&state, true)))
}

pub async fn delete_custom_standard(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut list = state.devices.settings().custom_standards;
    let pos = list
        .iter()
        .position(|x| x.id == id)
        .ok_or_else(|| ApiError::not_found("Standard nicht gefunden"))?;
    let removed = list.remove(pos);
    save_custom(&state, list)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "avstd.delete",
        &format!("Eigener AV-Standard „{}“ ({id}) gelöscht", removed.name),
    );
    Ok(Json(custom_json(&state, true)))
}

#[derive(Deserialize)]
pub struct CustomTestBody {
    pub standard: crate::customstd::CustomStandard,
    pub host: String,
    pub interface: Option<String>,
}

/// Einen (auch ungespeicherten) Standard gegen eine Adresse prüfen (TCP-Ports, Banner,
/// HTTP, MAC aus der ARP-Tabelle). Nur Admins, wie die Discovery.
pub async fn test_custom_standard(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<CustomTestBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let c = crate::customstd::validate(&body.standard)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let ip: IpAddr = body
        .host
        .trim()
        .parse()
        .map_err(|_| ApiError::bad_request("Bitte eine IP-Adresse angeben"))?;
    let iface = body
        .interface
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(name) = &iface {
        if !crate::netif::exists(name) {
            return Err(ApiError::bad_request(format!(
                "Unbekannte Schnittstelle: {name}"
            )));
        }
        crate::discovery::check_interface(name, ip)
            .map_err(|e| ApiError::bad_request(e.to_string()))?;
    }
    let (ev, ok) = crate::customstd::test_host(&c, ip, iface).await;
    crate::api::audit_pub(
        &state,
        &headers,
        "avstd.test",
        &format!(
            "Eigener AV-Standard „{}“ gegen {ip} geprüft: {}",
            c.name,
            if ok { "erkannt" } else { "nicht erkannt" }
        ),
    );
    let sources: Vec<String> = ev.into_iter().map(|e| e.source).collect();
    Ok(Json(json!({"ok": true, "match": ok, "evidence": sources})))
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
    let (mut created, mut updated, mut skipped) = (0, 0, 0);
    for inp in items {
        let host = inp.host.clone().map(|h| clip(&h, 253)).unwrap_or_default();
        if !valid_host(&host) {
            continue;
        }
        let existing = state
            .devices
            .store
            .rd()
            .devices
            .iter()
            .find(|d| d.host == host && !crate::demo::is_demo(&d.id))
            .cloned();
        let is_new = existing.is_none();
        let mut d = existing.unwrap_or_else(|| Device {
            id: uuid::Uuid::new_v4().to_string(),
            created: now(),
            ..Default::default()
        });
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
            let mut store = state.devices.store.wr();
            if is_new {
                if room_left(store.devices.len()) == 0 {
                    // Obergrenze: neue Geräte überspringen, bekannte weiter aktualisieren
                    skipped += 1;
                    continue;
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
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "device.import",
        &format!("{created} neu, {updated} aktualisiert, {skipped} über der Obergrenze"),
    );
    Ok(Json(json!({
        "created": created,
        "updated": updated,
        "skipped": skipped,
        "device_count": state.devices.count(),
        "device_limit": MAX_DEVICES,
    })))
}

pub async fn poll_device_now(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    // auf eine laufende automatische Abfrage warten, statt parallel abzufragen
    let deadline = Instant::now() + POLL_MAX;
    let _claim = loop {
        if let Some(c) = claim_poll(&id) {
            break c;
        }
        if Instant::now() >= deadline {
            return Err(ApiError::bad_request(
                "Gerät wird gerade abgefragt – bitte später erneut versuchen",
            ));
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    let st = poll_device(&state, &id).await?;
    // manuelle Abfrage: Ergebnis sofort im Verlauf sichtbar (sonst erst beim nächsten Takt)
    let stf = state.clone();
    let _ = tokio::task::spawn_blocking(move || stf.devices.db.flush()).await;
    let d = state
        .devices
        .get(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let mut v = device_json(&state, &d);
    v["status"] = json!(st);
    v["alarm"] = alarm_json(&state, &id).await;
    Ok(Json(v))
}

/// Zusammenfassung der offenen Alarme eines Geräts (siehe alerts::AlarmSum).
async fn alarm_json(state: &Arc<AppState>, id: &str) -> serde_json::Value {
    let (st, id) = (state.clone(), id.to_string());
    tokio::task::spawn_blocking(move || st.devices.db.open_alarms_by_device().remove(&id))
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
        .to_json()
}

/// Längste Wartezeit der Quittierung auf die erneute Prüfung (danach läuft sie weiter,
/// die Ansicht zeigt das Ergebnis bei der nächsten Aktualisierung).
const RECHECK_WAIT: Duration = Duration::from_secs(30);

/// Gerät nach dem Quittieren eines Alarms sofort erneut prüfen, damit die Anzeige den
/// aktuellen Zustand zeigt (statt bis zum nächsten Abfragetakt zu warten). Läuft gerade
/// eine Abfrage, wird deren Ende abgewartet und danach neu geprüft. `true` = Prüfung fertig.
pub async fn recheck_after_ack(state: &Arc<AppState>, id: &str) -> bool {
    if state.devices.get(id).is_none() {
        return false;
    }
    let (st, id) = (state.clone(), id.to_string());
    let job = tokio::spawn(async move {
        let deadline = Instant::now() + POLL_MAX;
        let _claim = loop {
            if let Some(c) = claim_poll(&id) {
                break c;
            }
            if Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        // gleiche Grenzen wie der Abfragetakt: Platz und Höchstdauer
        let ok = match limited_poll(&POLL_SLOTS, POLL_MAX, poll_device(&st, &id)).await {
            Some(r) => r.is_ok(),
            None => {
                tracing::warn!(
                    "Prüfung von Gerät {id} nach dem Quittieren nach {} s abgebrochen",
                    POLL_MAX.as_secs()
                );
                false
            }
        };
        let stf = st.clone();
        let _ = tokio::task::spawn_blocking(move || stf.devices.db.flush()).await;
        ok
    });
    matches!(tokio::time::timeout(RECHECK_WAIT, job).await, Ok(Ok(true)))
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    /// Zeitraum in Stunden (Default 24, max. 366 Tage)
    pub hours: Option<i64>,
}

/// Verlauf eines Geräts aus der Monitoring-Datenbank (Rohwerte oder Stundenwerte).
pub async fn device_history(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_viewer(&state, &headers)?;
    if state.devices.get(&id).is_none() {
        return Err(ApiError::not_found("Gerät nicht gefunden"));
    }
    let hours = q.hours.unwrap_or(24);
    let st = state.clone();
    let raw_days = state.devices.retention.raw_days;
    let h = tokio::task::spawn_blocking(move || st.devices.db.history(&id, hours, now(), raw_days))
        .await
        .map_err(|e| ApiError::internal(e.into()))?
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(h)))
}

/// Ein einzelnes Gerät mit Status (Geräteansicht im Hauptfenster; Nicht-Admins ohne Geheimnis-Flags).
pub async fn get_device(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let admin = require_viewer(&state, &headers)?;
    let d = state
        .devices
        .get(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let mut v = device_json(&state, &d);
    v["alarm"] = alarm_json(&state, &id).await;
    if !admin {
        redact_for_viewer(&mut v);
    }
    Ok(Json(json!({ "device": v, "read_only": !admin })))
}

/// Auswertung der Verfügbarkeit eines Geräts (jeder Angemeldete, wie der Verlauf).
pub async fn device_availability(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_viewer(&state, &headers)?;
    if state.devices.get(&id).is_none() {
        return Err(ApiError::not_found("Gerät nicht gefunden"));
    }
    let st = state.clone();
    let a = tokio::task::spawn_blocking(move || st.devices.db.availability(&id, now()))
        .await
        .map_err(|e| ApiError::internal(e.into()))?
        .map_err(|e| ApiError::internal(e.into()))?;
    let mut v = json!(a);
    v["raw_days"] = json!(state.devices.retention.raw_days);
    Ok(Json(v))
}

/// Zustand der Monitoring-Datenbank (Größe, Zeilen, Aufbewahrung).
pub async fn monitoring_stats(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let st = state.clone();
    let mut s = tokio::task::spawn_blocking(move || st.devices.db.stats())
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    s.retention = Some(state.devices.retention);
    // Pfad nicht preisgeben, nur den Dateinamen
    s.path = "monitoring.db".into();
    let mut v = json!(s);
    v["inventory"] = json!(state.devices.inv.stats());
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct MaintainInput {
    /// maintain | vacuum | integrity | purge_history
    pub action: String,
}

/// Wartungsaktionen für die Monitoring-Datenbank (nur Admins, im Audit-Log).
pub async fn monitoring_maintain(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<MaintainInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let action = inp.action;
    let (audit_action, label) = match action.as_str() {
        "maintain" => (
            "monitoring.maintain",
            "Verdichtung und Aufbewahrung ausgeführt",
        ),
        "vacuum" => ("monitoring.vacuum", "Datenbank komprimiert (VACUUM)"),
        "integrity" => ("monitoring.integrity", "Integritätsprüfung"),
        "purge_history" => ("monitoring.purge", "Abfrageverlauf gelöscht"),
        _ => return Err(ApiError::bad_request("Unbekannte Aktion")),
    };
    let st = state.clone();
    let act = action.clone();
    let res = tokio::task::spawn_blocking(move || -> rusqlite::Result<serde_json::Value> {
        let db = &st.devices.db;
        let started = Instant::now();
        let before = db.stats().size_bytes;
        let mut out = json!({});
        match act.as_str() {
            "maintain" => db.maintain(now(), &st.devices.retention)?,
            "vacuum" => db.vacuum(now())?,
            "integrity" => {
                let (ok, msgs) = db.integrity_check(now())?;
                out = json!({"integrity_ok": ok, "messages": msgs});
            }
            _ => db.purge_history()?,
        }
        out["duration_ms"] = json!(started.elapsed().as_millis() as u64);
        out["size_before"] = json!(before);
        out["size_after"] = json!(db.stats().size_bytes);
        Ok(out)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(|e| ApiError::internal(e.into()))?;
    let detail = match res.get("integrity_ok").and_then(|v| v.as_bool()) {
        Some(ok) => format!("{label}: {}", if ok { "ok" } else { "Fehler gefunden" }),
        None => label.to_string(),
    };
    crate::api::audit_pub(&state, &headers, audit_action, &detail);
    let mut res = res;
    res["ok"] = json!(true);
    Ok(Json(res))
}

/// Stündliche Wartung der Monitoring-Datenbank (Verdichtung + Aufbewahrung).
pub fn spawn_maintenance(state: Arc<AppState>) {
    crate::health::supervise("db-maintenance", None, move || {
        let state = state.clone();
        async move {
            loop {
                // Bei unplausibler Uhr oder großem Zeitsprung einmal aussetzen: sonst würden
                // Roh- und Stundenwerte anhand einer falschen Zeit gelöscht
                if let Some(why) = crate::health::maintenance_should_skip() {
                    let msg = format!("Monitoring-Wartung ausgesetzt: {why}");
                    tracing::warn!("{msg}");
                    crate::applog::app(
                        crate::applog::Level::Warn,
                        "monitoring",
                        "monitoring.maintain_skip",
                        &msg,
                        None,
                    );
                } else {
                    let st = state.clone();
                    let ret = state.devices.retention;
                    match tokio::task::spawn_blocking(move || st.devices.db.maintain(now(), &ret))
                        .await
                    {
                        Ok(Ok(_)) => crate::applog::app(
                            crate::applog::Level::Debug,
                            "monitoring",
                            "monitoring.maintain",
                            "Stündliche Wartung abgeschlossen",
                            None,
                        ),
                        Ok(Err(e)) => tracing::warn!("Monitoring-Wartung fehlgeschlagen: {e}"),
                        Err(e) => tracing::warn!("Monitoring-Wartung abgebrochen: {e}"),
                    }
                }
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        }
    });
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
    let admin = require_viewer(&state, &headers)?;
    let limit = q.limit.unwrap_or(200).min(MAX_TRAPS);
    let mut traps = {
        let st = state.clone();
        tokio::task::spawn_blocking(move || st.devices.db.list_traps(q.device.as_deref(), limit))
            .await
            .map_err(|e| ApiError::internal(e.into()))?
    };
    if !admin {
        // SNMPv3-Benutzernamen nur für Admins
        traps.iter_mut().for_each(|t| t.user = None);
        return Ok(Json(json!({
            "traps": traps,
            "read_only": true,
            "mail_recipients": mail_recipients(&state),
            "listeners": *state.devices.trap_listeners.lk(),
            "error": *state.devices.trap_error.lk(),
        })));
    }
    let log = state.devices.traps.lk();
    Ok(Json(json!({
        "traps": traps,
        "dropped_unverified": log.dropped_unverified,
        "dropped_rate": log.dropped_rate,
        "rejected": log.rejected,
        "last_dropped_source": log.last_dropped_source,
        "listeners": *state.devices.trap_listeners.lk(),
        "error": *state.devices.trap_error.lk(),
    })))
}

pub async fn clear_traps(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    {
        let mut log = state.devices.traps.lk();
        log.dropped_unverified = 0;
        log.dropped_rate = 0;
        log.rejected = 0;
        log.last_dropped_source = None;
    }
    {
        let st = state.clone();
        let _ = tokio::task::spawn_blocking(move || st.devices.db.clear_traps()).await;
    }
    crate::api::audit_pub(&state, &headers, "snmp.traps.clear", "");
    Ok(Json(json!({"ok": true})))
}

/// Empfänger der Trap-Mails (nur wenn aktiv) – auch für Nicht-Admins sichtbar.
fn mail_recipients(state: &AppState) -> Vec<String> {
    let m = state.devices.settings().mail;
    if m.enabled {
        m.recipients
    } else {
        Vec::new()
    }
}

#[derive(Deserialize)]
pub struct SettingsInput {
    pub accept_unverified_traps: Option<bool>,
    /// globale Trap-Community (write-only; "" = löschen)
    pub trap_community: Option<String>,
    /// E-Mail-Benachrichtigung bei Traps (Empfänger, Filter, Drosselung;
    /// die SMTP-Felder werden ignoriert, siehe `update_smtp`)
    pub mail: Option<crate::trapmail::MailSettings>,
}

pub async fn update_settings(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<SettingsInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    if let Some(m) = &inp.mail {
        // Nur die Trap-bezogenen Felder übernehmen; die Verbindung zum
        // E-Mail-Server (SMTP) wird separat unter /api/mail/smtp gepflegt.
        let before = state.devices.settings().mail;
        let mut m = crate::trapmail::MailSettings {
            host: before.host.clone(),
            port: before.port,
            security: before.security,
            tls_insecure: before.tls_insecure,
            from: before.from.clone(),
            username: before.username.clone(),
            ..m.clone()
        };
        m.recipients = m
            .recipients
            .iter()
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
        crate::trapmail::validate(&m).map_err(ApiError::bad_request)?;
        if before != m {
            let detail = format!(
                "Trap-Mail {} ({} Empfänger, SMTP {}:{})",
                if m.enabled { "aktiv" } else { "aus" },
                m.recipients.len(),
                m.host,
                m.port
            );
            state.devices.store.wr().settings.mail = m;
            crate::api::audit_pub(&state, &headers, "snmp.mail", &detail);
        }
    }
    if let Some(a) = inp.accept_unverified_traps {
        state.devices.store.wr().settings.accept_unverified_traps = a;
    }
    if let Some(c) = inp.trap_community {
        if c.len() > 64 {
            return Err(ApiError::bad_request("Community zu lang (max. 64 Zeichen)"));
        }
        let s = DeviceSecrets {
            community: if c.is_empty() { None } else { Some(c) },
            ..Default::default()
        };
        s.save(&state.data_dir, GLOBAL_TRAP_SECRET_ID)
            .map_err(|e| ApiError::internal(e.into()))?;
    }
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "snmp.settings",
        "Trap-Einstellungen geändert",
    );
    Ok(Json(
        json!({"ok": true, "settings": state.devices.settings()}),
    ))
}

/// Verbindung zum E-Mail-Server (SMTP) – allgemeine Einstellung unter
/// Sicherheit → E-Mail-Server; genutzt von der Trap-Benachrichtigung.
#[derive(Deserialize)]
pub struct SmtpInput {
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub security: crate::trapmail::SmtpSecurity,
    #[serde(default)]
    pub tls_insecure: bool,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub username: String,
    /// write-only; None = unverändert, "" = löschen
    pub password: Option<String>,
}

fn smtp_json(state: &AppState) -> serde_json::Value {
    let m = state.devices.settings().mail;
    json!({
        "host": m.host,
        "port": m.port,
        "security": m.security,
        "tls_insecure": m.tls_insecure,
        "from": m.from,
        "username": m.username,
        "has_password": crate::vault::device_secret_get(&state.data_dir, crate::trapmail::SMTP_SECRET_ID).is_some(),
        "status": state.devices.mail.lk().status(),
        "recipients": m.recipients,
    })
}

pub async fn get_smtp(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    Ok(Json(smtp_json(&state)))
}

pub async fn update_smtp(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<SmtpInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let before = state.devices.settings().mail;
    let m = crate::trapmail::MailSettings {
        host: inp.host.trim().to_string(),
        port: if inp.port == 0 { 587 } else { inp.port },
        security: inp.security,
        tls_insecure: inp.tls_insecure,
        from: inp.from.trim().to_string(),
        username: inp.username.trim().to_string(),
        ..before.clone()
    };
    crate::trapmail::validate(&m).map_err(ApiError::bad_request)?;
    if let Some(p) = &inp.password {
        if p.len() > 256 {
            return Err(ApiError::bad_request("Passwort zu lang"));
        }
    }
    if let Some(p) = inp.password {
        crate::vault::device_secret_set(
            &state.data_dir,
            crate::trapmail::SMTP_SECRET_ID,
            if p.is_empty() { None } else { Some(&p) },
        )
        .map_err(|e| ApiError::internal(e.into()))?;
    }
    if before != m {
        let detail = format!("SMTP {}:{} ({:?})", m.host, m.port, m.security);
        state.devices.store.wr().settings.mail = m;
        state
            .devices
            .save()
            .map_err(|e| ApiError::internal(e.into()))?;
        crate::api::audit_pub(&state, &headers, "mail.smtp", &detail);
    }
    Ok(Json(smtp_json(&state)))
}

#[derive(Deserialize, Default)]
struct TestMailInput {
    /// optionaler Test-Empfänger statt der Trap-Empfänger
    #[serde(default)]
    to: String,
}

/// Test-Mail mit den gespeicherten Einstellungen (auch wenn der Versand noch aus ist).
pub async fn test_mail(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let inp: TestMailInput = if body.is_empty() {
        TestMailInput::default()
    } else {
        serde_json::from_slice(&body).map_err(|_| ApiError::bad_request("Ungültige Eingabe"))?
    };
    let mut cfg = state.devices.settings().mail;
    if !inp.to.trim().is_empty() {
        cfg.recipients = vec![inp.to.trim().to_string()];
    }
    let mut probe = cfg.clone();
    probe.enabled = true;
    crate::trapmail::validate(&probe).map_err(ApiError::bad_request)?;
    let pw = crate::vault::device_secret_get(&state.data_dir, crate::trapmail::SMTP_SECRET_ID);
    let body = "Test-Mail von AV Pilot: Die E-Mail-Benachrichtigung für SNMP-Traps funktioniert.\n\
                Test mail from AV Pilot: e-mail notification for SNMP traps works.\n"
        .to_string();
    let res = crate::trapmail::send(&cfg, pw, "[AV Pilot] Test-Mail / test mail", body).await;
    let err = res.as_ref().err().map(|e| format!("{e:#}"));
    crate::trapmail::record_result(&state.devices.mail, res);
    crate::api::audit_pub(
        &state,
        &headers,
        "snmp.mail.test",
        if err.is_none() {
            "ok"
        } else {
            "fehlgeschlagen"
        },
    );
    match err {
        None => Ok(Json(json!({"ok": true}))),
        Some(e) => Err(ApiError::bad_request(format!(
            "Versand fehlgeschlagen: {}",
            e.chars().take(300).collect::<String>()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_ports_order_and_limit() {
        let mut d = Device {
            host: "10.0.0.1".into(),
            ..Default::default()
        };
        assert_eq!(reach_ports(&d), vec![80, 443, 22, 23]);
        d.access.port = Some(8080);
        d.services = vec![
            ServiceHit {
                port: 5960,
                banner: None,
            },
            ServiceHit {
                port: 80,
                banner: None,
            },
            ServiceHit {
                port: 1710,
                banner: None,
            },
        ];
        assert_eq!(reach_ports(&d), vec![8080, 5960, 80, 1710, 443, 22]);
    }

    #[tokio::test]
    async fn reach_check_open_and_refused_count_as_reachable() {
        // offener Port
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open = l.local_addr().unwrap().port();
        let d = Device {
            host: "127.0.0.1".into(),
            access: AccessSettings {
                port: Some(open),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(reach_check(&d).await, Ok(true));
        // geschlossener Port: „Verbindung abgelehnt“ heißt trotzdem erreichbar
        drop(l);
        let d = Device {
            host: "127.0.0.1".into(),
            access: AccessSettings {
                port: Some(open),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(reach_check(&d).await, Ok(true));
        // leere Adresse und nicht auflösbarer Name
        assert!(reach_check(&Device::default()).await.is_err());
        let d = Device {
            host: "gibt-es-nicht.invalid".into(),
            ..Default::default()
        };
        assert!(reach_check(&d).await.is_err());
    }

    #[test]
    fn monitored_vs_reach_only() {
        let mut d = Device {
            host: "10.0.0.1".into(),
            ..Default::default()
        };
        assert!(!is_monitored(&d));
        d.monitor.tcp_port = Some(22);
        assert!(is_monitored(&d));
        d.monitor.tcp_port = None;
        d.snmp.enabled = true;
        assert!(is_monitored(&d));
    }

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
        let vb = tlv(
            0x30,
            &[tlv(0x06, &oid_trap), tlv(0x06, &oid_linkup)].concat(),
        );
        let pdu = tlv(
            0xA7,
            &[
                tlv(0x02, &[1]),
                tlv(0x02, &[0]),
                tlv(0x02, &[0]),
                tlv(0x30, &vb),
            ]
            .concat(),
        );
        tlv(
            0x30,
            &[tlv(0x02, &[1]), tlv(0x04, community.as_bytes()), pdu].concat(),
        )
    }

    #[tokio::test]
    async fn hanging_poll_is_cut_off_and_frees_slot_and_claim() {
        let slots = tokio::sync::Semaphore::new(1);
        let id = format!("hang-{}", uuid::Uuid::new_v4());
        {
            let _claim = claim_poll(&id).expect("Anspruch frei");
            // läuft gerade: kein zweiter Anspruch
            assert!(claim_poll(&id).is_none());
            // eine Abfrage, die nie antwortet, endet an der Zeitgrenze
            let r = limited_poll(
                &slots,
                Duration::from_millis(50),
                std::future::pending::<()>(),
            )
            .await;
            assert!(r.is_none());
        }
        // Platz und Anspruch sind wieder frei: das Gerät wird weiter abgefragt
        assert_eq!(slots.available_permits(), 1);
        assert!(claim_poll(&id).is_some());
        // normale Abfrage läuft durch; mehr als die Plätze laufen nicht gleichzeitig
        assert_eq!(
            limited_poll(&slots, Duration::from_secs(5), async { 7 }).await,
            Some(7)
        );
        let held = slots.acquire().await.unwrap();
        let waiting = tokio::time::timeout(
            Duration::from_millis(50),
            limited_poll(&slots, Duration::from_secs(5), async { 1 }),
        )
        .await;
        assert!(waiting.is_err(), "Abfrage lief ohne freien Platz");
        drop(held);
    }

    #[test]
    fn trap_admission_limits_per_source() {
        let (state, dir) = test_state();
        // unplausible Quelle: weder Auswertung noch Weiterleitung
        assert!(!trap_admit(&state, "0.0.0.0".parse().unwrap()));
        let src: IpAddr = "10.9.9.9".parse().unwrap();
        assert!(trap_admit(&state, src));
        let admitted = (0..10_000).filter(|_| trap_admit(&state, src)).count();
        assert!(admitted < 10_000, "Mengenbegrenzung greift nicht");
        assert!(state.devices.traps.lk().dropped_rate > 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn trap_verification_and_storage() {
        let (state, dir) = test_state();
        let mut d = Device {
            id: "dev1".into(),
            name: "Stagebox".into(),
            host: "10.1.2.3".into(),
            ..Default::default()
        };
        let mut s = DeviceSecrets::default();
        assert!(apply_input(
            &mut d,
            DeviceInput {
                community: Some("geheim".into()),
                ..Default::default()
            },
            &mut s
        )
        .is_ok());
        s.save(&state.data_dir, "dev1").unwrap();
        state.devices.store.wr().devices.push(d);
        let src: IpAddr = "10.1.2.3".parse().unwrap();
        // falsche Community → verworfen (Standard: nur verifizierte)
        assert!(handle_trap(&state, &v2c_trap("public"), src).is_none());
        assert_eq!(state.devices.db.list_traps(None, 10).len(), 0);
        assert_eq!(state.devices.traps.lk().dropped_unverified, 1);
        // richtige Community → gespeichert und dem Gerät zugeordnet
        handle_trap(&state, &v2c_trap("geheim"), src);
        {
            let log = state.devices.db.list_traps(None, 10);
            assert_eq!(log.len(), 1);
            let r = &log[0];
            assert!(r.verified);
            assert_eq!(r.device_name.as_deref(), Some("Stagebox"));
            assert_eq!(r.trap_name.as_deref(), Some("linkUp"));
        }
        // Community steht weder in der Monitoring-Datenbank noch im Inventar
        let raw = std::fs::read(dir.join("monitoring.db")).unwrap();
        let wal = std::fs::read(dir.join("monitoring.db-wal")).unwrap_or_default();
        assert!(!raw.windows(6).chain(wal.windows(6)).any(|w| w == b"geheim"));
        state.devices.save().unwrap();
        let raw = std::fs::read(dir.join("devices").join("inventory.db")).unwrap();
        let wal = std::fs::read(dir.join("devices").join("inventory.db-wal")).unwrap_or_default();
        assert!(!raw.windows(6).chain(wal.windows(6)).any(|w| w == b"geheim"));
        // Ratenbegrenzung
        for _ in 0..50 {
            handle_trap(&state, &v2c_trap("geheim"), src);
        }
        assert!(state.devices.traps.lk().dropped_rate > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn device_limit_is_fixed_at_500() {
        assert_eq!(MAX_DEVICES, 500);
        assert_eq!(room_left(0), 500);
        assert_eq!(room_left(499), 1);
        assert_eq!(room_left(500), 0);
        assert_eq!(room_left(650), 0);
    }

    fn dev(id: String, n: usize) -> Device {
        Device {
            id,
            name: format!("G{n}"),
            host: format!("10.1.{}.{}", n / 250, n % 250 + 1),
            ..Default::default()
        }
    }

    #[test]
    fn demo_replace_stops_at_device_limit() {
        let (state, dir) = test_state();
        {
            let mut st = state.devices.store.wr();
            st.devices = (0..490).map(|i| dev(format!("real-{i}"), i)).collect();
        }
        let mut demo: Vec<Device> = (0..30).map(|i| dev(format!("demo-x-{i}"), i)).collect();
        state.devices.demo_replace("demo-x-", &mut demo).unwrap();
        assert_eq!(demo.len(), 10, "nur der freie Platz wird belegt");
        assert_eq!(state.devices.count(), 500);
        // erneutes Laden desselben Szenarios ersetzt nur die eigenen Geräte
        let mut again: Vec<Device> = (0..30).map(|i| dev(format!("demo-x-{i}"), i)).collect();
        state.devices.demo_replace("demo-x-", &mut again).unwrap();
        assert_eq!(again.len(), 10);
        assert_eq!(state.devices.count(), 500);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inventory_over_limit_is_kept_on_restart() {
        // Altbestand über der Grenze (z. B. aus einer Sicherung): nichts wird gelöscht
        let (state, dir) = test_state();
        {
            let mut st = state.devices.store.wr();
            st.devices = (0..620).map(|i| dev(format!("alt-{i}"), i)).collect();
        }
        state.devices.save().unwrap();
        drop(state);
        let state = AppState::load(dir.clone()).unwrap();
        assert_eq!(state.devices.count(), 620);
        assert_eq!(room_left(state.devices.count()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_devices_json_once() {
        let dir = std::env::temp_dir().join(format!("devices-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("devices")).unwrap();
        let old = r#"{"devices":[{"id":"d1","name":"Stagebox","host":"10.0.0.9","group":"Halle 1"}],"settings":{"accept_unverified_traps":true}}"#;
        std::fs::write(dir.join("devices").join("devices.json"), old).unwrap();
        {
            let state = AppState::load(dir.clone()).unwrap();
            let d = state.devices.get("d1").unwrap();
            assert_eq!(d.name, "Stagebox");
            assert!(state.devices.settings().accept_unverified_traps);
            assert!(!dir.join("devices").join("devices.json").exists());
            assert!(dir.join("devices").join("devices.json.migriert").exists());
        }
        // zweiter Start: aus der Datenbank, keine erneute Übernahme
        std::fs::write(
            dir.join("devices").join("devices.json"),
            r#"{"devices":[]}"#,
        )
        .unwrap();
        let state = AppState::load(dir.clone()).unwrap();
        assert!(state.devices.get("d1").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_devices_json_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("devices-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("devices")).unwrap();
        std::fs::write(
            dir.join("devices").join("devices.json"),
            "{\"devices\":[{\"id\":\"d1\",",
        )
        .unwrap();
        let state = AppState::load(dir.clone()).unwrap();
        assert!(state.devices.get("d1").is_none());
        let aside: Vec<_> = std::fs::read_dir(dir.join("devices"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("devices.json.unlesbar-")
            })
            .collect();
        assert_eq!(aside.len(), 1);
        assert_eq!(
            std::fs::read_to_string(aside[0].path()).unwrap(),
            "{\"devices\":[{\"id\":\"d1\","
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn viewer_redaction() {
        let (state, dir) = test_state();
        let mut d = Device {
            id: "d1".into(),
            name: "Enc".into(),
            host: "10.0.0.5".into(),
            ..Default::default()
        };
        d.snmp.v3_user = "usm-geheim".into();
        d.access.username = "login-geheim".into();
        let mut v = device_json(&state, &d);
        assert!(v.get("has_community").is_some());
        redact_for_viewer(&mut v);
        let txt = v.to_string();
        assert!(!txt.contains("has_community") && !txt.contains("has_login_password"));
        assert!(!txt.contains("usm-geheim") && !txt.contains("login-geheim"));
        assert_eq!(v["name"], "Enc");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn standards_manual_and_excluded() {
        let mut d = Device::default();
        d.add_evidence([Evidence {
            standard: AvStandard::Dante,
            source: "mDNS".into(),
        }]);
        d.standards_manual = vec![AvStandard::Aes67];
        assert_eq!(d.standards(), vec![AvStandard::Dante, AvStandard::Aes67]);
        d.standards_excluded = vec![AvStandard::Dante];
        assert_eq!(d.standards(), vec![AvStandard::Aes67]);
    }

    #[test]
    fn input_validation() {
        let mut d = Device::default();
        let mut s = DeviceSecrets::default();
        assert!(apply_input(
            &mut d,
            DeviceInput {
                host: Some("bad host;rm".into()),
                ..Default::default()
            },
            &mut s
        )
        .is_err());
        assert!(apply_input(
            &mut d,
            DeviceInput {
                mac: Some("zz:00".into()),
                ..Default::default()
            },
            &mut s
        )
        .is_err());
        apply_input(
            &mut d,
            DeviceInput {
                host: Some("10.0.0.1".into()),
                group: Some(" Halle 1 // FOH ".into()),
                mac: Some("00-1D-C1-AA-BB-CC".into()),
                ..Default::default()
            },
            &mut s,
        )
        .ok()
        .expect("gültige Eingabe");
        assert_eq!(d.group, "Halle 1/FOH");
        assert_eq!(d.vendor.as_deref(), Some("Audinate"));
        assert!(d.standards().contains(&AvStandard::Dante));
        // v3 mit zu kurzem Passwort wird abgelehnt
        let snmp = SnmpSettings {
            enabled: true,
            version: SnmpVersion::V3,
            v3_user: "mon".into(),
            ..Default::default()
        };
        let r = apply_input(
            &mut d,
            DeviceInput {
                snmp: Some(snmp),
                auth_pass: Some("kurz".into()),
                priv_pass: Some("auchkurz".into()),
                ..Default::default()
            },
            &mut s,
        );
        assert!(r.is_err());
    }

    #[test]
    fn rejected_trap_log_is_throttled_per_source() {
        assert_eq!(
            reject_log_due("test-reject", "198.51.100.7").as_deref(),
            Some("")
        );
        for _ in 0..50 {
            assert!(reject_log_due("test-reject", "198.51.100.7").is_none());
        }
        // andere Quelle bzw. andere Art: eigene Meldung
        assert!(reject_log_due("test-reject", "198.51.100.8").is_some());
        assert!(reject_log_due("test-unverified", "198.51.100.7").is_some());
    }

    #[test]
    fn poll_claim_is_exclusive_until_dropped() {
        let c = claim_poll("test-claim-1").expect("erste Abfrage");
        assert!(
            claim_poll("test-claim-1").is_none(),
            "zweite Abfrage parallel eingeplant"
        );
        assert!(claim_poll("test-claim-2").is_some());
        drop(c);
        assert!(
            claim_poll("test-claim-1").is_some(),
            "nach Ende wieder frei"
        );
    }
}
