//! Demo-Szenarien: fertige Beispiel-Installationen (Leitstelle, TV-Sender, Konferenzbereich,
//! Event-Arena …) mit Verbindungen, Geräten, Verlauf, Alarmen und Traps.
//!
//! Die Szenarien liegen als JSON in `demo/scenarios/` und werden zur Compile-Zeit eingebettet.
//! Alle IDs beginnen mit `demo-<szenario>-` (Gruppen, Verbindungen, Geräte) bzw. `demo_<szenario>`
//! (eigene Standards). Daran erkennt die App Demo-Geräte: Sie werden NIE über das Netz abgefragt,
//! sondern hier simuliert (Tagesverlauf je Szenario, geplante Störungen). Die simulierten Werte
//! laufen durch dieselbe Alarm-Auswertung wie echte Messwerte; Mails/Webhooks gibt es für
//! Demo-Geräte nicht. Entfernen löscht alles mit dem Präfix wieder.
#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use axum::extract::{Path as AxPath, State};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

use crate::alerts::{Alert, EventKind};
use crate::api::ApiError;
use crate::av::{AvStandard, Evidence};
use crate::devices::{Device, DeviceStatus, TrapRecord};
use crate::metrics::MetricValue;
use crate::state::AppState;

/// Präfix aller Demo-IDs
pub const PREFIX: &str = "demo-";
/// Abstand der nachträglich erzeugten Verlaufswerte (Sekunden)
const BACKFILL_STEP: i64 = 300;
/// Ortszeit der Simulation (Mitteleuropa, ohne Sommerzeit – genügt für Tagesverläufe)
const TZ_OFFSET: i64 = 3600;
/// 1970-01-05 war ein Montag: Wochen-Anker für Ereignisse
const MONDAY: i64 = 4 * 86_400;

static FILES: &[&str] = &[
    include_str!("../demo/scenarios/leitstelle.json"),
    include_str!("../demo/scenarios/tv-sender.json"),
    include_str!("../demo/scenarios/konferenz.json"),
    include_str!("../demo/scenarios/arena.json"),
    include_str!("../demo/scenarios/campus.json"),
    include_str!("../demo/scenarios/museum.json"),
    include_str!("../demo/scenarios/kirche.json"),
    include_str!("../demo/scenarios/hotel.json"),
    include_str!("../demo/scenarios/schiff.json"),
];

// ---------------------------------------------------------------------------
// Szenario-Format
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Text {
    pub de: String,
    pub en: String,
    pub fr: String,
    // Seit v1.90 in allen elf Sprachen der Oberfläche (fehlt eine, zeigt die App Englisch)
    pub it: String,
    pub pl: String,
    pub es: String,
    pub cs: String,
    pub da: String,
    pub sv: String,
    pub fi: String,
    pub nl: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Scenario {
    /// Kennung [a-z0-9], Teil aller IDs
    pub id: String,
    pub icon: String,
    pub title: Text,
    pub summary: Text,
    /// Wurzel im Gerätebaum, z. B. „Demo Leitstelle Nordhafen“
    pub group: String,
    /// Tagesverlauf der Auslastung (siehe load())
    pub pattern: String,
    /// Abfrageintervall der Szenario-Gruppe (Sekunden)
    pub interval: u32,
    pub conn_groups: Vec<ConnGroupSpec>,
    pub connections: Vec<ConnSpec>,
    pub custom_standards: Vec<serde_json::Value>,
    /// Netze an den (simulierten) Schnittstellen: LAN-Name, VLANs, Zuordnung der Geräte
    pub networks: Vec<NetSpec>,
    /// Anzeige-Link für die Statusanzeige (Schlüssel wird beim Laden einmal gezeigt)
    pub display: Option<DisplaySpec>,
    /// Benutzergruppe mit dem Recht „Alarme quittieren“
    pub ack_group: String,
    /// Makros/Skripte (Multi-Exec), für alle freigegeben
    pub macros: Vec<MacroSpec>,
    /// Firmware-Ablage mit Installationsverlauf
    pub firmware: Vec<FwSpec>,
    /// Handbücher/Datenblätter (als kleine PDF erzeugt)
    pub manuals: Vec<ManualSpec>,
    pub devices: Vec<DeviceSpec>,
}

/// Netz an einer Schnittstelle des Controllers (eth0 … eth5, wlan0)
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct NetSpec {
    pub iface: String,
    /// LAN-Name in der Statusanzeige
    pub name: String,
    pub vlans: Vec<u16>,
    /// Gerätegruppen (relativ zur Szenario-Gruppe, längster Treffer gewinnt)
    pub groups: Vec<String>,
    /// einzelne Gerätevorlagen (Schlüssel), gehen den Gruppen vor
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct DisplaySpec {
    pub name: String,
    /// nur diese Schnittstellen (leer = alle)
    pub ifaces: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct MacroSpec {
    /// Ordner unterhalb von „Demo <Szenario>“
    pub folder: String,
    pub name: String,
    pub kind: String,
    pub description: String,
    pub commands: Vec<String>,
    pub variables: Vec<crate::models::MacroVar>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct FwSpec {
    #[serde(rename = "type")]
    pub fw_type: String,
    pub version: String,
    pub file: String,
    pub notes: String,
    /// empfohlene Version des Gerätetyps
    pub current: bool,
    /// ssh | http
    pub method: String,
    /// tftp | sftp | http
    pub transfer: String,
    pub installs: Vec<InstallSpec>,
}

/// Installationen einer Firmware: vor `ago` Tagen (erledigt) oder in `in` Stunden (geplant)
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct InstallSpec {
    /// Gerätevorlage (Schlüssel)
    pub devices: String,
    pub ago: f64,
    #[serde(rename = "in")]
    pub in_hours: f64,
    /// nur diese Exemplare (leer = alle)
    pub only: Vec<u32>,
    /// diese Exemplare schlagen fehl
    pub failed: Vec<u32>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ManualSpec {
    pub vendor: String,
    pub model: String,
    pub title: String,
    pub kind: String,
    /// Inhalt (eine Zeile je Eintrag)
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ConnGroupSpec {
    pub key: String,
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ConnSpec {
    pub name: String,
    pub group: String,
    pub protocol: String,
    pub host: String,
    pub port: Option<u16>,
    pub username: String,
    pub notes: String,
    pub domain: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct DeviceSpec {
    pub key: String,
    pub name: String,
    pub host: String,
    /// so viele gleichartige Geräte ({n} bzw. {nn} im Namen, Host fortlaufend)
    pub count: u32,
    pub group: String,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub location: Option<String>,
    pub mac: Option<String>,
    pub notes: String,
    pub kind: String,
    /// [Standard, Quelle] wie aus der Discovery
    pub evidence: Vec<(String, String)>,
    pub manual: Vec<String>,
    pub services: Vec<(u16, Option<String>)>,
    pub mdns: Vec<String>,
    pub sap: Vec<String>,
    pub lighting: Vec<String>,
    pub platform: Option<crate::platforms::PlatformInfo>,
    /// [Standard, Anzeige] wie aus der Discovery (Versionen/Varianten, z. B. ["ndi", "NDI|HX3"])
    pub variants: Vec<(String, String)>,
    /// Streams [Quelle, Name, Adresse bzw. SDP] ({n}, {nn}, {host} werden ersetzt)
    pub streams: Vec<(String, String, String)>,
    pub sys_descr: Option<String>,
    pub sys_object_id: Option<String>,
    pub tcp_port: Option<u16>,
    pub access: Option<crate::devices::AccessSettings>,
    /// Netzwerkschnittstelle (simuliert, z. B. „eth1“) – für die Statusanzeige
    pub interface: Option<String>,
    pub sim: Sim,
    pub events: Vec<EventSpec>,
}

/// Grundwerte der Simulation (fehlend = Messgröße gibt es bei diesem Gerät nicht)
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Sim {
    pub cpu: Option<f64>,
    pub mem: Option<f64>,
    pub disk: Option<f64>,
    pub temp: Option<f64>,
    pub if_util: Option<f64>,
    pub mcast: Option<f64>,
    pub ptp: Option<f64>,
    pub poe: Option<f64>,
    pub igmp: Option<f64>,
    pub rtt: Option<f64>,
    /// [Schnittstellen up, down]
    pub ifs: Option<(u32, u32)>,
    /// Hersteller-API (Crestron/AMX/Lightware) wird mit abgefragt
    pub api: bool,
    /// Auslastung folgt nicht dem Tagesverlauf (z. B. Core-Switch, Server)
    pub flat: bool,
}

/// Geplante Störung: alle `every` Stunden ab Stunde `at` (Ortszeit, ab Montag 0 Uhr) für `dur`
/// Minuten. `every` = 0: dauerhaft. `m` = Messgröße, „down“ (nicht erreichbar) oder „trap“.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct EventSpec {
    pub m: String,
    pub v: f64,
    pub every: f64,
    pub at: f64,
    pub dur: f64,
    /// nur für dieses Exemplar (bei count > 1, ab 1)
    pub n: Option<u32>,
    /// Trap-Name bei m = „trap“ (coldStart, linkDown, authenticationFailure …)
    pub trap: Option<String>,
}

impl EventSpec {
    fn period(&self) -> i64 {
        (self.every * 3600.0) as i64
    }
    fn len(&self) -> i64 {
        ((self.dur * 60.0) as i64).max(60)
    }
    fn offset(&self) -> i64 {
        (self.at * 3600.0) as i64
    }
    /// Beginn des letzten Auftretens bis einschließlich t (Unix-Zeit)
    fn last_start(&self, t: i64) -> Option<i64> {
        let p = self.period();
        if p <= 0 {
            return None;
        }
        let rel = t + TZ_OFFSET - MONDAY - self.offset();
        Some(t - rel.rem_euclid(p))
    }
    fn active(&self, t: i64) -> bool {
        if self.every <= 0.0 {
            return true;
        }
        self.last_start(t)
            .map(|s| t - s < self.len())
            .unwrap_or(false)
    }
    /// Beginn- und Endzeitpunkte im Zeitraum (from, to]
    fn edges(&self, from: i64, to: i64) -> Vec<(i64, bool)> {
        let p = self.period();
        let mut out = Vec::new();
        if p <= 0 || to <= from {
            return out;
        }
        let Some(mut s) = self.last_start(to) else {
            return out;
        };
        // auch Auftreten, die vor `from` begonnen haben und darin enden
        while s + self.len() > from {
            if s > from && s <= to {
                out.push((s, true));
            }
            let e = s + self.len();
            if e > from && e <= to {
                out.push((e, false));
            }
            s -= p;
            if out.len() > 10_000 {
                break;
            }
        }
        out.sort();
        out
    }
}

/// Eingebettete Szenarien (fehlerhafte Dateien werden übersprungen und gemeldet)
pub static SCENARIOS: LazyLock<Vec<Scenario>> = LazyLock::new(|| {
    FILES
        .iter()
        .filter_map(|s| match serde_json::from_str::<Scenario>(s) {
            Ok(sc) => Some(sc),
            Err(e) => {
                tracing::error!("Demo-Szenario fehlerhaft: {e}");
                None
            }
        })
        .collect()
});

/// Geräte-ID → (Szenario, Gerätevorlage, Exemplar ab 1)
static INDEX: LazyLock<HashMap<String, (usize, usize, u32)>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    for (si, sc) in SCENARIOS.iter().enumerate() {
        for (di, d) in sc.devices.iter().enumerate() {
            for n in 1..=d.count.max(1) {
                m.insert(device_id(sc, d, n), (si, di, n));
            }
        }
    }
    m
});

pub fn is_demo(id: &str) -> bool {
    id.starts_with(PREFIX)
}

fn scenario(id: &str) -> Option<&'static Scenario> {
    SCENARIOS.iter().find(|s| s.id == id)
}

fn id_prefix(sc: &Scenario) -> String {
    format!("{PREFIX}{}-", sc.id)
}

fn device_id(sc: &Scenario, d: &DeviceSpec, n: u32) -> String {
    if d.count > 1 {
        format!("{}{}{n}", id_prefix(sc), d.key)
    } else {
        format!("{}{}", id_prefix(sc), d.key)
    }
}

/// Präfix eigener Standards eines Szenarios (CustomId: nur a-z, 0-9, _)
fn custom_prefix(sc: &Scenario) -> String {
    format!("demo_{}", sc.id.replace('-', "_"))
}

/// Platzhalter {n}/{nn} ersetzen
fn fill(s: &str, n: u32) -> String {
    s.replace("{nn}", &format!("{n:02}"))
        .replace("{n}", &n.to_string())
}

/// IPv4-Host um n-1 weiterzählen (letztes Oktett)
fn host_n(h: &str, n: u32) -> String {
    match h.parse::<std::net::Ipv4Addr>() {
        Ok(ip) if n > 1 => {
            let v = u32::from(ip).wrapping_add(n - 1);
            std::net::Ipv4Addr::from(v).to_string()
        }
        _ => h.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Simulation
// ---------------------------------------------------------------------------

/// deterministisches Rauschen in [-1, 1] (splitmix64)
fn noise(seed: &str, salt: &str, t: i64) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes().chain(salt.bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    let mut z = h.wrapping_add((t as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z as f64 / u64::MAX as f64) * 2.0 - 1.0
}

/// weiches Rauschen: lineare Interpolation zwischen Stützstellen alle 15 Minuten
fn smooth(seed: &str, salt: &str, t: i64) -> f64 {
    let s = 900;
    let a = t.div_euclid(s);
    let f = (t.rem_euclid(s)) as f64 / s as f64;
    noise(seed, salt, a) * (1.0 - f) + noise(seed, salt, a + 1) * f
}

fn bell(h: f64, c: f64, w: f64) -> f64 {
    (-((h - c) / w).powi(2)).exp()
}

/// Auslastung 0..1 nach Tagesverlauf des Szenarios
pub fn load_factor(pattern: &str, t: i64) -> f64 {
    let lt = t + TZ_OFFSET;
    let h = (lt.rem_euclid(86_400)) as f64 / 3600.0;
    // 0 = Montag
    let wd = (lt - MONDAY).div_euclid(86_400).rem_euclid(7);
    let between = |a: f64, b: f64| h >= a && h < b;
    let v: f64 = match pattern {
        // Leitstelle: rund um die Uhr, Tagschicht etwas lebhafter
        "24x7" => 0.55 + 0.25 * bell(h, 14.0, 5.0) - 0.1 * bell(h, 3.5, 2.0),
        // Rundfunk: Mittagsmagazin, Vorabend und Hauptnachrichten
        "broadcast" => {
            0.55 + 0.15 * bell(h, 12.5, 1.2) + 0.35 * bell(h, 19.5, 1.5) + 0.2 * bell(h, 22.0, 1.0)
        }
        // Büro/Konferenz: werktags 8–18 Uhr
        "office" | "campus" => {
            let end = if pattern == "campus" { 20.0 } else { 18.5 };
            if wd < 5 && between(7.5, end) {
                0.55 + 0.3 * bell(h, 10.5, 1.8) + 0.3 * bell(h, 14.5, 1.8)
            } else {
                0.06
            }
        }
        // Arena: Veranstaltungen Mi, Fr, Sa abends; Sa Probe am Mittag
        "event" => {
            let show_day = matches!(wd, 2 | 4 | 5);
            if show_day && between(18.0, 23.5) {
                0.85 + 0.15 * bell(h, 21.0, 1.0)
            } else if show_day && between(14.0, 18.0) {
                0.45
            } else if wd == 5 && between(10.0, 14.0) {
                0.35
            } else {
                0.08
            }
        }
        // Museum: Di–So 10–18 Uhr, donnerstags lange Nacht bis 21 Uhr, montags geschlossen
        "museum" => {
            if wd == 0 {
                0.05
            } else if between(10.0, 18.0) || (wd == 3 && between(18.0, 21.0)) {
                0.6 + 0.2 * bell(h, 14.0, 2.0)
            } else {
                0.08
            }
        }
        // Gemeinde: Sonntagsgottesdienst, Mittwochabend, Samstag Probe
        "worship" => {
            if wd == 6 && between(9.0, 12.5) {
                0.95
            } else if wd == 2 && between(19.0, 21.0) {
                0.6
            } else if wd == 5 && between(17.0, 19.0) {
                0.45
            } else {
                0.05
            }
        }
        // Hotel: Tagungen werktags, Bankette/Bar abends
        "hotel" => {
            0.25 + if wd < 5 {
                0.45 * bell(h, 11.0, 2.5)
            } else {
                0.0
            } + 0.4 * bell(h, 21.0, 1.8)
        }
        // Schiff: Tagesprogramm, Shows am Abend
        "ship" => 0.35 + 0.2 * bell(h, 11.0, 2.5) + 0.55 * bell(h, 21.0, 1.5),
        _ => 0.5,
    };
    v.clamp(0.0, 1.0)
}

/// Ergebnis einer simulierten Abfrage
pub struct SimResult {
    pub status: DeviceStatus,
    pub values: Vec<MetricValue>,
    pub rtt_ms: Option<f64>,
}

fn mv(metric: &str, inst: &str, label: &str, v: f64) -> MetricValue {
    MetricValue::new(metric, inst, label, (v * 100.0).round() / 100.0)
}

/// Simuliert eine Abfrage zum Zeitpunkt t. None: kein Demo-Gerät.
pub fn simulate(dev: &Device, t: i64) -> Option<SimResult> {
    if !is_demo(&dev.id) {
        return None;
    }
    let Some(&(si, di, n)) = INDEX.get(&dev.id) else {
        // Szenario-Datei geändert/entfernt: Gerät bleibt sichtbar, gilt als erreichbar
        return Some(SimResult {
            status: DeviceStatus {
                state: "up".into(),
                checked_at: t,
                snmp_ok: Some(true),
                ..Default::default()
            },
            values: Vec::new(),
            rtt_ms: Some(2.0),
        });
    };
    let sc = &SCENARIOS[si];
    let spec = &sc.devices[di];
    let s = &spec.sim;
    let id = dev.id.as_str();
    let l = if s.flat {
        0.5 + 0.05 * smooth(id, "flat", t)
    } else {
        load_factor(&sc.pattern, t)
    };
    let ev: Vec<&EventSpec> = spec
        .events
        .iter()
        .filter(|e| e.n.map(|x| x == n).unwrap_or(true) && e.active(t))
        .collect();
    let ev_val = |m: &str| {
        ev.iter()
            .find(|e| e.m == m)
            .map(|e| e.v * (1.0 + 0.02 * noise(id, m, t)))
    };
    let mut st = DeviceStatus {
        checked_at: t,
        ..Default::default()
    };
    if ev.iter().any(|e| e.m == "down") {
        st.state = "down".into();
        st.snmp_ok = Some(false);
        if dev.monitor.tcp_port.is_some() {
            st.tcp_ok = Some(false);
        }
        if s.api {
            st.api_ok = Some(false);
        }
        st.error = Some("Keine Antwort (Demo-Simulation)".into());
        return Some(SimResult {
            status: st,
            values: Vec::new(),
            rtt_ms: None,
        });
    }
    st.state = "up".into();
    st.snmp_ok = Some(true);
    if dev.monitor.tcp_port.is_some() {
        st.tcp_ok = Some(true);
    }
    // Laufzeit seit dem letzten simulierten Ausfall (sonst ~40 Tage)
    let boot = spec
        .events
        .iter()
        .filter(|e| e.m == "down" && e.n.map(|x| x == n).unwrap_or(true))
        .filter_map(|e| e.last_start(t).map(|s| s + e.len()))
        .filter(|b| *b <= t)
        .max()
        .unwrap_or(t - 40 * 86_400 - (noise(id, "boot", 0).abs() * 20.0 * 86_400.0) as i64);
    st.uptime = Some(crate::snmp::format_ticks(
        (((t - boot).max(0) as u64 * 100).min(u32::MAX as u64)) as u32,
    ));
    let mut values = Vec::new();
    let r = |salt: &str, amp: f64| 1.0 + amp * smooth(id, salt, t);
    if let Some(b) = s.cpu {
        let v = ev_val("cpu").unwrap_or(b * (0.55 + 0.75 * l) * r("cpu", 0.12));
        values.push(mv("cpu", "", "", v.clamp(0.5, 100.0)));
    }
    if let Some(b) = s.mem {
        let v = ev_val("mem").unwrap_or(b + 4.0 * l + 1.5 * smooth(id, "mem", t));
        values.push(mv("mem", "", "", v.clamp(1.0, 100.0)));
    }
    if let Some(b) = s.disk {
        values.push(mv(
            "disk",
            "",
            "",
            ev_val("disk").unwrap_or(b + 0.3 * smooth(id, "disk", t)),
        ));
    }
    if let Some(b) = s.temp {
        let v = ev_val("temp").unwrap_or(b + 7.0 * l + 1.2 * smooth(id, "temp", t));
        values.push(mv("temp", "1", "Gehäuse", v));
    }
    if let Some(b) = s.if_util {
        let v = ev_val("if_util").unwrap_or(b * (0.15 + 0.95 * l) * r("ifu", 0.1));
        values.push(mv("if_util", "1", "Uplink", v.clamp(0.0, 100.0)));
    }
    if let Some(b) = s.mcast {
        let v = ev_val("if_mcast").unwrap_or(b * (0.3 + 0.8 * l) * r("mc", 0.05));
        values.push(mv("if_mcast", "1", "Uplink", v.max(0.0).round()));
    }
    if let Some(b) = s.ptp {
        let v = ev_val("ptp_offset").unwrap_or(b * (1.0 + 0.6 * smooth(id, "ptp", t)).abs());
        values.push(mv("ptp_offset", "0", "PTP-Domäne 0", v));
    }
    if let Some(b) = s.poe {
        let v = ev_val("poe_budget").unwrap_or(b + 6.0 * l + 1.0 * smooth(id, "poe", t));
        values.push(mv("poe_budget", "1", "PoE-Budget", v.clamp(0.0, 100.0)));
    }
    if let Some(b) = s.igmp {
        let v = ev_val("igmp_groups").unwrap_or(b * (0.5 + 0.6 * l));
        values.push(mv("igmp_groups", "", "", v.round().max(0.0)));
    }
    if s.api {
        let down = ev_val("api_down").is_some();
        st.api_ok = Some(!down);
        values.push(mv(
            "api_down",
            "",
            "Hersteller-API",
            if down { 1.0 } else { 0.0 },
        ));
        if down {
            st.error = Some("Hersteller-API antwortet nicht (Demo-Simulation)".into());
        }
    }
    // Fehlerzustände nur, solange ein Ereignis läuft
    for (m, inst, label) in [
        ("fan", "1", "Lüfter 1"),
        ("psu", "2", "Netzteil 2"),
        ("if_errors", "1", "Uplink"),
        ("if_discards", "1", "Uplink"),
        ("link_lost", "1", "Port 1"),
        ("poe_fault", "1", "Port 1"),
        ("ptp_fault", "0", "PTP-Domäne 0"),
        ("igmp_querier", "", ""),
        ("reboot", "", ""),
    ] {
        if let Some(v) = ev_val(m) {
            values.push(mv(m, inst, label, v.round()));
        }
    }
    if let Some((up, down)) = s.ifs {
        let lost = if ev_val("link_lost").is_some() { 1 } else { 0 };
        st.ifs_up = Some(up.saturating_sub(lost));
        st.ifs_down = Some(down + lost);
    }
    let rtt = ev_val("rtt")
        .unwrap_or(s.rtt.unwrap_or(2.0) * (1.0 + 0.4 * l) * r("rtt", 0.25))
        .max(0.2);
    Some(SimResult {
        status: st,
        values,
        rtt_ms: Some((rtt * 10.0).round() / 10.0),
    })
}

/// Traps, die ein Demo-Gerät im Zeitraum (from, to] „gesendet“ hätte.
pub fn traps_between(dev: &Device, from: i64, to: i64) -> Vec<TrapRecord> {
    let Some(&(si, di, n)) = INDEX.get(&dev.id) else {
        return Vec::new();
    };
    let spec = &SCENARIOS[si].devices[di];
    let mut out = Vec::new();
    for e in spec
        .events
        .iter()
        .filter(|e| e.n.map(|x| x == n).unwrap_or(true))
    {
        for (ts, start) in e.edges(from, to) {
            let name = match (e.m.as_str(), start) {
                ("down", false) => Some("coldStart"),
                ("link_lost", true) => Some("linkDown"),
                ("link_lost", false) => Some("linkUp"),
                ("trap", true) => e.trap.as_deref(),
                _ => None,
            };
            if let Some(name) = name {
                out.push(trap(dev, ts, name));
            }
        }
    }
    out
}

fn trap(dev: &Device, ts: i64, name: &str) -> TrapRecord {
    let (oid, vb): (&str, Vec<(String, String)>) = match name {
        "coldStart" => ("1.3.6.1.6.3.1.1.5.1", vec![]),
        "warmStart" => ("1.3.6.1.6.3.1.1.5.2", vec![]),
        "linkDown" | "linkUp" => (
            if name == "linkDown" {
                "1.3.6.1.6.3.1.1.5.3"
            } else {
                "1.3.6.1.6.3.1.1.5.4"
            },
            vec![
                ("1.3.6.1.2.1.2.2.1.1.1".into(), "1".into()),
                ("1.3.6.1.2.1.2.2.1.7.1".into(), "1".into()),
                (
                    "1.3.6.1.2.1.2.2.1.8.1".into(),
                    if name == "linkDown" { "2" } else { "1" }.into(),
                ),
            ],
        ),
        "authenticationFailure" => ("1.3.6.1.6.3.1.1.5.5", vec![]),
        _ => ("1.3.6.1.6.3.1.1.5.1", vec![]),
    };
    TrapRecord {
        id: 0,
        ts,
        source: format!("{}:161", dev.host),
        device_id: Some(dev.id.clone()),
        device_name: Some(dev.name.clone()),
        verified: true,
        version: "v2c".into(),
        kind: "trap".into(),
        trap_oid: oid.into(),
        trap_name: Some(name.into()),
        uptime: None,
        user: None,
        varbinds: vb,
    }
}

// ---------------------------------------------------------------------------
// Laden und Entfernen
// ---------------------------------------------------------------------------

fn build_devices(sc: &Scenario, now: i64) -> Vec<Device> {
    let mut out = Vec::new();
    for d in &sc.devices {
        for n in 1..=d.count.max(1) {
            let mut dev = Device {
                id: device_id(sc, d, n),
                name: fill(&d.name, n),
                host: host_n(&d.host, n),
                group: if d.group.is_empty() {
                    sc.group.clone()
                } else {
                    format!("{}/{}", sc.group, fill(&d.group, n))
                },
                mac: d.mac.as_deref().map(|m| fill(m, n)),
                vendor: d.vendor.clone(),
                model: d.model.clone(),
                location: d.location.as_deref().map(|l| fill(l, n)),
                notes: fill(&d.notes, n),
                kind: d.kind.clone(),
                services: d
                    .services
                    .iter()
                    .map(|(port, banner)| crate::devices::ServiceHit {
                        port: *port,
                        banner: banner.clone(),
                    })
                    .collect(),
                mdns_names: d.mdns.iter().map(|m| fill(m, n)).collect(),
                sap_sessions: d.sap.iter().map(|m| fill(m, n)).collect(),
                lighting: d.lighting.iter().map(|m| fill(m, n)).collect(),
                platform: d.platform.clone().map(|mut p| {
                    p.name = fill(&p.name, n);
                    p.serial = fill(&p.serial, n);
                    p.detail = p.detail.iter().map(|x| fill(x, n)).collect();
                    p
                }),
                sys_descr: d.sys_descr.clone(),
                sys_object_id: d.sys_object_id.clone(),
                sys_name: Some(fill(&d.name, n).to_lowercase().replace(' ', "-")),
                interface: device_iface(sc, d),
                created: now - 45 * 86_400,
                updated: now,
                last_seen: Some(now),
                ..Default::default()
            };
            dev.evidence = d
                .evidence
                .iter()
                .filter_map(|(k, src)| {
                    AvStandard::from_key(&custom_key(sc, k)).map(|s| Evidence {
                        standard: s,
                        source: src.clone(),
                    })
                })
                .collect();
            dev.evidence.sort();
            for (i, (src, name, data)) in d.streams.iter().enumerate() {
                let data = fill(data, n).replace("{host}", &dev.host);
                let sdp = data.starts_with("v=0");
                dev.streams.push(crate::streams::Stream {
                    id: format!("demo{i}"),
                    name: fill(name, n),
                    source: src.clone(),
                    url: if sdp { String::new() } else { data.clone() },
                    sdp: if sdp { data } else { String::new() },
                    updated: now,
                });
            }
            // Versionen/Varianten: angegebene + abgeleitete (z. B. Dante + AES67 = AES67-Modus)
            let given = d.variants.iter().filter_map(|(k, label)| {
                AvStandard::from_key(&custom_key(sc, k))
                    .map(|s| crate::avvar::var(s, label.clone(), "Demo-Szenario"))
            });
            dev.variants = crate::avvar::finish(given.collect(), &dev.evidence);
            dev.standards_manual = d
                .manual
                .iter()
                .filter_map(|k| AvStandard::from_key(&custom_key(sc, k)))
                .collect();
            dev.snmp.enabled = true;
            dev.snmp.poll_inherit = true;
            dev.monitor.tcp_port = d.tcp_port;
            dev.monitor.traps = true;
            if let Some(a) = &d.access {
                dev.access = a.clone();
            }
            out.push(dev);
        }
    }
    out
}

/// Schnittstelle einer Gerätevorlage: fest am Gerät, sonst über `networks`
/// (Schlüssel vor Gruppe, längster Gruppenpfad gewinnt).
fn device_iface(sc: &Scenario, d: &DeviceSpec) -> Option<String> {
    if let Some(i) = d.interface.as_deref().filter(|i| !i.is_empty()) {
        return Some(i.to_string());
    }
    if let Some(n) = sc
        .networks
        .iter()
        .find(|n| n.keys.iter().any(|k| k == &d.key))
    {
        return Some(n.iface.clone());
    }
    let mut best: Option<(&NetSpec, usize)> = None;
    for n in &sc.networks {
        for g in &n.groups {
            if crate::macros::in_folder(&d.group, g) && best.is_none_or(|(_, l)| g.len() > l) {
                best = Some((n, g.len()));
            }
        }
    }
    best.map(|(n, _)| n.iface.clone())
}

/// „c_museum“ im Szenario → „c_demo_museum_museum“ (eigene Standards bekommen das Szenario-Präfix)
fn custom_key(sc: &Scenario, k: &str) -> String {
    match k.strip_prefix(crate::av::CUSTOM_PREFIX) {
        Some(rest) => format!("{}{}_{rest}", crate::av::CUSTOM_PREFIX, custom_prefix(sc)),
        None => k.to_string(),
    }
}

fn build_connections(
    sc: &Scenario,
    owner: Option<String>,
) -> (Vec<crate::models::Group>, Vec<crate::models::Connection>) {
    let p = id_prefix(sc);
    let groups: Vec<crate::models::Group> = sc
        .conn_groups
        .iter()
        .map(|g| crate::models::Group {
            id: format!("{p}g-{}", g.key),
            name: g.name.clone(),
            color: g.color.clone(),
            owner: None,
        })
        .collect();
    let conns = sc
        .connections
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let port = c.port.unwrap_or(match c.protocol.as_str() {
                "rdp" => 3389,
                "vnc" => 5900,
                "telnet" => 23,
                _ => 22,
            });
            serde_json::from_value(json!({
                "id": format!("{p}c{:02}", i + 1),
                "name": c.name,
                "group_id": if c.group.is_empty() { None } else { Some(format!("{p}g-{}", c.group)) },
                "host": c.host,
                "port": port,
                "username": c.username,
                "auth_method": "password",
                "protocol": if c.protocol.is_empty() { "ssh" } else { c.protocol.as_str() },
                "notes": c.notes,
                "domain": c.domain,
                "owner": owner,
            }))
            .ok()
        })
        .collect();
    (groups, conns)
}

fn build_custom(sc: &Scenario, now: i64) -> Vec<crate::customstd::CustomStandard> {
    sc.custom_standards
        .iter()
        .filter_map(|v| {
            let c: crate::customstd::CustomStandard = serde_json::from_value(v.clone()).ok()?;
            let mut c = crate::customstd::validate(&c).ok()?;
            c.id = format!("{}_{}", custom_prefix(sc), c.id);
            c.created = now;
            c.updated = now;
            crate::av::CustomId::new(&c.id).map(|_| c)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Weitere Demo-Daten: LAN-Namen, Anzeige-Link, Quittier-Gruppe, Makros,
// Firmware mit Installationsverlauf, Handbücher
// ---------------------------------------------------------------------------

/// Kennung, unter der Demo-Handbücher abgelegt werden („Hinzugefügt von“)
fn demo_adder(sc: &Scenario) -> String {
    format!("demo:{}", sc.id)
}

/// ID der Quittier-Gruppe eines Szenarios
fn ack_group_id(sc: &Scenario) -> String {
    format!("{}ack", id_prefix(sc))
}

fn build_macros(sc: &Scenario, owner: Option<String>, now: i64) -> Vec<crate::models::Snippet> {
    let p = id_prefix(sc);
    sc.macros
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let mut s = crate::models::Snippet {
                id: format!("{p}m{:02}", i + 1),
                name: m.name.clone(),
                category: format!("{}/{}", sc.group, m.folder),
                commands: m.commands.clone(),
                owner: owner.clone(),
                created_at: now - 30 * 86_400,
                description: m.description.clone(),
                kind: m.kind.clone(),
                variables: m.variables.clone(),
                shared: true,
                allowed_groups: Vec::new(),
                updated_at: now - 30 * 86_400,
            };
            crate::macros::validate(&mut s).ok().map(|_| s)
        })
        .collect()
}

/// Inhalt einer Demo-Firmware-Datei (keine echte Firmware)
fn fw_content(sc: &Scenario, f: &FwSpec) -> Vec<u8> {
    format!(
        "AV Pilot – Demo-Firmware (keine echte Firmware, nur für Vorführungen)\n\
         Szenario: {}\nGerätetyp: {}\nVersion: {}\nDatei: {}\n",
        sc.title.de, f.fw_type, f.version, f.file
    )
    .into_bytes()
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn build_firmware(
    sc: &Scenario,
    owner: &str,
    now: i64,
) -> Vec<(crate::models::FirmwareFile, Vec<u8>)> {
    let p = id_prefix(sc);
    sc.firmware
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let content = fw_content(sc, f);
            let oldest = f.installs.iter().map(|x| x.ago).fold(0.0_f64, f64::max);
            let rec = crate::models::FirmwareFile {
                id: format!("{p}fw{:02}", i + 1),
                device_type: f.fw_type.clone(),
                version: f.version.clone(),
                filename: f.file.clone(),
                size: content.len() as u64,
                sha256: sha256_hex(&content),
                notes: if f.notes.is_empty() {
                    "Demo-Datei – keine echte Firmware".into()
                } else {
                    format!("{} (Demo-Datei – keine echte Firmware)", f.notes)
                },
                allowed_groups: Vec::new(),
                uploaded_by: owner.to_string(),
                uploaded_at: now - ((oldest + 2.0) * 86_400.0) as i64,
                is_current: f.current,
            };
            (rec, content)
        })
        .collect()
}

fn fw_dir(state: &AppState, f: &crate::models::FirmwareFile) -> std::path::PathBuf {
    state
        .data_dir
        .join("firmware")
        .join(&f.device_type)
        .join(&f.version)
}

fn method_of(s: &str) -> crate::fwjobs::Method {
    if s == "http" {
        crate::fwjobs::Method::Http
    } else {
        crate::fwjobs::Method::Ssh
    }
}

fn transfer_of(s: &str) -> crate::fwjobs::Transfer {
    match s {
        "sftp" => crate::fwjobs::Transfer::Sftp,
        "http" => crate::fwjobs::Transfer::Http,
        _ => crate::fwjobs::Transfer::Tftp,
    }
}

fn template_for(sc: &Scenario, f: &FwSpec, now: i64) -> crate::fwjobs::Template {
    let method = method_of(&f.method);
    let transfer = transfer_of(&f.transfer);
    let m = if method == crate::fwjobs::Method::Http {
        "http"
    } else {
        "ssh"
    };
    let t = match transfer {
        crate::fwjobs::Transfer::Sftp => "sftp",
        crate::fwjobs::Transfer::Http => "http",
        crate::fwjobs::Transfer::Tftp => "tftp",
    };
    let mut tpl = crate::fwjobs::Template {
        id: format!("{}t-{m}-{t}", id_prefix(sc)),
        name: format!(
            "{} · {} + {}",
            sc.group,
            if m == "http" { "HTTP-API" } else { "SSH" },
            t.to_uppercase()
        ),
        method,
        transfer,
        timeout_s: 600,
        notes: "Demo-Vorlage mit erfundenen Befehlen – nur für Demo-Geräte".into(),
        updated: now - 40 * 86_400,
        updated_by: "demo".into(),
        ..Default::default()
    };
    if method == crate::fwjobs::Method::Http {
        tpl.http_method = "POST".into();
        tpl.http_url = "https://{host}/api/v1/firmware/update".into();
        tpl.http_body =
            "{\"url\":\"{url}\",\"version\":\"{version}\",\"sha256\":\"{sha256}\"}".into();
        tpl.http_content_type = "application/json".into();
        tpl.http_auth = true;
        tpl.insecure_tls = true;
        tpl.ok_text = "accepted".into();
    } else {
        tpl.command = "firmware download {url}\nfirmware verify {file} sha256 {sha256}\nfirmware install {file}\nreload in 1".into();
        tpl.ok_text = "Installation abgeschlossen".into();
        tpl.fail_text = "ERROR".into();
    }
    tpl
}

/// Felder eines (simulierten) Installationsauftrags
#[derive(Default)]
pub struct InstallFields {
    pub server_iface: Option<String>,
    pub server_kind: Option<String>,
    pub server_addr: Option<String>,
    pub url: Option<String>,
    pub exit_code: Option<i32>,
    pub http_status: Option<u16>,
    pub downloads: u32,
}

/// Simulierte Adresse des Controllers im Netz des Geräts (x.y.z.250)
fn controller_addr(host: &str) -> String {
    match host.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => {
            let o = ip.octets();
            format!("{}.{}.{}.250", o[0], o[1], o[2])
        }
        Err(_) => "10.200.0.250".into(),
    }
}

pub fn install_fields(
    job: &crate::fwjobs::Job,
    dev: &Device,
    fw: &crate::models::FirmwareFile,
    ok: bool,
) -> InstallFields {
    let iface = dev.interface.clone().unwrap_or_else(|| "eth0".into());
    let kind = if iface.starts_with("wl") {
        "WLAN"
    } else {
        "LAN"
    };
    let srv = controller_addr(&dev.host);
    let path = format!("{}/{}/{}", fw.device_type, fw.version, fw.filename).replace(' ', "%20");
    let url = match job.template.transfer {
        crate::fwjobs::Transfer::Tftp => format!("tftp://{srv}:69/{path}"),
        crate::fwjobs::Transfer::Sftp => format!("sftp://{srv}:2222/{path}"),
        crate::fwjobs::Transfer::Http => {
            format!("https://{srv}/fwdl/demo/{}", fw.filename)
        }
    };
    let http = job.template.method == crate::fwjobs::Method::Http;
    InstallFields {
        server_iface: Some(iface),
        server_kind: Some(kind.into()),
        server_addr: Some(srv),
        url: Some(url),
        exit_code: (!http).then_some(if ok { 0 } else { 1 }),
        http_status: http.then_some(if ok { 200 } else { 500 }),
        downloads: u32::from(ok),
    }
}

/// Simulierter Ablauf einer Installation an einem Demo-Gerät: Protokollzeilen und Ergebnis.
pub fn install_steps(
    job: &crate::fwjobs::Job,
    dev: &Device,
    fw: &crate::models::FirmwareFile,
    ok: bool,
) -> (Vec<(&'static str, String)>, Result<(), String>) {
    let f = install_fields(job, dev, fw, ok);
    let iface = f.server_iface.clone().unwrap_or_default();
    let kind = f.server_kind.clone().unwrap_or_default();
    let srv = f.server_addr.clone().unwrap_or_default();
    let url = f.url.clone().unwrap_or_default();
    let mut l: Vec<(&'static str, String)> = vec![
        (
            "info",
            "Demo-Gerät: Ablauf wird simuliert, das Gerät wird nicht angesprochen".into(),
        ),
        (
            "info",
            format!(
                "Gerät {} ({}), Firmware {}/{} – {} ({} Byte, sha256 {})",
                dev.name, dev.host, fw.device_type, fw.version, fw.filename, fw.size, fw.sha256
            ),
        ),
        (
            "info",
            format!("Server-Adresse {srv} auf {iface} ({kind}) – automatisch (Weg zum Gerät)"),
        ),
    ];
    match job.template.transfer {
        crate::fwjobs::Transfer::Tftp => {
            l.push(("info", format!("TFTP läuft auf {iface} (Port 69)")))
        }
        crate::fwjobs::Transfer::Sftp => {
            l.push(("info", format!("SFTP läuft auf {iface} (Port 2222)")))
        }
        crate::fwjobs::Transfer::Http => l.push((
            "info",
            "HTTP-Einmal-Link erstellt (gültig bis 2 h nach Auftragsende)".into(),
        )),
    }
    let http = job.template.method == crate::fwjobs::Method::Http;
    if http {
        l.push((
            "info",
            format!("POST https://{}/api/v1/firmware/update", dev.host),
        ));
        l.push((
            "out",
            format!("{{\"status\":\"accepted\",\"url\":\"{url}\"}}"),
        ));
    } else {
        l.push(("info", format!("SSH-Anmeldung an {} als admin", dev.host)));
        l.push(("info", format!("$ firmware download {url}")));
        l.push(("out", format!("Lade {} … 100 %", fw.filename)));
    }
    let result = if ok {
        l.push((
            "info",
            format!("Download der Datei durch das Gerät: {}", url),
        ));
        if http {
            l.push((
                "out",
                format!("{{\"state\":\"installed\",\"version\":\"{}\"}}", fw.version),
            ));
            l.push(("info", "HTTP-Status 200".into()));
        } else {
            l.push((
                "out",
                format!("Prüfsumme in Ordnung – Version {} installiert", fw.version),
            ));
            l.push((
                "out",
                "Installation abgeschlossen – Neustart in 1 min".into(),
            ));
            l.push(("info", "Exit-Code 0".into()));
        }
        Ok(())
    } else if http {
        l.push((
            "out",
            "{\"state\":\"error\",\"reason\":\"flash write failed\"}".into(),
        ));
        l.push(("error", "HTTP-Status 500".into()));
        Err("Gerät meldet Fehler beim Schreiben (HTTP 500)".into())
    } else {
        l.push((
            "out",
            "ERROR: download incomplete (timeout after 120 s)".into(),
        ));
        l.push(("error", "Exit-Code 1, Ausgabe enthält „ERROR“".into()));
        Err("Download unvollständig – Gerät meldet Zeitüberschreitung".into())
    };
    (l, result)
}

/// Installationsaufträge eines Szenarios (erledigte mit Protokoll, geplante)
fn build_jobs(
    sc: &Scenario,
    devices: &[Device],
    fws: &[(crate::models::FirmwareFile, Vec<u8>)],
    owner: &str,
    now: i64,
) -> (Vec<crate::fwjobs::Template>, Vec<crate::fwjobs::Job>) {
    use crate::fwjobs::{Job, LogLine, Status};
    let mut templates: Vec<crate::fwjobs::Template> = Vec::new();
    let mut jobs = Vec::new();
    let mut k = 0;
    for (spec, (fw, _)) in sc.firmware.iter().zip(fws) {
        let tpl = template_for(sc, spec, now);
        if !templates.iter().any(|t| t.id == tpl.id) {
            templates.push(tpl.clone());
        }
        for inst in &spec.installs {
            let Some(dspec) = sc.devices.iter().find(|d| d.key == inst.devices) else {
                continue;
            };
            for n in 1..=dspec.count.max(1) {
                if !inst.only.is_empty() && !inst.only.contains(&n) {
                    continue;
                }
                let Some(dev) = devices.iter().find(|d| d.id == device_id(sc, dspec, n)) else {
                    continue;
                };
                k += 1;
                let planned = inst.in_hours > 0.0;
                let at = if planned {
                    now + (inst.in_hours * 3600.0) as i64 + (n as i64 - 1) * 120
                } else {
                    now - (inst.ago * 86_400.0) as i64 + (n as i64 - 1) * 90
                };
                let mut j = Job {
                    id: format!("{}j{k:03}", id_prefix(sc)),
                    created: if planned { now - 3_600 } else { at - 86_400 },
                    created_by: owner.to_string(),
                    device_id: dev.id.clone(),
                    device_name: dev.name.clone(),
                    host: dev.host.clone(),
                    firmware_id: fw.id.clone(),
                    fw_type: fw.device_type.clone(),
                    fw_version: fw.version.clone(),
                    fw_file: fw.filename.clone(),
                    fw_sha256: fw.sha256.clone(),
                    template: tpl.clone(),
                    at,
                    ..Default::default()
                };
                let created_line = format!(
                    "Auftrag angelegt von {owner}: {} {} → {} ({}), Vorlage „{}“, Server-Schnittstelle automatisch, geplant für {}",
                    fw.device_type,
                    fw.version,
                    dev.name,
                    dev.host,
                    tpl.name,
                    crate::fwjobs::fmt_time(at)
                );
                j.log.push(LogLine {
                    ts: j.created * 1000,
                    lvl: "info".into(),
                    msg: created_line,
                });
                if planned {
                    j.status = Status::Scheduled;
                } else {
                    let ok = !inst.failed.contains(&n);
                    let (lines, res) = install_steps(&j, dev, fw, ok);
                    let f = install_fields(&j, dev, fw, ok);
                    let mut ts = at * 1000;
                    j.log.push(LogLine {
                        ts,
                        lvl: "info".into(),
                        msg: "Installation gestartet".into(),
                    });
                    for (lvl, msg) in lines {
                        ts += 2_000 + ((noise(&j.id, &msg, at) + 1.0) * 20_000.0) as i64;
                        j.log.push(LogLine {
                            ts,
                            lvl: lvl.into(),
                            msg,
                        });
                    }
                    let fin = ts / 1000 + 5;
                    j.started = Some(at);
                    j.finished = Some(fin);
                    j.server_iface = f.server_iface;
                    j.server_kind = f.server_kind;
                    j.server_addr = f.server_addr;
                    j.url = f.url;
                    j.exit_code = f.exit_code;
                    j.http_status = f.http_status;
                    j.downloads = f.downloads;
                    let dur = fin - at;
                    match res {
                        Ok(()) => {
                            j.status = Status::Ok;
                            j.log.push(LogLine {
                                ts: fin * 1000,
                                lvl: "info".into(),
                                msg: format!("Ergebnis: erfolgreich (Dauer {dur} s)"),
                            });
                        }
                        Err(e) => {
                            j.status = Status::Failed;
                            j.log.push(LogLine {
                                ts: fin * 1000,
                                lvl: "error".into(),
                                msg: format!("Ergebnis: fehlgeschlagen – {e} (Dauer {dur} s)"),
                            });
                            j.error = Some(e);
                        }
                    }
                }
                jobs.push(j);
            }
        }
    }
    (templates, jobs)
}

/// Einfache einseitige PDF (Helvetica, WinAnsi) für Demo-Handbücher.
pub fn mini_pdf(title: &str, lines: &[String]) -> Vec<u8> {
    fn enc(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for c in s.chars() {
            let b: u8 = match c {
                '(' | ')' | '\\' => {
                    out.push(b'\\');
                    c as u8
                }
                '€' => 0x80,
                '„' => 0x84,
                '…' => 0x85,
                '•' => 0x95,
                '–' => 0x96,
                '—' => 0x97,
                '‘' => 0x91,
                '’' => 0x92,
                '“' => 0x93,
                '”' => 0x94,
                '→' => b'>',
                c if (c as u32) < 0x20 => b' ',
                c if (c as u32) < 0x7f => c as u8,
                c if (0xa0..=0xff).contains(&(c as u32)) => c as u32 as u8,
                _ => b'?',
            };
            out.push(b);
        }
        out
    }
    let mut stream: Vec<u8> = Vec::new();
    stream.extend_from_slice(b"BT /F1 18 Tf 56 780 Td (");
    stream.extend(enc(title));
    stream.extend_from_slice(b") Tj /F1 10 Tf 0 -22 Td (");
    stream.extend(enc(
        "Demo-Dokument von AV Pilot - erfundener Inhalt, nur fuer Vorfuehrungen",
    ));
    stream.extend_from_slice(b") Tj /F1 11 Tf 0 -30 Td 16 TL");
    for l in lines.iter().take(40) {
        stream.extend_from_slice(b" (");
        stream.extend(enc(&format!("- {l}")));
        stream.extend_from_slice(b") '");
    }
    stream.extend_from_slice(b" ET");
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        {
            let mut v = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
            v.extend_from_slice(&stream);
            v.extend_from_slice(b"\nendstream");
            v
        },
    ];
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// Dateiname eines Demo-Handbuchs
fn manual_file(m: &ManualSpec) -> String {
    let base: String = m
        .title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let base = base
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!("{base}-demo.pdf")
}

/// Zusätzliche Demo-Daten laden. Schreibt die Zähler in `sum`.
fn load_extras(
    state: &AppState,
    sc: &Scenario,
    devices: &[Device],
    owner: Option<String>,
    now: i64,
    sum: &mut LoadSummary,
) -> anyhow::Result<()> {
    let user = owner.clone().unwrap_or_else(|| "admin".into());
    // LAN-Namen und VLANs der Schnittstellen (eigene Einträge des Admins bleiben)
    let nets: Vec<(String, String, Vec<u16>)> = sc
        .networks
        .iter()
        .map(|n| (n.iface.clone(), n.name.clone(), n.vlans.clone()))
        .collect();
    sum.networks = crate::statusboard::demo_apply(&sc.id, &nets);
    // Anzeige-Link (Schlüssel nur in dieser Antwort)
    if let Some(d) = &sc.display {
        if let Some(key) = crate::statusboard::demo_display(
            &sc.id,
            &format!("{}sb", id_prefix(sc)),
            &d.name,
            &d.ifaces,
            &user,
        ) {
            sum.display = Some(json!({ "name": d.name, "key": key }));
        }
    }
    // Gruppe mit Recht „Alarme quittieren“
    if !sc.ack_group.is_empty()
        && state
            .auth
            .demo_group(&ack_group_id(sc), &sc.ack_group)
            .is_ok()
    {
        sum.ack_group = Some(sc.ack_group.clone());
    }
    // Makros/Skripte
    let macros = build_macros(sc, owner.clone(), now);
    sum.macros = macros.len();
    // Firmware-Ablage (Platz frei, keine fremde Datei gleicher Version)
    let mut fws = Vec::new();
    {
        let store = state.store.rd();
        for (rec, content) in build_firmware(sc, &user, now) {
            let same_type = store
                .firmware
                .iter()
                .filter(|f| f.device_type == rec.device_type)
                .count()
                + fws
                    .iter()
                    .filter(|(f, _): &&(crate::models::FirmwareFile, Vec<u8>)| {
                        f.device_type == rec.device_type
                    })
                    .count();
            let taken = store
                .firmware
                .iter()
                .any(|f| f.device_type == rec.device_type && f.version == rec.version);
            if same_type < crate::fwjobs::MAX_VERSIONS_PER_TYPE && !taken {
                fws.push((rec, content));
            }
        }
    }
    for (rec, content) in &fws {
        let dir = fw_dir(state, rec);
        std::fs::create_dir_all(&dir)?;
        crate::fsutil::atomic_write(&dir.join(&rec.filename), content)?;
    }
    {
        let mut store = state.store.wr();
        store.snippets.extend(macros);
        for (rec, _) in fws.iter_mut() {
            // eine schon empfohlene Version (auch eine eigene des Admins) bleibt empfohlen
            if store
                .firmware
                .iter()
                .any(|f| f.device_type == rec.device_type && f.is_current)
            {
                rec.is_current = false;
            }
            store.firmware.push(rec.clone());
        }
    }
    state.save()?;
    sum.firmware = fws.len();
    let used: Vec<FwSpec> = sc
        .firmware
        .iter()
        .zip(build_firmware(sc, &user, now))
        .filter(|(_, (r, _))| fws.iter().any(|(f, _)| f.id == r.id))
        .map(|(s, _)| s.clone())
        .collect();
    let sc_used = Scenario {
        firmware: used,
        ..sc.clone()
    };
    let (templates, jobs) = build_jobs(&sc_used, devices, &fws, &user, now);
    sum.installs = crate::fwjobs::demo_replace(&id_prefix(sc), templates, jobs);
    // Handbücher (kleine PDF, je Hersteller/Modell/Titel nur einmal)
    for m in &sc.manuals {
        let exists = state
            .manuals
            .list_for(&m.vendor, &m.model)
            .map(|l| l.iter().any(|d| d.title == m.title))
            .unwrap_or(false);
        if exists {
            continue;
        }
        let pdf = mini_pdf(&m.title, &m.lines);
        let n = crate::manuals::NewDoc {
            vendor: m.vendor.clone(),
            model: m.model.clone(),
            title: m.title.clone(),
            kind: if crate::manuals::KINDS.contains(&m.kind.as_str()) {
                m.kind.clone()
            } else {
                "other".into()
            },
            source: "upload".into(),
            url: String::new(),
            added_by: demo_adder(sc),
        };
        if state.manuals.demo_add(n, &pdf, &manual_file(m)).is_ok() {
            sum.manuals += 1;
        }
    }
    Ok(())
}

/// Zusätzliche Demo-Daten eines Szenarios entfernen.
fn remove_extras(state: &AppState, sc: &Scenario) -> std::io::Result<()> {
    let p = id_prefix(sc);
    crate::statusboard::demo_remove(&sc.id, &p);
    let _ = state.auth.delete_group(&ack_group_id(sc));
    crate::fwjobs::demo_replace(&p, Vec::new(), Vec::new());
    let gone: Vec<crate::models::FirmwareFile> = {
        let mut store = state.store.wr();
        store.snippets.retain(|s| !s.id.starts_with(&p));
        let gone = store
            .firmware
            .iter()
            .filter(|f| f.id.starts_with(&p))
            .cloned()
            .collect();
        store.firmware.retain(|f| !f.id.starts_with(&p));
        gone
    };
    for f in &gone {
        let dir = fw_dir(state, f);
        let _ = std::fs::remove_file(dir.join(&f.filename));
        // leere Ordner (Version, Typ) aufräumen
        let _ = std::fs::remove_dir(&dir);
        if let Some(parent) = dir.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
    state.manuals.delete_added_by(&demo_adder(sc));
    Ok(())
}

/// Entfernt alle Daten eines Szenarios (Verbindungen, Gruppen, Geräte, Verlauf, Alarme, Traps,
/// eigene Standards, Gruppen-Intervall). Liefert die Zahl entfernter Geräte.
pub fn remove(state: &AppState, sc: &Scenario) -> std::io::Result<usize> {
    let p = id_prefix(sc);
    remove_extras(state, sc)?;
    {
        let mut store = state.store.wr();
        store.connections.retain(|c| !c.id.starts_with(&p));
        store.groups.retain(|g| !g.id.starts_with(&p));
    }
    state.save()?;
    let removed = state.devices.demo_replace(&p, &mut Vec::new())?;
    for id in &removed {
        state.devices.db.delete_device(id);
        state.devices.db.delete_traps_of(id);
    }
    let cp = custom_prefix(sc);
    let list = state.devices.settings().custom_standards;
    if list.iter().any(|c| c.id.starts_with(&cp)) {
        state.devices.set_custom_standards(
            list.into_iter()
                .filter(|c| !c.id.starts_with(&cp))
                .collect(),
        )?;
    }
    let mut a = state.devices.settings().alerts;
    let before = a.group_intervals.len();
    a.group_intervals.retain(|g| g.group != sc.group);
    if a.group_intervals.len() != before {
        state.devices.set_alert_settings(a)?;
    }
    Ok(removed.len())
}

#[derive(Debug, Default, serde::Serialize)]
pub struct LoadSummary {
    pub devices: usize,
    /// wegen der festen Geräte-Obergrenze nicht geladene Geräte
    pub devices_skipped: usize,
    pub connections: usize,
    pub samples: usize,
    pub alerts: usize,
    pub open_alerts: usize,
    pub traps: usize,
    /// benannte Schnittstellen (LAN-Name/VLANs)
    pub networks: usize,
    pub macros: usize,
    pub firmware: usize,
    pub installs: usize,
    pub manuals: usize,
    pub ack_group: Option<String>,
    /// Anzeige-Link {name, key} – der Schlüssel erscheint nur hier
    pub display: Option<serde_json::Value>,
}

/// Lädt ein Szenario (vorher vorhandene Daten desselben Szenarios werden ersetzt) und erzeugt
/// `days` Tage Verlauf mit Alarmen und Traps.
pub fn load_scenario(
    state: &AppState,
    sc: &Scenario,
    days: i64,
    owner: Option<String>,
) -> anyhow::Result<LoadSummary> {
    remove(state, sc)?;
    let now = crate::models::now_epoch();
    let mut sum = LoadSummary::default();
    // Verbindungen
    let owner_extra = owner.clone();
    let (groups, conns) = build_connections(sc, owner);
    sum.connections = conns.len();
    {
        let mut store = state.store.wr();
        store.groups.extend(groups);
        store.connections.extend(conns);
    }
    state.save()?;
    // eigene Standards vor den Geräten (Hinweise werden sonst nicht erkannt)
    let customs = build_custom(sc, now);
    if !customs.is_empty() {
        let mut list = state.devices.settings().custom_standards;
        // gleichnamige eigene Standards des Admins haben Vorrang
        let names: Vec<String> = list.iter().map(|c| c.name.to_lowercase()).collect();
        list.extend(
            customs
                .into_iter()
                .filter(|c| !names.contains(&c.name.to_lowercase())),
        );
        state.devices.set_custom_standards(list)?;
    }
    // Abfrageintervall für die Szenario-Gruppe
    if sc.interval > 0 {
        let mut a = state.devices.settings().alerts;
        a.group_intervals.retain(|g| g.group != sc.group);
        a.group_intervals.push(crate::alerts::GroupInterval {
            group: sc.group.clone(),
            interval: sc.interval,
        });
        state.devices.set_alert_settings(a)?;
    }
    let mut devices = build_devices(sc, now);
    let wanted = devices.len();
    // kürzt auf den freien Platz bis zur festen Geräte-Obergrenze
    state.devices.demo_replace(&id_prefix(sc), &mut devices)?;
    sum.devices = devices.len();
    sum.devices_skipped = wanted - devices.len();
    // Verlauf, Alarme und Traps nachträglich erzeugen
    let bf = backfill(state, &devices, now, days.clamp(1, 31));
    sum.samples = bf.samples.len();
    sum.alerts = bf.alerts.len();
    sum.open_alerts = bf.alerts.iter().filter(|a| a.ended.is_none()).count();
    sum.traps = bf.traps.len();
    if let Err(e) = state.devices.db.demo_insert(&bf) {
        // blockweise geschrieben: halb geladenes Szenario wieder abräumen
        let _ = remove(state, sc);
        return Err(e.into());
    }
    let open: Vec<Alert> = bf
        .alerts
        .iter()
        .filter(|a| a.ended.is_none())
        .cloned()
        .collect();
    state.devices.alerts.lk().restore(&open);
    state.devices.demo_status(bf.last_status);
    load_extras(state, sc, &devices, owner_extra, now, &mut sum)?;
    Ok(sum)
}

/// Daten für monitoring::MonitorDb::demo_insert
#[derive(Default)]
pub struct Backfill {
    /// (Gerät, Status, Antwortzeit)
    pub samples: Vec<(String, DeviceStatus, Option<u32>)>,
    /// (Gerät, Stunde, n, n_up, n_down, ifs_up_avg, ifs_down_avg, ifs_down_max, rtt_avg, rtt_max)
    #[allow(clippy::type_complexity)] // Zeile der Tabelle samples_hourly, wie gespeichert
    pub samples_hourly: Vec<(
        String,
        i64,
        i64,
        i64,
        i64,
        Option<f64>,
        Option<f64>,
        Option<i64>,
        Option<f64>,
        Option<i64>,
    )>,
    /// (Gerät, Zeit, Messgröße, Wert)
    pub metrics: Vec<(String, i64, String, f64)>,
    /// (Gerät, Stunde, Messgröße, n, avg, max)
    pub metrics_hourly: Vec<(String, i64, String, i64, f64, f64)>,
    pub alerts: Vec<Alert>,
    pub traps: Vec<TrapRecord>,
    pub last_status: Vec<(String, DeviceStatus)>,
}

#[derive(Default)]
struct HourAcc {
    n: i64,
    up: i64,
    down: i64,
    ifs_up: (f64, i64),
    ifs_down: (f64, i64),
    ifs_down_max: Option<i64>,
    rtt: (f64, i64),
    rtt_max: Option<i64>,
    metrics: HashMap<String, (i64, f64, f64)>,
}

/// Simuliert `days` Tage im 5-Minuten-Raster und lässt die echte Alarm-Auswertung darüber laufen.
pub fn backfill(state: &AppState, devices: &[Device], now: i64, days: i64) -> Backfill {
    let settings = state.devices.settings().alerts;
    let raw_days = state.devices.retention.raw_days.max(1);
    let agg_until = state.devices.db.agg_until().unwrap_or(0);
    let start = now - days * 86_400;
    let start = start - start.rem_euclid(BACKFILL_STEP);
    let raw_from = now - (raw_days * 86_400).min(48 * 3600);
    let cur_hour = now - now.rem_euclid(3600);
    let mut out = Backfill::default();
    let mut engine = crate::alerts::Engine::default();
    for dev in devices {
        let kind = crate::alerts::device_kind(dev);
        let mut hours: std::collections::BTreeMap<i64, HourAcc> = Default::default();
        let mut open: HashMap<String, usize> = HashMap::new();
        let mut t = start;
        let mut last = None;
        while t <= now {
            let Some(sim) = simulate(dev, t) else { break };
            let down = sim.status.state == "down";
            let rtt = sim.rtt_ms.map(|r| r.round() as u32);
            let mut values = sim.values;
            values.push(MetricValue::new(
                "down",
                "",
                "",
                if down { 1.0 } else { 0.0 },
            ));
            if let Some(r) = sim.rtt_ms {
                values.push(MetricValue::new("rtt", "", "", r));
            }
            // Verlauf wie alerts::process: je Messgröße Maximum bzw. Summe
            let mut agg: Vec<(String, f64)> = Vec::new();
            for v in &values {
                let (Some(x), Some(info)) = (v.value, crate::metrics::info(&v.metric)) else {
                    continue;
                };
                match agg.iter_mut().find(|(m, _)| *m == v.metric) {
                    Some((_, a)) => *a = if info.agg_max { a.max(x) } else { *a + x },
                    None => agg.push((v.metric.clone(), x)),
                }
            }
            let hour = t - t.rem_euclid(3600);
            let h = hours.entry(hour).or_default();
            h.n += 1;
            if down {
                h.down += 1;
            } else {
                h.up += 1;
            }
            if let Some(x) = sim.status.ifs_up {
                h.ifs_up.0 += x as f64;
                h.ifs_up.1 += 1;
            }
            if let Some(x) = sim.status.ifs_down {
                h.ifs_down.0 += x as f64;
                h.ifs_down.1 += 1;
                h.ifs_down_max = Some(h.ifs_down_max.unwrap_or(0).max(x as i64));
            }
            if let Some(r) = rtt {
                h.rtt.0 += r as f64;
                h.rtt.1 += 1;
                h.rtt_max = Some(h.rtt_max.unwrap_or(0).max(r as i64));
            }
            for (m, x) in &agg {
                let e = h.metrics.entry(m.clone()).or_insert((0, 0.0, f64::MIN));
                e.0 += 1;
                e.1 += x;
                e.2 = e.2.max(*x);
            }
            if t >= raw_from {
                out.samples.push((dev.id.clone(), sim.status.clone(), rtt));
                for (m, x) in agg {
                    out.metrics.push((dev.id.clone(), t, m, x));
                }
            }
            // echte Alarm-Auswertung
            if settings.enabled {
                for e in engine.evaluate(&settings, dev, &kind, &values, !down, t) {
                    match e.kind {
                        EventKind::Raise => {
                            let mut a = e.alert;
                            a.id = 0;
                            open.insert(a.akey.clone(), out.alerts.len());
                            out.alerts.push(a);
                        }
                        EventKind::Change => {
                            if let Some(&i) = open.get(&e.alert.akey) {
                                let a = &mut out.alerts[i];
                                a.severity = e.alert.severity;
                                a.peak = a.peak.max(e.alert.severity);
                                a.value = e.alert.value;
                                a.threshold = e.alert.threshold;
                                a.updated = t;
                            }
                        }
                        EventKind::Clear => {
                            if let Some(i) = open.remove(&e.alert.akey) {
                                let a = &mut out.alerts[i];
                                a.ended = Some(t);
                                a.updated = t;
                                if e.alert.value.is_some() {
                                    a.value = e.alert.value;
                                }
                            }
                        }
                    }
                }
            }
            last = Some(sim.status);
            t += BACKFILL_STEP;
        }
        // abgeschlossene Stunden ohne Rohwerte bzw. vor der letzten Verdichtung als Stundenwerte
        for (hour, h) in hours {
            if hour >= cur_hour || (hour + 3600 > raw_from && hour >= agg_until) {
                continue;
            }
            let avg = |(s, n): (f64, i64)| (n > 0).then(|| s / n as f64);
            out.samples_hourly.push((
                dev.id.clone(),
                hour,
                h.n,
                h.up,
                h.down,
                avg(h.ifs_up),
                avg(h.ifs_down),
                h.ifs_down_max,
                avg(h.rtt),
                h.rtt_max,
            ));
            for (m, (n, s, mx)) in h.metrics {
                out.metrics_hourly
                    .push((dev.id.clone(), hour, m, n, s / n as f64, mx));
            }
        }
        out.traps.extend(traps_between(dev, start, now));
        if let Some(st) = last {
            out.last_status.push((dev.id.clone(), st));
        }
        engine.forget_device(&dev.id);
    }
    out
}

// ---------------------------------------------------------------------------
// API (nur Admins)
// ---------------------------------------------------------------------------

fn text(t: &Text) -> serde_json::Value {
    json!({
        "de": t.de, "en": t.en, "fr": t.fr, "it": t.it, "pl": t.pl, "es": t.es,
        "cs": t.cs, "da": t.da, "sv": t.sv, "fi": t.fi, "nl": t.nl,
    })
}

/// GET /api/demo – Szenarien mit Umfang und Ladezustand
pub async fn list(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let loaded: HashMap<String, usize> = {
        let mut m = HashMap::new();
        for id in state.devices.ids_with_prefix(PREFIX) {
            if let Some(&(si, _, _)) = INDEX.get(&id) {
                *m.entry(SCENARIOS[si].id.clone()).or_insert(0) += 1;
            }
        }
        m
    };
    let conns: Vec<String> = state
        .store
        .rd()
        .connections
        .iter()
        .filter(|c| is_demo(&c.id))
        .map(|c| c.id.clone())
        .collect();
    let items: Vec<serde_json::Value> = SCENARIOS
        .iter()
        .map(|sc| {
            let n: u32 = sc.devices.iter().map(|d| d.count.max(1)).sum();
            let mut stds: Vec<String> = Vec::new();
            for d in &sc.devices {
                for (k, _) in &d.evidence {
                    if !k.starts_with(crate::av::CUSTOM_PREFIX) && !stds.contains(k) {
                        stds.push(k.clone());
                    }
                }
            }
            let p = id_prefix(sc);
            json!({
                "id": sc.id,
                "icon": sc.icon,
                "title": text(&sc.title),
                "summary": text(&sc.summary),
                "group": sc.group,
                "devices": n,
                "connections": sc.connections.len(),
                "standards": stds,
                "loaded_devices": loaded.get(&sc.id).copied().unwrap_or(0),
                "loaded_connections": conns.iter().filter(|c| c.starts_with(&p)).count(),
            })
        })
        .collect();
    Ok(Json(json!({ "scenarios": items })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct LoadBody {
    /// Tage Verlauf (1–31, Standard 7)
    pub days: Option<i64>,
}

/// POST /api/demo/{id}/load
pub async fn load(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    body: Option<Json<LoadBody>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let sc = scenario(&id).ok_or_else(|| ApiError::not_found("Szenario nicht gefunden"))?;
    let days = body.and_then(|b| b.0.days).unwrap_or(7);
    let owner = crate::api::auth_user(&state, &headers).username;
    let st = state.clone();
    let sum = tokio::task::spawn_blocking(move || load_scenario(&st, sc, days, owner))
        .await
        .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))?
        .map_err(ApiError::internal)?;
    // Ein Eintrag (Audit → App-Log, Kategorie Geräte) statt zwei mit unterschiedlichem Text
    crate::api::audit_pub(
        &state,
        &headers,
        "demo.load",
        &format!(
            "Demo-Szenario „{}“ ({}) geladen: {} Geräte, {} Verbindungen, {} Alarme, {days} Tage",
            sc.title.de, sc.id, sum.devices, sum.connections, sum.alerts
        ),
    );
    Ok(Json(json!({"ok": true, "summary": sum})))
}

/// POST /api/demo/{id}/remove („all“ = alle Szenarien)
pub async fn remove_api(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let list: Vec<&'static Scenario> = if id == "all" {
        SCENARIOS.iter().collect()
    } else {
        vec![scenario(&id).ok_or_else(|| ApiError::not_found("Szenario nicht gefunden"))?]
    };
    let st = state.clone();
    let n = tokio::task::spawn_blocking(move || -> std::io::Result<usize> {
        let mut n = 0;
        for sc in list {
            n += remove(&st, sc)?;
        }
        Ok(n)
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))?
    .map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "demo.remove",
        &format!("{id} ({n} Geräte)"),
    );
    Ok(Json(json!({"ok": true, "devices": n})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_scenarios_parse_and_are_consistent() {
        assert_eq!(
            SCENARIOS.len(),
            FILES.len(),
            "jede Szenario-Datei muss sich lesen lassen"
        );
        let mut hosts = std::collections::HashSet::new();
        for sc in SCENARIOS.iter() {
            assert!(
                !sc.id.is_empty()
                    && sc
                        .id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                "{}",
                sc.id
            );
            for t in [&sc.title, &sc.summary] {
                let all = [
                    &t.de, &t.en, &t.fr, &t.it, &t.pl, &t.es, &t.cs, &t.da, &t.sv, &t.fi, &t.nl,
                ];
                assert!(
                    all.iter().all(|x| !x.is_empty()),
                    "{}: Titel/Beschreibung in allen elf Sprachen",
                    sc.id
                );
            }
            assert!(sc.group.starts_with("Demo "), "{}", sc.group);
            let devs = build_devices(sc, 1_700_000_000);
            assert!(devs.len() >= 10, "{}: zu wenige Geräte", sc.id);
            for d in &devs {
                assert!(crate::models::is_safe_id(&d.id), "{}", d.id);
                assert!(hosts.insert(d.host.clone()), "doppelter Host {}", d.host);
                assert!(d.host.parse::<std::net::Ipv4Addr>().is_ok(), "{}", d.host);
                let spec = &sc.devices[INDEX[&d.id].1];
                for (k, _) in &spec.evidence {
                    let key = custom_key(sc, k);
                    if !k.starts_with(crate::av::CUSTOM_PREFIX) {
                        assert!(
                            AvStandard::from_key(&key).is_some(),
                            "{}: unbekannter Standard {k}",
                            sc.id
                        );
                    }
                }
            }
            let (groups, conns) = build_connections(sc, Some("admin".into()));
            assert_eq!(
                conns.len(),
                sc.connections.len(),
                "{}: Verbindung nicht lesbar",
                sc.id
            );
            for c in &conns {
                assert!(crate::models::is_safe_id(&c.id));
                if let Some(g) = &c.group_id {
                    assert!(
                        groups.iter().any(|x| &x.id == g),
                        "{}: Gruppe {g} fehlt",
                        sc.id
                    );
                }
            }
            for c in build_custom(sc, 0) {
                assert!(crate::av::CustomId::new(&c.id).is_some(), "{}", c.id);
            }
        }
    }

    #[test]
    fn networks_assign_every_device() {
        let ok_name = |n: &str| {
            !n.is_empty()
                && n.len() <= 32
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.:@".contains(c))
        };
        for sc in SCENARIOS.iter() {
            assert!(sc.networks.len() >= 5, "{}: zu wenige Netze", sc.id);
            let names: Vec<&str> = sc.networks.iter().map(|n| n.iface.as_str()).collect();
            for n in &sc.networks {
                assert!(ok_name(&n.iface), "{}: {}", sc.id, n.iface);
                assert!(
                    !n.name.is_empty() && n.name.chars().count() <= 60,
                    "{}",
                    sc.id
                );
                assert!(!n.vlans.is_empty(), "{}: {} ohne VLAN", sc.id, n.iface);
                assert!(n.vlans.iter().all(|v| (1..=4094).contains(v)), "{}", sc.id);
                assert_eq!(
                    names.iter().filter(|x| **x == n.iface).count(),
                    1,
                    "{}",
                    sc.id
                );
                for k in &n.keys {
                    assert!(
                        sc.devices.iter().any(|d| &d.key == k),
                        "{}: Schlüssel {k}",
                        sc.id
                    );
                }
            }
            for d in build_devices(sc, 1_700_000_000) {
                let i = d.interface.as_deref().unwrap_or("");
                assert!(
                    names.contains(&i),
                    "{}: {} ohne Netz ({i:?})",
                    sc.id,
                    d.name
                );
            }
            // jedes Netz hat Geräte
            for n in &names {
                assert!(
                    build_devices(sc, 0)
                        .iter()
                        .any(|d| d.interface.as_deref() == Some(n)),
                    "{}: {n} ohne Geräte",
                    sc.id
                );
            }
            if let Some(disp) = &sc.display {
                assert!(
                    !disp.name.is_empty() && disp.name.starts_with("Demo "),
                    "{}",
                    sc.id
                );
                for i in &disp.ifaces {
                    assert!(names.contains(&i.as_str()), "{}: Anzeige {i}", sc.id);
                }
            }
            assert!(sc.ack_group.starts_with("Demo "), "{}", sc.id);
        }
    }

    #[test]
    fn macros_firmware_and_manuals_are_valid() {
        let now = 1_700_000_000;
        let mut fw_ids = std::collections::HashSet::new();
        // Typ + Version über alle Szenarien eindeutig (sonst fehlt sie beim zweiten Szenario)
        let mut fw_versions = std::collections::HashSet::new();
        for sc in SCENARIOS.iter() {
            for f in &sc.firmware {
                assert!(
                    fw_versions.insert((f.fw_type.clone(), f.version.clone())),
                    "{}: {} {} doppelt",
                    sc.id,
                    f.fw_type,
                    f.version
                );
            }
        }
        for sc in SCENARIOS.iter() {
            let m = build_macros(sc, Some("admin".into()), now);
            assert_eq!(m.len(), sc.macros.len(), "{}: Makro ungültig", sc.id);
            assert!(m
                .iter()
                .all(|x| x.shared && x.category.starts_with(&sc.group)));
            assert!(!sc.firmware.is_empty(), "{}: keine Firmware", sc.id);
            let fws = build_firmware(sc, "admin", now);
            for (f, content) in &fws {
                assert!(fw_ids.insert(f.id.clone()));
                for part in [&f.device_type, &f.version, &f.filename] {
                    assert!(
                        !part.is_empty()
                            && part.len() <= 64
                            && !part.starts_with('.')
                            && part
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || "-_.() ".contains(c)),
                        "{}: {part}",
                        sc.id
                    );
                }
                assert_eq!(f.size as usize, content.len());
                assert_eq!(f.sha256, sha256_hex(content));
            }
            for f in &sc.firmware {
                for i in &f.installs {
                    let d = sc.devices.iter().find(|d| d.key == i.devices);
                    let d = d.unwrap_or_else(|| panic!("{}: Gerät {}", sc.id, i.devices));
                    for n in i.only.iter().chain(&i.failed) {
                        assert!(*n >= 1 && *n <= d.count.max(1), "{}: Exemplar {n}", sc.id);
                    }
                    assert!(
                        (i.ago > 0.0) != (i.in_hours > 0.0),
                        "{}: ago oder in",
                        sc.id
                    );
                }
            }
            let devs = build_devices(sc, now);
            let (tpls, jobs) = build_jobs(sc, &devs, &fws, "admin", now);
            assert!(!tpls.is_empty() && !jobs.is_empty(), "{}", sc.id);
            for j in &jobs {
                assert!(
                    j.id.starts_with(&id_prefix(sc)) && tpls.iter().any(|t| t.id == j.template.id)
                );
                assert!(devs.iter().any(|d| d.id == j.device_id));
                match j.status {
                    crate::fwjobs::Status::Scheduled => assert!(j.at > now && j.started.is_none()),
                    crate::fwjobs::Status::Ok => {
                        assert!(j.at < now && j.error.is_none() && j.downloads == 1);
                        assert!(j.log.last().unwrap().msg.contains("erfolgreich"));
                    }
                    crate::fwjobs::Status::Failed => {
                        assert!(j.error.is_some() && j.log.iter().any(|l| l.lvl == "error"))
                    }
                    s => panic!("unerwarteter Status {s:?}"),
                }
                assert!(
                    j.log.windows(2).all(|w| w[0].ts <= w[1].ts),
                    "{}: Zeitfolge",
                    j.id
                );
            }
            for m in &sc.manuals {
                assert!(
                    crate::manuals::KINDS.contains(&m.kind.as_str()),
                    "{}: {}",
                    sc.id,
                    m.kind
                );
                assert!(
                    sc.devices
                        .iter()
                        .any(|d| d.vendor.as_deref() == Some(m.vendor.as_str())
                            && d.model.as_deref() == Some(m.model.as_str())),
                    "{}: kein Gerät für {}",
                    sc.id,
                    m.title
                );
                assert!(manual_file(m).ends_with("-demo.pdf"));
            }
        }
    }

    #[test]
    fn mini_pdf_is_wellformed() {
        let pdf = mini_pdf(
            "Größe (Test) – „Demo“",
            &["Zeile 1: 0–40 °C".into(), "Pfad C:\\x".into()],
        );
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let t = String::from_utf8_lossy(&pdf);
        let sx: usize = t
            .rsplit("startxref\n")
            .next()
            .and_then(|r| r.lines().next())
            .and_then(|n| n.trim().parse().ok())
            .unwrap();
        assert!(pdf[sx..].starts_with(b"xref"));
        // Klammern maskiert, Umlaute als WinAnsi-Byte
        assert!(t.contains("\\(Test\\)"));
        assert!(pdf.windows(3).any(|w| w == [b'G', b'r', 0xf6]));
        let (ext, mime) = crate::manuals::classify(&pdf, "", "x.pdf").unwrap();
        assert_eq!((ext.as_str(), mime.as_str()), ("pdf", "application/pdf"));
    }

    #[test]
    fn events_follow_schedule() {
        // täglich um 14 Uhr Ortszeit für 30 Minuten
        let e = EventSpec {
            m: "temp".into(),
            v: 70.0,
            every: 24.0,
            at: 14.0,
            dur: 30.0,
            ..Default::default()
        };
        let day = 20_000 * 86_400; // Mitternacht UTC
        let t14 = day + 14 * 3600 - TZ_OFFSET;
        assert!(!e.active(t14 - 60));
        assert!(e.active(t14));
        assert!(e.active(t14 + 29 * 60));
        assert!(!e.active(t14 + 31 * 60));
        assert!(e.active(t14 + 86_400 + 60));
        let edges = e.edges(t14 - 3600, t14 + 3600);
        assert_eq!(edges, vec![(t14, true), (t14 + 1800, false)]);
        // dauerhaft
        let p = EventSpec {
            m: "poe_budget".into(),
            v: 85.0,
            ..Default::default()
        };
        assert!(p.active(0) && p.edges(0, 1000).is_empty());
    }

    #[test]
    fn load_patterns_stay_in_range() {
        for p in [
            "24x7",
            "broadcast",
            "office",
            "campus",
            "event",
            "museum",
            "worship",
            "hotel",
            "ship",
            "x",
        ] {
            for k in 0..(7 * 96) {
                let v = load_factor(p, 1_700_000_000 + k * 900);
                assert!((0.0..=1.0).contains(&v), "{p}: {v}");
            }
        }
        // Büro: Montag 11 Uhr lebhaft, Sonntag 11 Uhr ruhig (1970-01-05 = Montag)
        let monday11 = MONDAY + 2000 * 7 * 86_400 + 11 * 3600 - TZ_OFFSET;
        assert!(load_factor("office", monday11) > 0.6);
        assert!(load_factor("office", monday11 + 6 * 86_400) < 0.1);
    }

    #[test]
    fn simulation_is_deterministic_and_plausible() {
        let sc = &SCENARIOS[0];
        let devs = build_devices(sc, 1_700_000_000);
        for d in &devs {
            let a = simulate(d, 1_700_000_000).unwrap();
            let b = simulate(d, 1_700_000_000).unwrap();
            assert_eq!(a.status.state, b.status.state);
            assert_eq!(a.values.len(), b.values.len());
            for v in &a.values {
                let x = v.value.unwrap();
                assert!(x.is_finite() && x >= 0.0, "{} {}: {x}", d.name, v.metric);
                if matches!(v.metric.as_str(), "cpu" | "mem" | "if_util" | "poe_budget") {
                    assert!(x <= 100.0, "{} {}: {x}", d.name, v.metric);
                }
            }
        }
        // echte Geräte werden nie simuliert
        assert!(simulate(
            &Device {
                id: "1234".into(),
                ..Default::default()
            },
            0
        )
        .is_none());
    }

    #[test]
    fn placeholders_and_hosts() {
        assert_eq!(fill("Decoder {nn} / {n}", 3), "Decoder 03 / 3");
        assert_eq!(host_n("10.201.20.11", 3), "10.201.20.13");
        assert_eq!(host_n("10.201.20.11", 1), "10.201.20.11");
    }
}
