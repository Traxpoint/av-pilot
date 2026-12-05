//! AV-Erkennung: ordnet gefundene Geräte AV-Standards zu (NDI, Dante, AES67, RAVENNA,
//! SMPTE ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay) – anhand von mDNS/DNS-SD-Diensten,
//! SAP/SDP-Ankündigungen, Q-SYS-Discovery (QDP), offenen Ports, MAC-OUI und SNMP
//! (sysDescr/sysObjectID).
//!
//! Alle Proben sind passiv bzw. reine Abfragen (mDNS-Query, Multicast-Mithören),
//! es werden keine Konfigurationen an Geräten verändert.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvStandard {
    Ndi,
    Dante,
    Aes67,
    Ravenna,
    St2110,
    Nmos,
    Ipmx,
    Sdvoe,
    Avb,
    Qsys,
    Airplay,
}

impl AvStandard {
    pub const ALL: [AvStandard; 11] = [
        AvStandard::Ndi,
        AvStandard::Dante,
        AvStandard::Aes67,
        AvStandard::Ravenna,
        AvStandard::St2110,
        AvStandard::Nmos,
        AvStandard::Ipmx,
        AvStandard::Sdvoe,
        AvStandard::Avb,
        AvStandard::Qsys,
        AvStandard::Airplay,
    ];
}

/// Ein Hinweis auf einen Standard mit Quelle (für die Anzeige „warum?“).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Evidence {
    pub standard: AvStandard,
    pub source: String,
}

// ---------------------------------------------------------------------------
// Regeln
// ---------------------------------------------------------------------------

/// DNS-SD-Diensttypen → Standard.
pub const MDNS_SERVICES: &[(&str, AvStandard)] = &[
    ("_ndi._tcp.local", AvStandard::Ndi),
    ("_netaudio-arc._udp.local", AvStandard::Dante),
    ("_netaudio-cmc._udp.local", AvStandard::Dante),
    ("_netaudio-dbc._udp.local", AvStandard::Dante),
    ("_netaudio-chan._udp.local", AvStandard::Dante),
    ("_ravenna._sub._rtsp._tcp.local", AvStandard::Ravenna),
    ("_ravenna._sub._http._tcp.local", AvStandard::Ravenna),
    ("_ravenna_session._sub._rtsp._tcp.local", AvStandard::Ravenna),
    ("_nmos-node._tcp.local", AvStandard::Nmos),
    ("_nmos-register._tcp.local", AvStandard::Nmos),
    ("_nmos-registration._tcp.local", AvStandard::Nmos),
    ("_nmos-query._tcp.local", AvStandard::Nmos),
    ("_airplay._tcp.local", AvStandard::Airplay),
    ("_raop._tcp.local", AvStandard::Airplay),
];

/// TCP-Ports, die einen Standard nahelegen (schwacher Hinweis).
pub const PORT_HINTS: &[(u16, AvStandard, &str)] = &[
    (5960, AvStandard::Ndi, "TCP 5960 (NDI-Messaging)"),
    (1710, AvStandard::Qsys, "TCP 1710 (Q-SYS QRC)"),
    // BlueRiver Control Server (SDVoE-API, TCI-Protokoll)
    (6970, AvStandard::Sdvoe, "TCP 6970 (SDVoE-API-Server)"),
];

/// MAC-Präfixe (OUI) bekannter AV-Hersteller: (Präfix, Hersteller, Standard-Hinweis).
pub const OUI_TABLE: &[(&str, &str, Option<AvStandard>)] = &[
    ("00:1d:c1", "Audinate", Some(AvStandard::Dante)),
    ("00:60:74", "QSC", Some(AvStandard::Qsys)),
    ("00:0e:dd", "Shure", None),
    ("00:a0:de", "Yamaha", None),
    ("00:10:7f", "Crestron", None),
    ("7c:2e:0d", "Blackmagic Design", None),
];

pub fn oui_vendor(mac: &str) -> Option<(&'static str, Option<AvStandard>)> {
    let m = mac.to_ascii_lowercase().replace('-', ":");
    OUI_TABLE.iter().find(|(p, _, _)| m.starts_with(p)).map(|(_, v, s)| (*v, *s))
}

/// Text-Stichwörter in sysDescr / Modell / mDNS-Namen.
const TEXT_HINTS: &[(&str, AvStandard)] = &[
    ("ndi", AvStandard::Ndi),
    ("dante", AvStandard::Dante),
    ("aes67", AvStandard::Aes67),
    ("ravenna", AvStandard::Ravenna),
    ("2110", AvStandard::St2110),
    ("nmos", AvStandard::Nmos),
    ("ipmx", AvStandard::Ipmx),
    ("sdvoe", AvStandard::Sdvoe),
    ("blueriver", AvStandard::Sdvoe),
    ("aptovision", AvStandard::Sdvoe),
    ("milan", AvStandard::Avb),
    ("avb", AvStandard::Avb),
    ("avdecc", AvStandard::Avb),
    ("q-sys", AvStandard::Qsys),
    ("qsys", AvStandard::Qsys),
];

/// Erkennt Standards in einem Freitext (ganze Wörter bzw. Wortbestandteile mit Grenzen).
pub fn text_hints(text: &str, source: &str) -> Vec<Evidence> {
    let low = text.to_ascii_lowercase();
    let mut out = Vec::new();
    for (kw, std) in TEXT_HINTS {
        if contains_word(&low, kw) {
            out.push(Evidence { standard: *std, source: format!("{source}: „{kw}“") });
        }
    }
    out
}

fn contains_word(hay: &str, kw: &str) -> bool {
    let b = hay.as_bytes();
    let mut start = 0;
    while let Some(i) = hay[start..].find(kw) {
        let s = start + i;
        let e = s + kw.len();
        let before = s == 0 || !b[s - 1].is_ascii_alphanumeric();
        let after = e >= b.len() || !b[e].is_ascii_alphanumeric();
        if before && after {
            return true;
        }
        start = s + 1;
    }
    false
}

/// SDP (aus SAP oder RTSP) klassifizieren.
pub fn sdp_hints(sdp: &str) -> Vec<Evidence> {
    let low = sdp.to_ascii_lowercase();
    let mut out = Vec::new();
    let ptp = low.contains("a=ts-refclk:ptp");
    let audio = low.contains("l24/") || low.contains("l16/") || low.contains("am824");
    if low.contains("smpte2110") || low.contains("2110tpn") || low.contains("raw/90000") || low.contains("smpte291") {
        out.push(Evidence { standard: AvStandard::St2110, source: "SDP (ST 2110-Parameter)".into() });
    }
    if ptp && audio {
        out.push(Evidence { standard: AvStandard::Aes67, source: "SDP (PTP-Referenztakt + L16/L24)".into() });
    }
    // IPMX (VSF TR-10-5 HKEP / TR-10-13 Privacy, AMWA BCP-005-02/-03; USB: TR-10-14, BCP-007-02)
    if low.contains("a=hkep") {
        out.push(Evidence { standard: AvStandard::Ipmx, source: "SDP a=hkep (IPMX HDCP)".into() });
    }
    if low.contains("a=privacy") {
        out.push(Evidence { standard: AvStandard::Ipmx, source: "SDP a=privacy (IPMX PEP)".into() });
    }
    if low.contains("tcp usb") {
        out.push(Evidence { standard: AvStandard::Ipmx, source: "SDP m=application … usb (IPMX USB)".into() });
    }
    if low.contains("a=clock-domain:ptpv2") {
        out.push(Evidence { standard: AvStandard::Ravenna, source: "SDP (a=clock-domain)".into() });
    }
    out
}

// ---------------------------------------------------------------------------
// mDNS / DNS-SD
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize)]
pub struct MdnsInfo {
    pub hostname: Option<String>,
    pub services: BTreeSet<String>,
    pub instances: BTreeSet<String>,
    pub txt: BTreeMap<String, String>,
    /// Port je Diensttyp (aus SRV), z. B. für die NMOS-Node-API
    pub ports: BTreeMap<String, u16>,
}

fn dns_name(out: &mut Vec<u8>, name: &str) {
    for label in name.trim_end_matches('.').split('.') {
        let l = &label.as_bytes()[..label.len().min(63)];
        out.push(l.len() as u8);
        out.extend_from_slice(l);
    }
    out.push(0);
}

/// mDNS-Anfrage (PTR) für alle bekannten Diensttypen.
pub fn build_mdns_query() -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, MDNS_SERVICES.len() as u8, 0, 0, 0, 0, 0, 0];
    for (svc, _) in MDNS_SERVICES {
        dns_name(&mut q, svc);
        q.extend_from_slice(&[0, 12, 0, 1]); // PTR, IN
    }
    q
}

fn read_name(buf: &[u8], mut pos: usize) -> Result<(String, usize)> {
    let mut labels = Vec::new();
    let mut end = None;
    let mut jumps = 0;
    loop {
        let len = *buf.get(pos).ok_or_else(|| anyhow!("DNS: Ende"))? as usize;
        if len == 0 {
            pos += 1;
            break;
        }
        if len & 0xC0 == 0xC0 {
            let lo = *buf.get(pos + 1).ok_or_else(|| anyhow!("DNS: Ende"))? as usize;
            if end.is_none() {
                end = Some(pos + 2);
            }
            pos = ((len & 0x3F) << 8) | lo;
            jumps += 1;
            if jumps > 32 {
                return Err(anyhow!("DNS: Kompressionsschleife"));
            }
            continue;
        }
        let l = buf.get(pos + 1..pos + 1 + len).ok_or_else(|| anyhow!("DNS: Label"))?;
        labels.push(String::from_utf8_lossy(l).to_string());
        pos += 1 + len;
        if labels.len() > 64 {
            return Err(anyhow!("DNS: zu viele Labels"));
        }
    }
    Ok((labels.join("."), end.unwrap_or(pos)))
}

/// mDNS-Antwort auswerten (alle Abschnitte).
pub fn parse_mdns(buf: &[u8], info: &mut MdnsInfo, addrs: &mut HashMap<String, IpAddr>) -> Result<()> {
    if buf.len() < 12 {
        return Err(anyhow!("DNS: zu kurz"));
    }
    let qd = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let rr = (u16::from_be_bytes([buf[6], buf[7]]) as usize)
        + (u16::from_be_bytes([buf[8], buf[9]]) as usize)
        + (u16::from_be_bytes([buf[10], buf[11]]) as usize);
    let mut pos = 12;
    for _ in 0..qd {
        let (_, p) = read_name(buf, pos)?;
        pos = p + 4;
    }
    for _ in 0..rr.min(256) {
        let (name, p) = read_name(buf, pos)?;
        let hdr = buf.get(p..p + 10).ok_or_else(|| anyhow!("DNS: RR"))?;
        let typ = u16::from_be_bytes([hdr[0], hdr[1]]);
        let rdlen = u16::from_be_bytes([hdr[8], hdr[9]]) as usize;
        let rd_start = p + 10;
        let rdata = buf.get(rd_start..rd_start + rdlen).ok_or_else(|| anyhow!("DNS: RDATA"))?;
        let lname = name.to_ascii_lowercase();
        match typ {
            12 => {
                // PTR: Diensttyp → Instanz
                let (target, _) = read_name(buf, rd_start)?;
                if MDNS_SERVICES.iter().any(|(s, _)| *s == lname) {
                    info.services.insert(lname.clone());
                    let inst = target.strip_suffix(&format!(".{name}")).unwrap_or(&target).to_string();
                    if info.instances.len() < 32 {
                        info.instances.insert(inst.chars().take(120).collect());
                    }
                }
            }
            33 if rdlen > 6 => {
                // SRV: Instanz → Host
                let (target, _) = read_name(buf, rd_start + 6)?;
                info.hostname.get_or_insert(target.trim_end_matches('.').to_string());
                if let Some(svc) = MDNS_SERVICES.iter().find(|(s, _)| lname.ends_with(s)) {
                    info.services.insert(svc.0.to_string());
                    let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                    if port > 0 {
                        info.ports.entry(svc.0.to_string()).or_insert(port);
                    }
                }
            }
            16 => {
                // TXT: key=value-Paare (begrenzt)
                let mut i = 0;
                while i < rdata.len() {
                    let l = rdata[i] as usize;
                    if let Some(s) = rdata.get(i + 1..i + 1 + l) {
                        let s = String::from_utf8_lossy(s);
                        if let Some((k, v)) = s.split_once('=') {
                            if info.txt.len() < 24 && k.len() <= 32 {
                                info.txt.insert(k.to_string(), v.chars().take(80).collect());
                            }
                        }
                    }
                    i += 1 + l;
                }
            }
            1 if rdlen == 4 => {
                addrs.insert(lname.trim_end_matches('.').to_string(), IpAddr::V4(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3])));
            }
            _ => {}
        }
        pos = rd_start + rdlen;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SAP (RFC 2974) und Q-SYS QDP
// ---------------------------------------------------------------------------

/// SAP-Paket → (Ursprungs-IP, SDP-Text).
pub fn parse_sap(buf: &[u8]) -> Option<(IpAddr, String)> {
    if buf.len() < 8 {
        return None;
    }
    let flags = buf[0];
    if flags >> 5 != 1 || flags & 0x02 != 0 || flags & 0x01 != 0 {
        return None; // falsche Version, verschlüsselt oder komprimiert
    }
    let ipv6 = flags & 0x10 != 0;
    let auth_len = buf[1] as usize * 4;
    let (origin, mut pos) = if ipv6 {
        let o: [u8; 16] = buf.get(4..20)?.try_into().ok()?;
        (IpAddr::from(o), 20)
    } else {
        (IpAddr::V4(Ipv4Addr::new(buf[4], buf[5], buf[6], buf[7])), 8)
    };
    pos += auth_len;
    let rest = buf.get(pos..)?;
    let text = String::from_utf8_lossy(rest);
    let sdp = if text.starts_with("v=0") {
        text.to_string()
    } else {
        // Payload-Typ "application/sdp\0" überspringen
        let i = text.find('\0')?;
        text[i + 1..].to_string()
    };
    Some((origin, sdp.chars().take(4096).collect()))
}

/// Sessionname (s=) aus SDP.
pub fn sdp_session_name(sdp: &str) -> Option<String> {
    sdp.lines().find_map(|l| l.strip_prefix("s=")).map(|s| s.trim().chars().take(80).collect())
}

/// Q-SYS QDP: Name/Typ aus dem Klartext-Payload (XML-artig) ziehen, falls vorhanden.
pub fn parse_qdp(buf: &[u8]) -> BTreeMap<String, String> {
    let text = String::from_utf8_lossy(&buf[..buf.len().min(4096)]);
    let mut out = BTreeMap::new();
    for tag in ["name", "type", "part_number", "platform"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        if let Some(s) = text.find(&open) {
            if let Some(e) = text[s..].find(&close) {
                let v: String = text[s + open.len()..s + e].chars().filter(|c| !c.is_control()).take(80).collect();
                if !v.is_empty() {
                    out.insert(tag.to_string(), v);
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Multicast-Proben (laufen parallel zum TCP-Scan)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Serialize)]
pub struct PassiveFinding {
    pub mdns: Option<MdnsInfo>,
    pub sap_sessions: Vec<String>,
    pub qdp: Option<BTreeMap<String, String>>,
    pub evidence: Vec<Evidence>,
}

/// IPv4-Adresse einer Schnittstelle (für IP_MULTICAST_IF / Gruppenbeitritt).
fn iface_v4(iface: Option<&str>) -> Option<Ipv4Addr> {
    let name = iface?;
    crate::netif::list().into_iter().find_map(|n| {
        if n.name == name {
            n.addr.parse::<Ipv4Addr>().ok()
        } else {
            None
        }
    })
}

fn mcast_listener(port: u16, group: Ipv4Addr, iface: Option<&str>) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    let _ = s.set_reuse_port(true);
    if let Some(dev) = iface {
        s.bind_device(Some(dev.as_bytes()))?;
    }
    let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, port).into();
    s.bind(&bind.into())?;
    s.join_multicast_v4(&group, &iface_v4(iface).unwrap_or(Ipv4Addr::UNSPECIFIED))?;
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

fn mdns_socket(iface: Option<&str>) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    if let Some(dev) = iface {
        s.bind_device(Some(dev.as_bytes()))?;
    }
    if let Some(a) = iface_v4(iface) {
        s.set_multicast_if_v4(&a)?;
    }
    s.set_multicast_ttl_v4(255)?;
    let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, 0).into();
    s.bind(&bind.into())?;
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

/// Lauscht `dur` lang auf mDNS-Antworten (Legacy-Unicast-Query), SAP und QDP.
/// Fehler einzelner Proben (z. B. Port belegt) werden still übergangen.
pub async fn passive_probe(iface: Option<String>, dur: Duration) -> HashMap<IpAddr, PassiveFinding> {
    let iface_ref = iface.as_deref();
    let mdns = mdns_socket(iface_ref).ok();
    let sap = mcast_listener(9875, Ipv4Addr::new(239, 255, 255, 255), iface_ref).ok();
    let qdp = mcast_listener(2467, Ipv4Addr::new(224, 0, 23, 175), iface_ref).ok();
    let mut found: HashMap<IpAddr, PassiveFinding> = HashMap::new();
    let mdns_dst: SocketAddr = (Ipv4Addr::new(224, 0, 0, 251), 5353).into();
    let query = build_mdns_query();
    if let Some(s) = &mdns {
        let _ = s.send_to(&query, mdns_dst).await;
    }
    let deadline = tokio::time::Instant::now() + dur;
    let mut resent = false;
    let (mut b1, mut b2, mut b3) = (vec![0u8; 9000], vec![0u8; 9000], vec![0u8; 9000]);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() || found.len() > 2048 {
            break;
        }
        // Query nach der Hälfte der Zeit einmal wiederholen (verlorene Pakete)
        if !resent && left < dur / 2 {
            resent = true;
            if let Some(s) = &mdns {
                let _ = s.send_to(&query, mdns_dst).await;
            }
        }
        let tick = left.min(Duration::from_millis(250));
        tokio::select! {
            r = async { match &mdns { Some(s) => s.recv_from(&mut b1).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    let mut info = MdnsInfo::default();
                    let mut addrs = HashMap::new();
                    if parse_mdns(&b1[..n], &mut info, &mut addrs).is_ok() && !info.services.is_empty() {
                        let f = found.entry(from.ip()).or_default();
                        let m = f.mdns.get_or_insert_with(MdnsInfo::default);
                        m.services.extend(info.services.iter().cloned());
                        m.instances.extend(info.instances);
                        m.txt.extend(info.txt);
                        m.ports.extend(info.ports);
                        if m.hostname.is_none() { m.hostname = info.hostname; }
                        for svc in &info.services {
                            if let Some((_, std)) = MDNS_SERVICES.iter().find(|(s, _)| s == svc) {
                                f.evidence.push(Evidence { standard: *std, source: format!("mDNS {}", svc.trim_end_matches(".local")) });
                            }
                        }
                    }
                }
            }
            r = async { match &sap { Some(s) => s.recv_from(&mut b2).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    if let Some((origin, sdp)) = parse_sap(&b2[..n]) {
                        let ip = if origin.is_unspecified() { from.ip() } else { origin };
                        let f = found.entry(ip).or_default();
                        if let Some(name) = sdp_session_name(&sdp) {
                            if f.sap_sessions.len() < 16 && !f.sap_sessions.contains(&name) { f.sap_sessions.push(name); }
                        }
                        f.evidence.extend(sdp_hints(&sdp));
                    }
                }
            }
            r = async { match &qdp { Some(s) => s.recv_from(&mut b3).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    let f = found.entry(from.ip()).or_default();
                    f.qdp = Some(parse_qdp(&b3[..n]));
                    f.evidence.push(Evidence { standard: AvStandard::Qsys, source: "Q-SYS Discovery (QDP)".into() });
                }
            }
            _ = tokio::time::sleep(tick) => {}
        }
    }
    for f in found.values_mut() {
        f.evidence.sort();
        f.evidence.dedup();
    }
    found
}

// ---------------------------------------------------------------------------
// NMOS IS-04 (Node API) → IPMX-Merkmale
// ---------------------------------------------------------------------------

/// IPMX-Merkmale in IS-04-Ressourcen (Senders/Receivers als JSON-Text).
/// Offizielle Kennungen aus den NMOS Parameter Registers (BCP-005-02 HKEP,
/// BCP-005-03 Privacy, BCP-007-02 USB) plus die Sender-Attribute hkep/privacy.
pub fn nmos_ipmx_hints(body: &str) -> Vec<Evidence> {
    let low = body.to_ascii_lowercase();
    let mut out = Vec::new();
    let checks: &[(&str, &str)] = &[
        ("urn:x-nmos:cap:transport:hkep", "IS-04 Capability transport:hkep"),
        ("urn:x-nmos:cap:transport:privacy", "IS-04 Capability transport:privacy"),
        ("urn:x-nmos:cap:transport:usb_class", "IS-04 Capability transport:usb_class"),
        ("urn:x-nmos:transport:usb", "IS-04 Transport urn:x-nmos:transport:usb"),
        ("application/usb", "IS-04 media_type application/usb"),
        ("\"hkep\"", "IS-04 Sender-Attribut hkep"),
        ("\"privacy\"", "IS-04 Sender-Attribut privacy"),
        ("urn:x-matrox:hkep", "IS-04 Sender-Attribut hkep"),
        ("urn:x-matrox:privacy", "IS-04 Sender-Attribut privacy"),
        ("urn:x-matrox:info_block", "IS-04 IPMX-Info-Block"),
    ];
    for (needle, label) in checks {
        if low.contains(needle) && !out.iter().any(|e: &Evidence| e.source == *label) {
            out.push(Evidence { standard: AvStandard::Ipmx, source: label.to_string() });
        }
    }
    if contains_word(&low, "ipmx") {
        out.push(Evidence { standard: AvStandard::Ipmx, source: "IS-04: „IPMX“".into() });
    }
    out
}

/// Minimaler HTTP/1.0-GET (nur lesend, max. 512 KiB, kurze Timeouts), optional an
/// eine Schnittstelle gebunden. Liefert den Body bei Status 200.
async fn http_get(ip: IpAddr, port: u16, path: &str, iface: Option<&str>) -> Option<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4().ok()?,
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6().ok()?,
    };
    if let Some(dev) = iface {
        sock.bind_device(Some(dev.as_bytes())).ok()?;
    }
    let addr = SocketAddr::new(ip, port);
    let mut s = tokio::time::timeout(Duration::from_millis(800), sock.connect(addr)).await.ok()?.ok()?;
    let host = match ip {
        IpAddr::V6(v6) => format!("[{v6}]:{port}"),
        IpAddr::V4(v4) => format!("{v4}:{port}"),
    };
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nAccept: application/json\r\nConnection: close\r\n\r\n");
    tokio::time::timeout(Duration::from_millis(800), s.write_all(req.as_bytes())).await.ok()?.ok()?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let deadline = tokio::time::Instant::now() + Duration::from_millis(1500);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(left, s.read(&mut chunk)).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => break,
            Ok(Ok(n)) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > 512 * 1024 {
                    break;
                }
            }
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status_ok = head.lines().next().map(|l| l.split_whitespace().nth(1) == Some("200")).unwrap_or(false);
    if status_ok {
        Some(body.to_string())
    } else {
        None
    }
}

/// Fragt die IS-04-Node-API (v1.3, von IPMX vorausgesetzt) nach Senders/Receivers
/// ab und sucht IPMX-Merkmale.
pub async fn probe_nmos_ipmx(ip: IpAddr, port: u16, iface: Option<String>) -> Vec<Evidence> {
    let mut out: Vec<Evidence> = Vec::new();
    for path in ["/x-nmos/node/v1.3/senders/", "/x-nmos/node/v1.3/receivers/", "/x-nmos/node/v1.3/self/"] {
        if let Some(body) = http_get(ip, port, path, iface.as_deref()).await {
            for e in nmos_ipmx_hints(&body) {
                if !out.contains(&e) {
                    out.push(e);
                }
            }
        }
    }
    out
}

/// ARP-Tabelle des Hosts (IP → MAC), nur Geräte im selben L2-Segment.
pub fn arp_table() -> HashMap<IpAddr, String> {
    let mut out = HashMap::new();
    if let Ok(text) = std::fs::read_to_string("/proc/net/arp") {
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 && cols[3] != "00:00:00:00:00:00" {
                if let Ok(ip) = cols[0].parse::<IpAddr>() {
                    out.insert(ip, cols[3].to_ascii_lowercase());
                }
            }
        }
    }
    out
}

/// Hinweise aus SNMP-Systemdaten.
pub fn snmp_hints(descr: Option<&str>, object_id: Option<&str>) -> Vec<Evidence> {
    let mut out = Vec::new();
    if let Some(d) = descr {
        out.extend(text_hints(d, "sysDescr"));
    }
    if let Some(o) = object_id {
        out.extend(text_hints(o, "sysObjectID"));
    }
    out
}

/// Evidenzen zu einer sortierten, eindeutigen Standardliste zusammenfassen.
pub fn standards_of(ev: &[Evidence]) -> Vec<AvStandard> {
    let set: BTreeSet<AvStandard> = ev.iter().map(|e| e.standard).collect();
    set.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mdns_query_and_response_roundtrip() {
        let q = build_mdns_query();
        assert_eq!(q[5] as usize, MDNS_SERVICES.len());
        // Antwort bauen: PTR _ndi._tcp.local → "STUDIO (CAM 1)._ndi._tcp.local", A-Record
        let mut r = vec![0, 0, 0x84, 0, 0, 0, 0, 2, 0, 0, 0, 0];
        dns_name(&mut r, "_ndi._tcp.local");
        r.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 120]);
        let mut rd = Vec::new();
        dns_name(&mut rd, "STUDIO (CAM 1)._ndi._tcp.local");
        r.extend_from_slice(&(rd.len() as u16).to_be_bytes());
        r.extend_from_slice(&rd);
        dns_name(&mut r, "studio.local");
        r.extend_from_slice(&[0, 1, 0, 1, 0, 0, 0, 120, 0, 4, 10, 0, 0, 9]);
        let mut info = MdnsInfo::default();
        let mut addrs = HashMap::new();
        parse_mdns(&r, &mut info, &mut addrs).unwrap();
        assert!(info.services.contains("_ndi._tcp.local"));
        assert!(info.instances.contains("STUDIO (CAM 1)"));
        assert_eq!(addrs.get("studio.local").unwrap().to_string(), "10.0.0.9");
    }

    #[test]
    fn mdns_compression_loop_rejected() {
        let mut r = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        r.extend_from_slice(&[0xC0, 12]); // zeigt auf sich selbst
        let mut info = MdnsInfo::default();
        assert!(parse_mdns(&r, &mut info, &mut HashMap::new()).is_err());
    }

    #[test]
    fn sap_and_sdp_classification() {
        let sdp = "v=0\r\no=- 1 1 IN IP4 10.0.0.20\r\ns=Stage Left\r\nm=audio 5004 RTP/AVP 96\r\na=rtpmap:96 L24/48000/8\r\na=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-00-00-01:0\r\n";
        let mut pkt = vec![0x20, 0, 0x12, 0x34, 10, 0, 0, 20];
        pkt.extend_from_slice(b"application/sdp\0");
        pkt.extend_from_slice(sdp.as_bytes());
        let (origin, body) = parse_sap(&pkt).unwrap();
        assert_eq!(origin.to_string(), "10.0.0.20");
        assert_eq!(sdp_session_name(&body).as_deref(), Some("Stage Left"));
        assert_eq!(standards_of(&sdp_hints(&body)), vec![AvStandard::Aes67]);
        let video = "v=0\r\nm=video 5000 RTP/AVP 96\r\na=rtpmap:96 raw/90000\r\na=fmtp:96 sampling=YCbCr-4:2:2; TP=2110TPN\r\n";
        assert_eq!(standards_of(&sdp_hints(video)), vec![AvStandard::St2110]);
        // verschlüsselte SAP-Pakete werden ignoriert
        assert!(parse_sap(&[0x22, 0, 0, 0, 1, 2, 3, 4, b'v']).is_none());
    }

    #[test]
    fn text_and_oui_hints() {
        let ev = text_hints("Shure ULXD4Q Dante receiver", "sysDescr");
        assert_eq!(standards_of(&ev), vec![AvStandard::Dante]);
        // keine Fehltreffer in Wortteilen
        assert!(text_hints("Standalone device", "x").is_empty());
        assert!(text_hints("Q-SYS Core 110f", "x").iter().any(|e| e.standard == AvStandard::Qsys));
        assert_eq!(oui_vendor("00-1D-C1-12-34-56"), Some(("Audinate", Some(AvStandard::Dante))));
        assert_eq!(oui_vendor("aa:bb:cc:00:00:00"), None);
    }

    #[test]
    fn sdvoe_detection() {
        assert_eq!(standards_of(&text_hints("Lightware HDMI-TPN-TX SDVoE 10G encoder", "x")), vec![AvStandard::Sdvoe]);
        assert_eq!(standards_of(&text_hints("BlueRiver NT2000 transmitter", "x")), vec![AvStandard::Sdvoe]);
        assert!(text_hints("riverside office", "x").is_empty());
        assert!(PORT_HINTS.iter().any(|(p, s, _)| *p == 6970 && *s == AvStandard::Sdvoe));
    }

    #[test]
    fn ipmx_detection() {
        let sdp = "v=0\r\ns=Desk 4K\r\na=hkep:5000 IN IP4 10.0.0.5 1 0\r\nm=video 5004 RTP/AVP 96\r\na=rtpmap:96 raw/90000\r\na=privacy:protocol=RTP;mode=AES-128-CTR\r\n";
        let st = standards_of(&sdp_hints(sdp));
        assert!(st.contains(&AvStandard::Ipmx) && st.contains(&AvStandard::St2110));
        // reines ST 2110 ist kein IPMX
        assert!(!standards_of(&sdp_hints("m=video 5004 RTP/AVP 96\r\na=rtpmap:96 raw/90000\r\n")).contains(&AvStandard::Ipmx));
        let senders = r#"[{"id":"x","transport":"urn:x-nmos:transport:rtp.mcast","caps":{"constraint_sets":[{"urn:x-nmos:cap:transport:hkep":{"enum":[true]}}]}}]"#;
        assert_eq!(standards_of(&nmos_ipmx_hints(senders)), vec![AvStandard::Ipmx]);
        assert!(nmos_ipmx_hints(r#"[{"transport":"urn:x-nmos:transport:rtp"}]"#).is_empty());
        assert!(!nmos_ipmx_hints(r#"[{"transport":"urn:x-nmos:transport:usb","media_type":"application/usb"}]"#).is_empty());
    }

    #[tokio::test]
    async fn nmos_probe_against_fake_node() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            for _ in 0..3 {
                let (mut s, _) = l.accept().await.unwrap();
                let mut b = [0u8; 1024];
                let n = s.read(&mut b).await.unwrap();
                let req = String::from_utf8_lossy(&b[..n]).to_string();
                let body = if req.starts_with("GET /x-nmos/node/v1.3/senders/") { r#"[{"hkep":true}]"# } else { "[]" };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{body}").as_bytes()).await;
            }
        });
        let ev = probe_nmos_ipmx("127.0.0.1".parse().unwrap(), port, None).await;
        assert_eq!(standards_of(&ev), vec![AvStandard::Ipmx]);
    }

    #[test]
    fn qdp_fields() {
        let m = parse_qdp(b"<QDP><device><name>Core-1</name><type>Core</type></device></QDP>");
        assert_eq!(m.get("name").map(String::as_str), Some("Core-1"));
        assert_eq!(m.get("type").map(String::as_str), Some("Core"));
    }
}
