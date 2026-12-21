//! Weitere AV-Standards in der Discovery (seit v1.78): PTP (IEEE 1588 / SMPTE ST 2059),
//! ONVIF (WS-Discovery), PJLink, VISCA over IP, UPnP/SSDP, LLDP (über die LLDP-MIB der
//! Switches), PosiStageNet, Ember+ und KNXnet/IP. AES70, Google Cast, RTP-MIDI und
//! MVR-xchange laufen über die mDNS-Liste, ST 2022/JPEG XS über SDP/NMOS (siehe `av.rs`).
//!
//! Alle Proben sind passiv (Mithören) oder reine Lese-Abfragen; es wird nichts an den
//! Geräten verändert:
//! - Mithören: PTP Announce/Sync/Delay_Req (UDP 319/320, 224.0.1.129), PSN (UDP 56565,
//!   236.10.10.10)
//! - einmalige Suchanfragen: WS-Discovery-Probe (UDP 3702, 239.255.255.250), SSDP M-SEARCH
//!   (UDP 1900, 239.255.255.250), KNXnet/IP SEARCH_REQUEST (UDP 3671, 224.0.23.12),
//!   PJLink-Suche `%2SRCH` (UDP 4352, nur in die gescannten Netze)
//! - je Host: PJLink (TCP 4352, Abfragen NAME/INF1/INF2/CLSS nur ohne Passwortschutz),
//!   VISCA `CAM_VersionInq` (UDP 52381), Ember+ S101-Keep-Alive (TCP 9000)
//! - SNMP (nur mit SNMP-Option): LLDP-Nachbartabelle der Switches (LLDP-MIB)

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::av::{AvStandard, Evidence};
use crate::platforms::PlatformInfo;

pub const PTP_EVENT_PORT: u16 = 319;
pub const PTP_GENERAL_PORT: u16 = 320;
pub const PTP_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 1, 129);
pub const PSN_PORT: u16 = 56565;
pub const PSN_GROUP: Ipv4Addr = Ipv4Addr::new(236, 10, 10, 10);
pub const WSD_PORT: u16 = 3702;
pub const SSDP_PORT: u16 = 1900;
pub const UPNP_GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
pub const KNX_PORT: u16 = 3671;
pub const KNX_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 23, 12);
pub const PJLINK_PORT: u16 = 4352;
pub const VISCA_PORT: u16 = 52381;
pub const EMBER_PORT: u16 = 9000;

/// Eine Infozeile für die Anzeige („PTP“, „Grandmaster · Domain 0 …“).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MoreLine {
    pub tag: String,
    pub text: String,
}

/// Ergebnis je Host: Hinweise, Infozeilen und Gerätedaten (Hersteller, Modell, Name …).
#[derive(Debug, Clone, Default, Serialize)]
pub struct MoreFinding {
    pub evidence: Vec<Evidence>,
    pub lines: Vec<MoreLine>,
    /// Gerätedaten ohne Plattform (fließen beim Übernehmen in `Device.platform`)
    pub info: PlatformInfo,
    /// Versionen/Varianten (PTP-Profil, ONVIF-Profile, PJLink-Klasse, KNX-Dienste)
    pub variants: Vec<crate::avvar::Variant>,
    /// zuletzt gesehene PTP-Werte (für die Profilschätzung)
    #[serde(skip)]
    ptp: PtpSeen,
}

/// PTP-Werte eines Hosts über mehrere Nachrichten.
#[derive(Debug, Clone, Default)]
struct PtpSeen {
    domain: Option<u8>,
    sync: Option<i8>,
    announce: Option<i8>,
    transport: u8,
    minor: u8,
}

impl MoreFinding {
    fn ev(&mut self, standard: AvStandard, source: &str) {
        let e = Evidence {
            standard,
            source: source.to_string(),
        };
        if !self.evidence.contains(&e) {
            self.evidence.push(e);
        }
    }

    fn line(&mut self, tag: &str, text: String) {
        let text: String = text.chars().filter(|c| !c.is_control()).take(160).collect();
        let l = MoreLine {
            tag: tag.into(),
            text: text.trim().to_string(),
        };
        if !l.text.is_empty() && !self.lines.contains(&l) && self.lines.len() < 12 {
            self.lines.push(l);
        }
    }

    fn set_info(&mut self, p: PlatformInfo) {
        self.info.merge(p);
    }

    fn var(&mut self, standard: AvStandard, label: &str, source: String) {
        crate::avvar::push(
            &mut self.variants,
            crate::avvar::var(standard, label, source),
        );
    }

    pub fn merge(&mut self, o: MoreFinding) {
        for e in o.evidence {
            if !self.evidence.contains(&e) {
                self.evidence.push(e);
            }
        }
        for l in o.lines {
            if !self.lines.contains(&l) && self.lines.len() < 12 {
                self.lines.push(l);
            }
        }
        self.info.merge(o.info);
        crate::avvar::extend(&mut self.variants, o.variants);
    }

    /// Gerätedaten, falls etwas bekannt ist.
    pub fn info(&self) -> Option<PlatformInfo> {
        let i = self.info.clone().clipped();
        let any = !(i.make.is_empty()
            && i.model.is_empty()
            && i.name.is_empty()
            && i.firmware.is_empty()
            && i.serial.is_empty()
            && i.mac.is_empty());
        any.then_some(i)
    }
}

fn clean(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(n)
        .collect::<String>()
        .trim()
        .to_string()
}

fn mac_str(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(":")
}

// ---------------------------------------------------------------------------
// XML-Hilfe (ohne Namensraum-Präfix, ohne Abhängigkeit)
// ---------------------------------------------------------------------------

/// Text des ersten Elements mit dem lokalen Namen `local` (Groß-/Kleinschreibung egal,
/// Präfix wie `d:` wird ignoriert). Entitäten &amp; &lt; &gt; werden aufgelöst.
pub fn xml_first(text: &str, local: &str) -> Option<String> {
    let low = text.to_ascii_lowercase();
    let want = local.to_ascii_lowercase();
    let b = low.as_bytes();
    let mut i = 0;
    while let Some(p) = low[i..].find('<') {
        let s = i + p + 1;
        i = s;
        if s >= b.len() || b[s] == b'/' || b[s] == b'?' || b[s] == b'!' {
            continue;
        }
        let end = low[s..]
            .find(|c: char| c == '>' || c == ' ' || c == '/' || c.is_whitespace())
            .map(|e| s + e)?;
        let name = &low[s..end];
        let lname = name.rsplit(':').next().unwrap_or(name);
        if lname != want {
            continue;
        }
        let gt = low[end..].find('>').map(|e| end + e)?;
        if b[gt - 1] == b'/' {
            return Some(String::new());
        }
        let close = low[gt + 1..].find('<').map(|e| gt + 1 + e)?;
        let v = text[gt + 1..close]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&");
        return Some(clean(&v, 400));
    }
    None
}

// ---------------------------------------------------------------------------
// PTP (IEEE 1588-2008/2019, SMPTE ST 2059-2, AES67-Profil)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct PtpMsg {
    /// 0 Sync, 1 Delay_Req, 2/3 Pdelay, 8 Follow_Up, 9 Delay_Resp, 0xB Announce …
    pub kind: u8,
    pub domain: u8,
    pub clock_id: [u8; 8],
    pub announce: Option<PtpAnnounce>,
    /// transportSpecific (1 = IEEE 802.1AS/gPTP)
    pub transport: u8,
    /// minorVersionPTP (1 = IEEE 1588-2019)
    pub minor: u8,
    /// logMessageInterval (0x7F = nicht angegeben)
    pub log_interval: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PtpAnnounce {
    pub priority1: u8,
    pub clock_class: u8,
    pub priority2: u8,
    pub gm_id: [u8; 8],
    pub steps: u16,
}

/// PTPv2-Nachricht (Kopf 34 Byte, Announce 64 Byte).
pub fn parse_ptp(buf: &[u8]) -> Option<PtpMsg> {
    if buf.len() < 34 || buf[1] & 0x0f != 2 {
        return None;
    }
    let kind = buf[0] & 0x0f;
    let len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
    if len < 34 || len > buf.len() {
        return None;
    }
    let clock_id: [u8; 8] = buf[20..28].try_into().ok()?;
    let announce = if kind == 0x0b && len >= 64 {
        Some(PtpAnnounce {
            priority1: buf[47],
            clock_class: buf[48],
            priority2: buf[52],
            gm_id: buf[53..61].try_into().ok()?,
            steps: u16::from_be_bytes([buf[61], buf[62]]),
        })
    } else {
        None
    };
    Some(PtpMsg {
        kind,
        domain: buf[4],
        clock_id,
        announce,
        transport: buf[0] >> 4,
        minor: buf[1] >> 4,
        log_interval: buf[33] as i8,
    })
}

/// Hersteller-OUI aus einer Clock Identity (EUI-64 aus der MAC: xx:xx:xx:ff:fe:…).
pub fn clock_oui(id: &[u8; 8]) -> Option<String> {
    (id[3] == 0xff && id[4] == 0xfe).then(|| mac_str(&id[..3]))
}

/// PTP-Profil aus Domain und Intervallen schätzen (Standardwerte der Profile):
/// SMPTE ST 2059-2: Domain 127, Announce 2^-2 s, Sync 2^-3 s; AES67-Medienprofil: Domain 0,
/// Sync 2^-3 s, Announce 2 s; IEEE 1588 Default: Sync 1 s, Announce 2 s; 802.1AS: transportSpecific 1.
pub fn ptp_profile(
    domain: Option<u8>,
    sync: Option<i8>,
    announce: Option<i8>,
    transport: u8,
) -> Option<(&'static str, String)> {
    if transport == 1 {
        return Some(("IEEE 802.1AS (gPTP)", "transportSpecific 1".into()));
    }
    if domain == Some(127) {
        return Some(("SMPTE ST 2059-2", "Domain 127 (Vorgabe ST 2059-2)".into()));
    }
    if let Some(a) = announce.filter(|a| *a <= -2) {
        return Some((
            "SMPTE ST 2059-2",
            format!("Announce-Intervall 2^{a} s (Vorgabe ST 2059-2)"),
        ));
    }
    if let Some(s) = sync.filter(|s| *s <= -1) {
        return Some((
            "AES67-Medienprofil",
            format!("Sync-Intervall 2^{s} s (Vorgabe AES67)"),
        ));
    }
    if sync == Some(0) && announce.is_none_or(|a| a >= 0) {
        return Some((
            "IEEE 1588 Default-Profil",
            "Sync-Intervall 1 s (Vorgabe Default-Profil)".into(),
        ));
    }
    None
}

fn record_ptp(f: &mut MoreFinding, m: &PtpMsg) {
    // Profil-Schätzung: Intervalle nur aus Sync/Announce (0x7F = keine Angabe)
    f.ptp.domain = Some(m.domain);
    f.ptp.transport = f.ptp.transport.max(m.transport);
    f.ptp.minor = f.ptp.minor.max(m.minor);
    if m.log_interval != 0x7f {
        match m.kind {
            0x00 => f.ptp.sync = Some(m.log_interval),
            0x0b => f.ptp.announce = Some(m.log_interval),
            _ => {}
        }
    }
    let p = f.ptp.clone();
    if let Some((label, why)) = ptp_profile(p.domain, p.sync, p.announce, p.transport) {
        // eine Profilangabe je Host: neuere Schätzung ersetzt die alte
        f.variants
            .retain(|v| !(v.standard == AvStandard::Ptp && v.source.starts_with("PTP-Profil")));
        f.var(
            AvStandard::Ptp,
            label,
            format!("PTP-Profil (vermutet): {why}"),
        );
    }
    if p.minor >= 1 {
        f.var(
            AvStandard::Ptp,
            "PTPv2.1 (IEEE 1588-2019)",
            "PTP-Kopf minorVersionPTP 1".into(),
        );
    }
    let role = match (m.kind, &m.announce) {
        (0x0b, Some(a)) if a.gm_id == m.clock_id => "Grandmaster",
        (0x0b, _) | (0x00, _) | (0x08, _) | (0x09, _) => "Leader (Master)",
        (0x01, _) => "Follower (Slave)",
        (0x02, _) | (0x03, _) | (0x0a, _) => "Peer-Delay",
        _ => "PTP",
    };
    f.ev(AvStandard::Ptp, &format!("PTP {role} (UDP 319/320)"));
    let mut parts = vec![role.to_string(), format!("Domain {}", m.domain)];
    if let Some(a) = &m.announce {
        parts.push(format!("Clock Class {}", a.clock_class));
        parts.push(format!("Priorität {}/{}", a.priority1, a.priority2));
        if a.gm_id != m.clock_id {
            parts.push(format!("Grandmaster {}", mac_str(&a.gm_id)));
        }
    }
    let mut id = format!("Clock-ID {}", mac_str(&m.clock_id));
    if let Some((v, _)) = clock_oui(&m.clock_id)
        .as_deref()
        .and_then(crate::av::oui_vendor)
    {
        id.push_str(&format!(" ({v})"));
    }
    parts.push(id);
    // Leader-Zeile vor Follower-Zeile bevorzugen: nur eine Zeile je Rolle
    f.lines
        .retain(|l| !(l.tag == "PTP" && l.text.starts_with(role)));
    f.line("PTP", parts.join(" · "));
}

// ---------------------------------------------------------------------------
// PosiStageNet (PSN, UDP 56565, 236.10.10.10)
// ---------------------------------------------------------------------------

pub const PSN_INFO_PACKET: u16 = 0x6756;
pub const PSN_DATA_PACKET: u16 = 0x6755;

fn psn_chunk(b: &[u8]) -> Option<(u16, usize, bool)> {
    let h = u32::from_le_bytes(b.get(..4)?.try_into().ok()?);
    Some((
        (h & 0xffff) as u16,
        ((h >> 16) & 0x7fff) as usize,
        h >> 31 == 1,
    ))
}

/// PSN-Paket → (Info-Paket?, Systemname). `None`, wenn es kein PSN ist.
pub fn parse_psn(buf: &[u8]) -> Option<(bool, Option<String>)> {
    let (id, len, _) = psn_chunk(buf)?;
    if (id != PSN_INFO_PACKET && id != PSN_DATA_PACKET) || 4 + len > buf.len() {
        return None;
    }
    let mut name = None;
    if id == PSN_INFO_PACKET {
        let data = &buf[4..4 + len];
        let mut i = 0;
        while i + 4 <= data.len() {
            let (sid, slen, _) = psn_chunk(&data[i..])?;
            let body = data.get(i + 4..i + 4 + slen)?;
            if sid == 0x0001 {
                name = Some(clean(&String::from_utf8_lossy(body), 80)).filter(|s| !s.is_empty());
            }
            i += 4 + slen;
        }
    }
    Some((id == PSN_INFO_PACKET, name))
}

// ---------------------------------------------------------------------------
// ONVIF: WS-Discovery (UDP 3702)
// ---------------------------------------------------------------------------

/// WS-Discovery-Probe für ONVIF-Geräte (`types` z. B. „dn:NetworkVideoTransmitter“).
pub fn wsd_probe(types: &str, msg_id: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<e:Envelope xmlns:e=\"http://www.w3.org/2003/05/soap-envelope\" \
xmlns:w=\"http://schemas.xmlsoap.org/ws/2004/08/addressing\" \
xmlns:d=\"http://schemas.xmlsoap.org/ws/2005/04/discovery\" \
xmlns:dn=\"http://www.onvif.org/ver10/network/wsdl\" \
xmlns:tds=\"http://www.onvif.org/ver10/device/wsdl\">\
<e:Header><w:MessageID>uuid:{msg_id}</w:MessageID>\
<w:To e:mustUnderstand=\"true\">urn:schemas-xmlsoap-org:ws:2005:04:discovery</w:To>\
<w:Action e:mustUnderstand=\"true\">http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</w:Action>\
</e:Header><e:Body><d:Probe><d:Types>{types}</d:Types></d:Probe></e:Body></e:Envelope>"
    )
    .into_bytes()
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// ProbeMatch auswerten: ONVIF-Gerät? Name/Modell/Hersteller aus den Scopes.
pub fn parse_wsd(text: &str) -> Option<MoreFinding> {
    if !text.contains("ProbeMatch") {
        return None;
    }
    let types = xml_first(text, "Types").unwrap_or_default();
    let scopes = xml_first(text, "Scopes").unwrap_or_default();
    let xaddrs = xml_first(text, "XAddrs").unwrap_or_default();
    let low = format!("{types} {scopes}").to_ascii_lowercase();
    if !low.contains("onvif") && !low.contains("networkvideotransmitter") {
        return None;
    }
    let mut f = MoreFinding::default();
    f.ev(AvStandard::Onvif, "ONVIF WS-Discovery (UDP 3702)");
    let mut info = PlatformInfo {
        source: "ONVIF WS-Discovery (UDP 3702)".into(),
        ..Default::default()
    };
    let mut kinds = Vec::new();
    for sc in scopes.split_whitespace().take(32) {
        let Some(rest) = sc.strip_prefix("onvif://www.onvif.org/") else {
            continue;
        };
        let (k, v) = rest.split_once('/').unwrap_or((rest, ""));
        let v = clean(&pct_decode(v), 80);
        match k.to_ascii_lowercase().as_str() {
            "name" if info.name.is_empty() => info.name = v,
            "hardware" if info.model.is_empty() => info.model = v,
            "mfr" | "manufacturer" if info.make.is_empty() => info.make = v,
            "type" if !v.is_empty() && kinds.len() < 4 => kinds.push(v),
            "profile" => {
                // „Profile/Streaming“ = Profil S, sonst Buchstabe („Profile/T“, „Profile/Q/Operational“)
                let raw = rest.split('/').nth(1).unwrap_or("").to_ascii_lowercase();
                let label = match raw.as_str() {
                    "streaming" | "s" => Some("Profil S (Video-Streaming)"),
                    "t" => Some("Profil T (Video, H.265, Ereignisse)"),
                    "g" => Some("Profil G (Aufzeichnung)"),
                    "m" => Some("Profil M (Metadaten/Analyse)"),
                    "q" => Some("Profil Q (Schnelleinrichtung)"),
                    "c" => Some("Profil C (Zutrittskontrolle)"),
                    "a" => Some("Profil A (Zutrittsrechte)"),
                    "d" => Some("Profil D (Zutrittsperipherie)"),
                    _ => None,
                };
                if let Some(l) = label {
                    f.var(
                        AvStandard::Onvif,
                        l,
                        format!("WS-Discovery-Scope {}", clean(sc, 80)),
                    );
                }
            }
            _ => {}
        }
    }
    let mut parts = Vec::new();
    if !kinds.is_empty() {
        parts.push(kinds.join(", "));
    }
    if let Some(x) = xaddrs.split_whitespace().next() {
        parts.push(x.to_string());
    }
    f.line("ONVIF", parts.join(" · "));
    f.set_info(info);
    Some(f)
}

// ---------------------------------------------------------------------------
// UPnP/SSDP (UDP 1900)
// ---------------------------------------------------------------------------

pub const SSDP_MSEARCH: &str = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: ssdp:all\r\n\r\n";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SsdpReply {
    pub server: String,
    pub st: String,
    pub location: String,
}

/// SSDP-Antwort (HTTP/1.1 200) oder NOTIFY → Kopfzeilen.
pub fn parse_ssdp(buf: &[u8]) -> Option<SsdpReply> {
    let text = String::from_utf8_lossy(&buf[..buf.len().min(2048)]);
    let mut lines = text.split("\r\n");
    let first = lines.next()?.to_ascii_uppercase();
    if !(first.starts_with("HTTP/1.1 200") || first.starts_with("NOTIFY * HTTP/1.1")) {
        return None;
    }
    let mut r = SsdpReply::default();
    for l in lines {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let v = clean(v, 200);
        match k.trim().to_ascii_uppercase().as_str() {
            "SERVER" => r.server = v,
            "ST" | "NT" => r.st = v,
            "LOCATION" => r.location = v,
            _ => {}
        }
    }
    Some(r)
}

/// Kurzform eines UPnP-Typs: „urn:schemas-upnp-org:device:MediaRenderer:1“ → „MediaRenderer“.
fn upnp_type(st: &str) -> Option<String> {
    let mut it = st.split(':');
    let (_, _, kind, name) = (it.next()?, it.next()?, it.next()?, it.next()?);
    (kind == "device" && !name.is_empty()).then(|| clean(name, 40))
}

fn record_ssdp(f: &mut MoreFinding, r: &SsdpReply, loc: &mut BTreeMap<String, ()>) {
    f.ev(AvStandard::Ssdp, "SSDP (UDP 1900)");
    for e in crate::av::text_hints(&r.server, "SSDP SERVER") {
        if !f.evidence.contains(&e) {
            f.evidence.push(e);
        }
    }
    let mut parts: Vec<String> = f
        .lines
        .iter()
        .find(|l| l.tag == "UPnP")
        .map(|l| l.text.split(" · ").map(str::to_string).collect())
        .unwrap_or_default();
    if parts.is_empty() && !r.server.is_empty() {
        parts.push(clean(&r.server, 80));
    }
    if let Some(t) = upnp_type(&r.st) {
        if !parts.contains(&t) && parts.len() < 5 {
            parts.push(t);
        }
    }
    f.lines.retain(|l| l.tag != "UPnP");
    f.line("UPnP", parts.join(" · "));
    if !r.location.is_empty() && loc.len() < 4 {
        loc.insert(r.location.clone(), ());
    }
}

/// UPnP-Gerätebeschreibung (XML unter LOCATION).
pub fn parse_upnp_description(xml: &str) -> Option<PlatformInfo> {
    let get = |t: &str| xml_first(xml, t).map(|s| clean(&s, 80)).unwrap_or_default();
    let p = PlatformInfo {
        make: get("manufacturer"),
        model: {
            let (n, num) = (get("modelName"), get("modelNumber"));
            if !num.is_empty() && !n.contains(&num) {
                format!("{n} {num}").trim().to_string()
            } else {
                n
            }
        },
        name: get("friendlyName"),
        serial: get("serialNumber"),
        source: "UPnP-Gerätebeschreibung".into(),
        ..Default::default()
    };
    (!(p.make.is_empty() && p.model.is_empty() && p.name.is_empty())).then_some(p)
}

/// LOCATION-URL zerlegen: nur http:// zum antwortenden Host selbst (kein Umweg über Dritte).
pub fn location_target(url: &str, from: IpAddr) -> Option<(u16, String)> {
    let rest = url.strip_prefix("http://")?;
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()?),
        None => (hostport, 80),
    };
    if host.parse::<IpAddr>().ok()? != from || port == 0 {
        return None;
    }
    if path.len() > 256 || path.contains(['\r', '\n', ' ']) {
        return None;
    }
    Some((port, path.to_string()))
}

// ---------------------------------------------------------------------------
// KNXnet/IP (UDP 3671, 224.0.23.12)
// ---------------------------------------------------------------------------

/// SEARCH_REQUEST mit Rückadresse (HPAI). 0.0.0.0:0 = „an den Absender“ (Route-back).
pub fn knx_search(local: Ipv4Addr, port: u16) -> Vec<u8> {
    let mut v = vec![0x06, 0x10, 0x02, 0x01, 0x00, 0x0e, 0x08, 0x01];
    v.extend_from_slice(&local.octets());
    v.extend_from_slice(&port.to_be_bytes());
    v
}

/// SEARCH_RESPONSE (0x0202) bzw. SEARCH_RESPONSE_EXTENDED (0x020C) → (Geräte-IP, Daten).
pub fn parse_knx(buf: &[u8]) -> Option<(Option<Ipv4Addr>, PlatformInfo, String)> {
    if buf.len() < 14 + 54 || buf[0] != 0x06 || buf[1] != 0x10 {
        return None;
    }
    let svc = u16::from_be_bytes([buf[2], buf[3]]);
    if svc != 0x0202 && svc != 0x020c {
        return None;
    }
    let ip = Ipv4Addr::new(buf[8], buf[9], buf[10], buf[11]);
    let dib = &buf[14..];
    if dib[0] < 54 || dib[1] != 0x01 {
        return None;
    }
    let ia = u16::from_be_bytes([dib[4], dib[5]]);
    let serial = &dib[8..14];
    let name = {
        let raw = &dib[24..54];
        let end = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
        clean(&String::from_utf8_lossy(&raw[..end]), 30)
    };
    let p = PlatformInfo {
        name,
        serial: serial.iter().map(|b| format!("{b:02X}")).collect(),
        mac: mac_str(&dib[18..24]),
        source: "KNXnet/IP Search (UDP 3671)".into(),
        ..Default::default()
    };
    let addr = format!("{}.{}.{}", ia >> 12, (ia >> 8) & 0x0f, ia & 0xff);
    let ip = (!ip.is_unspecified()).then_some(ip);
    Some((ip, p, format!("Individualadresse {addr}")))
}

/// Unterstützte Dienstfamilien (DIB 0x02 nach dem Geräte-DIB) einer KNX-Suchantwort →
/// Tunneling/Routing/Secure mit Version.
pub fn knx_variants(buf: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(dev_len) = buf.get(14).map(|x| *x as usize) else {
        return out;
    };
    let mut pos = 14 + dev_len;
    // Antwort kann mehrere DIBs haben (erweiterte Suche): bis zum Familien-DIB laufen
    while let (Some(len), Some(typ)) = (buf.get(pos), buf.get(pos + 1)) {
        let len = *len as usize;
        if len < 2 {
            break;
        }
        if *typ == 0x02 {
            let Some(d) = buf.get(pos + 2..pos + len) else {
                break;
            };
            for pair in d.chunks_exact(2) {
                let (fam, ver) = (pair[0], pair[1]);
                let label = match fam {
                    0x04 => format!("Tunneling (v{ver})"),
                    0x05 => format!("Routing (v{ver})"),
                    0x09 => format!("KNX IP Secure (v{ver})"),
                    0x07 => format!("Fernkonfiguration (v{ver})"),
                    _ => continue,
                };
                out.push((label, format!("KNX-Suchantwort Dienstfamilie 0x{fam:02X}")));
            }
            break;
        }
        pos += len;
    }
    out
}

// ---------------------------------------------------------------------------
// PJLink (TCP/UDP 4352)
// ---------------------------------------------------------------------------

/// Antwort „%2ACKN=00:11:22:33:44:55“ auf die Suche `%2SRCH`.
pub fn parse_pjlink_ackn(buf: &[u8]) -> Option<String> {
    let t = String::from_utf8_lossy(buf);
    let v = t.trim().strip_prefix("%2ACKN=")?;
    let mac: String = v.chars().take(17).collect();
    (mac.len() == 17).then(|| mac.to_ascii_lowercase())
}

/// Antwortzeile „%1NAME=Beamer Saal“ → Wert (ohne ERR-Antworten).
pub fn pjlink_value(line: &str, cmd: &str) -> Option<String> {
    let v = line.trim().strip_prefix(cmd)?.strip_prefix('=')?;
    if v.starts_with("ERR") {
        return None;
    }
    Some(clean(v, 64)).filter(|s| !s.is_empty())
}

async fn read_line(s: &mut tokio::net::TcpStream, wait: Duration) -> Option<String> {
    let mut buf = Vec::new();
    let mut b = [0u8; 256];
    let deadline = tokio::time::Instant::now() + wait;
    while buf.len() < 512 && !buf.contains(&b'\r') {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(left, s.read(&mut b)).await {
            Ok(Ok(n)) if n > 0 => buf.extend_from_slice(&b[..n]),
            _ => break,
        }
    }
    (!buf.is_empty()).then(|| String::from_utf8_lossy(&buf).to_string())
}

async fn tcp_connect(
    ip: IpAddr,
    port: u16,
    iface: Option<&str>,
    wlan: bool,
) -> Option<tokio::net::TcpStream> {
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    }
    .ok()?;
    if let Some(dev) = iface {
        crate::netif::bind_tcp(&sock, dev, ip.is_ipv6()).ok()?;
    }
    let wait = Duration::from_millis(if wlan { 1500 } else { 500 });
    tokio::time::timeout(wait, sock.connect(SocketAddr::new(ip, port)))
        .await
        .ok()?
        .ok()
}

/// Betriebszustand eines PJLink-Geräts (Widget „Projektoren“ der Statusanzeige).
#[derive(Debug, Clone, Default, Serialize)]
pub struct PjStatus {
    /// ok | auth (Passwortschutz) | offline | error
    pub reach: &'static str,
    /// 0 aus, 1 an, 2 kühlt ab, 3 wärmt auf
    pub power: Option<u8>,
    /// Lampenstunden (erste Lampe)
    pub lamp_hours: Option<u32>,
    /// ERST: Lüfter, Lampe, Temperatur, Abdeckung, Filter, Sonstiges (0 ok, 1 Warnung, 2 Fehler)
    pub errors: Option<[u8; 6]>,
    pub input: Option<String>,
}

/// „%1ERST=000100“ → [0,0,0,1,0,0]
pub fn parse_pjlink_erst(v: &str) -> Option<[u8; 6]> {
    let b = v.as_bytes();
    if b.len() < 6 {
        return None;
    }
    let mut out = [0u8; 6];
    for (k, c) in b.iter().take(6).enumerate() {
        out[k] = match c {
            b'0' => 0,
            b'1' => 1,
            b'2' => 2,
            _ => return None,
        };
    }
    Some(out)
}

/// PJLink-Zustand abfragen: POWR, ERST, LAMP, INPT (nur ohne Passwortschutz).
pub async fn pjlink_status(ip: IpAddr) -> PjStatus {
    let mut st = PjStatus {
        reach: "offline",
        ..Default::default()
    };
    let wait = Duration::from_millis(1500);
    let Some(mut s) = tcp_connect(ip, PJLINK_PORT, None, true).await else {
        return st;
    };
    let Some(greet) = read_line(&mut s, wait).await else {
        st.reach = "error";
        return st;
    };
    let g = greet.trim();
    if g.starts_with("PJLINK 1") {
        st.reach = "auth";
        let _ = s.shutdown().await;
        return st;
    }
    if !g.starts_with("PJLINK 0") {
        st.reach = "error";
        return st;
    }
    st.reach = "ok";
    for cmd in ["%1POWR", "%1ERST", "%1LAMP", "%1INPT"] {
        if s.write_all(format!("{cmd} ?\r").as_bytes()).await.is_err() {
            break;
        }
        let Some(resp) = read_line(&mut s, wait).await else {
            break;
        };
        let Some(v) = resp.split('\r').find_map(|l| pjlink_value(l, cmd)) else {
            continue;
        };
        match cmd {
            "%1POWR" => st.power = v.trim().parse::<u8>().ok().filter(|p| *p <= 3),
            "%1ERST" => st.errors = parse_pjlink_erst(v.trim()),
            "%1LAMP" => st.lamp_hours = v.split_whitespace().next().and_then(|h| h.parse().ok()),
            _ => st.input = Some(v),
        }
    }
    let _ = s.shutdown().await;
    st
}

/// PJLink: Begrüßung lesen; ohne Passwortschutz Name, Hersteller, Modell, Klasse abfragen.
async fn probe_pjlink(ip: IpAddr, iface: Option<&str>, wlan: bool) -> Option<MoreFinding> {
    let mut s = tcp_connect(ip, PJLINK_PORT, iface, wlan).await?;
    let wait = Duration::from_millis(if wlan { 1500 } else { 900 });
    let greet = read_line(&mut s, wait).await?;
    let g = greet.trim();
    if !g.starts_with("PJLINK") {
        return None;
    }
    let mut f = MoreFinding::default();
    f.ev(AvStandard::Pjlink, "PJLink-Begrüßung (TCP 4352)");
    let mut info = PlatformInfo {
        source: "PJLink (TCP 4352)".into(),
        ..Default::default()
    };
    let mut parts = Vec::new();
    if g.starts_with("PJLINK 0") {
        for cmd in ["%1NAME", "%1INF1", "%1INF2", "%1CLSS"] {
            if s.write_all(format!("{cmd} ?\r").as_bytes()).await.is_err() {
                break;
            }
            let Some(resp) = read_line(&mut s, wait).await else {
                break;
            };
            let Some(v) = resp.split('\r').find_map(|l| pjlink_value(l, cmd)) else {
                continue;
            };
            match cmd {
                "%1NAME" => info.name = v,
                "%1INF1" => info.make = v,
                "%1INF2" => info.model = v,
                _ => {
                    if v == "1" || v == "2" {
                        f.var(
                            AvStandard::Pjlink,
                            &format!("Class {v}"),
                            "PJLink %1CLSS".into(),
                        );
                    }
                    parts.push(format!("Klasse {v}"))
                }
            }
        }
    } else if g.starts_with("PJLINK 1") {
        parts.push("Passwortschutz aktiv".to_string());
    } else {
        parts.push(clean(g, 40));
    }
    let _ = s.shutdown().await;
    f.line("PJLink", {
        let mut v = vec![[info.make.as_str(), info.model.as_str()]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" ")];
        v.extend(parts);
        v.retain(|x| !x.is_empty());
        if v.is_empty() {
            "Projektor/Display".into()
        } else {
            v.join(" · ")
        }
    });
    f.set_info(info);
    Some(f)
}

// ---------------------------------------------------------------------------
// VISCA over IP (UDP 52381)
// ---------------------------------------------------------------------------

/// CAM_VersionInq (81 09 00 02 FF) mit VISCA-over-IP-Kopf (Abfrage 0x0110).
pub fn visca_version_inq(seq: u32) -> Vec<u8> {
    let mut v = vec![0x01, 0x10, 0x00, 0x05];
    v.extend_from_slice(&seq.to_be_bytes());
    v.extend_from_slice(&[0x81, 0x09, 0x00, 0x02, 0xff]);
    v
}

/// Antwort → (Hersteller-ID, Modell-ID, ROM-Version); `Some(None)` = VISCA-Gerät ohne Daten.
pub fn parse_visca(buf: &[u8]) -> Option<Option<(u16, u16, u16)>> {
    let p = if buf.len() >= 9 && buf[0] == 0x01 && buf[1] == 0x11 {
        &buf[8..]
    } else if buf.first().map(|b| b & 0xf0 == 0x90).unwrap_or(false) {
        buf
    } else {
        return None;
    };
    if p.len() < 3 || p[0] & 0xf0 != 0x90 || *p.last()? != 0xff {
        return None;
    }
    if p[1] == 0x50 && p.len() >= 9 {
        let w = |i: usize| u16::from_be_bytes([p[i], p[i + 1]]);
        return Some(Some((w(2), w(4), w(6))));
    }
    // ACK (4x), Fehler (6x) – ebenfalls ein VISCA-Gerät
    matches!(p[1] & 0xf0, 0x40 | 0x60).then_some(None)
}

async fn probe_visca(ip: IpAddr, iface: Option<&str>, wlan: bool) -> Option<MoreFinding> {
    let s = udp_socket(iface, 0, false).ok()?;
    let mut buf = [0u8; 64];
    let wait = Duration::from_millis(if wlan { 1500 } else { 600 });
    for seq in 1..=2u32 {
        let _ = s
            .send_to(&visca_version_inq(seq), SocketAddr::new(ip, VISCA_PORT))
            .await;
        if let Ok(Ok((n, from))) = tokio::time::timeout(wait, s.recv_from(&mut buf)).await {
            if from.ip() != ip {
                continue;
            }
            let r = parse_visca(&buf[..n])?;
            let mut f = MoreFinding::default();
            f.ev(AvStandard::Visca, "VISCA over IP (UDP 52381)");
            match r {
                Some((vendor, model, rom)) => {
                    let make = match vendor {
                        0x0001 => "Sony".to_string(),
                        _ => String::new(),
                    };
                    f.line(
                        "VISCA",
                        format!("Hersteller-ID 0x{vendor:04X} · Modell-ID 0x{model:04X} · ROM 0x{rom:04X}"),
                    );
                    f.set_info(PlatformInfo {
                        make,
                        model: format!("VISCA 0x{model:04X}"),
                        firmware: format!("ROM 0x{rom:04X}"),
                        source: "VISCA over IP (UDP 52381)".into(),
                        ..Default::default()
                    });
                }
                None => f.line("VISCA", "PTZ-Kamera (antwortet auf VISCA)".into()),
            }
            return Some(f);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Ember+ (S101-Rahmen, TCP 9000)
// ---------------------------------------------------------------------------

/// CRC-CCITT (reflektiert, Polynom 0x8408, Start 0xFFFF, Ergebnis invertiert) wie in libember.
pub fn s101_crc(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xffff;
    for b in data {
        crc ^= *b as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0x8408
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// S101-Rahmen: 0xFE, Nutzdaten (Bytes ≥ 0xF8 maskiert), CRC (LE, maskiert), 0xFF.
pub fn s101_frame(payload: &[u8]) -> Vec<u8> {
    let crc = s101_crc(payload);
    let mut out = vec![0xfe];
    for b in payload.iter().chain(crc.to_le_bytes().iter()) {
        if *b >= 0xf8 {
            out.push(0xfd);
            out.push(b ^ 0x20);
        } else {
            out.push(*b);
        }
    }
    out.push(0xff);
    out
}

/// Keep-Alive-Anfrage: Slot 0, Nachricht 0x0E (EmBER), Kommando 0x01, Version 0x01.
pub fn ember_keepalive() -> Vec<u8> {
    s101_frame(&[0x00, 0x0e, 0x01, 0x01])
}

/// Antwort ist ein S101-Rahmen mit Nachrichtentyp EmBER (0x0E).
pub fn is_s101(buf: &[u8]) -> bool {
    buf.len() >= 4 && buf[0] == 0xfe && buf[2] == 0x0e
}

async fn probe_ember(ip: IpAddr, iface: Option<&str>, wlan: bool) -> Option<MoreFinding> {
    let mut s = tcp_connect(ip, EMBER_PORT, iface, wlan).await?;
    let wait = Duration::from_millis(if wlan { 1500 } else { 800 });
    tokio::time::timeout(wait, s.write_all(&ember_keepalive()))
        .await
        .ok()?
        .ok()?;
    let mut buf = [0u8; 64];
    let n = match tokio::time::timeout(wait, s.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => n,
        _ => return None,
    };
    let _ = s.shutdown().await;
    if !is_s101(&buf[..n]) {
        return None;
    }
    let mut f = MoreFinding::default();
    f.ev(AvStandard::EmberPlus, "Ember+ S101 (TCP 9000)");
    f.line(
        "Ember+",
        "Provider antwortet auf Keep-Alive (TCP 9000)".into(),
    );
    Some(f)
}

// ---------------------------------------------------------------------------
// Sockets
// ---------------------------------------------------------------------------

fn udp_socket(
    iface: Option<&str>,
    port: u16,
    broadcast: bool,
) -> anyhow::Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    if port != 0 {
        s.set_reuse_address(true)?;
        crate::netif::reuse_port(&s);
    }
    if broadcast {
        s.set_broadcast(true)?;
    }
    if let Some(dev) = iface {
        crate::netif::bind_socket(&s, dev, false, false)?;
    }
    if let Some(a) = crate::av::iface_v4(iface) {
        s.set_multicast_if_v4(&a)?;
    }
    s.set_multicast_ttl_v4(4)?;
    let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, port).into();
    s.bind(&bind.into())?;
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

/// KNX-Suche je eigenem Netz mit passender Rückadresse.
async fn send_knx(s: &tokio::net::UdpSocket, iface: Option<&str>) {
    let port = s.local_addr().map(|a| a.port()).unwrap_or(0);
    let dst = SocketAddr::from((KNX_GROUP, KNX_PORT));
    let locals = crate::av::mcast_locals(iface);
    if locals.is_empty() || locals.iter().all(|a| a.is_unspecified()) {
        let _ = s.send_to(&knx_search(Ipv4Addr::UNSPECIFIED, 0), dst).await;
        return;
    }
    for a in locals {
        if iface.is_none() {
            let _ = socket2::SockRef::from(s).set_multicast_if_v4(&a);
        }
        let _ = s.send_to(&knx_search(a, port), dst).await;
    }
}

async fn send_to_all(s: &tokio::net::UdpSocket, msg: &[u8], to: &[Ipv4Addr], port: u16) {
    for (i, a) in to.iter().enumerate() {
        let _ = s.send_to(msg, SocketAddr::from((*a, port))).await;
        if i % 64 == 63 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

// ---------------------------------------------------------------------------
// Discovery: Multicast/Broadcast-Phase (parallel zum TCP-Scan)
// ---------------------------------------------------------------------------

/// Lauscht `dur` lang auf PTP und PSN und sendet einmalige Suchanfragen (WS-Discovery,
/// SSDP, KNXnet/IP, PJLink `%2SRCH` an `bcast_to`). Fehler einzelner Proben (Port belegt,
/// fehlende Rechte für Port 319/320) werden still übergangen.
pub async fn multicast_probe(
    iface: Option<String>,
    dur: Duration,
    bcast_to: Vec<Ipv4Addr>,
) -> HashMap<IpAddr, MoreFinding> {
    use crate::av::mcast_listener;
    let ifr = iface.as_deref();
    let ptp_ev = mcast_listener(PTP_EVENT_PORT, PTP_GROUP, ifr).ok();
    let ptp_gen = mcast_listener(PTP_GENERAL_PORT, PTP_GROUP, ifr).ok();
    let psn = mcast_listener(PSN_PORT, PSN_GROUP, ifr).ok();
    let wsd = udp_socket(ifr, 0, false).ok();
    let ssdp = udp_socket(ifr, 0, false).ok();
    let knx = udp_socket(ifr, 0, false).ok();
    let pj = udp_socket(ifr, PJLINK_PORT, true)
        .or_else(|_| udp_socket(ifr, 0, true))
        .ok();
    let own = crate::av::local_v4_addrs();
    let mid = format!(
        "{:08x}-1c2d-4e5f-8a9b-{:012x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64 & 0xffff_ffff_ffff)
            .unwrap_or(0)
    );
    let probes = [
        wsd_probe("dn:NetworkVideoTransmitter", &mid),
        wsd_probe("tds:Device", &format!("{mid}1")),
    ];
    let send_all = |first: bool| {
        let (wsd, ssdp, knx, pj, probes, bcast_to) = (&wsd, &ssdp, &knx, &pj, &probes, &bcast_to);
        async move {
            if let Some(s) = wsd {
                for p in probes.iter() {
                    crate::av::send_mdns(s, p, (UPNP_GROUP, WSD_PORT).into(), ifr).await;
                }
            }
            if let Some(s) = ssdp {
                crate::av::send_mdns(
                    s,
                    SSDP_MSEARCH.as_bytes(),
                    (UPNP_GROUP, SSDP_PORT).into(),
                    ifr,
                )
                .await;
            }
            if let Some(s) = knx {
                send_knx(s, ifr).await;
            }
            if let (Some(s), true) = (pj, first) {
                send_to_all(s, b"%2SRCH\r", bcast_to, PJLINK_PORT).await;
            }
        }
    };
    send_all(true).await;
    let mut found: HashMap<IpAddr, MoreFinding> = HashMap::new();
    let mut locations: HashMap<IpAddr, BTreeMap<String, ()>> = HashMap::new();
    let deadline = tokio::time::Instant::now() + dur;
    let mut resent = false;
    let (mut b1, mut b2, mut b3) = (vec![0u8; 1500], vec![0u8; 1500], vec![0u8; 1500]);
    let (mut b4, mut b5, mut b6, mut b7) = (
        vec![0u8; 9000],
        vec![0u8; 2048],
        vec![0u8; 1024],
        vec![0u8; 256],
    );
    macro_rules! recv {
        ($s:expr, $b:expr) => {
            async {
                match &$s {
                    Some(s) => s.recv_from(&mut $b).await,
                    None => std::future::pending().await,
                }
            }
        };
    }
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() || found.len() > 2048 {
            break;
        }
        if !resent && left < dur / 2 {
            resent = true;
            send_all(false).await;
        }
        let tick = left.min(Duration::from_millis(250));
        tokio::select! {
            r = recv!(ptp_ev, b1) => if let Ok((n, from)) = r {
                if let Some(m) = parse_ptp(&b1[..n]) { record_ptp(found.entry(from.ip()).or_default(), &m); }
            },
            r = recv!(ptp_gen, b2) => if let Ok((n, from)) = r {
                if let Some(m) = parse_ptp(&b2[..n]) { record_ptp(found.entry(from.ip()).or_default(), &m); }
            },
            r = recv!(psn, b3) => if let Ok((n, from)) = r {
                if let Some((_, name)) = parse_psn(&b3[..n]) {
                    let f = found.entry(from.ip()).or_default();
                    f.ev(AvStandard::Psn, "PosiStageNet (UDP 56565)");
                    if let Some(nm) = name {
                        f.lines.retain(|l| l.tag != "PSN");
                        f.line("PSN", format!("Server „{nm}“"));
                        f.set_info(PlatformInfo { name: nm, ..Default::default() });
                    } else if !f.lines.iter().any(|l| l.tag == "PSN") {
                        f.line("PSN", "Tracking-Daten (Multicast 236.10.10.10)".into());
                    }
                }
            },
            r = recv!(wsd, b4) => if let Ok((n, from)) = r {
                if let Some(x) = parse_wsd(&String::from_utf8_lossy(&b4[..n])) {
                    found.entry(from.ip()).or_default().merge(x);
                }
            },
            r = recv!(ssdp, b5) => if let Ok((n, from)) = r {
                if !own.contains(&from.ip()) {
                    if let Some(x) = parse_ssdp(&b5[..n]) {
                        let loc = locations.entry(from.ip()).or_default();
                        record_ssdp(found.entry(from.ip()).or_default(), &x, loc);
                    }
                }
            },
            r = recv!(knx, b6) => if let Ok((n, from)) = r {
                if let Some((ip, info, extra)) = parse_knx(&b6[..n]) {
                    let ip = ip.map(IpAddr::V4).unwrap_or(from.ip());
                    let f = found.entry(ip).or_default();
                    f.ev(AvStandard::Knx, "KNXnet/IP Search (UDP 3671)");
                    let mut t = vec![info.name.clone(), extra, format!("Seriennr. {}", info.serial)];
                    t.retain(|x| !x.is_empty());
                    f.line("KNX", t.join(" · "));
                    f.set_info(info);
                    for (label, why) in knx_variants(&b6[..n]) {
                        f.var(AvStandard::Knx, &label, why);
                    }
                }
            },
            r = recv!(pj, b7) => if let Ok((n, from)) = r {
                if !own.contains(&from.ip()) {
                    if let Some(mac) = parse_pjlink_ackn(&b7[..n]) {
                        let f = found.entry(from.ip()).or_default();
                        f.ev(AvStandard::Pjlink, "PJLink-Suche (UDP 4352)");
                        // Suche %2SRCH gibt es erst ab Class 2
                        f.var(AvStandard::Pjlink, "Class 2", "Antwort auf PJLink-Suche %2SRCH".into());
                        f.set_info(PlatformInfo { mac, ..Default::default() });
                    }
                }
            },
            _ = tokio::time::sleep(tick) => {}
        }
    }
    // UPnP-Gerätebeschreibungen der antwortenden Hosts (max. 64, nur am Host selbst)
    let mut tasks = Vec::new();
    for (ip, locs) in locations.into_iter().take(64) {
        let Some((port, path)) = locs.keys().find_map(|u| location_target(u, ip)) else {
            continue;
        };
        let iface = iface.clone();
        tasks.push(tokio::spawn(async move {
            let xml = crate::av::http_get(ip, port, &path, iface.as_deref()).await?;
            Some((ip, parse_upnp_description(&xml)?))
        }));
    }
    for t in tasks {
        if let Ok(Some((ip, p))) = t.await {
            let f = found.entry(ip).or_default();
            for e in crate::av::text_hints(
                &format!("{} {} {}", p.make, p.model, p.name),
                "UPnP-Beschreibung",
            ) {
                if !f.evidence.contains(&e) {
                    f.evidence.push(e);
                }
            }
            f.set_info(p);
        }
    }
    for f in found.values_mut() {
        f.evidence.sort();
    }
    found
}

// ---------------------------------------------------------------------------
// Discovery: Abfragen je Host (PJLink, VISCA, Ember+)
// ---------------------------------------------------------------------------

pub async fn active_probe(
    targets: Vec<IpAddr>,
    iface: Option<String>,
) -> HashMap<IpAddr, MoreFinding> {
    let sem = Arc::new(tokio::sync::Semaphore::new(128));
    let nets = Arc::new(crate::netif::v4_nets());
    let mut tasks = Vec::new();
    for ip in targets.into_iter().take(1024) {
        let (sem, iface, nets) = (sem.clone(), iface.clone(), nets.clone());
        tasks.push(tokio::spawn(async move {
            let _p = sem.acquire().await.ok()?;
            let ifr = iface.as_deref();
            let wlan = crate::netif::via_wireless(ip, ifr, &nets);
            let (pj, vi, em) = tokio::join!(
                probe_pjlink(ip, ifr, wlan),
                probe_visca(ip, ifr, wlan),
                probe_ember(ip, ifr, wlan)
            );
            let mut f = MoreFinding::default();
            let mut any = false;
            for x in [pj, vi, em].into_iter().flatten() {
                f.merge(x);
                any = true;
            }
            any.then_some((ip, f))
        }));
    }
    let mut out = HashMap::new();
    for t in tasks {
        if let Ok(Some((ip, f))) = t.await {
            out.insert(ip, f);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// LLDP über die LLDP-MIB der Switches (SNMP, IEEE 802.1AB)
// ---------------------------------------------------------------------------

const LLDP_REM_MANADDR_IFSUBTYPE: &str = "1.0.8802.1.1.2.1.4.2.1.3";
const LLDP_REM_SYSNAME: &str = "1.0.8802.1.1.2.1.4.1.1.9";
const LLDP_REM_SYSDESC: &str = "1.0.8802.1.1.2.1.4.1.1.10";
const LLDP_LOC_PORTDESC: &str = "1.0.8802.1.1.2.1.3.7.1.4";

/// Index „timeMark.localPort.remIndex.1.4.a.b.c.d“ → ((timeMark, Port, remIndex), IPv4).
pub fn lldp_manaddr_index(suffix: &str) -> Option<((u32, u32, u32), Ipv4Addr)> {
    let n: Vec<u32> = suffix
        .split('.')
        .map(|x| x.parse().ok())
        .collect::<Option<Vec<_>>>()?;
    if n.len() != 9 || n[3] != 1 || n[4] != 4 || n[5..].iter().any(|x| *x > 255) {
        return None;
    }
    Some((
        (n[0], n[1], n[2]),
        Ipv4Addr::new(n[5] as u8, n[6] as u8, n[7] as u8, n[8] as u8),
    ))
}

fn row3(suffix: &str) -> Option<(u32, u32, u32)> {
    let n: Vec<u32> = suffix
        .split('.')
        .map(|x| x.parse().ok())
        .collect::<Option<Vec<_>>>()?;
    (n.len() == 3).then(|| (n[0], n[1], n[2]))
}

async fn lldp_of_switch(
    ip: IpAddr,
    creds: crate::snmp::Credentials,
    port: u16,
    iface: Option<String>,
    sw_name: String,
) -> Option<(IpAddr, Vec<(Ipv4Addr, MoreFinding)>)> {
    let target = SocketAddr::new(ip, port);
    let opts = crate::snmp::ClientOpts {
        timeout: Duration::from_millis(1200),
        retries: 0,
        iface,
    };
    let man = crate::snmp::walk_bulk(target, &creds, LLDP_REM_MANADDR_IFSUBTYPE, 256, &opts)
        .await
        .ok()?;
    let sysname = crate::snmp::walk_bulk(target, &creds, LLDP_REM_SYSNAME, 256, &opts)
        .await
        .unwrap_or_default();
    let sysdesc = crate::snmp::walk_bulk(target, &creds, LLDP_REM_SYSDESC, 256, &opts)
        .await
        .unwrap_or_default();
    if man.is_empty() && sysname.is_empty() {
        return None;
    }
    let ports = crate::snmp::walk_bulk(target, &creds, LLDP_LOC_PORTDESC, 128, &opts)
        .await
        .unwrap_or_default();
    let col = |list: &[crate::snmp::VarBind], root: &str| -> HashMap<(u32, u32, u32), String> {
        list.iter()
            .filter_map(|(oid, v)| {
                let k = row3(oid.strip_prefix(root)?.strip_prefix('.')?)?;
                Some((k, clean(&v.to_text(), 200)))
            })
            .collect()
    };
    let names = col(&sysname, LLDP_REM_SYSNAME);
    let descs = col(&sysdesc, LLDP_REM_SYSDESC);
    let pdesc: HashMap<u32, String> = ports
        .iter()
        .filter_map(|(oid, v)| {
            let p = oid
                .strip_prefix(LLDP_LOC_PORTDESC)?
                .strip_prefix('.')?
                .parse()
                .ok()?;
            Some((p, clean(&v.to_text(), 40)))
        })
        .collect();
    let sw = if sw_name.is_empty() {
        ip.to_string()
    } else {
        sw_name
    };
    let mut out = Vec::new();
    for (oid, _) in &man {
        let Some(sfx) = oid
            .strip_prefix(LLDP_REM_MANADDR_IFSUBTYPE)
            .and_then(|s| s.strip_prefix('.'))
        else {
            continue;
        };
        let Some((row, nip)) = lldp_manaddr_index(sfx) else {
            continue;
        };
        let port = pdesc
            .get(&row.1)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| row.1.to_string());
        let mut f = MoreFinding::default();
        f.ev(AvStandard::Lldp, &format!("LLDP-Nachbar von {sw}"));
        let name = names.get(&row).cloned().unwrap_or_default();
        let desc = descs.get(&row).cloned().unwrap_or_default();
        for e in crate::av::text_hints(&desc, "LLDP-Systembeschreibung") {
            f.evidence.push(e);
        }
        let mut t = vec![name.clone(), desc.chars().take(80).collect::<String>()];
        t.push(format!("an {sw} Port {port}"));
        t.retain(|x| !x.is_empty());
        f.line("LLDP", t.join(" · "));
        f.set_info(PlatformInfo {
            name,
            source: "LLDP (LLDP-MIB des Switches)".into(),
            ..Default::default()
        });
        out.push((nip, f));
    }
    Some((ip, out))
}

/// LLDP-Nachbarn aller per SNMP erreichten Hosts (max. 32 Switches parallel). Liefert die
/// Nachbarn (Management-Adresse IPv4) und die Switches, die eine LLDP-MIB haben.
pub async fn lldp_neighbors(
    hosts: Vec<(IpAddr, crate::snmp::Credentials, String)>,
    port: u16,
    iface: Option<String>,
) -> HashMap<IpAddr, MoreFinding> {
    let mut tasks = Vec::new();
    for (ip, creds, name) in hosts.into_iter().take(32) {
        let iface = iface.clone();
        tasks.push(tokio::spawn(lldp_of_switch(ip, creds, port, iface, name)));
    }
    let mut out: HashMap<IpAddr, MoreFinding> = HashMap::new();
    let mut seen: HashSet<(IpAddr, IpAddr)> = HashSet::new();
    for t in tasks {
        let Ok(Some((sw, list))) = t.await else {
            continue;
        };
        out.entry(sw)
            .or_default()
            .ev(AvStandard::Lldp, "LLDP-MIB (SNMP)");
        for (nip, f) in list {
            let nip = IpAddr::V4(nip);
            if nip == sw || !seen.insert((sw, nip)) {
                continue;
            }
            out.entry(nip).or_default().merge(f);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_first_ignores_prefix_and_case() {
        let x = "<?xml?><s:Envelope><d:Types>dn:NetworkVideoTransmitter</d:Types><a:XAddrs>http://10.0.0.5/onvif/device_service</a:XAddrs></s:Envelope>";
        assert_eq!(
            xml_first(x, "types").as_deref(),
            Some("dn:NetworkVideoTransmitter")
        );
        assert_eq!(
            xml_first(x, "XAddrs").as_deref(),
            Some("http://10.0.0.5/onvif/device_service")
        );
        assert_eq!(xml_first("<a>x &amp; y</a>", "a").as_deref(), Some("x & y"));
        assert!(xml_first(x, "Scopes").is_none());
    }

    fn ptp_announce(gm_same: bool) -> Vec<u8> {
        let mut b = vec![0u8; 64];
        b[0] = 0x0b;
        b[1] = 0x02;
        b[2..4].copy_from_slice(&64u16.to_be_bytes());
        b[4] = 127;
        let id = [0x00, 0x1d, 0xc1, 0xff, 0xfe, 0x12, 0x34, 0x56];
        b[20..28].copy_from_slice(&id);
        b[47] = 128;
        b[48] = 6;
        b[52] = 127;
        if gm_same {
            b[53..61].copy_from_slice(&id);
        } else {
            b[53..61].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        }
        b
    }

    #[test]
    fn ptp_announce_and_grandmaster() {
        let m = parse_ptp(&ptp_announce(true)).unwrap();
        assert_eq!(m.kind, 0x0b);
        assert_eq!(m.domain, 127);
        let a = m.announce.clone().unwrap();
        assert_eq!((a.priority1, a.clock_class, a.priority2), (128, 6, 127));
        assert_eq!(clock_oui(&m.clock_id).as_deref(), Some("00:1d:c1"));
        let mut f = MoreFinding::default();
        record_ptp(&mut f, &m);
        assert_eq!(f.evidence[0].standard, AvStandard::Ptp);
        assert!(f.lines[0].text.starts_with("Grandmaster · Domain 127"));
        assert!(f.lines[0].text.contains("Audinate"));
        // Delay_Req eines Followers
        let mut d = ptp_announce(false);
        d[0] = 0x01;
        d[2..4].copy_from_slice(&44u16.to_be_bytes());
        let m = parse_ptp(&d).unwrap();
        assert!(m.announce.is_none());
        record_ptp(&mut f, &m);
        assert!(f.lines.iter().any(|l| l.text.starts_with("Follower")));
        // PTPv1 / zu kurz
        let mut v1 = ptp_announce(true);
        v1[1] = 1;
        assert!(parse_ptp(&v1).is_none());
        assert!(parse_ptp(&[0u8; 20]).is_none());
    }

    fn psn_chunk_bytes(id: u16, data: &[u8], sub: bool) -> Vec<u8> {
        let h = id as u32 | ((data.len() as u32) << 16) | if sub { 1 << 31 } else { 0 };
        let mut v = h.to_le_bytes().to_vec();
        v.extend_from_slice(data);
        v
    }

    #[test]
    fn psn_info_packet_name() {
        let mut inner = psn_chunk_bytes(0x0000, &[0u8; 12], false);
        inner.extend(psn_chunk_bytes(0x0001, b"Tracker-1", false));
        let pkt = psn_chunk_bytes(PSN_INFO_PACKET, &inner, true);
        assert_eq!(parse_psn(&pkt), Some((true, Some("Tracker-1".into()))));
        let data = psn_chunk_bytes(PSN_DATA_PACKET, &[0u8; 16], true);
        assert_eq!(parse_psn(&data), Some((false, None)));
        assert!(parse_psn(b"hello world").is_none());
    }

    #[test]
    fn wsd_probe_match() {
        assert!(
            String::from_utf8(wsd_probe("dn:NetworkVideoTransmitter", "x"))
                .unwrap()
                .contains("<d:Types>dn:NetworkVideoTransmitter</d:Types>")
        );
        let resp = "<SOAP-ENV:Envelope><SOAP-ENV:Body><d:ProbeMatches><d:ProbeMatch>\
<d:Types>dn:NetworkVideoTransmitter tds:Device</d:Types>\
<d:Scopes>onvif://www.onvif.org/type/video_encoder onvif://www.onvif.org/type/ptz onvif://www.onvif.org/hardware/SRG-X400 onvif://www.onvif.org/name/Kamera%20Saal onvif://www.onvif.org/mfr/Sony</d:Scopes>\
<d:XAddrs>http://10.0.0.9/onvif/device_service</d:XAddrs></d:ProbeMatch></d:ProbeMatches></SOAP-ENV:Body></SOAP-ENV:Envelope>";
        let f = parse_wsd(resp).unwrap();
        assert_eq!(f.evidence[0].standard, AvStandard::Onvif);
        let i = f.info().unwrap();
        assert_eq!(
            (i.make.as_str(), i.model.as_str(), i.name.as_str()),
            ("Sony", "SRG-X400", "Kamera Saal")
        );
        assert!(f.lines[0].text.contains("video_encoder, ptz"));
        // Windows-WSD ohne ONVIF
        assert!(parse_wsd(
            "<d:ProbeMatch><d:Types>wsdp:Device pub:Computer</d:Types></d:ProbeMatch>"
        )
        .is_none());
    }

    #[test]
    fn ssdp_and_upnp_description() {
        let r = parse_ssdp(b"HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: http://10.0.0.7:49152/desc.xml\r\nSERVER: Linux/4.9 UPnP/1.0 DLNADOC/1.50\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\nUSN: uuid:x\r\n\r\n").unwrap();
        assert_eq!(r.location, "http://10.0.0.7:49152/desc.xml");
        let mut f = MoreFinding::default();
        let mut loc = BTreeMap::new();
        record_ssdp(&mut f, &r, &mut loc);
        assert!(f.evidence.iter().any(|e| e.standard == AvStandard::Ssdp));
        assert!(f.lines[0].text.contains("MediaRenderer"));
        let ip: IpAddr = "10.0.0.7".parse().unwrap();
        assert_eq!(
            location_target(&r.location, ip),
            Some((49152, "/desc.xml".into()))
        );
        // fremder Host oder https wird nicht abgefragt
        assert!(location_target("http://10.0.0.8/d.xml", ip).is_none());
        assert!(location_target("https://10.0.0.7/d.xml", ip).is_none());
        let d = parse_upnp_description("<root><device><friendlyName>Display Foyer</friendlyName><manufacturer>Samsung</manufacturer><modelName>QM55B</modelName><serialNumber>ABC</serialNumber></device></root>").unwrap();
        assert_eq!(
            (d.make.as_str(), d.model.as_str(), d.name.as_str()),
            ("Samsung", "QM55B", "Display Foyer")
        );
        assert!(parse_ssdp(b"GET / HTTP/1.1\r\n\r\n").is_none());
    }

    #[test]
    fn knx_search_and_response() {
        let q = knx_search(Ipv4Addr::new(10, 0, 0, 2), 40000);
        assert_eq!(q.len(), 14);
        assert_eq!(&q[..6], &[0x06, 0x10, 0x02, 0x01, 0x00, 0x0e]);
        assert_eq!(&q[8..14], &[10, 0, 0, 2, 0x9c, 0x40]);
        let mut r = vec![
            0x06, 0x10, 0x02, 0x02, 0x00, 0x4e, 0x08, 0x01, 10, 0, 0, 30, 0x0e, 0x57,
        ];
        let mut dib = vec![0x36, 0x01, 0x20, 0x00, 0x11, 0x05, 0x00, 0x00];
        dib.extend_from_slice(&[0x00, 0xc5, 0x01, 0x02, 0x03, 0x04]); // Seriennr.
        dib.extend_from_slice(&[224, 0, 23, 12]);
        dib.extend_from_slice(&[0x00, 0x24, 0x6d, 0x01, 0x02, 0x03]); // MAC
        let mut name = b"KNX IP Router".to_vec();
        name.resize(30, 0);
        dib.extend_from_slice(&name);
        r.extend_from_slice(&dib);
        r.extend_from_slice(&[0x08, 0x02, 0x02, 0x01, 0x03, 0x01, 0x04, 0x01]);
        let (ip, p, extra) = parse_knx(&r).unwrap();
        assert_eq!(ip, Some(Ipv4Addr::new(10, 0, 0, 30)));
        assert_eq!(p.name, "KNX IP Router");
        assert_eq!(p.mac, "00:24:6d:01:02:03");
        assert_eq!(p.serial, "00C501020304");
        assert_eq!(extra, "Individualadresse 1.1.5");
        assert!(parse_knx(&r[..40]).is_none());
        let v: Vec<String> = knx_variants(&r).into_iter().map(|x| x.0).collect();
        assert_eq!(v, vec!["Tunneling (v1)"]);
    }

    #[test]
    fn knx_routing_and_secure_variants() {
        let mut r = vec![0u8; 14];
        let mut dib = vec![0x36, 0x01];
        dib.resize(0x36, 0);
        r.extend_from_slice(&dib);
        r.extend_from_slice(&[0x0a, 0x02, 0x02, 0x02, 0x04, 0x02, 0x05, 0x02, 0x09, 0x01]);
        let v: Vec<String> = knx_variants(&r).into_iter().map(|x| x.0).collect();
        assert_eq!(
            v,
            vec!["Tunneling (v2)", "Routing (v2)", "KNX IP Secure (v1)"]
        );
        assert!(knx_variants(&r[..20]).is_empty());
    }

    #[test]
    fn ptp_profile_guess() {
        assert_eq!(
            ptp_profile(Some(127), Some(-3), Some(-2), 0).unwrap().0,
            "SMPTE ST 2059-2"
        );
        assert_eq!(
            ptp_profile(Some(0), Some(-3), Some(-2), 0).unwrap().0,
            "SMPTE ST 2059-2"
        );
        assert_eq!(
            ptp_profile(Some(0), Some(-3), Some(1), 0).unwrap().0,
            "AES67-Medienprofil"
        );
        assert_eq!(
            ptp_profile(Some(0), Some(0), Some(1), 0).unwrap().0,
            "IEEE 1588 Default-Profil"
        );
        assert_eq!(
            ptp_profile(Some(0), None, None, 1).unwrap().0,
            "IEEE 802.1AS (gPTP)"
        );
        assert!(ptp_profile(Some(0), None, None, 0).is_none());
        // aus Nachrichten: Announce Domain 127 → ST 2059-2, PTPv2.1
        let mut b = ptp_announce(true);
        b[1] = 0x12;
        b[33] = (-2i8) as u8;
        let m = parse_ptp(&b).unwrap();
        assert_eq!((m.minor, m.log_interval), (1, -2));
        let mut f = MoreFinding::default();
        record_ptp(&mut f, &m);
        let l: Vec<&str> = f.variants.iter().map(|v| v.label.as_str()).collect();
        assert_eq!(l, vec!["SMPTE ST 2059-2", "PTPv2.1 (IEEE 1588-2019)"]);
    }

    #[test]
    fn onvif_profiles_from_scopes() {
        let resp = "<d:ProbeMatch><d:Types>dn:NetworkVideoTransmitter</d:Types>\
<d:Scopes>onvif://www.onvif.org/Profile/Streaming onvif://www.onvif.org/Profile/T onvif://www.onvif.org/Profile/G onvif://www.onvif.org/Profile/Q/Operational</d:Scopes>\
</d:ProbeMatch>";
        let f = parse_wsd(resp).unwrap();
        let l: Vec<&str> = f.variants.iter().map(|v| v.label.as_str()).collect();
        assert_eq!(
            l,
            vec![
                "Profil S (Video-Streaming)",
                "Profil T (Video, H.265, Ereignisse)",
                "Profil G (Aufzeichnung)",
                "Profil Q (Schnelleinrichtung)"
            ]
        );
    }

    #[test]
    fn pjlink_values() {
        assert_eq!(
            pjlink_value("%1NAME=Beamer Saal", "%1NAME").as_deref(),
            Some("Beamer Saal")
        );
        assert_eq!(pjlink_value("%1INF1=ERR1", "%1INF1"), None);
        assert_eq!(pjlink_value("%1INF2=EB-L1500U", "%1NAME"), None);
        assert_eq!(
            parse_pjlink_ackn(b"%2ACKN=00:11:22:AA:BB:CC\r").as_deref(),
            Some("00:11:22:aa:bb:cc")
        );
        assert!(parse_pjlink_ackn(b"%2SRCH\r").is_none());
    }

    #[tokio::test]
    async fn pjlink_probe_against_fake_projector() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            s.write_all(b"PJLINK 0\r").await.unwrap();
            let mut b = [0u8; 64];
            loop {
                let n = match s.read(&mut b).await {
                    Ok(n) if n > 0 => n,
                    _ => break,
                };
                let q = String::from_utf8_lossy(&b[..n]).to_string();
                let a = match &q[..6] {
                    "%1NAME" => "%1NAME=Beamer Saal\r",
                    "%1INF1" => "%1INF1=EPSON\r",
                    "%1INF2" => "%1INF2=EB-L1500U\r",
                    _ => "%1CLSS=2\r",
                };
                s.write_all(a.as_bytes()).await.unwrap();
            }
        });
        // Testport statt 4352: Probe direkt über die Hilfsfunktionen
        let mut s = tcp_connect("127.0.0.1".parse().unwrap(), port, None, false)
            .await
            .unwrap();
        assert_eq!(
            read_line(&mut s, Duration::from_millis(500))
                .await
                .unwrap()
                .trim(),
            "PJLINK 0"
        );
        s.write_all(b"%1INF2 ?\r").await.unwrap();
        let r = read_line(&mut s, Duration::from_millis(500)).await.unwrap();
        assert_eq!(
            pjlink_value(r.trim(), "%1INF2").as_deref(),
            Some("EB-L1500U")
        );
    }

    #[test]
    fn visca_version_reply() {
        let q = visca_version_inq(7);
        assert_eq!(
            q,
            vec![0x01, 0x10, 0x00, 0x05, 0, 0, 0, 7, 0x81, 0x09, 0x00, 0x02, 0xff]
        );
        let mut r = vec![0x01, 0x11, 0x00, 0x0a, 0, 0, 0, 7];
        r.extend_from_slice(&[0x90, 0x50, 0x00, 0x01, 0x05, 0x19, 0x02, 0x00, 0x02, 0xff]);
        assert_eq!(parse_visca(&r), Some(Some((0x0001, 0x0519, 0x0200))));
        // rohes VISCA ohne IP-Kopf, Fehlerantwort
        assert_eq!(parse_visca(&[0x90, 0x60, 0x02, 0xff]), Some(None));
        assert_eq!(parse_visca(b"HTTP/1.1"), None);
    }

    #[test]
    fn ember_s101_keepalive() {
        let k = ember_keepalive();
        assert_eq!(k[0], 0xfe);
        assert_eq!(*k.last().unwrap(), 0xff);
        assert_eq!(&k[1..5], &[0x00, 0x0e, 0x01, 0x01]);
        // CRC-CCITT (X.25) der Nutzdaten 0x00 0x0E 0x01 0x01
        assert_eq!(s101_crc(b"123456789"), 0x906e);
        // Maskierung von Bytes ≥ 0xF8
        assert_eq!(s101_frame(&[0xfe])[1..3], [0xfd, 0xde]);
        assert!(is_s101(&[0xfe, 0x00, 0x0e, 0x02, 0x01, 0x00, 0x00, 0xff]));
        assert!(!is_s101(b"HTTP/1.1 400"));
    }

    #[test]
    fn lldp_index() {
        let (row, ip) = lldp_manaddr_index("0.12.3.1.4.10.0.0.44").unwrap();
        assert_eq!(row, (0, 12, 3));
        assert_eq!(ip, Ipv4Addr::new(10, 0, 0, 44));
        assert!(lldp_manaddr_index("0.12.3.2.16.1.2").is_none());
        assert_eq!(row3("5.1.2"), Some((5, 1, 2)));
    }
}
