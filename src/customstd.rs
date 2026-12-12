//! Eigene AV-Standards (seit v1.42): Admins legen einen Standard mit Name, Beschreibung,
//! Icon/Farbe und den Merkmalen an, an denen er im LAN zu erkennen ist. Die Discovery,
//! der SNMP-Poller und das Inventar werten diese Merkmale zusätzlich zu den eingebauten
//! Regeln aus (`AvStandard::Custom`, API-Schlüssel „c_<id>“).
//!
//! Merkmalsarten (alle optional, mindestens eine Pflicht):
//! - offene TCP-Ports (Verbindungsaufbau, keine Daten gesendet)
//! - DNS-SD-/mDNS-Diensttypen (werden in die mDNS-Anfrage aufgenommen)
//! - MAC-Präfixe (OUI, 3–6 Bytes)
//! - Stichwörter in Banner, sysDescr, sysObjectID-Text, mDNS-Namen, Modell
//! - sysObjectID-Präfixe (SNMP)
//! - HTTP(S)-Abfrage: Port + Pfad, Kennung im Antwortkopf oder -inhalt
//!
//! Sicherheit: Es gibt bewusst KEINE regulären Ausdrücke (kein ReDoS); Stichwörter und
//! Kennungen sind reine ASCII-Teilzeichenketten mit Längengrenzen. Pfade dürfen keine
//! Leer- oder Steuerzeichen enthalten (keine Header-Injektion). HTTP-Proben sind reine
//! GET-Anfragen ohne Weiterleitungen und ohne Proxy, Antworten werden auf 256 KiB begrenzt.
//! Anzahl der Standards, Ports und Diensttypen ist begrenzt, damit ein Scan nicht ausufert.
//!
//! Speicherung: `GlobalSettings.custom_standards` (inventory.db, Partner-Abgleich wie alle
//! Einstellungen). Für die Klassifizierung hält dieses Modul eine Kopie (Registry), die bei
//! jedem Laden/Speichern/Abgleich per `install()` erneuert wird.

use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::av::{AvStandard, CustomId, Evidence};
use crate::sync::RwLockExt;

pub const MAX_STANDARDS: usize = 32;
pub const MAX_PORTS: usize = 8;
/// zusätzlich gescannte Ports aller aktiven eigenen Standards zusammen
pub const MAX_PORTS_TOTAL: usize = 16;
pub const MAX_MDNS: usize = 4;
/// zusätzliche mDNS-Diensttypen aller aktiven eigenen Standards zusammen (Paketgröße!)
pub const MAX_MDNS_TOTAL: usize = 16;
pub const MAX_OUIS: usize = 16;
pub const MAX_KEYWORDS: usize = 16;
pub const MAX_OIDS: usize = 8;
pub const MAX_HTTP: usize = 2;
/// Hosts, die pro Scan per HTTP geprüft werden
pub const MAX_HTTP_HOSTS: usize = 256;

/// Auswählbare Icons (Lucide, in static/icons.js vorhanden)
pub const ICONS: &[&str] = &[
    "radio-tower",
    "monitor",
    "server",
    "network-tree",
    "zap",
    "activity",
    "star",
    "hard-drive",
    "usb",
    "gauge",
    "screen-share",
    "sliders-horizontal",
    "wrench",
    "thermometer",
    "bell",
    "square-terminal",
    "database",
    "link",
];
/// Auswählbare Farben (CSS-Klassen .av-col-<name>)
pub const COLORS: &[&str] = &[
    "blue", "teal", "green", "lime", "amber", "orange", "red", "pink", "purple", "slate",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HttpRule {
    pub port: u16,
    pub tls: bool,
    /// Pfad, z. B. "/api/info" (beginnt mit „/“, ASCII ohne Leerzeichen)
    pub path: String,
    /// Kennung, die im Antwortkopf oder -inhalt vorkommen muss (ohne Groß-/Kleinschreibung)
    pub marker: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CustomStandard {
    /// feste Kennung (vom Server aus dem Namen erzeugt), API-Schlüssel „c_<id>“
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    /// Gerätetyp für Alarm-Vorlagen ("" = keiner, sonst alerts::KINDS)
    pub kind: String,
    pub enabled: bool,
    /// false = ein Merkmal genügt; true = jede angegebene Merkmalsart muss zutreffen
    pub match_all: bool,
    pub tcp_ports: Vec<u16>,
    pub mdns_services: Vec<String>,
    pub mac_ouis: Vec<String>,
    pub keywords: Vec<String>,
    pub sys_object_ids: Vec<String>,
    pub http: Vec<HttpRule>,
    pub created: i64,
    pub updated: i64,
}

impl CustomStandard {
    pub fn std(&self) -> Option<AvStandard> {
        CustomId::new(&self.id).map(AvStandard::Custom)
    }

    /// Merkmalsarten, die angegeben sind
    fn categories(&self) -> BTreeSet<Cat> {
        let mut s = BTreeSet::new();
        if !self.tcp_ports.is_empty() {
            s.insert(Cat::Port);
        }
        if !self.mdns_services.is_empty() {
            s.insert(Cat::Mdns);
        }
        if !self.mac_ouis.is_empty() {
            s.insert(Cat::Oui);
        }
        if !self.keywords.is_empty() {
            s.insert(Cat::Keyword);
        }
        if !self.sys_object_ids.is_empty() {
            s.insert(Cat::Oid);
        }
        if !self.http.is_empty() {
            s.insert(Cat::Http);
        }
        s
    }
}

/// Merkmalsart eines Hinweises (aus dem Quelltext abgeleitet, den dieses Modul selbst erzeugt)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cat {
    Port,
    Mdns,
    Oui,
    Keyword,
    Oid,
    Http,
}

fn cat_of(source: &str) -> Cat {
    if source.starts_with("TCP ") {
        Cat::Port
    } else if source.starts_with("mDNS ") {
        Cat::Mdns
    } else if source.starts_with("MAC-OUI ") {
        Cat::Oui
    } else if source.starts_with("sysObjectID ") {
        Cat::Oid
    } else if source.starts_with("HTTP") {
        Cat::Http
    } else {
        Cat::Keyword
    }
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

fn reg() -> &'static RwLock<Arc<Vec<CustomStandard>>> {
    static REG: OnceLock<RwLock<Arc<Vec<CustomStandard>>>> = OnceLock::new();
    REG.get_or_init(|| RwLock::new(Arc::new(Vec::new())))
}

/// Liste übernehmen (nach Laden, Speichern, Partner-Abgleich)
pub fn install(list: &[CustomStandard]) {
    *reg().wr() = Arc::new(list.to_vec());
}

/// alle eigenen Standards (auch deaktivierte)
pub fn all() -> Arc<Vec<CustomStandard>> {
    reg().rd().clone()
}

fn active() -> Vec<CustomStandard> {
    all().iter().filter(|c| c.enabled).cloned().collect()
}

/// Zählt ein eigener Standard angesichts dieser Hinweise? (existiert, aktiv, Merkmale erfüllt)
pub fn accepted(id: CustomId, ev: &[Evidence]) -> bool {
    let list = all();
    let Some(c) = list.iter().find(|c| c.id == id.as_str()) else {
        return false;
    };
    accepted_in(c, ev)
}

fn accepted_in(c: &CustomStandard, ev: &[Evidence]) -> bool {
    if !c.enabled {
        return false;
    }
    let me = c.std();
    let found: BTreeSet<Cat> = ev
        .iter()
        .filter(|e| Some(e.standard) == me)
        .map(|e| cat_of(&e.source))
        .collect();
    if found.is_empty() {
        return false;
    }
    !c.match_all || c.categories().is_subset(&found)
}

/// Gerätetyp eines eigenen Standards in der Liste (erster mit gesetztem Typ)
pub fn kind_of(stds: &[AvStandard]) -> Option<&'static str> {
    let list = all();
    stds.iter().filter_map(|s| s.custom_id()).find_map(|id| {
        let c = list.iter().find(|c| c.id == id.as_str() && c.enabled)?;
        crate::alerts::KINDS.iter().find(|k| **k == c.kind).copied()
    })
}

// ---------------------------------------------------------------------------
// Abgleich der Merkmale
// ---------------------------------------------------------------------------

/// Stichwörter (Text bereits in Kleinbuchstaben)
pub fn text_matches(low: &str, source: &str) -> Vec<Evidence> {
    text_matches_in(&active(), low, source)
}

fn text_matches_in(list: &[CustomStandard], low: &str, source: &str) -> Vec<Evidence> {
    let mut out = Vec::new();
    for c in list {
        let Some(std) = c.std() else { continue };
        for kw in &c.keywords {
            if crate::av::contains_word(low, kw) {
                out.push(Evidence {
                    standard: std,
                    source: format!("{source}: „{kw}“"),
                });
            }
        }
    }
    out
}

/// sysObjectID-Präfixe (ohne führenden Punkt)
pub fn oid_matches(oid: &str) -> Vec<Evidence> {
    oid_matches_in(&active(), oid)
}

fn oid_matches_in(list: &[CustomStandard], oid: &str) -> Vec<Evidence> {
    let oid = oid.trim_start_matches('.');
    let mut out = Vec::new();
    for c in list {
        let Some(std) = c.std() else { continue };
        for p in &c.sys_object_ids {
            if oid == p
                || (oid.starts_with(p.as_str()) && oid.as_bytes().get(p.len()) == Some(&b'.'))
            {
                out.push(Evidence {
                    standard: std,
                    source: format!("sysObjectID {p}"),
                });
            }
        }
    }
    out
}

/// MAC-Präfixe
pub fn oui_matches(mac: &str) -> Vec<Evidence> {
    oui_matches_in(&active(), mac)
}

fn oui_matches_in(list: &[CustomStandard], mac: &str) -> Vec<Evidence> {
    let m = mac.to_ascii_lowercase().replace('-', ":");
    let mut out = Vec::new();
    for c in list {
        let Some(std) = c.std() else { continue };
        for p in &c.mac_ouis {
            if m.starts_with(p.as_str()) {
                out.push(Evidence {
                    standard: std,
                    source: format!("MAC-OUI {p}"),
                });
            }
        }
    }
    out
}

/// offene TCP-Ports
pub fn port_matches(open: &[u16]) -> Vec<Evidence> {
    port_matches_in(&active(), open)
}

fn port_matches_in(list: &[CustomStandard], open: &[u16]) -> Vec<Evidence> {
    let mut out = Vec::new();
    for c in list {
        let Some(std) = c.std() else { continue };
        for p in &c.tcp_ports {
            if open.contains(p) {
                out.push(Evidence {
                    standard: std,
                    source: format!("TCP {p}"),
                });
            }
        }
    }
    out
}

/// zusätzlich zu scannende TCP-Ports (Ports und HTTP-Ports aktiver Standards)
pub fn scan_ports() -> Vec<u16> {
    let mut s = BTreeSet::new();
    for c in active() {
        s.extend(c.tcp_ports.iter().copied());
    }
    s.into_iter().collect()
}

/// mDNS-Diensttypen aktiver Standards (mit „.local“)
pub fn mdns_services() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for c in active() {
        for s in &c.mdns_services {
            if !v.contains(s) {
                v.push(s.clone());
            }
        }
    }
    v
}

pub fn mdns_lookup(svc: &str) -> Vec<AvStandard> {
    active()
        .iter()
        .filter(|c| c.mdns_services.iter().any(|s| s == svc))
        .filter_map(|c| c.std())
        .collect()
}

/// Hinweise aus gespeicherten Gerätedaten (ohne neue Abfrage): Ports, Banner, MAC,
/// sysDescr/sysObjectID, mDNS-Namen, Modell. HTTP- und mDNS-Diensttypen erst beim nächsten Scan.
pub fn offline_evidence(d: &crate::devices::Device, only: &[CustomStandard]) -> Vec<Evidence> {
    let list: Vec<CustomStandard> = only.iter().filter(|c| c.enabled).cloned().collect();
    let mut out = Vec::new();
    let ports: Vec<u16> = d.services.iter().map(|s| s.port).collect();
    out.extend(port_matches_in(&list, &ports));
    for s in &d.services {
        if let Some(b) = &s.banner {
            out.extend(text_matches_in(
                &list,
                &b.to_ascii_lowercase(),
                &format!("Banner Port {}", s.port),
            ));
        }
    }
    if let Some(m) = &d.mac {
        out.extend(oui_matches_in(&list, m));
    }
    if let Some(t) = &d.sys_descr {
        out.extend(text_matches_in(&list, &t.to_ascii_lowercase(), "sysDescr"));
    }
    if let Some(o) = &d.sys_object_id {
        out.extend(text_matches_in(
            &list,
            &o.to_ascii_lowercase(),
            "sysObjectID",
        ));
        out.extend(oid_matches_in(&list, o));
    }
    for n in &d.mdns_names {
        out.extend(text_matches_in(&list, &n.to_ascii_lowercase(), "mDNS-Name"));
    }
    if let Some(m) = &d.model {
        out.extend(text_matches_in(&list, &m.to_ascii_lowercase(), "Modell"));
    }
    out
}

// ---------------------------------------------------------------------------
// HTTP(S)-Probe
// ---------------------------------------------------------------------------

fn http_client(iface: Option<&str>) -> Option<reqwest::Client> {
    #[allow(unused_mut)]
    let mut b = reqwest::Client::builder()
        .timeout(Duration::from_millis(2500))
        .connect_timeout(Duration::from_millis(800))
        .redirect(reqwest::redirect::Policy::none())
        // AV-Geräte haben fast immer selbstsignierte Zertifikate; es wird nur gelesen
        .danger_accept_invalid_certs(true)
        .no_proxy()
        .user_agent(concat!("AV-Pilot/", env!("CARGO_PKG_VERSION")));
    #[cfg(target_os = "linux")]
    if let Some(i) = iface {
        b = b.interface(i);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = iface;
    b.build().ok()
}

fn host_url(ip: IpAddr, r: &HttpRule) -> String {
    let scheme = if r.tls { "https" } else { "http" };
    match ip {
        IpAddr::V4(v4) => format!("{scheme}://{v4}:{}{}", r.port, r.path),
        IpAddr::V6(v6) => format!("{scheme}://[{v6}]:{}{}", r.port, r.path),
    }
}

/// Liest höchstens 256 KiB der Antwort und sucht die Kennung in Kopf und Inhalt.
async fn http_check(client: &reqwest::Client, ip: IpAddr, r: &HttpRule) -> bool {
    let Ok(mut resp) = client.get(host_url(ip, r)).send().await else {
        return false;
    };
    let mut text = String::new();
    for (k, v) in resp.headers() {
        text.push_str(k.as_str());
        text.push_str(": ");
        text.push_str(&String::from_utf8_lossy(v.as_bytes()));
        text.push('\n');
    }
    let mut body: Vec<u8> = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        body.extend_from_slice(&chunk);
        if body.len() > 256 * 1024 {
            break;
        }
    }
    text.push_str(&String::from_utf8_lossy(&body));
    text.to_ascii_lowercase()
        .contains(&r.marker.to_ascii_lowercase())
}

fn http_source(r: &HttpRule) -> String {
    format!(
        "{} {}{} „{}“",
        if r.tls { "HTTPS" } else { "HTTP" },
        r.port,
        r.path,
        r.marker
    )
}

/// HTTP-Regeln aktiver Standards (oder der übergebenen Liste) gegen Hosts prüfen.
pub async fn http_probe(
    hosts: Vec<IpAddr>,
    iface: Option<String>,
    list: Option<Vec<CustomStandard>>,
) -> HashMap<IpAddr, Vec<Evidence>> {
    let list = list.unwrap_or_else(active);
    let rules: Vec<(AvStandard, HttpRule)> = list
        .iter()
        .filter(|c| c.enabled)
        .filter_map(|c| Some((c.std()?, c.http.clone())))
        .flat_map(|(s, rs)| rs.into_iter().map(move |r| (s, r)))
        .collect();
    let mut out: HashMap<IpAddr, Vec<Evidence>> = HashMap::new();
    if rules.is_empty() || hosts.is_empty() {
        return out;
    }
    let Some(client) = http_client(iface.as_deref()) else {
        return out;
    };
    let rules = Arc::new(rules);
    let sem = Arc::new(tokio::sync::Semaphore::new(32));
    let mut tasks = Vec::new();
    for ip in hosts.into_iter().take(MAX_HTTP_HOSTS) {
        let (client, rules, sem) = (client.clone(), rules.clone(), sem.clone());
        tasks.push(tokio::spawn(async move {
            let _p = sem.acquire().await.ok()?;
            let mut ev = Vec::new();
            for (std, r) in rules.iter() {
                if http_check(&client, ip, r).await {
                    ev.push(Evidence {
                        standard: *std,
                        source: http_source(r),
                    });
                }
            }
            Some((ip, ev))
        }));
    }
    for t in tasks {
        if let Ok(Some((ip, ev))) = t.await {
            if !ev.is_empty() {
                out.insert(ip, ev);
            }
        }
    }
    out
}

/// Prüft einen (noch nicht gespeicherten) Standard gegen einen Host: TCP-Ports (mit Banner),
/// HTTP-Regeln, MAC aus der ARP-Tabelle. mDNS und SNMP werden hier nicht abgefragt.
pub async fn test_host(
    c: &CustomStandard,
    ip: IpAddr,
    iface: Option<String>,
) -> (Vec<Evidence>, bool) {
    let mut c = c.clone();
    c.enabled = true;
    if c.id.is_empty() {
        c.id = "test".into();
    }
    let list = vec![c.clone()];
    let hits = crate::discovery::scan(vec![ip], c.tcp_ports.clone(), iface.clone()).await;
    let open: Vec<u16> = hits.iter().map(|h| h.port).collect();
    let mut ev = port_matches_in(&list, &open);
    for h in &hits {
        if let Some(b) = &h.banner {
            ev.extend(text_matches_in(
                &list,
                &b.to_ascii_lowercase(),
                &format!("Banner Port {}", h.port),
            ));
        }
    }
    if let Some(mac) = crate::av::arp_table().get(&ip) {
        ev.extend(oui_matches_in(&list, mac));
    }
    if let Some(e) = http_probe(vec![ip], iface, Some(list)).await.remove(&ip) {
        ev.extend(e);
    }
    ev.sort();
    ev.dedup();
    let ok = accepted_in(&c, &ev);
    (ev, ok)
}

// ---------------------------------------------------------------------------
// Validierung
// ---------------------------------------------------------------------------

fn printable_ascii(s: &str) -> bool {
    s.bytes().all(|b| (0x20..0x7f).contains(&b))
}

fn clean_text(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max)
        .collect()
}

/// Kennung aus dem Namen ableiten (eindeutig gegenüber `taken`)
pub fn slug_for(name: &str, taken: &[String]) -> String {
    let mut base = String::new();
    for ch in name.chars() {
        let c = match ch {
            'ä' | 'Ä' => "ae".to_string(),
            'ö' | 'Ö' => "oe".to_string(),
            'ü' | 'Ü' => "ue".to_string(),
            'ß' => "ss".to_string(),
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase().to_string(),
            _ => "_".to_string(),
        };
        base.push_str(&c);
    }
    let mut base: String = base
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    base.truncate(16);
    let base = base.trim_end_matches('_').to_string();
    let base = if base.is_empty() {
        "std".to_string()
    } else {
        base
    };
    if !taken.contains(&base) {
        return base;
    }
    for n in 2..1000 {
        let cand = format!("{base}_{n}");
        if !taken.contains(&cand) {
            return cand;
        }
    }
    format!("{base}_x")
}

fn norm_mdns(s: &str) -> Result<String> {
    let s = s.trim().trim_end_matches('.').to_ascii_lowercase();
    let s = s.strip_suffix(".local").unwrap_or(&s).to_string();
    let labels: Vec<&str> = s.split('.').collect();
    let ok_label = |l: &str| {
        l.len() >= 2
            && l.len() <= 40
            && l.starts_with('_')
            && l[1..]
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let proto = labels.last().copied().unwrap_or("");
    if !(2..=4).contains(&labels.len())
        || !labels.iter().all(|l| ok_label(l))
        || !(proto == "_tcp" || proto == "_udp")
    {
        bail!("Ungültiger mDNS-Diensttyp „{s}“ (Beispiel: _meingeraet._tcp)");
    }
    Ok(format!("{s}.local"))
}

fn norm_oui(s: &str) -> Result<String> {
    let hex: String = s
        .trim()
        .chars()
        .filter(|c| !matches!(c, ':' | '-' | '.' | ' '))
        .collect::<String>()
        .to_ascii_lowercase();
    if !hex.len().is_multiple_of(2)
        || !(6..=12).contains(&hex.len())
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        bail!(
            "Ungültiger MAC-Präfix „{}“ (3 bis 6 Bytes, z. B. 00:1d:c1)",
            s.trim()
        );
    }
    Ok(hex
        .as_bytes()
        .chunks(2)
        .map(|c| String::from_utf8_lossy(c).to_string())
        .collect::<Vec<_>>()
        .join(":"))
}

fn norm_oid(s: &str) -> Result<String> {
    let s = s.trim().trim_start_matches('.').to_string();
    let parts: Vec<&str> = s.split('.').collect();
    if s.len() > 128
        || parts.len() < 4
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 10 && p.bytes().all(|b| b.is_ascii_digit()))
    {
        bail!("Ungültige sysObjectID „{s}“ (z. B. 1.3.6.1.4.1.12345)");
    }
    Ok(s)
}

fn norm_keyword(s: &str) -> Result<String> {
    let k = s.trim().to_ascii_lowercase();
    if k.len() < 3 || k.len() > 48 || !printable_ascii(&k) {
        bail!(
            "Ungültiges Stichwort „{}“ (3–48 Zeichen, nur ASCII ohne Umlaute)",
            s.trim()
        );
    }
    Ok(k)
}

fn norm_http(r: &HttpRule) -> Result<HttpRule> {
    if r.port == 0 {
        bail!("HTTP-Abfrage: Port fehlt");
    }
    let path = r.path.trim();
    let path = if path.is_empty() { "/" } else { path };
    if !path.starts_with('/')
        || path.len() > 128
        || !path.bytes().all(|b| (0x21..0x7f).contains(&b))
        || path.contains('#')
    {
        bail!("HTTP-Abfrage: ungültiger Pfad „{path}“ (beginnt mit /, ohne Leerzeichen, max. 128 Zeichen)");
    }
    let marker = r.marker.trim();
    if marker.len() < 3 || marker.len() > 64 || !printable_ascii(marker) {
        bail!("HTTP-Abfrage: Kennung muss 3–64 ASCII-Zeichen lang sein");
    }
    Ok(HttpRule {
        port: r.port,
        tls: r.tls,
        path: path.to_string(),
        marker: marker.to_string(),
    })
}

fn dedup<T: PartialEq>(v: Vec<T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in v {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// Eingabe prüfen und normalisieren. `id`, `created`, `updated` setzt der Aufrufer.
pub fn validate(inp: &CustomStandard) -> Result<CustomStandard> {
    let name = clean_text(&inp.name, 32);
    if name.is_empty() {
        bail!("Name fehlt");
    }
    let builtin_clash = AvStandard::ALL.iter().any(|s| {
        let k = s.key();
        k.eq_ignore_ascii_case(&name) || k.eq_ignore_ascii_case(&name.replace([' ', '-', '/'], ""))
    });
    if builtin_clash {
        bail!("„{name}“ ist bereits ein eingebauter Standard");
    }
    let icon = if ICONS.contains(&inp.icon.as_str()) {
        inp.icon.clone()
    } else {
        "radio-tower".into()
    };
    let color = if COLORS.contains(&inp.color.as_str()) {
        inp.color.clone()
    } else {
        "slate".into()
    };
    let kind = if inp.kind.is_empty() || crate::alerts::KINDS.contains(&inp.kind.as_str()) {
        inp.kind.clone()
    } else {
        bail!("Unbekannter Gerätetyp „{}“", inp.kind)
    };
    if inp.tcp_ports.len() > MAX_PORTS || inp.tcp_ports.contains(&0) {
        bail!("Höchstens {MAX_PORTS} TCP-Ports (1–65535)");
    }
    if inp.mdns_services.len() > MAX_MDNS {
        bail!("Höchstens {MAX_MDNS} mDNS-Diensttypen");
    }
    if inp.mac_ouis.len() > MAX_OUIS {
        bail!("Höchstens {MAX_OUIS} MAC-Präfixe");
    }
    if inp.keywords.len() > MAX_KEYWORDS {
        bail!("Höchstens {MAX_KEYWORDS} Stichwörter");
    }
    if inp.sys_object_ids.len() > MAX_OIDS {
        bail!("Höchstens {MAX_OIDS} sysObjectIDs");
    }
    if inp.http.len() > MAX_HTTP {
        bail!("Höchstens {MAX_HTTP} HTTP-Abfragen");
    }
    let mut out = CustomStandard {
        id: inp.id.clone(),
        name,
        description: clean_text(&inp.description, 200),
        icon,
        color,
        kind,
        enabled: inp.enabled,
        match_all: inp.match_all,
        tcp_ports: dedup(inp.tcp_ports.clone()),
        mdns_services: dedup(
            inp.mdns_services
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| norm_mdns(s))
                .collect::<Result<Vec<_>>>()?,
        ),
        mac_ouis: dedup(
            inp.mac_ouis
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| norm_oui(s))
                .collect::<Result<Vec<_>>>()?,
        ),
        keywords: dedup(
            inp.keywords
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| norm_keyword(s))
                .collect::<Result<Vec<_>>>()?,
        ),
        sys_object_ids: dedup(
            inp.sys_object_ids
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| norm_oid(s))
                .collect::<Result<Vec<_>>>()?,
        ),
        http: dedup(inp.http.iter().map(norm_http).collect::<Result<Vec<_>>>()?),
        created: inp.created,
        updated: inp.updated,
    };
    out.tcp_ports.sort();
    if out.categories().is_empty() {
        bail!("Mindestens ein Erkennungsmerkmal angeben (Port, mDNS, MAC-Präfix, Stichwort, sysObjectID oder HTTP)");
    }
    Ok(out)
}

/// Grenzen über alle aktiven Standards (Scan-Aufwand, mDNS-Paketgröße) prüfen.
pub fn validate_list(list: &[CustomStandard]) -> Result<()> {
    if list.len() > MAX_STANDARDS {
        bail!("Höchstens {MAX_STANDARDS} eigene Standards");
    }
    let mut names = BTreeSet::new();
    for c in list {
        if !names.insert(c.name.to_lowercase()) {
            bail!("Name „{}“ ist doppelt vergeben", c.name);
        }
    }
    let ports: BTreeSet<u16> = list
        .iter()
        .filter(|c| c.enabled)
        .flat_map(|c| c.tcp_ports.iter().copied())
        .collect();
    if ports.len() > MAX_PORTS_TOTAL {
        bail!("Alle aktiven eigenen Standards zusammen dürfen höchstens {MAX_PORTS_TOTAL} verschiedene TCP-Ports nutzen (jetzt {})", ports.len());
    }
    let mdns: BTreeSet<&String> = list
        .iter()
        .filter(|c| c.enabled)
        .flat_map(|c| c.mdns_services.iter())
        .collect();
    if mdns.len() > MAX_MDNS_TOTAL {
        bail!("Alle aktiven eigenen Standards zusammen dürfen höchstens {MAX_MDNS_TOTAL} mDNS-Diensttypen nutzen (jetzt {})", mdns.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CustomStandard {
        CustomStandard {
            id: "videowall".into(),
            name: "VideoWall X".into(),
            enabled: true,
            tcp_ports: vec![7000],
            keywords: vec!["vwx".into()],
            mac_ouis: vec!["00:11:22".into()],
            sys_object_ids: vec!["1.3.6.1.4.1.99999".into()],
            mdns_services: vec!["_vwx._tcp.local".into()],
            ..Default::default()
        }
    }

    #[test]
    fn validate_normalizes_and_rejects() {
        let mut c = sample();
        c.mac_ouis = vec!["00-11-22".into(), "AABBCCDD".into()];
        c.mdns_services = vec!["_VWX._tcp".into()];
        c.keywords = vec!["  VWX ".into()];
        c.sys_object_ids = vec![".1.3.6.1.4.1.99999".into()];
        c.icon = "<script>".into();
        let v = validate(&c).unwrap();
        assert_eq!(v.mac_ouis, vec!["00:11:22", "aa:bb:cc:dd"]);
        assert_eq!(v.mdns_services, vec!["_vwx._tcp.local"]);
        assert_eq!(v.keywords, vec!["vwx"]);
        assert_eq!(v.sys_object_ids, vec!["1.3.6.1.4.1.99999"]);
        assert_eq!(v.icon, "radio-tower");

        for bad in [
            CustomStandard {
                name: "".into(),
                ..sample()
            },
            CustomStandard {
                name: "Dante".into(),
                ..sample()
            },
            CustomStandard {
                tcp_ports: vec![0],
                ..sample()
            },
            CustomStandard {
                keywords: vec!["ab".into()],
                ..sample()
            },
            CustomStandard {
                keywords: vec!["grüße".into()],
                ..sample()
            },
            CustomStandard {
                mac_ouis: vec!["00:11".into()],
                ..sample()
            },
            CustomStandard {
                mdns_services: vec!["vwx._tcp".into()],
                ..sample()
            },
            CustomStandard {
                mdns_services: vec!["_vwx._sctp".into()],
                ..sample()
            },
            CustomStandard {
                sys_object_ids: vec!["1.3.x".into()],
                ..sample()
            },
            CustomStandard {
                http: vec![HttpRule {
                    port: 80,
                    tls: false,
                    path: "/a b".into(),
                    marker: "abc".into(),
                }],
                ..sample()
            },
            CustomStandard {
                http: vec![HttpRule {
                    port: 80,
                    tls: false,
                    path: "/a\r\nX: y".into(),
                    marker: "abc".into(),
                }],
                ..sample()
            },
            CustomStandard {
                http: vec![HttpRule {
                    port: 80,
                    tls: false,
                    path: "/".into(),
                    marker: "a".into(),
                }],
                ..sample()
            },
            CustomStandard {
                tcp_ports: vec![],
                keywords: vec![],
                mac_ouis: vec![],
                sys_object_ids: vec![],
                mdns_services: vec![],
                ..sample()
            },
            CustomStandard {
                kind: "toaster".into(),
                ..sample()
            },
        ] {
            assert!(validate(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn list_limits() {
        let mut many: Vec<CustomStandard> = (0..3)
            .map(|i| CustomStandard {
                name: format!("S{i}"),
                tcp_ports: (0..8).map(|p| 7000 + i * 8 + p).collect(),
                ..sample()
            })
            .collect();
        assert!(validate_list(&many).is_err()); // 24 Ports > 16
        many[2].enabled = false;
        assert!(validate_list(&many).is_ok());
        many[1].name = "s0".into();
        assert!(validate_list(&many).is_err()); // doppelter Name
    }

    #[test]
    fn slugs_unique() {
        assert_eq!(slug_for("Mein Gerät 1", &[]), "mein_geraet_1");
        assert_eq!(
            slug_for("Mein Gerät 1", &["mein_geraet_1".into()]),
            "mein_geraet_1_2"
        );
        assert_eq!(slug_for("***", &[]), "std");
        assert!(CustomId::new(&slug_for("Ein sehr langer Name für einen Standard", &[])).is_some());
    }

    #[test]
    fn matching_and_match_all() {
        let c = sample();
        let list = vec![c.clone()];
        let std = c.std().unwrap();
        assert_eq!(port_matches_in(&list, &[22, 7000]).len(), 1);
        assert_eq!(
            text_matches_in(&list, "firmware vwx 2.1", "sysDescr")[0].source,
            "sysDescr: „vwx“"
        );
        assert!(text_matches_in(&list, "vwxtra", "sysDescr").is_empty()); // Wortgrenze
        assert_eq!(oui_matches_in(&list, "00-11-22-33-44-55").len(), 1);
        assert_eq!(oid_matches_in(&list, ".1.3.6.1.4.1.99999.1.2").len(), 1);
        assert!(oid_matches_in(&list, "1.3.6.1.4.1.999991").is_empty());

        let ev = port_matches_in(&list, &[7000]);
        assert!(accepted_in(&c, &ev));
        let all = CustomStandard {
            match_all: true,
            ..c.clone()
        };
        assert!(!accepted_in(&all, &ev));
        let mut full = ev.clone();
        full.extend(text_matches_in(&list, "vwx", "Banner Port 7000"));
        full.extend(oui_matches_in(&list, "00:11:22:00:00:01"));
        full.extend(oid_matches_in(&list, "1.3.6.1.4.1.99999"));
        full.push(Evidence {
            standard: std,
            source: "mDNS _vwx._tcp".into(),
        });
        assert!(accepted_in(&all, &full));
        let off = CustomStandard {
            enabled: false,
            ..c
        };
        assert!(!accepted_in(&off, &full));
    }

    #[test]
    fn custom_key_roundtrip() {
        let s = AvStandard::Custom(CustomId::new("videowall").unwrap());
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(j, "\"c_videowall\"");
        assert_eq!(serde_json::from_str::<AvStandard>(&j).unwrap(), s);
        assert_eq!(
            serde_json::from_str::<AvStandard>("\"st2110\"").unwrap(),
            AvStandard::St2110
        );
        assert!(serde_json::from_str::<AvStandard>("\"c_Böse\"").is_err());
        assert!(serde_json::from_str::<AvStandard>("\"gibtsnicht\"").is_err());
        for s in AvStandard::ALL {
            assert_eq!(AvStandard::from_key(&s.key()), Some(s));
        }
    }

    #[tokio::test]
    async fn http_probe_finds_marker() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            for _ in 0..2 {
                let (mut s, _) = l.accept().await.unwrap();
                let mut b = [0u8; 1024];
                let n = s.read(&mut b).await.unwrap();
                let req = String::from_utf8_lossy(&b[..n]).to_string();
                let body = if req.starts_with("GET /info ") {
                    "{\"product\":\"VideoWall X\"}"
                } else {
                    "nope"
                };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nServer: vwx-httpd\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
            }
        });
        let c = CustomStandard {
            http: vec![HttpRule {
                port,
                tls: false,
                path: "/info".into(),
                marker: "videowall x".into(),
            }],
            ..sample()
        };
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let r = http_probe(vec![ip], None, Some(vec![c.clone()])).await;
        assert_eq!(r.get(&ip).map(|v| v.len()), Some(1));
        let c2 = CustomStandard {
            http: vec![HttpRule {
                port,
                tls: false,
                path: "/x".into(),
                marker: "vwx-httpd".into(),
            }],
            ..sample()
        };
        let r = http_probe(vec![ip], None, Some(vec![c2])).await;
        assert_eq!(
            r.get(&ip).map(|v| v[0].source.clone()),
            Some(format!("HTTP {port}/x „vwx-httpd“"))
        );
    }
}
