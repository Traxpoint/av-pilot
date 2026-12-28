//! Hersteller-Plattformen für AV-over-IP-Codecs und Mediensteuerungen:
//! Crestron (DM NVX, Steuerprozessoren der 3-/4-Series), AMX/Harman (SVSI N-Series,
//! NetLinx-Controller), Matrox (ConvertIP, Maevex, Monarch) und Lightware
//! (UBEX, VINX, HDMI-TPN, Taurus/MMX-Switcher).
//!
//! Erkennung (alles reine Lese-Abfragen, es wird nichts am Gerät verändert):
//! - Crestron: Autodiscovery-Anfrage per UDP 41794 (wie Crestron Toolbox), Antwort mit
//!   Hostname, Modell, Firmware und MAC; offene Ports 41794/41796 (CIP)
//! - AMX SVSI: `getStatus` an die N-Series-API (TCP 50002), Antwort `SVSI_TXGEN2:…`
//!   (Encoder), `SVSI_RXGEN2:…` (Decoder) usw.; MAC-OUI 00:19:0B (SVSI)
//! - AMX NetLinx: AMX-Device-Discovery-Beacons (UDP 9131, Multicast 239.255.250.250),
//!   ICSP-Port TCP 1319; MAC-OUI 00:60:9F (AMX)
//! - Lightware: LW3-Protokoll (TCP 6107), `GET /.ProductName` usw.
//! - Matrox: MAC-OUI 00:20:FC, mDNS-Namen `mtxcip-…` (ConvertIP), Stichwörter;
//!   ConvertIP meldet sich zusätzlich per NMOS/IPMX (siehe `av.rs`)
//!
//! In der Überwachung fragt `poll()` dieselben Schnittstellen zyklisch ab
//! (Erreichbarkeit der Hersteller-API, Firmware, bei Lightware die CPU-Temperatur).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::av::{AvStandard, Evidence};

pub const CRESTRON_PORT: u16 = 41794;
pub const CRESTRON_SECURE_PORT: u16 = 41796;
pub const SVSI_PORT: u16 = 50002;
pub const AMX_ICSP_PORT: u16 = 1319;
pub const AMX_BEACON_PORT: u16 = 9131;
pub const AMX_BEACON_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 250, 250);
pub const LW3_PORT: u16 = 6107;
/// SVSI-Discovery-Pakete (N-Series, alle 10 s; Inhalt nicht öffentlich dokumentiert)
pub const SVSI_DISCOVERY_PORT: u16 = 50019;
pub const SVSI_DISCOVERY_GROUP: Ipv4Addr = Ipv4Addr::new(239, 254, 12, 16);

const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const READ_TIMEOUT: Duration = Duration::from_millis(900);
const MAX_READ: usize = 8192;

/// Vom Gerät selbst gemeldete Daten (Discovery bzw. letzte Abfrage).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformInfo {
    /// Plattform (crestron, amx, matrox, lightware); leer bei fremden Geräten, die nur
    /// AMX-Beacons senden (z. B. Projektoren)
    pub platform: Option<AvStandard>,
    pub make: String,
    pub model: String,
    pub name: String,
    pub firmware: String,
    pub serial: String,
    pub mac: String,
    /// encoder | decoder | codec | switcher | recorder | control | other
    pub role: String,
    /// Herkunft, z. B. „Crestron-Autodiscovery (UDP 41794)“
    pub source: String,
    /// weitere Statuszeilen (z. B. SVSI-Stream, Modus)
    pub detail: Vec<String>,
}

impl PlatformInfo {
    /// Begrenzt alle Felder (Daten kommen vom Netz bzw. vom Client).
    pub fn clipped(mut self) -> Self {
        fn c(s: &mut String, n: usize) {
            let t: String = s.chars().filter(|c| !c.is_control()).take(n).collect();
            *s = t.trim().to_string();
        }
        c(&mut self.make, 40);
        c(&mut self.model, 80);
        c(&mut self.name, 80);
        c(&mut self.firmware, 80);
        c(&mut self.serial, 64);
        c(&mut self.mac, 32);
        c(&mut self.source, 80);
        if !ROLES.contains(&self.role.as_str()) {
            self.role = String::new();
        }
        self.detail.truncate(8);
        for d in &mut self.detail {
            c(d, 120);
        }
        self.detail.retain(|d| !d.is_empty());
        self
    }

    /// Ergänzt leere Felder aus einer weiteren Quelle.
    pub fn merge(&mut self, o: PlatformInfo) {
        if self.platform.is_none() {
            self.platform = o.platform;
        }
        for (a, b) in [
            (&mut self.make, o.make),
            (&mut self.model, o.model),
            (&mut self.name, o.name),
            (&mut self.firmware, o.firmware),
            (&mut self.serial, o.serial),
            (&mut self.mac, o.mac),
            (&mut self.source, o.source),
        ] {
            if a.is_empty() {
                *a = b;
            }
        }
        if (self.role.is_empty() || self.role == "other") && !o.role.is_empty() {
            self.role = o.role;
        }
        for d in o.detail {
            if !self.detail.contains(&d) && self.detail.len() < 8 {
                self.detail.push(d);
            }
        }
    }
}

pub const ROLES: &[&str] = &[
    "encoder", "decoder", "codec", "switcher", "recorder", "control", "other",
];

// ---------------------------------------------------------------------------
// Rollen-Erkennung aus Modellbezeichnungen
// ---------------------------------------------------------------------------

fn starts_any(m: &str, list: &[&str]) -> bool {
    list.iter().any(|p| m.starts_with(p))
}

/// Rolle aus Modellname/Text (Großschreibung egal). `None`, wenn nicht eindeutig.
pub fn role_from_model(platform: Option<AvStandard>, model: &str) -> Option<&'static str> {
    let m = model.trim().to_ascii_uppercase();
    if m.is_empty() {
        return None;
    }
    let has = |k: &str| m.contains(k);
    let is = |p: AvStandard| platform == Some(p);
    // ohne bekannte Plattform nur eindeutige Herstellerbegriffe auswerten
    let crestron = (is(AvStandard::Crestron) || platform.is_none())
        && (has("NVX")
            || starts_any(
                &m,
                &[
                    "CP3", "CP4", "MC3", "MC4", "PRO3", "PRO4", "RMC3", "RMC4", "VC-4", "DIN-AP",
                    "DMPS",
                ],
            )
            || (is(AvStandard::Crestron) && starts_any(&m, &["AV3", "AV4", "CP2", "MC2", "VC4"])));
    let amx = (is(AvStandard::Amx) || platform.is_none())
        && (has("SVSI")
            || has("NMX-")
            || has("NETLINX")
            || (is(AvStandard::Amx)
                && starts_any(
                    &m,
                    &[
                        "NX-", "NI-", "DVX-", "NX ", "MCP-", "N1", "N2", "N3", "N4", "N5", "N6",
                        "N7", "N8", "N9",
                    ],
                )));
    let lightware = (is(AvStandard::Lightware) || platform.is_none())
        && (has("LIGHTWARE")
            || has("UBEX")
            || has("VINX")
            || has("TAURUS")
            || (is(AvStandard::Lightware)
                && (has("TPN")
                    || has("TPX")
                    || has("TPS")
                    || has("UCX")
                    || has("MMX")
                    || has("MX2")
                    || has("HDMI")
                    || has("DP-"))));
    let matrox = (is(AvStandard::Matrox) || platform.is_none())
        && (has("MATROX") || has("MAEVEX") || has("CONVERTIP") || has("MONARCH") || has("MTXCIP"));
    if crestron {
        if has("NVX") {
            // DM-NVX-E30/E760/E20 = Encoder, D30/D80/D20/D200 = Decoder, 35x/36x/38x = wahlweise
            if has("NVX-E") {
                return Some("encoder");
            }
            if has("NVX-D") {
                return Some("decoder");
            }
            if has("DIR") {
                return Some("switcher");
            }
            return Some("codec");
        }
        if m.starts_with("DMPS") {
            return Some("switcher");
        }
        return Some("control");
    }
    if amx {
        return if has("ENC") || has("SVSI_TX") || has("TXGEN") {
            Some("encoder")
        } else if has("DEC") || has("SVSI_RX") || has("RXGEN") {
            Some("decoder")
        } else if has("DVR") || has("NVR") {
            Some("recorder")
        } else if has("WIN") || has("PRC") {
            Some("switcher")
        } else if starts_any(&m, &["NX-", "NI-", "NX ", "MCP-"]) || has("NETLINX") {
            Some("control")
        } else if m.starts_with("DVX-") {
            Some("switcher")
        } else if has("SVSI") || has("NMX-") {
            Some("codec")
        } else {
            None
        };
    }
    if lightware {
        return if has("UCX") || has("MMX") || has("TAURUS") || has("MX2") {
            Some("switcher")
        } else if has("-TX") || has("ENC") || has("TX-") {
            Some("encoder")
        } else if has("-RX") || has("DEC") || has("RX-") {
            Some("decoder")
        } else {
            Some("codec")
        };
    }
    if matrox {
        if has("MAEVEX 6020") {
            return Some("recorder");
        }
        if has("MAEVEX 60") || has("MAEVEX 61") || has("MAEVEX 51") || has("MONARCH") {
            return Some("encoder");
        }
        // ConvertIP: SRH/SRS/SRST = Sender, DRH/DRS = Empfänger, DSH = beides
        let tail = m.rsplit([' ', '-']).next().unwrap_or("");
        return if tail.starts_with('S') && tail.len() <= 4 {
            Some("encoder")
        } else if tail.starts_with("DR") {
            Some("decoder")
        } else {
            Some("codec")
        };
    }
    None
}

/// Gerätetyp für Alarm-Vorlagen: Steuerungen → „control“, Codecs/Switcher → „video“.
pub fn kind_of_role(role: &str) -> &'static str {
    match role {
        "control" => "control",
        "" | "other" => "",
        _ => "video",
    }
}

// ---------------------------------------------------------------------------
// Crestron-Autodiscovery (UDP 41794)
// ---------------------------------------------------------------------------

/// Autodiscovery-Anfrage: Kopf 14 00 00 00 01 04 00 03 00 00, dann der eigene Hostname
/// (mit Nullen auf 256 Byte aufgefüllt).
pub fn crestron_query(hostname: &str) -> Vec<u8> {
    let mut q = vec![0x14, 0x00, 0x00, 0x00, 0x01, 0x04, 0x00, 0x03, 0x00, 0x00];
    let h: Vec<u8> = hostname
        .bytes()
        .filter(|b| b.is_ascii_graphic())
        .take(255)
        .collect();
    q.extend_from_slice(&h);
    q.resize(10 + 256, 0);
    q
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end])
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Antwort (erstes Byte 0x15): Hostname ab Byte 10, ab Byte 266 ein Text wie
/// „DM-NVX-350 [v6.1.4835.00048 (Jun 17 2021), #00000000] @E-00107f123456“.
pub fn parse_crestron_reply(buf: &[u8]) -> Option<PlatformInfo> {
    if buf.len() < 266 || buf[0] != 0x15 {
        return None;
    }
    let host = cstr(&buf[10..buf.len().min(50)]);
    let data = cstr(&buf[266..]);
    let mut p = PlatformInfo {
        platform: Some(AvStandard::Crestron),
        make: "Crestron".into(),
        name: host,
        source: "Crestron-Autodiscovery (UDP 41794)".into(),
        ..Default::default()
    };
    match data.split_once(" [") {
        Some((model, rest)) => {
            p.model = model.trim().to_string();
            if let Some(v) = rest.strip_prefix('v') {
                p.firmware = v.split([' ', ',', ']']).next().unwrap_or("").to_string();
            }
            if let Some(i) = rest.find("@E-") {
                let hex: String = rest[i + 3..]
                    .chars()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .take(12)
                    .collect();
                if hex.len() == 12 {
                    p.mac = hex
                        .as_bytes()
                        .chunks(2)
                        .map(|c| String::from_utf8_lossy(c).to_ascii_lowercase())
                        .collect::<Vec<_>>()
                        .join(":");
                }
            }
        }
        None => p.model = data.split_whitespace().next().unwrap_or("").to_string(),
    }
    p.role = role_from_model(Some(AvStandard::Crestron), &p.model)
        .unwrap_or("other")
        .into();
    Some(p.clipped())
}

// ---------------------------------------------------------------------------
// AMX Device Discovery (Beacon)
// ---------------------------------------------------------------------------

/// Beacon „AMXB<-UUID=…><-SDKClass=…><-Make=…><-Model=…><-Revision=…>…“.
/// Auch Fremdgeräte (Projektoren, Gateways) senden AMX-Beacons: dann ohne Plattform.
pub fn parse_amx_beacon(buf: &[u8]) -> Option<PlatformInfo> {
    let s = String::from_utf8_lossy(buf);
    let body = s
        .trim_matches(|c: char| c.is_control() || c == ' ')
        .strip_prefix("AMXB")?;
    let mut kv: HashMap<String, String> = HashMap::new();
    for part in body.split('<').skip(1) {
        let part = part.trim_end_matches(|c: char| c == '>' || c.is_whitespace() || c.is_control());
        let part = part.strip_prefix('-').unwrap_or(part);
        if let Some((k, v)) = part.split_once('=') {
            if kv.len() < 32 {
                kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
    }
    let make = kv.get("make").cloned().unwrap_or_default();
    let model = kv.get("model").cloned().unwrap_or_default();
    let class = kv.get("sdkclass").cloned().unwrap_or_default();
    let low = make.to_ascii_lowercase();
    let platform = (low.contains("amx") || low.contains("svsi") || low.contains("harman"))
        .then_some(AvStandard::Amx);
    let mut p = PlatformInfo {
        platform,
        make: if make.is_empty() {
            "AMX-Beacon".into()
        } else {
            make
        },
        model,
        firmware: kv.get("revision").cloned().unwrap_or_default(),
        name: kv
            .get("config-name")
            .or_else(|| kv.get("uuid"))
            .cloned()
            .unwrap_or_default(),
        source: "AMX Device Discovery (UDP 9131)".into(),
        ..Default::default()
    };
    if !class.is_empty() {
        p.detail.push(format!("SDKClass {class}"));
    }
    p.role = match role_from_model(platform, &p.model) {
        Some(r) => r.into(),
        None if platform.is_some() && class.eq_ignore_ascii_case("Master") => "control".into(),
        None => "other".into(),
    };
    Some(p.clipped())
}

// ---------------------------------------------------------------------------
// SVSI N-Series (TCP 50002, getStatus)
// ---------------------------------------------------------------------------

/// Antwort auf `getStatus`: Zeilen „SCHLÜSSEL:Wert“, getrennt durch CR/LF.
pub fn parse_svsi_status(text: &str) -> Option<PlatformInfo> {
    let mut kind = None;
    let mut kv: Vec<(String, String)> = Vec::new();
    for line in text.split(['\r', '\n']) {
        let Some((k, v)) = line.trim().split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if kind.is_none() && k.starts_with("SVSI_") {
            kind = Some((k.to_string(), v.to_string()));
            continue;
        }
        if kv.len() < 64 {
            kv.push((k.to_string(), v.to_string()));
        }
    }
    let (kkey, kval) = kind?;
    let get = |key: &str| {
        kv.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    // SVSI_TXGEN2 → Encoder, SVSI_RXGEN2 → Decoder, SVSI_DVRGEN2 → Recorder …
    let t = kkey.trim_start_matches("SVSI_").to_ascii_uppercase();
    let role = if t.starts_with("TX") || t.starts_with("ENC") {
        "encoder"
    } else if t.starts_with("RX") || t.starts_with("DEC") {
        "decoder"
    } else if t.starts_with("DVR") || t.starts_with("NVR") {
        "recorder"
    } else if t.starts_with("WIN") || t.starts_with("PRC") {
        "switcher"
    } else {
        "codec"
    };
    let mut p = PlatformInfo {
        platform: Some(AvStandard::Amx),
        make: "AMX SVSI".into(),
        model: {
            let m = get("MODEL");
            if !m.is_empty() {
                m
            } else if let Some(m) = svsi_model_from_serial(&kval) {
                m
            } else {
                format!("N-Series ({t})")
            }
        },
        name: get("NAME"),
        firmware: {
            let r = get("rel");
            if r.is_empty() {
                get("SWVER")
            } else {
                r
            }
        },
        serial: kval,
        mac: get("MAC").to_ascii_lowercase(),
        role: role.into(),
        source: "SVSI-API getStatus (TCP 50002)".into(),
        ..Default::default()
    };
    for (key, label) in [
        ("STREAM", "Stream"),
        ("STREAMAUDIO", "Audio-Stream"),
        ("MODE", "Modus"),
        ("DVIINPUT", "Eingang"),
    ] {
        let v = get(key);
        if !v.is_empty() {
            p.detail.push(format!("{label} {v}"));
        }
    }
    Some(p.clipped())
}

/// Die SVSI-Seriennummer beginnt mit der Modellnummer: „N2412A-1492000011“ → „N2412A“.
/// Ohne Bindestrich nur bei eindeutigem Muster N + 3–4 Ziffern + Buchstaben (z. B. „N2412AX…“
/// bleibt offen, weil nicht klar ist, wo die Nummer beginnt).
pub fn svsi_model_from_serial(serial: &str) -> Option<String> {
    let s = serial.trim();
    let head = match s.split_once('-') {
        Some((h, _)) => h,
        None => {
            // N + Ziffern + Buchstaben, danach nur noch Ziffern (laufende Nummer)
            let b = s.as_bytes();
            let digits = b.iter().skip(1).take_while(|c| c.is_ascii_digit()).count();
            let letters = b
                .iter()
                .skip(1 + digits)
                .take_while(|c| c.is_ascii_uppercase())
                .count();
            // leere Seriennummer: kein Rest (früher Zugriff hinter das Ende → Panic)
            let rest = b.get(1 + digits + letters..).unwrap_or(&[]);
            if letters == 0 || rest.len() < 6 || !rest.iter().all(|c| c.is_ascii_digit()) {
                return None;
            }
            &s[..1 + digits + letters]
        }
    };
    let b = head.as_bytes();
    let digits = b.iter().skip(1).take_while(|c| c.is_ascii_digit()).count();
    let ok = b.first() == Some(&b'N')
        && (3..=4).contains(&digits)
        && head.len() <= 12
        && b.iter().all(|c| c.is_ascii_alphanumeric());
    ok.then(|| head.to_string())
}

/// Windowing Processor (NMX-WP-N3510): `getStatus` antwortet mit XML statt SVSI_-Zeilen.
/// Die Feldnamen sind nicht öffentlich dokumentiert; ausgewertet werden gängige Elemente
/// (name, model, mac, swver/version/firmware, serial).
pub fn parse_svsi_xml(text: &str) -> Option<PlatformInfo> {
    let t = text.trim_start();
    if !t.starts_with('<') {
        return None;
    }
    let first = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| crate::avmore::xml_first(t, n).filter(|v| !v.is_empty()))
            .unwrap_or_default()
    };
    let mut p = PlatformInfo {
        platform: Some(AvStandard::Amx),
        make: "AMX SVSI".into(),
        model: first(&["model", "modelname", "product", "productname"]),
        name: first(&["name", "hostname", "devicename"]),
        firmware: first(&["swver", "firmware", "fwver", "version", "rel"]),
        serial: first(&["serial", "serialnumber", "serialno"]),
        mac: first(&["mac", "macaddress", "macaddr"]).to_ascii_lowercase(),
        role: "switcher".into(),
        source: "SVSI-API getStatus (TCP 50002, XML)".into(),
        ..Default::default()
    };
    if p.model.is_empty() && p.name.is_empty() && p.mac.is_empty() && p.serial.is_empty() {
        return None;
    }
    if p.model.is_empty() {
        p.model = svsi_model_from_serial(&p.serial)
            .unwrap_or_else(|| "N-Series Windowing Processor".into());
    }
    Some(p.clipped())
}

/// SVSI-Discovery-Paket (UDP 50019): Inhalt undokumentiert – Statuszeilen oder XML werden
/// ausgewertet, sonst gilt der Absender nur als SVSI-Gerät.
pub fn parse_svsi_discovery(buf: &[u8]) -> PlatformInfo {
    let text = String::from_utf8_lossy(&buf[..buf.len().min(4096)]);
    let mut p = parse_svsi_status(&text)
        .or_else(|| parse_svsi_xml(&text))
        .unwrap_or_else(|| PlatformInfo {
            platform: Some(AvStandard::Amx),
            make: "AMX SVSI".into(),
            ..Default::default()
        });
    p.source = "SVSI-Discovery (UDP 50019)".into();
    p
}

/// Ende einer getStatus-Antwort: SVSI-Zeilen oder abgeschlossenes XML-Wurzelelement.
fn svsi_done(t: &str) -> bool {
    if t.contains("SVSI_") && t.matches('\r').count() > 6 {
        return true;
    }
    let s = t.trim_start();
    if !s.starts_with('<') {
        return false;
    }
    let body = if s.starts_with("<?") {
        s.find("?>").map(|i| s[i + 2..].trim_start()).unwrap_or("")
    } else {
        s
    };
    let root: String = body
        .trim_start_matches('<')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == ':' || *c == '-')
        .collect();
    !root.is_empty() && body.contains(&format!("</{root}>"))
}

// ---------------------------------------------------------------------------
// Lightware LW3 (TCP 6107)
// ---------------------------------------------------------------------------

pub const LW3_QUERY: &str = "GET /.ProductName\r\nGET /.FirmwareVersion\r\nGET /.SerialNumber\r\nGET /MANAGEMENT/STATUS.CpuTemperature\r\n";

/// LW3-Antwort: Zeilen „pr /.ProductName=UBEX-PRO20-HDMI-F110“ (pr = nur lesbar,
/// pw = schreibbar), Fehler „pE …“. Liefert Infos und ggf. die CPU-Temperatur.
pub fn parse_lw3(text: &str) -> Option<(PlatformInfo, Option<f64>)> {
    let mut p = PlatformInfo {
        platform: Some(AvStandard::Lightware),
        make: "Lightware".into(),
        source: "Lightware LW3 (TCP 6107)".into(),
        ..Default::default()
    };
    let mut temp = None;
    let mut any = false;
    for line in text.split(['\r', '\n']) {
        let line = line
            .trim()
            .trim_start_matches(|c: char| c == '{' || c == '}' || c.is_ascii_digit() || c == '#');
        let Some(rest) = line
            .strip_prefix("pr ")
            .or_else(|| line.strip_prefix("pw "))
        else {
            continue;
        };
        let Some((path, val)) = rest.split_once('=') else {
            continue;
        };
        let val = val.trim().to_string();
        let prop = path.rsplit('.').next().unwrap_or("");
        match prop {
            "ProductName" => p.model = val,
            "FirmwareVersion" | "PackageVersion" => p.firmware = val,
            "SerialNumber" => p.serial = val,
            "MacAddress" => p.mac = val.to_ascii_lowercase().replace('-', ":"),
            "CpuTemperature" => {
                // „42 C; 0;75; 0;7“ → 42
                temp = val
                    .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                    .find(|s| !s.is_empty())
                    .and_then(|s| s.parse::<f64>().ok());
            }
            _ => continue,
        }
        any = true;
    }
    if !any {
        return None;
    }
    p.role = role_from_model(Some(AvStandard::Lightware), &p.model)
        .unwrap_or("other")
        .into();
    Some((p.clipped(), temp.filter(|t| (-40.0..=150.0).contains(t))))
}

// ---------------------------------------------------------------------------
// Netzwerk-Hilfen
// ---------------------------------------------------------------------------

async fn tcp_connect(ip: IpAddr, port: u16, iface: Option<&str>) -> Option<tokio::net::TcpStream> {
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    }
    .ok()?;
    if let Some(dev) = iface {
        crate::netif::bind_tcp(&sock, dev, ip.is_ipv6()).ok()?;
    }
    // über WLAN länger warten (Funk-Latenz, Energiesparmodus der Geräte)
    let wait = if crate::netif::via_wireless(ip, iface, &crate::netif::v4_nets()) {
        CONNECT_TIMEOUT * 3
    } else {
        CONNECT_TIMEOUT
    };
    tokio::time::timeout(wait, sock.connect(SocketAddr::new(ip, port)))
        .await
        .ok()?
        .ok()
}

pub async fn tcp_open(ip: IpAddr, port: u16, iface: Option<&str>) -> bool {
    tcp_connect(ip, port, iface).await.is_some()
}

/// Sendet `req` und liest, bis `done` erfüllt ist, die Gegenseite schließt oder der
/// Lese-Timeout greift. `None`, wenn keine Verbindung zustande kam.
async fn tcp_query(
    ip: IpAddr,
    port: u16,
    iface: Option<&str>,
    req: &[u8],
    done: impl Fn(&str) -> bool,
) -> Option<String> {
    let mut s = tcp_connect(ip, port, iface).await?;
    let _ = tokio::time::timeout(READ_TIMEOUT, s.write_all(req)).await;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let deadline = tokio::time::Instant::now() + READ_TIMEOUT;
    while buf.len() < MAX_READ {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            break;
        }
        match tokio::time::timeout(left, s.read(&mut chunk)).await {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
            Ok(Ok(n)) => {
                buf.extend_from_slice(&chunk[..n]);
                if done(&String::from_utf8_lossy(&buf)) {
                    break;
                }
            }
        }
    }
    Some(String::from_utf8_lossy(&buf).to_string())
}

pub async fn query_svsi(ip: IpAddr, iface: Option<&str>) -> Option<PlatformInfo> {
    let txt = tcp_query(ip, SVSI_PORT, iface, b"getStatus\r", svsi_done).await?;
    parse_svsi_status(&txt).or_else(|| parse_svsi_xml(&txt))
}

/// Port 50002 nimmt nur eine Verbindung gleichzeitig an (z. B. NetLinx/N-Command sind gerade
/// verbunden): in der Überwachung einmal kurz warten und erneut fragen, bevor die API als
/// „nicht erreichbar“ gilt.
pub async fn query_svsi_retry(ip: IpAddr, iface: Option<&str>) -> Option<PlatformInfo> {
    if let Some(p) = query_svsi(ip, iface).await {
        return Some(p);
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    query_svsi(ip, iface).await
}

pub async fn query_lw3(ip: IpAddr, iface: Option<&str>) -> Option<(PlatformInfo, Option<f64>)> {
    let txt = tcp_query(ip, LW3_PORT, iface, LW3_QUERY.as_bytes(), |t| {
        t.lines()
            .filter(|l| l.trim_start().starts_with('p'))
            .count()
            >= 4
    })
    .await?;
    parse_lw3(&txt)
}

/// UDP-Socket für die Crestron-Autodiscovery. Crestron-Geräte antworten an den
/// Quellport, manche Firmwares nur an 41794 – daher zuerst dieser Port, sonst beliebig.
pub fn crestron_socket(
    iface: Option<&str>,
    fixed_port: bool,
) -> anyhow::Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    if let Some(dev) = iface {
        crate::netif::bind_socket(&s, dev, false, false)?;
    }
    let port = if fixed_port { CRESTRON_PORT } else { 0 };
    let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, port).into();
    if s.bind(&bind.into()).is_err() {
        let any: SocketAddr = (Ipv4Addr::UNSPECIFIED, 0).into();
        s.bind(&any.into())?;
    }
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

/// Crestron-Autodiscovery als Unicast an ein Gerät (für die Überwachung).
pub async fn query_crestron(ip: Ipv4Addr, iface: Option<&str>) -> Option<PlatformInfo> {
    let s = crestron_socket(iface, false).ok()?;
    let q = crestron_query("avpilot");
    let mut buf = vec![0u8; 2048];
    for _ in 0..2 {
        let _ = s.send_to(&q, SocketAddr::from((ip, CRESTRON_PORT))).await;
        if let Ok(Ok((n, from))) =
            tokio::time::timeout(Duration::from_millis(600), s.recv_from(&mut buf)).await
        {
            if from.ip() == IpAddr::V4(ip) {
                if let Some(p) = parse_crestron_reply(&buf[..n]) {
                    return Some(p);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Discovery: aktive Proben je Host
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize)]
pub struct HostProbe {
    pub info: Option<PlatformInfo>,
    pub evidence: Vec<Evidence>,
}

/// Fragt je Host die Hersteller-Schnittstellen ab (LW3, SVSI-API) und prüft die
/// Steuerports von Crestron (CIP) und AMX (ICSP). Max. 128 Hosts parallel.
pub async fn active_probe(
    targets: Vec<IpAddr>,
    iface: Option<String>,
) -> HashMap<IpAddr, HostProbe> {
    let sem = Arc::new(tokio::sync::Semaphore::new(128));
    let mut tasks = Vec::new();
    for ip in targets.into_iter().take(1024) {
        let (sem, iface) = (sem.clone(), iface.clone());
        tasks.push(tokio::spawn(async move {
            let _p = sem.acquire().await.ok()?;
            let ifr = iface.as_deref();
            let (lw3, svsi, cip, cips, icsp) = tokio::join!(
                query_lw3(ip, ifr),
                query_svsi(ip, ifr),
                tcp_open(ip, CRESTRON_PORT, ifr),
                tcp_open(ip, CRESTRON_SECURE_PORT, ifr),
                tcp_open(ip, AMX_ICSP_PORT, ifr),
            );
            let mut hp = HostProbe::default();
            if let Some((p, _)) = lw3 {
                hp.evidence.push(Evidence {
                    standard: AvStandard::Lightware,
                    source: "LW3-Antwort (TCP 6107)".into(),
                });
                hp.info = Some(p);
            }
            if let Some(p) = svsi {
                hp.evidence.push(Evidence {
                    standard: AvStandard::Amx,
                    source: "SVSI-API getStatus (TCP 50002)".into(),
                });
                match &mut hp.info {
                    Some(i) => i.merge(p),
                    None => hp.info = Some(p),
                }
            }
            if cip {
                hp.evidence.push(Evidence {
                    standard: AvStandard::Crestron,
                    source: "TCP 41794 (Crestron CIP)".into(),
                });
            }
            if cips {
                hp.evidence.push(Evidence {
                    standard: AvStandard::Crestron,
                    source: "TCP 41796 (Crestron Secure CIP)".into(),
                });
            }
            if icsp {
                hp.evidence.push(Evidence {
                    standard: AvStandard::Amx,
                    source: "TCP 1319 (AMX ICSP/NetLinx)".into(),
                });
            }
            if hp.info.is_none() && hp.evidence.is_empty() {
                return None;
            }
            Some((ip, hp))
        }));
    }
    let mut out = HashMap::new();
    for t in tasks {
        if let Ok(Some((ip, hp))) = t.await {
            out.insert(ip, hp);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Überwachung
// ---------------------------------------------------------------------------

/// Ergebnis einer Abfrage der Hersteller-Schnittstelle.
#[derive(Debug, Clone, Default)]
pub struct PollResult {
    /// Schnittstelle antwortet
    pub ok: bool,
    /// welche Schnittstelle (für Fehlermeldungen)
    pub api: &'static str,
    pub info: Option<PlatformInfo>,
    pub temp: Option<f64>,
}

/// Welche Schnittstelle für ein Gerät abgefragt wird. `None` = keine (Matrox).
pub fn poll_api(platform: AvStandard, info: Option<&PlatformInfo>) -> Option<&'static str> {
    match platform {
        AvStandard::Crestron => Some("Crestron CIP (TCP 41794/41796)"),
        AvStandard::Lightware => Some("Lightware LW3 (TCP 6107)"),
        AvStandard::Amx => {
            let svsi = info
                .map(|i| {
                    i.source.contains("SVSI")
                        || i.make.contains("SVSI")
                        || i.model.to_ascii_uppercase().contains("SVSI")
                })
                .unwrap_or(false);
            let ctrl = info.map(|i| i.role == "control").unwrap_or(false);
            Some(if ctrl && !svsi {
                "AMX ICSP (TCP 1319)"
            } else {
                "SVSI-API (TCP 50002)"
            })
        }
        _ => None,
    }
}

pub async fn poll(
    ip: IpAddr,
    platform: AvStandard,
    info: Option<&PlatformInfo>,
    iface: Option<&str>,
) -> Option<PollResult> {
    let api = poll_api(platform, info)?;
    let mut r = PollResult {
        api,
        ..Default::default()
    };
    match platform {
        AvStandard::Crestron => {
            if let IpAddr::V4(v4) = ip {
                r.info = query_crestron(v4, iface).await;
            }
            r.ok = r.info.is_some()
                || tcp_open(ip, CRESTRON_PORT, iface).await
                || tcp_open(ip, CRESTRON_SECURE_PORT, iface).await;
        }
        AvStandard::Lightware => {
            if let Some((p, t)) = query_lw3(ip, iface).await {
                r.ok = true;
                r.info = Some(p);
                r.temp = t;
            }
        }
        AvStandard::Amx if api.starts_with("AMX ICSP") => {
            r.ok = tcp_open(ip, AMX_ICSP_PORT, iface).await;
        }
        AvStandard::Amx => {
            r.info = query_svsi_retry(ip, iface).await;
            r.ok = r.info.is_some();
        }
        _ => return None,
    }
    Some(r)
}

/// Plattform eines Geräts (erste erkannte).
pub fn platform_of(stds: &[AvStandard]) -> Option<AvStandard> {
    stds.iter().copied().find(|s| s.is_platform())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svsi_model_serial_xml_discovery() {
        assert_eq!(
            svsi_model_from_serial("N2412A-1492000011").as_deref(),
            Some("N2412A")
        );
        assert_eq!(
            svsi_model_from_serial("N3132-150100023").as_deref(),
            Some("N3132")
        );
        assert_eq!(
            svsi_model_from_serial("N2412A1492000011").as_deref(),
            Some("N2412A")
        );
        assert_eq!(svsi_model_from_serial("12345678"), None);
        assert_eq!(svsi_model_from_serial("N21221492000011"), None);
        // Modell aus der Seriennummer statt „N-Series (TXGEN2)“
        let p = parse_svsi_status(
            "SVSI_TXGEN2:N2412A-1492000011\rNAME:Enc 1\rMAC:00:19:0B:80:01:02\rSWVER:1.2\r",
        )
        .unwrap();
        assert_eq!(p.model, "N2412A");
        assert_eq!(p.role, "encoder");
        // Windowing Processor (XML)
        let x = "<?xml version=\"1.0\"?><status><name>WP Saal</name><mac>00:19:0B:00:AA:BB</mac><swver>2.1.3</swver><serial>N3510-1600000001</serial></status>";
        assert!(svsi_done(x));
        assert!(!svsi_done("<?xml version=\"1.0\"?><status><name>WP"));
        let w = parse_svsi_xml(x).unwrap();
        assert_eq!(
            (w.name.as_str(), w.model.as_str(), w.firmware.as_str()),
            ("WP Saal", "N3510", "2.1.3")
        );
        assert_eq!(w.role, "switcher");
        assert!(parse_svsi_xml("SVSI_TXGEN2:x").is_none());
        // XML ohne Modell und Seriennummer darf nicht abstürzen (v1.88.1)
        let w = parse_svsi_xml("<status><name>Wand 1</name></status>").unwrap();
        assert_eq!(w.name, "Wand 1");
        assert_eq!(w.model, "N-Series Windowing Processor");
        assert_eq!(svsi_model_from_serial(""), None);
        assert_eq!(svsi_model_from_serial("N"), None);
        let d = parse_svsi_discovery(b"<status><mac>00:19:0b:00:00:01</mac></status>");
        assert_eq!(d.mac, "00:19:0b:00:00:01");
        // Discovery-Paket: unbekannter Inhalt → nur AMX-Hinweis
        let d = parse_svsi_discovery(&[1, 2, 3, 4]);
        assert_eq!(d.platform, Some(AvStandard::Amx));
        assert_eq!(d.source, "SVSI-Discovery (UDP 50019)");
    }

    fn crestron_reply(host: &str, data: &str) -> Vec<u8> {
        let mut b = vec![0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        b.extend_from_slice(host.as_bytes());
        b.resize(266, 0);
        b.extend_from_slice(data.as_bytes());
        b.push(0);
        b
    }

    #[test]
    fn crestron_query_and_reply() {
        let q = crestron_query("avpilot");
        assert_eq!(q.len(), 266);
        assert_eq!(&q[..10], &[0x14, 0, 0, 0, 1, 4, 0, 3, 0, 0]);
        assert_eq!(&q[10..17], b"avpilot");
        let r = crestron_reply(
            "NVX-ENC-HALL1",
            "DM-NVX-E30 [v7.1.5023.00025 (Mar 03 2025), #4B0C1F2A] @E-00107f1a2b3c",
        );
        let p = parse_crestron_reply(&r).unwrap();
        assert_eq!(p.platform, Some(AvStandard::Crestron));
        assert_eq!(p.name, "NVX-ENC-HALL1");
        assert_eq!(p.model, "DM-NVX-E30");
        assert_eq!(p.firmware, "7.1.5023.00025");
        assert_eq!(p.mac, "00:10:7f:1a:2b:3c");
        assert_eq!(p.role, "encoder");
        let cp4 = parse_crestron_reply(&crestron_reply(
            "CP4-ROOM",
            "CP4 Cntrl Eng [v2.8000.00028 (Jan 10 2025), #0042]",
        ))
        .unwrap();
        assert_eq!(cp4.role, "control");
        let nvx = parse_crestron_reply(&crestron_reply("x", "DM-NVX-360 [v7.0]")).unwrap();
        assert_eq!(nvx.role, "codec");
        // eigene Anfrage (0x14) und zu kurze Pakete werden ignoriert
        assert!(parse_crestron_reply(&q).is_none());
        assert!(parse_crestron_reply(&[0x15; 20]).is_none());
    }

    #[test]
    fn amx_beacons() {
        let b = b"AMXB<-UUID=00609f123456><-SDKClass=Master><-Make=AMX><-Model=NX-2200><-Revision=1.6.193><-Config-Name=Saal-Master><-Config-URL=http://10.0.0.5/>\r";
        let p = parse_amx_beacon(b).unwrap();
        assert_eq!(p.platform, Some(AvStandard::Amx));
        assert_eq!(p.model, "NX-2200");
        assert_eq!(p.firmware, "1.6.193");
        assert_eq!(p.name, "Saal-Master");
        assert_eq!(p.role, "control");
        // Fremdgerät mit AMX-Beacon: keine Plattform
        let o = parse_amx_beacon(b"AMXB<-UUID=GlobalCache_000C1E><-SDKClass=Utility><-Make=GlobalCache><-Model=iTachIP2IR><-Revision=710-1001-05>").unwrap();
        assert_eq!(o.platform, None);
        assert_eq!(o.make, "GlobalCache");
        assert!(parse_amx_beacon(b"HTTP/1.1 200 OK").is_none());
    }

    #[test]
    fn svsi_status() {
        let t = "SVSI_TXGEN2:N2312-000123\rNAME:Kamera Saal\rMAC:00:19:0B:80:12:34\rIP:10.0.0.21\rNM:255.255.255.0\rGW:10.0.0.1\rIPMODE:STATIC\rSWVER:12/01/2023\rrel:3.4.15\rSTREAM:12\rMODE:live\r";
        let p = parse_svsi_status(t).unwrap();
        assert_eq!(p.platform, Some(AvStandard::Amx));
        assert_eq!(p.role, "encoder");
        assert_eq!(p.name, "Kamera Saal");
        assert_eq!(p.firmware, "3.4.15");
        assert_eq!(p.serial, "N2312-000123");
        assert_eq!(p.mac, "00:19:0b:80:12:34");
        assert!(p.detail.contains(&"Stream 12".to_string()));
        let d = parse_svsi_status("SVSI_RXGEN2:X\rNAME:Beamer\r").unwrap();
        assert_eq!(d.role, "decoder");
        assert!(parse_svsi_status("NAME:foo\rIP:1.2.3.4\r").is_none());
    }

    #[test]
    fn lw3_parsing() {
        let t = "pr /.ProductName=UBEX-PRO20-HDMI-F110\r\npr /.FirmwareVersion=1.6.0b2\r\npr /.SerialNumber=8A012345\r\npr /MANAGEMENT/STATUS.CpuTemperature=42 C; 0;75; 0;7\r\n";
        let (p, temp) = parse_lw3(t).unwrap();
        assert_eq!(p.platform, Some(AvStandard::Lightware));
        assert_eq!(p.model, "UBEX-PRO20-HDMI-F110");
        assert_eq!(p.firmware, "1.6.0b2");
        assert_eq!(p.serial, "8A012345");
        assert_eq!(temp, Some(42.0));
        assert_eq!(p.role, "codec");
        let (tx, t2) = parse_lw3("pr /.ProductName=HDMI-TPN-TX107\r\npE /MANAGEMENT/STATUS.CpuTemperature %E002:Not exists\r\n").unwrap();
        assert_eq!(tx.role, "encoder");
        assert_eq!(t2, None);
        let (sw, _) = parse_lw3("pr /.ProductName=UCX-4x2-HC40\r\n").unwrap();
        assert_eq!(sw.role, "switcher");
        assert!(parse_lw3("SSH-2.0-OpenSSH_9.2\r\n").is_none());
    }

    #[test]
    fn roles_from_models() {
        assert_eq!(role_from_model(None, "DM-NVX-D30"), Some("decoder"));
        assert_eq!(role_from_model(None, "MC4-R"), Some("control"));
        assert_eq!(role_from_model(None, "NMX-ENC-N2312"), Some("encoder"));
        assert_eq!(role_from_model(None, "NMX-DEC-N2322"), Some("decoder"));
        assert_eq!(
            role_from_model(Some(AvStandard::Amx), "NX-4200"),
            Some("control")
        );
        assert_eq!(
            role_from_model(None, "Matrox ConvertIP DRH"),
            Some("decoder")
        );
        assert_eq!(
            role_from_model(None, "Matrox ConvertIP SRH"),
            Some("encoder")
        );
        assert_eq!(role_from_model(None, "Matrox Maevex 6100"), Some("encoder"));
        assert_eq!(role_from_model(None, "Generic Linux box"), None);
        assert_eq!(kind_of_role("control"), "control");
        assert_eq!(kind_of_role("decoder"), "video");
        assert_eq!(kind_of_role("other"), "");
    }

    #[tokio::test]
    async fn svsi_and_lw3_against_fake_devices() {
        use tokio::net::TcpListener;
        // simulierte SVSI-API und LW3-Gegenstelle auf Loopback-Ports
        let svsi = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let lw3 = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (sp, lp) = (
            svsi.local_addr().unwrap().port(),
            lw3.local_addr().unwrap().port(),
        );
        tokio::spawn(async move {
            let (mut s, _) = svsi.accept().await.unwrap();
            let mut b = [0u8; 64];
            let n = s.read(&mut b).await.unwrap();
            assert_eq!(&b[..n], b"getStatus\r");
            s.write_all(b"SVSI_RXGEN2:N2322-1\rNAME:Decoder 1\rMAC:00:19:0b:00:00:01\rrel:3.1\rSTREAM:7\rMODE:live\rIP:127.0.0.1\r").await.unwrap();
        });
        tokio::spawn(async move {
            let (mut s, _) = lw3.accept().await.unwrap();
            let mut b = [0u8; 256];
            let _ = s.read(&mut b).await.unwrap();
            s.write_all(b"pr /.ProductName=VINX-120-HDMI-ENC\r\npr /.FirmwareVersion=2.4.1\r\npr /.SerialNumber=7B0001\r\npr /MANAGEMENT/STATUS.CpuTemperature=51 C; 0;80; 0;5\r\n").await.unwrap();
        });
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let t = tcp_query(ip, sp, None, b"getStatus\r", |t| t.contains("IP:"))
            .await
            .unwrap();
        let p = parse_svsi_status(&t).unwrap();
        assert_eq!((p.role.as_str(), p.name.as_str()), ("decoder", "Decoder 1"));
        let t = tcp_query(ip, lp, None, LW3_QUERY.as_bytes(), |t| {
            t.matches("pr ").count() >= 4
        })
        .await
        .unwrap();
        let (p, temp) = parse_lw3(&t).unwrap();
        assert_eq!(p.role, "encoder");
        assert_eq!(temp, Some(51.0));
    }
}
