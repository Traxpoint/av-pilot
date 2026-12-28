//! Statusanzeige (seit v1.62): reine Statusseite `/status` für Wand-/Leitstellen-
//! bildschirme. Zeigt den Zustand der Geräte und des AV-LANs je Netzwerk-
//! schnittstelle sowie die offenen Alarme.
//!
//! Zugang auf zwei Wegen:
//! - angemeldeter Benutzer (jede Rolle, wie die Geräteverwaltung lesend),
//! - **Anzeige-Link**: von Admins angelegter, widerrufbarer Nur-Lese-Schlüssel
//!   (`/status#key=<64 hex>`). Gespeichert wird nur der SHA-256-Hash in
//!   `data/status-displays.json`; der Schlüssel steht im URL-Fragment und
//!   erreicht so weder Proxy- noch Server-Logs. Das Frontend schickt ihn im
//!   Header `X-Display-Key`. Optional nur von bestimmten Adressen (CIDR-Liste)
//!   und nur für ausgewählte Schnittstellen.
//!
//! Quittieren geht nie über den Anzeige-Link: dafür meldet sich ein Benutzer mit
//! dem Recht „Alarme quittieren“ (Admin oder Gruppenhaken) kurz persönlich an.

use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::{ConnectInfo, Path as AxPath, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Digest;

use crate::api::ApiError;
use crate::netif::IfKind;
use crate::state::AppState;
use crate::sync::LockExt;

/// Höchstzahl Anzeige-Links
pub const MAX_DISPLAYS: usize = 50;
const MAX_NAME: usize = 60;
const MAX_IFACES: usize = 16;
/// last_used höchstens so oft in die Datei schreiben (Sekunden)
const LAST_USED_PERSIST: i64 = 600;
/// Header, in dem die Statusseite den Anzeige-Schlüssel schickt
pub const KEY_HEADER: &str = "x-display-key";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Display {
    pub id: String,
    pub name: String,
    /// SHA-256 (hex) des Schlüssels – der Schlüssel selbst wird nie gespeichert
    pub key_hash: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub created_by: String,
    /// Erlaubte Absender (CIDR-Liste, Komma-getrennt; leer = alle, die die Web-UI erreichen)
    #[serde(default)]
    pub allow: String,
    /// Nur diese Schnittstellen zeigen (leer = alle)
    #[serde(default)]
    pub ifaces: Vec<String>,
    #[serde(default)]
    pub last_used: Option<i64>,
    #[serde(default)]
    pub last_ip: Option<String>,
    /// Widgets dieser Anzeige (None = Standardanzeige), siehe statuswidgets
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widgets: Option<Vec<crate::statuswidgets::WidgetPref>>,
}

impl Display {
    fn public(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "created_at": self.created_at,
            "created_by": self.created_by,
            "allow": self.allow,
            "ifaces": self.ifaces,
            "last_used": self.last_used,
            "last_ip": self.last_ip,
            "widgets": self.widgets,
        })
    }
}

/// Bezeichnung eines Netzes an einer Schnittstelle (vom Admin gepflegt)
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct NetLabel {
    /// Name des LANs, z. B. „AV-Core“ (leer = Schnittstellenname zeigen)
    #[serde(default)]
    pub name: String,
    /// VLAN-IDs (1–4094); leer = automatisch erkannte zeigen
    #[serde(default)]
    pub vlans: Vec<u16>,
    /// Von diesem Demo-Szenario eingetragen (wird mit ihm entfernt; Ändern durch
    /// den Admin macht den Eintrag zu einem eigenen)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demo: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FileData {
    #[serde(default)]
    displays: Vec<Display>,
    /// Schnittstellenname → LAN-Name und VLAN-IDs
    #[serde(default)]
    networks: BTreeMap<String, NetLabel>,
}

/// Höchstzahl VLAN-IDs je Schnittstelle
const MAX_VLANS: usize = 64;

struct Inner {
    path: PathBuf,
    data: Mutex<FileData>,
    /// Nicht lesbare Datei → keine Anzeige-Links (nichts überschreiben)
    broken: bool,
}

static INNER: OnceLock<Inner> = OnceLock::new();

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Beim Start laden (main.rs).
pub fn init(data_dir: &std::path::Path) {
    let path = data_dir.join("status-displays.json");
    let (data, broken) = match crate::fsutil::load_json(&path, |t| {
        serde_json::from_str::<FileData>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(d)) => (d, false),
        Ok(crate::fsutil::Loaded::Missing) => (FileData::default(), false),
        Err(e) => {
            tracing::error!("status-displays.json unlesbar: {e} – Anzeige-Links deaktiviert");
            (FileData::default(), true)
        }
    };
    let _ = INNER.set(Inner {
        path,
        data: Mutex::new(data),
        broken,
    });
}

fn inner() -> Result<&'static Inner, ApiError> {
    let i = INNER
        .get()
        .ok_or_else(|| ApiError::bad_request("Statusanzeige nicht initialisiert"))?;
    if i.broken {
        return Err(ApiError::bad_request(
            "status-displays.json ist beschädigt – Anzeige-Links deaktiviert",
        ));
    }
    Ok(i)
}

fn save(i: &Inner, d: &FileData) -> Result<(), ApiError> {
    let bytes = serde_json::to_vec_pretty(d).map_err(|e| ApiError::internal(e.into()))?;
    crate::fsutil::atomic_write(&i.path, &bytes).map_err(|e| ApiError::internal(e.into()))
}

/// Neuer Schlüssel: 32 Byte Zufall als 64 Hex-Zeichen.
fn new_key() -> String {
    let mut b = [0u8; 32];
    crate::rng::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash_key(key: &str) -> String {
    sha2::Sha256::digest(key.trim().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

/// Schlüssel formal prüfen (64 Hex-Zeichen) – alles andere gar nicht erst hashen.
fn key_wellformed(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Darf `ip` den Anzeige-Link benutzen? Leere Liste = ja.
fn allowed_from(allow: &str, ip: IpAddr) -> bool {
    let list = crate::forward::parse_cidr_list(allow);
    list.is_empty() || crate::forward::source_allowed(ip, &list)
}

/// CIDR-Liste prüfen und normalisieren (jeder Eintrag muss lesbar sein).
fn normalize_allow(raw: &str) -> Result<String, ApiError> {
    let parts: Vec<&str> = raw
        .split([',', '\n', ' ', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() > 32 {
        return Err(ApiError::bad_request("Höchstens 32 Adressbereiche"));
    }
    for p in &parts {
        if crate::forward::parse_cidr_list(p).len() != 1 {
            return Err(ApiError::bad_request(format!(
                "Ungültiger Adressbereich: {p}"
            )));
        }
        if let Some((_, pre)) = p.split_once('/') {
            let ok = match p.contains(':') {
                true => pre.trim().parse::<u8>().map(|v| v <= 128).unwrap_or(false),
                false => pre.trim().parse::<u8>().map(|v| v <= 32).unwrap_or(false),
            };
            if !ok {
                return Err(ApiError::bad_request(format!(
                    "Ungültiger Adressbereich: {p}"
                )));
            }
        }
    }
    Ok(parts.join(", "))
}

fn normalize_name(raw: &str) -> Result<String, ApiError> {
    let n = raw.trim();
    if n.is_empty() {
        return Err(ApiError::bad_request("Name fehlt"));
    }
    if n.chars().count() > MAX_NAME || n.chars().any(|c| c.is_control()) {
        return Err(ApiError::bad_request(format!(
            "Name zu lang (max. {MAX_NAME} Zeichen)"
        )));
    }
    Ok(n.to_string())
}

fn normalize_ifaces(list: &[String]) -> Result<Vec<String>, ApiError> {
    let mut out: Vec<String> = Vec::new();
    for n in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if n.len() > 32
            || !n
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.:@".contains(c))
        {
            return Err(ApiError::bad_request(format!(
                "Ungültiger Schnittstellenname: {n}"
            )));
        }
        if !out.iter().any(|x| x == n) {
            out.push(n.to_string());
        }
    }
    if out.len() > MAX_IFACES {
        return Err(ApiError::bad_request("Zu viele Schnittstellen"));
    }
    Ok(out)
}

/// Anzeige-Link zum Schlüssel suchen (prüft auch die erlaubten Adressen) und
/// „zuletzt benutzt“ vermerken.
fn display_for_key(key: &str, ip: IpAddr) -> Result<Display, &'static str> {
    if !key_wellformed(key) {
        return Err("invalid_key");
    }
    let i = INNER.get().filter(|i| !i.broken).ok_or("invalid_key")?;
    let h = hash_key(key);
    let mut data = i.data.lk();
    let Some(d) = data.displays.iter_mut().find(|d| d.key_hash == h) else {
        return Err("invalid_key");
    };
    if !allowed_from(&d.allow, ip) {
        return Err("ip_not_allowed");
    }
    let t = now();
    let ip_s = ip.to_canonical().to_string();
    let persist = d
        .last_used
        .map(|l| t - l >= LAST_USED_PERSIST)
        .unwrap_or(true)
        || d.last_ip.as_deref() != Some(&ip_s);
    d.last_used = Some(t);
    d.last_ip = Some(ip_s);
    let out = d.clone();
    if persist {
        if let Err(e) = save(i, &data) {
            tracing::warn!("status-displays.json: {}", e.msg);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Demo-Szenarien (demo.rs)
// ---------------------------------------------------------------------------

/// Demo-LAN-Namen in `map` eintragen, wo noch kein Eintrag besteht. Liefert die Zahl.
fn apply_demo_labels(
    map: &mut BTreeMap<String, NetLabel>,
    scenario: &str,
    nets: &[(String, String, Vec<u16>)],
) -> usize {
    let mut n = 0;
    for (iface, name, vlans) in nets {
        if iface.is_empty() || map.contains_key(iface) || map.len() >= 64 {
            continue;
        }
        let mut v: Vec<u16> = vlans
            .iter()
            .copied()
            .filter(|v| (1..=4094).contains(v))
            .collect();
        v.sort_unstable();
        v.dedup();
        map.insert(
            iface.clone(),
            NetLabel {
                name: name.chars().take(MAX_NAME).collect(),
                vlans: v,
                demo: Some(scenario.to_string()),
            },
        );
        n += 1;
    }
    n
}

/// LAN-Namen/VLANs eines Demo-Szenarios übernehmen (eigene Einträge bleiben).
pub fn demo_apply(scenario: &str, nets: &[(String, String, Vec<u16>)]) -> usize {
    let Ok(i) = inner() else { return 0 };
    let mut d = i.data.lk();
    let n = apply_demo_labels(&mut d.networks, scenario, nets);
    if n > 0 {
        if let Err(e) = save(i, &d) {
            tracing::warn!("status-displays.json: {}", e.msg);
        }
    }
    n
}

/// Anzeige-Link eines Demo-Szenarios anlegen (ersetzt einen alten mit derselben ID).
/// Liefert den Schlüssel (nur jetzt sichtbar).
pub fn demo_display(
    _scenario: &str,
    id: &str,
    name: &str,
    ifaces: &[String],
    user: &str,
) -> Option<String> {
    let i = inner().ok()?;
    let ifaces = normalize_ifaces(ifaces).ok()?;
    let name = normalize_name(name).ok()?;
    let mut d = i.data.lk();
    d.displays.retain(|x| x.id != id);
    if d.displays.len() >= MAX_DISPLAYS
        || d.displays
            .iter()
            .any(|x| x.name.eq_ignore_ascii_case(&name))
    {
        return None;
    }
    let key = new_key();
    d.displays.push(Display {
        id: id.to_string(),
        name,
        key_hash: hash_key(&key),
        created_at: now(),
        created_by: user.to_string(),
        allow: String::new(),
        ifaces,
        last_used: None,
        last_ip: None,
        widgets: None,
    });
    save(i, &d).ok()?;
    Some(key)
}

/// Daten eines Demo-Szenarios entfernen: Anzeige-Links mit ID-Präfix und unveränderte
/// LAN-Namen des Szenarios.
pub fn demo_remove(scenario: &str, id_prefix: &str) {
    let Ok(i) = inner() else { return };
    let mut d = i.data.lk();
    let before = (d.displays.len(), d.networks.len());
    d.displays.retain(|x| !x.id.starts_with(id_prefix));
    d.networks
        .retain(|_, l| l.demo.as_deref() != Some(scenario));
    if (d.displays.len(), d.networks.len()) != before {
        if let Err(e) = save(i, &d) {
            tracing::warn!("status-displays.json: {}", e.msg);
        }
    }
}

// ---------------------------------------------------------------------------
// Schnittstellen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct IfInfo {
    pub name: String,
    /// wired | wireless | demo (nur von Demo-Geräten genannt) | missing (fest
    /// eingestellt, aber auf diesem Host nicht vorhanden)
    pub kind: String,
    pub addrs: Vec<String>,
    pub mac: Option<String>,
    /// up | down | unknown (operstate)
    pub oper: String,
    /// Mbit/s, falls der Treiber es meldet
    pub speed: Option<u32>,
    /// Vom System erkannte VLAN-IDs (VLAN-Schnittstelle selbst oder ihre
    /// VLAN-Unterschnittstellen, /proc/net/vlan/config)
    #[serde(default)]
    pub vlans: Vec<u16>,
}

/// LAN-/WLAN-Schnittstellen des Hosts (ohne Loopback/virtuelle), auch ohne Adresse.
pub fn interfaces() -> Vec<IfInfo> {
    let mut map: std::collections::BTreeMap<String, IfInfo> = std::collections::BTreeMap::new();
    for n in crate::netif::list() {
        if !matches!(n.kind, IfKind::Wired | IfKind::Wireless) {
            continue;
        }
        let e = map.entry(n.name.clone()).or_insert_with(|| IfInfo {
            name: n.name.clone(),
            kind: kind_str(n.kind).into(),
            addrs: Vec::new(),
            mac: None,
            oper: "unknown".into(),
            speed: None,
            vlans: Vec::new(),
        });
        let a = match n.prefix {
            Some(p) => format!("{}/{p}", n.addr),
            None => n.addr.clone(),
        };
        // IPv4 zuerst, link-lokale IPv6 weglassen
        if n.addr.starts_with("fe80") {
            continue;
        }
        if n.addr.contains(':') {
            e.addrs.push(a);
        } else {
            e.addrs.insert(0, a);
        }
    }
    #[cfg(unix)]
    {
        let base = std::path::Path::new("/sys/class/net");
        if let Ok(rd) = std::fs::read_dir(base) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name == "lo" || name.len() > 32 {
                    continue;
                }
                let kind = crate::netif::kind_of(&name);
                if !matches!(kind, IfKind::Wired | IfKind::Wireless) {
                    continue;
                }
                let e = map.entry(name.clone()).or_insert_with(|| IfInfo {
                    name: name.clone(),
                    kind: kind_str(kind).into(),
                    addrs: Vec::new(),
                    mac: None,
                    oper: "unknown".into(),
                    speed: None,
                    vlans: Vec::new(),
                });
                let rd1 = |f: &str| {
                    std::fs::read_to_string(base.join(&name).join(f))
                        .ok()
                        .map(|s| s.trim().to_string())
                };
                e.oper = oper_of(rd1("operstate").as_deref(), rd1("carrier").as_deref());
                e.speed = rd1("speed")
                    .and_then(|s| s.parse::<i64>().ok())
                    .filter(|v| *v > 0 && *v < 1_000_000)
                    .map(|v| v as u32);
                e.mac = rd1("address").filter(|m| m != "00:00:00:00:00:00");
            }
        }
    }
    #[cfg(target_os = "linux")]
    if let Ok(t) = std::fs::read_to_string("/proc/net/vlan/config") {
        apply_vlan_config(&mut map, &t);
    }
    map.into_values().collect()
}

/// /proc/net/vlan/config auswerten: „eth0.20 | 20 | eth0“ → eth0.20 hat VLAN 20,
/// die Eltern-Schnittstelle eth0 trägt VLAN 20.
fn apply_vlan_config(map: &mut BTreeMap<String, IfInfo>, text: &str) {
    for line in text.lines() {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        if parts.len() < 3 {
            continue;
        }
        let Ok(id) = parts[1].parse::<u16>() else {
            continue;
        };
        if !(1..=4094).contains(&id) {
            continue;
        }
        for n in [parts[0], parts[2]] {
            if let Some(e) = map.get_mut(n) {
                if !e.vlans.contains(&id) {
                    e.vlans.push(id);
                    e.vlans.sort_unstable();
                }
            }
        }
    }
}

/// VLAN-Liste aus Eingabe wie „10, 20-22 30“ (1–4094, höchstens MAX_VLANS).
fn parse_vlans(raw: &str) -> Result<Vec<u16>, ApiError> {
    let mut out: Vec<u16> = Vec::new();
    let bad = |p: &str| ApiError::bad_request(format!("Ungültige VLAN-ID: {p} (erlaubt 1–4094)"));
    for p in raw
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let num = |x: &str| {
            x.trim()
                .parse::<u16>()
                .ok()
                .filter(|v| (1..=4094).contains(v))
                .ok_or_else(|| bad(p))
        };
        let (a, b) = match p.split_once('-') {
            Some((a, b)) => (num(a)?, num(b)?),
            None => {
                let v = num(p)?;
                (v, v)
            }
        };
        if a > b {
            return Err(bad(p));
        }
        for v in a..=b {
            if !out.contains(&v) {
                out.push(v);
            }
            if out.len() > MAX_VLANS {
                return Err(ApiError::bad_request(format!(
                    "Höchstens {MAX_VLANS} VLAN-IDs je Schnittstelle"
                )));
            }
        }
    }
    out.sort_unstable();
    Ok(out)
}

fn net_labels() -> BTreeMap<String, NetLabel> {
    INNER
        .get()
        .filter(|i| !i.broken)
        .map(|i| i.data.lk().networks.clone())
        .unwrap_or_default()
}

fn kind_str(k: IfKind) -> &'static str {
    match k {
        IfKind::Wireless => "wireless",
        IfKind::Wired => "wired",
        IfKind::Virtual => "virtual",
        IfKind::Loopback => "loopback",
    }
}

/// Schnittstellen ergänzen, die Geräte fest nennen, die es auf dem Host aber nicht
/// gibt: nur Demo-Geräte → „demo“ (simuliert, Link aktiv), sonst „missing“.
fn add_referenced(ifaces: &[IfInfo], devices: &[DevRow]) -> Vec<IfInfo> {
    let mut out = ifaces.to_vec();
    let mut extra: std::collections::BTreeMap<&str, bool> = std::collections::BTreeMap::new();
    for d in devices {
        let Some(n) = d
            .iface
            .as_deref()
            .filter(|n| d.iface_fixed && !n.is_empty())
        else {
            continue;
        };
        if ifaces.iter().any(|i| i.name == n) {
            continue;
        }
        let all_demo = extra.entry(n).or_insert(true);
        *all_demo &= d.demo;
    }
    for (n, demo) in extra {
        out.push(IfInfo {
            name: n.to_string(),
            kind: if demo { "demo" } else { "missing" }.into(),
            addrs: Vec::new(),
            mac: None,
            oper: if demo { "up" } else { "unknown" }.into(),
            speed: if demo { Some(10_000) } else { None },
            vlans: Vec::new(),
        });
    }
    out
}

/// operstate/carrier → up | down | unknown
fn oper_of(operstate: Option<&str>, carrier: Option<&str>) -> String {
    match operstate {
        Some("up") => "up".into(),
        Some("down") | Some("lowerlayerdown") | Some("notpresent") => "down".into(),
        Some("dormant") => "down".into(),
        _ => match carrier {
            Some("1") => "up".into(),
            Some("0") => "down".into(),
            _ => "unknown".into(),
        },
    }
}

// ---------------------------------------------------------------------------
// Übersicht
// ---------------------------------------------------------------------------

/// Gerät, wie es die Übersicht braucht
#[derive(Debug, Clone)]
pub struct DevRow {
    pub id: String,
    pub name: String,
    pub host: String,
    pub group: String,
    pub kind: String,
    pub iface: Option<String>,
    /// up | down | unknown
    pub state: String,
    pub stale: bool,
    pub monitored: bool,
    pub checked_at: Option<i64>,
    /// Schnittstelle am Gerät fest eingestellt (nicht über das Subnetz ermittelt)
    pub iface_fixed: bool,
    pub demo: bool,
}

/// Schnittstelle eines Geräts: fest eingestellt, sonst über das Subnetz.
pub fn resolve_iface(
    fixed: Option<&str>,
    host: &str,
    nets: &[(String, std::net::Ipv4Addr, u8, IfKind)],
) -> Option<String> {
    if let Some(f) = fixed.map(str::trim).filter(|f| !f.is_empty()) {
        return Some(f.to_string());
    }
    let ip: IpAddr = host.trim().parse().ok()?;
    crate::netif::iface_for(ip, nets).map(|(n, _)| n)
}

#[derive(Default, Clone, Copy)]
struct Counts {
    total: usize,
    up: usize,
    down: usize,
    unknown: usize,
    crit: usize,
    warn: usize,
    unacked: usize,
    crit_unacked: usize,
    warn_unacked: usize,
    /// offener Alarm „nicht erreichbar“ quittiert (nur je Gerät)
    down_acked: bool,
    /// Geräte je Stufe (für Schnittstellen und Gesamt)
    lv_crit: usize,
    lv_warn: usize,
    lv_ack: usize,
}

impl Counts {
    fn add_dev(&mut self, d: &DevRow, lv: &str) {
        self.total += 1;
        match d.state.as_str() {
            "up" if !d.stale => self.up += 1,
            "down" => self.down += 1,
            _ => self.unknown += 1,
        }
        match lv {
            "crit" => self.lv_crit += 1,
            "warn" => self.lv_warn += 1,
            "ack" => self.lv_ack += 1,
            _ => {}
        }
    }
    fn add_alert(&mut self, a: &crate::alerts::Alert) {
        if a.severity >= 2 {
            self.crit += 1;
        } else {
            self.warn += 1;
        }
        if a.acked_at.is_none() {
            self.unacked += 1;
            if a.severity >= 2 {
                self.crit_unacked += 1;
            } else {
                self.warn_unacked += 1;
            }
        } else if a.metric == "down" {
            self.down_acked = true;
        }
    }
}

/// Stufe eines Geräts: crit | warn | ack | ok. Quittierte Alarme färben das Gerät „ack“
/// (blau), der Zustand (erreichbar/nicht erreichbar) bleibt daneben sichtbar. Ein
/// unerreichbares Gerät ohne quittierten Ausfall-Alarm (z. B. nicht überwacht) bleibt rot.
fn dev_level(d: &DevRow, c: &Counts) -> &'static str {
    if c.crit_unacked > 0 || (d.state == "down" && !c.down_acked) {
        "crit"
    } else if c.warn_unacked > 0 {
        "warn"
    } else if c.crit + c.warn > 0 {
        "ack"
    } else if d.state != "up" || d.stale {
        "warn"
    } else {
        "ok"
    }
}

/// Stufe für Farbe/Symbol einer Schnittstelle bzw. gesamt: crit | warn | ack | ok | idle
fn level(c: &Counts, link_down: bool) -> &'static str {
    if link_down && c.total > 0 || c.lv_crit > 0 {
        "crit"
    } else if c.lv_warn > 0 || link_down {
        "warn"
    } else if c.total == 0 {
        "idle"
    } else if c.lv_ack > 0 {
        "ack"
    } else {
        "ok"
    }
}

fn dev_rank(d: &DevRow, c: &Counts) -> u8 {
    match dev_level(d, c) {
        "crit" if d.state == "down" => 0,
        "crit" => 1,
        "warn" if c.warn_unacked > 0 => 2,
        "warn" => 3,
        "ack" => 4,
        _ => 5,
    }
}

/// Übersicht zusammenstellen (rein, für Unit-Tests ohne Netz/DB).
/// `filter` = nur diese Schnittstellen (leer = alle).
pub fn build_overview(
    ifaces: &[IfInfo],
    devices: &[DevRow],
    alerts: &[crate::alerts::Alert],
    filter: &[String],
    labels: &BTreeMap<String, NetLabel>,
) -> Value {
    let ifaces = &add_referenced(ifaces, devices);
    let shown = |name: &str| filter.is_empty() || filter.iter().any(|f| f == name);
    let iface_names: Vec<&str> = ifaces.iter().map(|i| i.name.as_str()).collect();
    // Gerät → Bucket (Schnittstelle oder "" = ohne Zuordnung)
    let bucket = |d: &DevRow| -> String {
        match &d.iface {
            Some(n) if iface_names.contains(&n.as_str()) => n.clone(),
            _ => String::new(),
        }
    };
    let devs: Vec<(&DevRow, String)> = devices
        .iter()
        .map(|d| (d, bucket(d)))
        .filter(|(_, b)| {
            if filter.is_empty() {
                true
            } else {
                !b.is_empty() && shown(b)
            }
        })
        .collect();
    let dev_bucket: HashMap<&str, &str> = devs
        .iter()
        .map(|(d, b)| (d.id.as_str(), b.as_str()))
        .collect();
    // Alarme: nur offene, nur sichtbare Geräte
    let open: Vec<&crate::alerts::Alert> = alerts
        .iter()
        .filter(|a| a.ended.is_none() && dev_bucket.contains_key(a.device_id.as_str()))
        .collect();
    let mut per_dev: HashMap<&str, Counts> = HashMap::new();
    let mut per_if: HashMap<String, Counts> = HashMap::new();
    let mut total = Counts::default();
    for a in &open {
        per_dev
            .entry(a.device_id.as_str())
            .or_default()
            .add_alert(a);
        let b = dev_bucket.get(a.device_id.as_str()).copied().unwrap_or("");
        per_if.entry(b.to_string()).or_default().add_alert(a);
        total.add_alert(a);
    }
    for (d, b) in &devs {
        let c = per_dev.get(d.id.as_str()).copied().unwrap_or_default();
        let lv = dev_level(d, &c);
        per_if.entry(b.clone()).or_default().add_dev(d, lv);
        total.add_dev(d, lv);
    }
    let crit_unacked = open
        .iter()
        .filter(|a| a.severity >= 2 && a.acked_at.is_none())
        .count();
    let warn_unacked = open
        .iter()
        .filter(|a| a.severity < 2 && a.acked_at.is_none())
        .count();
    let counts_json = |c: &Counts| {
        json!({
            "total": c.total, "up": c.up, "down": c.down, "unknown": c.unknown,
            "crit": c.crit, "warn": c.warn, "unacked": c.unacked,
            "acked": c.lv_ack, "crit_unacked": c.crit_unacked, "warn_unacked": c.warn_unacked,
        })
    };
    let mut if_out: Vec<Value> = ifaces
        .iter()
        .filter(|i| shown(&i.name))
        .map(|i| {
            let c = per_if.get(&i.name).copied().unwrap_or_default();
            let mut lv = level(&c, i.oper == "down");
            if i.kind == "missing" && matches!(lv, "ok" | "idle" | "ack") {
                lv = "warn";
            }
            let lab = labels.get(&i.name);
            let label = lab.map(|l| l.name.clone()).unwrap_or_default();
            let vlans = match lab.filter(|l| !l.vlans.is_empty()) {
                Some(l) => l.vlans.clone(),
                None => i.vlans.clone(),
            };
            json!({
                "name": i.name,
                "label": label,
                "vlans": vlans,
                "kind": i.kind,
                "addrs": i.addrs,
                "mac": i.mac,
                "oper": i.oper,
                "speed": i.speed,
                "devices": counts_json(&c),
                "level": lv,
            })
        })
        .collect();
    if let Some(c) = per_if.get("").filter(|c| c.total > 0) {
        if_out.push(json!({
            "name": "",
            "label": "",
            "vlans": [],
            "kind": "other",
            "addrs": [],
            "mac": null,
            "oper": "unknown",
            "speed": null,
            "devices": counts_json(c),
            "level": level(c, false),
        }));
    }
    let mut rows: Vec<(&DevRow, &str, Counts)> = devs
        .iter()
        .map(|(d, b)| {
            (
                *d,
                b.as_str(),
                per_dev.get(d.id.as_str()).copied().unwrap_or_default(),
            )
        })
        .collect();
    rows.sort_by(|a, b| {
        dev_rank(a.0, &a.2)
            .cmp(&dev_rank(b.0, &b.2))
            .then_with(|| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()))
    });
    let dev_out: Vec<Value> = rows
        .iter()
        .map(|(d, b, c)| {
            json!({
                "id": d.id, "name": d.name, "host": d.host, "group": d.group,
                "kind": d.kind, "iface": b, "state": d.state, "stale": d.stale,
                "monitored": d.monitored, "checked_at": d.checked_at,
                "crit": c.crit, "warn": c.warn, "unacked": c.unacked,
                "level": dev_level(d, c),
            })
        })
        .collect();
    let mut al: Vec<&&crate::alerts::Alert> = open.iter().collect();
    // unquittiert vor quittiert, kritisch vor Warnung, neueste zuerst
    al.sort_by(|a, b| {
        a.acked_at
            .is_some()
            .cmp(&b.acked_at.is_some())
            .then(b.severity.cmp(&a.severity))
            .then(b.started.cmp(&a.started))
    });
    let al_out: Vec<Value> = al
        .iter()
        .take(300)
        .map(|a| {
            json!({
                "id": a.id, "device_id": a.device_id, "device_name": a.device_name,
                "iface": dev_bucket.get(a.device_id.as_str()).copied().unwrap_or(""),
                "severity": a.severity, "metric": a.metric, "label": a.label,
                "text": a.text, "value": a.value, "unit": a.unit, "threshold": a.threshold,
                "started": a.started, "updated": a.updated,
                "acked_by": a.acked_by, "acked_at": a.acked_at, "ack_note": a.ack_note,
            })
        })
        .collect();
    let mut tot = counts_json(&total);
    tot["crit_unacked"] = json!(crit_unacked);
    tot["warn_unacked"] = json!(warn_unacked);
    tot["level"] = json!(level(&total, false));
    json!({
        "totals": tot,
        "ifaces": if_out,
        "devices": dev_out,
        "alerts": al_out,
        "alerts_more": open.len().saturating_sub(300),
    })
}

fn device_rows(state: &AppState) -> Vec<DevRow> {
    let nets = crate::netif::v4_nets();
    let settings = state.devices.settings();
    let t = now();
    state
        .devices
        .all()
        .iter()
        .map(|d| {
            let st = state.devices.status_of(&d.id);
            let iv = crate::devices::check_interval(d, &settings.alerts) as i64;
            let stale_after = (3 * iv).max(180);
            let checked = st.as_ref().map(|s| s.checked_at).filter(|c| *c > 0);
            DevRow {
                id: d.id.clone(),
                name: d.name.clone(),
                host: d.host.clone(),
                group: d.group.clone(),
                kind: crate::alerts::device_kind(d).to_string(),
                iface: resolve_iface(d.interface.as_deref(), &d.host, &nets),
                state: st
                    .as_ref()
                    .map(|s| s.state.clone())
                    .unwrap_or_else(|| "unknown".into()),
                stale: checked.map(|c| t - c > stale_after).unwrap_or(false),
                monitored: crate::devices::is_monitored(d),
                checked_at: checked,
                iface_fixed: d.interface.as_deref().is_some_and(|i| !i.trim().is_empty()),
                demo: crate::demo::is_demo(&d.id),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// API
// ---------------------------------------------------------------------------

/// GET /api/status/overview – Anzeige-Link (Header X-Display-Key) oder Sitzung.
/// Von auth_middleware ausgenommen; die Prüfung erfolgt hier.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct OverviewQuery {
    /// angefragte Widgets, Komma-getrennt
    pub w: String,
}

pub async fn overview(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    headers: axum::http::HeaderMap,
    Query(q): Query<OverviewQuery>,
) -> Result<Json<Value>, ApiError> {
    let key = headers
        .get(KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let (mode, title, filter, can_ack, user, layout) = if let Some(key) = key {
        let ip_s = crate::api::client_ip(&headers, &peer);
        state
            .auth
            .ip_rate_check(&ip_s)
            .map_err(ApiError::unauthorized)?;
        let ip: IpAddr = ip_s.parse().unwrap_or(peer.ip());
        match display_for_key(&key, ip) {
            Ok(d) => ("display", d.name, d.ifaces, false, None, d.widgets),
            Err(code) => {
                state.auth.ip_rate_note(&ip_s, false);
                if code == "invalid_key" {
                    crate::audit::log(
                        &state.data_dir,
                        "-",
                        "display.key_invalid",
                        "Unbekannter Anzeige-Schlüssel",
                        Some(&ip_s),
                    );
                }
                return Err(ApiError::unauthorized(code));
            }
        }
    } else {
        // Ohne Anzeige-Link: normale Sitzung (die Middleware prüft hier nicht)
        let au = crate::api::auth_user(&state, &headers);
        if au.username.is_none() && !state.auth.open_access() {
            return Err(ApiError::unauthorized("not_authorized"));
        }
        if au.must_change_password {
            return Err(ApiError::forbidden("password_change_required"));
        }
        let ack = crate::alerts::can_ack(&state, &headers);
        let layout = au
            .username
            .as_deref()
            .and_then(|u| state.auth.ui_prefs(u).status_widgets);
        (
            "session",
            String::new(),
            Vec::new(),
            ack,
            au.username,
            layout,
        )
    };
    let is_admin = mode == "session" && crate::api::require_admin_pub(&state, &headers).is_ok();
    // Erlaubte Widgets: am Anzeige-Link nur die des Links, sonst alle (Betrieb nur Admins)
    let allowed: Vec<&str> = if mode == "display" {
        let l = layout
            .clone()
            .unwrap_or_else(crate::statuswidgets::default_layout);
        crate::statuswidgets::CATALOG
            .iter()
            .map(|(k, _)| *k)
            .filter(|k| l.iter().any(|w| w.id == *k) && !crate::statuswidgets::is_admin_widget(k))
            .collect()
    } else {
        crate::statuswidgets::CATALOG
            .iter()
            .map(|(k, _)| *k)
            .filter(|k| is_admin || !crate::statuswidgets::is_admin_widget(k))
            .collect()
    };
    let wanted: Vec<String> =
        q.w.split(',')
            .map(str::trim)
            .filter(|w| allowed.contains(w))
            .take(crate::statuswidgets::CATALOG.len())
            .map(str::to_string)
            .collect();
    let st = state.clone();
    let (ifaces, devices, alerts, health) = tokio::task::spawn_blocking(move || {
        let alerts = st.devices.db.list_alerts(true, None, 2000);
        let checks = crate::health::evaluate(&st);
        (
            interfaces(),
            device_rows(&st),
            alerts,
            crate::health::overall_pub(&checks).to_string(),
        )
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?;
    let mut v = build_overview(&ifaces, &devices, &alerts, &filter, &net_labels());
    if !wanted.is_empty() {
        let vis = crate::statuswidgets::Visible::from_overview(&v, filter.is_empty());
        let fk = format!("{mode}:{}", filter.join(","));
        v["widgets"] =
            crate::statuswidgets::build(state.clone(), wanted, vis, alerts.clone(), fk).await;
    }
    v["layout"] = json!(layout);
    v["allowed"] = json!(allowed);
    v["is_admin"] = json!(is_admin);
    v["generated"] = json!(now());
    v["version"] = json!(env!("CARGO_PKG_VERSION"));
    v["mode"] = json!(mode);
    v["title"] = json!(title);
    v["can_ack"] = json!(can_ack);
    v["user"] = json!(user);
    v["health"] = json!(health);
    v["filter"] = json!(filter);
    Ok(Json(v))
}

/// GET /api/status/displays (Admin)
pub async fn list_displays(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let (list, networks) = {
        let d = i.data.lk();
        let l: Vec<Value> = d.displays.iter().map(Display::public).collect();
        (l, d.networks.clone())
    };
    let st = state.clone();
    let all = tokio::task::spawn_blocking(move || add_referenced(&interfaces(), &device_rows(&st)))
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    let ifaces: Vec<Value> = all
        .iter()
        .map(|i| {
            let l = networks.get(&i.name).cloned().unwrap_or_default();
            json!({
                "name": i.name, "kind": i.kind, "addrs": i.addrs, "mac": i.mac,
                "vlans_auto": i.vlans, "label": l.name, "vlans": l.vlans,
                "demo": l.demo.is_some(),
            })
        })
        .collect();
    Ok(Json(
        json!({ "displays": list, "interfaces": ifaces, "max": MAX_DISPLAYS }),
    ))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DisplayBody {
    pub name: Option<String>,
    pub allow: Option<String>,
    pub ifaces: Option<Vec<String>>,
    /// Widgets ([] = Standardanzeige; fehlt = unverändert)
    pub widgets: Option<Vec<crate::statuswidgets::WidgetPref>>,
}

fn norm_widgets(
    w: Option<&[crate::statuswidgets::WidgetPref]>,
) -> Result<Option<Option<Vec<crate::statuswidgets::WidgetPref>>>, ApiError> {
    // Anzeige-Links sind ohne Anmeldung sichtbar: Betriebs-Widgets (nur Admins) fallen weg
    w.map(|l| {
        let l: Vec<_> = l
            .iter()
            .filter(|w| !crate::statuswidgets::is_admin_widget(&w.id))
            .cloned()
            .collect();
        crate::statuswidgets::normalize(&l).map_err(|_| ApiError::bad_request("Unbekanntes Widget"))
    })
    .transpose()
}

/// POST /api/status/displays (Admin) – liefert den Schlüssel genau einmal.
pub async fn create_display(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<DisplayBody>,
) -> Result<Json<Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let name = normalize_name(body.name.as_deref().unwrap_or(""))?;
    let allow = normalize_allow(body.allow.as_deref().unwrap_or(""))?;
    let ifaces = normalize_ifaces(body.ifaces.as_deref().unwrap_or(&[]))?;
    let widgets = norm_widgets(body.widgets.as_deref())?.flatten();
    let key = new_key();
    let d = Display {
        id: new_id(),
        name,
        key_hash: hash_key(&key),
        created_at: now(),
        created_by: user,
        allow,
        ifaces,
        last_used: None,
        last_ip: None,
        widgets,
    };
    {
        let mut data = i.data.lk();
        if data.displays.len() >= MAX_DISPLAYS {
            return Err(ApiError::bad_request(format!(
                "Höchstens {MAX_DISPLAYS} Anzeige-Links"
            )));
        }
        if data
            .displays
            .iter()
            .any(|x| x.name.eq_ignore_ascii_case(&d.name))
        {
            return Err(ApiError::bad_request("Name schon vergeben"));
        }
        data.displays.push(d.clone());
        save(i, &data)?;
    }
    crate::api::audit_pub(&state, &headers, "display.create", &d.name);
    Ok(Json(json!({ "display": d.public(), "key": key })))
}

/// PUT /api/status/displays/{id} (Admin)
pub async fn update_display(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<DisplayBody>,
) -> Result<Json<Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let name = body.name.as_deref().map(normalize_name).transpose()?;
    let allow = body.allow.as_deref().map(normalize_allow).transpose()?;
    let ifaces = body.ifaces.as_deref().map(normalize_ifaces).transpose()?;
    let widgets = norm_widgets(body.widgets.as_deref())?;
    let out = {
        let mut data = i.data.lk();
        if let Some(n) = &name {
            if data
                .displays
                .iter()
                .any(|x| x.id != id && x.name.eq_ignore_ascii_case(n))
            {
                return Err(ApiError::bad_request("Name schon vergeben"));
            }
        }
        let d = data
            .displays
            .iter_mut()
            .find(|d| d.id == id)
            .ok_or_else(|| ApiError::not_found("Anzeige-Link nicht gefunden"))?;
        if let Some(n) = name {
            d.name = n;
        }
        if let Some(a) = allow {
            d.allow = a;
        }
        if let Some(f) = ifaces {
            d.ifaces = f;
        }
        if let Some(w) = widgets {
            d.widgets = w;
        }
        let out = d.public();
        save(i, &data)?;
        out
    };
    crate::api::audit_pub(
        &state,
        &headers,
        "display.update",
        out["name"].as_str().unwrap_or(""),
    );
    Ok(Json(json!({ "display": out })))
}

/// POST /api/status/displays/{id}/renew (Admin) – neuer Schlüssel, der alte gilt nicht mehr.
pub async fn renew_display(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let key = new_key();
    let name = {
        let mut data = i.data.lk();
        let d = data
            .displays
            .iter_mut()
            .find(|d| d.id == id)
            .ok_or_else(|| ApiError::not_found("Anzeige-Link nicht gefunden"))?;
        d.key_hash = hash_key(&key);
        d.last_used = None;
        d.last_ip = None;
        let n = d.name.clone();
        save(i, &data)?;
        n
    };
    crate::api::audit_pub(&state, &headers, "display.renew", &name);
    Ok(Json(json!({ "ok": true, "key": key })))
}

/// DELETE /api/status/displays/{id} (Admin) – Link sofort ungültig.
pub async fn delete_display(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let i = inner()?;
    let name = {
        let mut data = i.data.lk();
        let pos = data
            .displays
            .iter()
            .position(|d| d.id == id)
            .ok_or_else(|| ApiError::not_found("Anzeige-Link nicht gefunden"))?;
        let d = data.displays.remove(pos);
        save(i, &data)?;
        d.name
    };
    crate::api::audit_pub(&state, &headers, "display.delete", &name);
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct NetworkBody {
    pub name: String,
    /// z. B. „10, 20-22“
    pub vlans: String,
}

/// PUT /api/status/networks/{iface} (Admin) – LAN-Name und VLAN-IDs einer
/// Schnittstelle; beides leer = Eintrag entfernen.
pub async fn set_network(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(iface): AxPath<String>,
    Json(body): Json<NetworkBody>,
) -> Result<Json<Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let iface = iface.trim().to_string();
    if iface.is_empty()
        || iface.len() > 32
        || !iface
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@' | ':'))
    {
        return Err(ApiError::bad_request("Ungültiger Schnittstellenname"));
    }
    let name: String = body
        .name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if name.chars().count() > MAX_NAME {
        return Err(ApiError::bad_request(format!(
            "Name zu lang (höchstens {MAX_NAME} Zeichen)"
        )));
    }
    let vlans = parse_vlans(&body.vlans)?;
    let i = inner()?;
    let label = NetLabel {
        name,
        vlans,
        demo: None,
    };
    {
        let mut d = i.data.lk();
        if label.name.is_empty() && label.vlans.is_empty() {
            d.networks.remove(&iface);
        } else {
            if !d.networks.contains_key(&iface) && d.networks.len() >= 64 {
                return Err(ApiError::bad_request("Zu viele Schnittstellen benannt"));
            }
            d.networks.insert(iface.clone(), label.clone());
        }
        save(i, &d)?;
    }
    let vl: Vec<String> = label.vlans.iter().map(|v| v.to_string()).collect();
    crate::api::audit_pub(
        &state,
        &headers,
        "display.network",
        &format!("{iface}: „{}“ VLAN {}", label.name, vl.join(",")),
    );
    Ok(Json(
        json!({ "iface": iface, "label": label.name, "vlans": label.vlans }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, iface: Option<&str>, state: &str) -> DevRow {
        DevRow {
            id: id.into(),
            name: id.into(),
            host: "10.0.0.1".into(),
            group: String::new(),
            kind: "video".into(),
            iface: iface.map(String::from),
            state: state.into(),
            stale: false,
            monitored: true,
            checked_at: Some(1),
            iface_fixed: iface.is_some(),
            demo: false,
        }
    }

    fn alert(id: i64, dev: &str, sev: u8, acked: bool) -> crate::alerts::Alert {
        crate::alerts::Alert {
            id,
            akey: format!("k{id}"),
            device_id: dev.into(),
            device_name: dev.into(),
            rule_id: "r".into(),
            metric: "down".into(),
            instance: String::new(),
            label: "Gerät nicht erreichbar".into(),
            severity: sev,
            peak: sev,
            value: None,
            text: None,
            threshold: None,
            unit: String::new(),
            started: 100 + id,
            updated: 100 + id,
            ended: None,
            acked_by: acked.then(|| "op".into()),
            acked_at: acked.then_some(200),
            ack_note: None,
        }
    }

    fn ifi(name: &str, oper: &str) -> IfInfo {
        IfInfo {
            name: name.into(),
            kind: "wired".into(),
            addrs: vec![],
            mac: None,
            oper: oper.into(),
            speed: Some(1000),
            vlans: vec![],
        }
    }

    #[test]
    fn overview_aggregates_per_interface() {
        let ifaces = vec![ifi("eth0", "up"), ifi("eth1", "down")];
        let devs = vec![
            dev("a", Some("eth0"), "up"),
            dev("b", Some("eth0"), "down"),
            dev("c", Some("eth1"), "unknown"),
            dev("d", None, "up"),
            dev("e", Some("docker0"), "up"),
        ];
        let alerts = vec![alert(1, "b", 2, false), alert(2, "a", 1, true)];
        let v = build_overview(&ifaces, &devs, &alerts, &[], &BTreeMap::new());
        let e0 = &v["ifaces"][0];
        assert_eq!(e0["name"], "eth0");
        assert_eq!(e0["devices"]["total"], 2);
        assert_eq!(e0["devices"]["down"], 1);
        assert_eq!(e0["devices"]["crit"], 1);
        assert_eq!(e0["level"], "crit");
        // Link unten mit Geräten → kritisch
        assert_eq!(v["ifaces"][1]["level"], "crit");
        // e nennt docker0 fest, das es nicht gibt → Kachel „missing“
        assert_eq!(v["ifaces"][2]["name"], "docker0");
        assert_eq!(v["ifaces"][2]["kind"], "missing");
        // d (ohne Schnittstelle, Subnetz unbekannt) → Bucket ohne Zuordnung
        assert_eq!(v["ifaces"][3]["name"], "");
        assert_eq!(v["ifaces"][3]["devices"]["total"], 1);
        assert_eq!(v["totals"]["total"], 5);
        assert_eq!(v["totals"]["crit_unacked"], 1);
        // ausgefallenes Gerät zuerst, unquittierter Alarm zuerst
        assert_eq!(v["devices"][0]["id"], "b");
        assert_eq!(v["alerts"][0]["id"], 1);
    }

    #[test]
    fn overview_acked_alarms_level_ack_but_keep_state() {
        let ifaces = vec![ifi("eth0", "up"), ifi("eth1", "up")];
        let devs = vec![
            dev("a", Some("eth0"), "up"),
            dev("b", Some("eth0"), "down"),
            dev("c", Some("eth1"), "down"),
            dev("d", Some("eth1"), "up"),
        ];
        let mut temp = alert(1, "a", 1, true);
        temp.metric = "temp".into();
        let mut d_warn = alert(4, "d", 1, false);
        d_warn.metric = "cpu".into();
        let alerts = vec![temp, alert(2, "b", 2, true), d_warn, alert(5, "d", 2, true)];
        let v = build_overview(&ifaces, &devs, &alerts, &[], &BTreeMap::new());
        let lv = |id: &str| {
            v["devices"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == id)
                .unwrap()["level"]
                .clone()
        };
        // quittiert → blau, Zustand bleibt „down“
        assert_eq!(lv("a"), "ack");
        assert_eq!(lv("b"), "ack");
        assert_eq!(
            v["devices"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == "b")
                .unwrap()["state"],
            "down"
        );
        // unerreichbar ohne quittierten Ausfall-Alarm → rot
        assert_eq!(lv("c"), "crit");
        // unquittierte Warnung neben quittiertem kritischem Alarm → gelb
        assert_eq!(lv("d"), "warn");
        assert_eq!(v["ifaces"][0]["level"], "ack");
        assert_eq!(v["ifaces"][0]["devices"]["down"], 1);
        assert_eq!(v["ifaces"][0]["devices"]["acked"], 2);
        assert_eq!(v["ifaces"][1]["level"], "crit");
        // Reihenfolge: rot, gelb, dann quittiert
        assert_eq!(v["devices"][0]["id"], "c");
        assert_eq!(v["devices"][1]["id"], "d");
    }

    #[test]
    fn overview_filter_limits_interfaces_devices_and_alerts() {
        let ifaces = vec![ifi("eth0", "up"), ifi("eth1", "up")];
        let devs = vec![dev("a", Some("eth0"), "up"), dev("b", Some("eth1"), "down")];
        let alerts = vec![alert(1, "b", 2, false)];
        let v = build_overview(
            &ifaces,
            &devs,
            &alerts,
            &["eth0".to_string()],
            &BTreeMap::new(),
        );
        assert_eq!(v["ifaces"].as_array().unwrap().len(), 1);
        assert_eq!(v["devices"].as_array().unwrap().len(), 1);
        assert_eq!(v["alerts"].as_array().unwrap().len(), 0);
        assert_eq!(v["ifaces"][0]["level"], "ok");
    }

    #[test]
    fn demo_interfaces_are_simulated() {
        let mut a = dev("a", Some("eth3"), "up");
        a.demo = true;
        let v = build_overview(&[ifi("eth0", "up")], &[a], &[], &[], &BTreeMap::new());
        assert_eq!(v["ifaces"][1]["name"], "eth3");
        assert_eq!(v["ifaces"][1]["kind"], "demo");
        assert_eq!(v["ifaces"][1]["oper"], "up");
        assert_eq!(v["ifaces"][1]["level"], "ok");
    }

    #[test]
    fn demo_labels_never_replace_own_ones() {
        let mut m: BTreeMap<String, NetLabel> = BTreeMap::new();
        m.insert(
            "eth1".into(),
            NetLabel {
                name: "Eigenes LAN".into(),
                vlans: vec![5],
                demo: None,
            },
        );
        let nets = vec![
            (
                "eth0".to_string(),
                "AV-Core".to_string(),
                vec![20, 10, 10, 5000],
            ),
            ("eth1".to_string(), "Videowand".to_string(), vec![20]),
            (String::new(), "leer".to_string(), vec![]),
        ];
        assert_eq!(apply_demo_labels(&mut m, "leitstelle", &nets), 1);
        assert_eq!(m["eth1"].name, "Eigenes LAN");
        assert_eq!(m["eth1"].demo, None);
        assert_eq!(m["eth0"].vlans, vec![10, 20]);
        assert_eq!(m["eth0"].demo.as_deref(), Some("leitstelle"));
        // zweites Szenario: eth0 bleibt beim ersten
        assert_eq!(apply_demo_labels(&mut m, "tv", &nets), 0);
        assert_eq!(m["eth0"].demo.as_deref(), Some("leitstelle"));
        // Speichern: Markierung nur bei Demo-Einträgen
        let j = serde_json::to_string(&m).unwrap();
        assert_eq!(j.matches("\"demo\"").count(), 1);
    }

    #[test]
    fn lan_names_and_vlans() {
        // Eingabe: Liste, Bereiche, Grenzen
        assert_eq!(
            parse_vlans("10, 20-22 30;10").ok().unwrap(),
            vec![10, 20, 21, 22, 30]
        );
        assert!(parse_vlans("").ok().unwrap().is_empty());
        assert!(parse_vlans("0").is_err());
        assert!(parse_vlans("4095").is_err());
        assert!(parse_vlans("30-20").is_err());
        assert!(parse_vlans("abc").is_err());
        assert!(parse_vlans("1-100").is_err());
        // /proc/net/vlan/config: Eltern-Schnittstelle trägt die VLANs
        let mut map = BTreeMap::new();
        map.insert("eth0".to_string(), ifi("eth0", "up"));
        map.insert("eth0.20".to_string(), ifi("eth0.20", "up"));
        apply_vlan_config(
            &mut map,
            "VLAN Dev name | VLAN ID\nName-Type: VLAN_NAME_TYPE_RAW_PLUS_VID_NO_PAD\neth0.20 | 20 | eth0\neth0.30 | 30 | eth0\n",
        );
        assert_eq!(map["eth0"].vlans, vec![20, 30]);
        assert_eq!(map["eth0.20"].vlans, vec![20]);
        // Übersicht: Admin-Name und -VLANs vor automatisch erkannten
        let ifaces: Vec<IfInfo> = map.into_values().collect();
        let mut labels = BTreeMap::new();
        labels.insert(
            "eth0".to_string(),
            NetLabel {
                name: "AV-Core".into(),
                vlans: vec![],
                demo: None,
            },
        );
        labels.insert(
            "eth0.20".to_string(),
            NetLabel {
                name: String::new(),
                vlans: vec![120],
                demo: None,
            },
        );
        let v = build_overview(&ifaces, &[], &[], &[], &labels);
        let e0 = v["ifaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == "eth0")
            .unwrap();
        assert_eq!(e0["label"], "AV-Core");
        assert_eq!(e0["vlans"], json!([20, 30]));
        let e20 = v["ifaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == "eth0.20")
            .unwrap();
        assert_eq!(e20["label"], "");
        assert_eq!(e20["vlans"], json!([120]));
    }

    #[test]
    fn iface_resolution_fixed_then_subnet() {
        let nets = vec![(
            "eth2".to_string(),
            "192.168.10.1".parse().unwrap(),
            24u8,
            IfKind::Wired,
        )];
        assert_eq!(
            resolve_iface(Some("eth5"), "192.168.10.7", &nets).as_deref(),
            Some("eth5")
        );
        assert_eq!(
            resolve_iface(None, "192.168.10.7", &nets).as_deref(),
            Some("eth2")
        );
        assert_eq!(resolve_iface(Some(" "), "10.1.1.1", &nets), None);
        assert_eq!(resolve_iface(None, "kamera.local", &nets), None);
    }

    #[test]
    fn display_key_hash_and_allow_list() {
        let k = new_key();
        assert!(key_wellformed(&k));
        assert!(!key_wellformed("abc"));
        assert_ne!(hash_key(&k), k);
        assert_eq!(hash_key(&k).len(), 64);
        assert!(allowed_from("", "8.8.8.8".parse().unwrap()));
        assert!(allowed_from(
            "10.0.0.0/8, 192.168.1.5",
            "10.2.3.4".parse().unwrap()
        ));
        assert!(!allowed_from("10.0.0.0/8", "192.168.1.6".parse().unwrap()));
        assert_eq!(
            normalize_allow("10.0.0.0/8\n192.168.1.5").ok().unwrap(),
            "10.0.0.0/8, 192.168.1.5"
        );
        assert!(normalize_allow("10.0.0.0/33").is_err());
        assert!(normalize_allow("kein-netz").is_err());
        assert!(normalize_ifaces(&["eth0;rm".into()]).is_err());
        assert_eq!(oper_of(Some("up"), None), "up");
        assert_eq!(oper_of(Some("unknown"), Some("0")), "down");
    }
}
