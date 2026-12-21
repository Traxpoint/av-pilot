//! Versionen und Varianten erkannter AV-Standards (NDI 5/6, NDI|HX, Dante mit AES67-Modus,
//! Milan, ST 2110-20/-22/-30/-40, NMOS IS-xx, ONVIF-Profile, PJLink-Klasse, PTP-Profil,
//! RDMnet, Art-Net 3/4, KNX Routing/Tunneling).
//!
//! Eine Variante ergänzt einen erkannten Standard um eine genauere Angabe. Sie hat – wie
//! `Evidence` – eine Quelle, damit die Oberfläche „woher?“ zeigen kann. Varianten werden aus
//! denselben Daten gewonnen wie die Standards (mDNS-Namen/TXT, SDP, ArtPollReply, PTP-Kopf,
//! WS-Discovery-Scopes, PJLink, KNX-Suchantwort, IS-04-Node-API, SNMP-sysDescr, Banner).
//! Es werden keine zusätzlichen Konfigurationsabfragen an Geräte gesendet; die einzige neue
//! aktive Probe ist ein TCP-Verbindungsaufbau zu den NDI-Ports 5959/5990 bei NDI-Geräten.

use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::av::{AvStandard, Evidence, MdnsInfo};

/// Höchstzahl gespeicherter Varianten je Gerät.
pub const MAX_VARIANTS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Variant {
    pub standard: AvStandard,
    /// Anzeige, z. B. „NDI 5“, „NDI|HX3“, „Milan“, „ST 2110-30 (Audio)“, „Profil S“
    pub label: String,
    /// woher die Angabe stammt (für den Tooltip)
    pub source: String,
}

pub fn var(standard: AvStandard, label: impl Into<String>, source: impl Into<String>) -> Variant {
    Variant {
        standard,
        label: label.into(),
        source: source.into(),
    }
}

/// Variante anhängen: je Standard + Anzeige nur einmal (erste Quelle gewinnt), begrenzt.
pub fn push(list: &mut Vec<Variant>, v: Variant) {
    if v.label.trim().is_empty() {
        return;
    }
    if list
        .iter()
        .any(|x| x.standard == v.standard && x.label == v.label)
    {
        return;
    }
    if list.len() < MAX_VARIANTS {
        list.push(v);
    }
}

pub fn extend(list: &mut Vec<Variant>, more: impl IntoIterator<Item = Variant>) {
    for v in more {
        push(list, v);
    }
}

/// Eingabe säubern (für Varianten aus der Discovery-Übernahme).
pub fn clipped(list: Vec<Variant>) -> Vec<Variant> {
    let mut out = Vec::new();
    for v in list {
        let clip = |s: &str, n: usize| -> String {
            s.chars()
                .filter(|c| !c.is_control())
                .take(n)
                .collect::<String>()
                .trim()
                .to_string()
        };
        push(
            &mut out,
            Variant {
                standard: v.standard,
                label: clip(&v.label, 60),
                source: clip(&v.source, 120),
            },
        );
    }
    out
}

// ---------------------------------------------------------------------------
// Text (Gerätenamen, mDNS-Namen, sysDescr, Banner, Modell)
// ---------------------------------------------------------------------------

/// Kleinbuchstaben; „®“, „™“, „|“, „_“ und „-“ werden zu Leerzeichen, damit „NDI®|HX3“,
/// „NDI-HX2“ und „NDI_5“ gleich aussehen. Punkte bleiben (Versionsnummern).
fn norm(text: &str) -> String {
    let mut s = String::with_capacity(text.len());
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() || c == '.' || c == '=' || c == '"' || c == '\'' {
            s.push(c);
        } else {
            s.push(' ');
        }
    }
    s
}

/// Wörter (durch Leerzeichen getrennt) – Positionen über einen Index.
fn words(n: &str) -> Vec<&str> {
    n.split(' ').filter(|w| !w.is_empty()).collect()
}

/// „5“, „5.6“, „v6.1“, „6.1.1“ → („5“/„5.6“…) für NDI 3–6 (ohne Suffix wie „4k“).
fn ndi_version(w: &str) -> Option<String> {
    let w = w.strip_prefix('v').unwrap_or(w);
    let w = w.trim_end_matches('.');
    let mut parts = w.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    if !(3..=9).contains(&major) {
        return None;
    }
    let minor = parts.next();
    match minor {
        None => Some(major.to_string()),
        Some(m) if !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()) && m.len() <= 2 => {
            Some(format!("{major}.{m}"))
        }
        _ => None,
    }
}

/// NDI-SDK-Version aus einem Text wie `sdk="5.6.1"` bzw. `ndi_version … sdk=5.6` (Handshake,
/// Banner, TXT) – nur Major.Minor.
fn ndi_sdk(low: &str) -> Option<String> {
    let i = low.find("sdk=")?;
    let rest = low[i + 4..].trim_start_matches(['"', '\'']);
    let v: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mut p = v.split('.');
    let major: u32 = p.next()?.parse().ok()?;
    if !(1..=9).contains(&major) {
        return None;
    }
    match p.next().filter(|m| !m.is_empty()) {
        Some(m) => Some(format!("{major}.{m}")),
        None => Some(major.to_string()),
    }
}

/// Varianten aus freiem Text. `ndi_ctx`: Der Host spricht nachweislich NDI (dann zählen auch
/// „HX2“/„HX3“ ohne vorangestelltes „NDI“, z. B. in Modellnamen).
pub fn from_text(text: &str, source: &str, ndi_ctx: bool) -> Vec<Variant> {
    let mut out = Vec::new();
    if text.trim().is_empty() {
        return out;
    }
    let n = norm(text);
    let w = words(&n);
    let src = |what: &str| format!("{source}: „{what}“");
    let has_ndi = w.iter().any(|x| *x == "ndi" || x.starts_with("ndihx"));
    // --- NDI ---------------------------------------------------------------
    for (i, x) in w.iter().enumerate() {
        // „ndihx2“ (zusammengeschrieben)
        let (is_ndi, glued_hx) = match *x {
            "ndi" => (true, None),
            _ if x.starts_with("ndihx") => (true, Some(&x[5..])),
            _ if x.starts_with("ndi") && ndi_version(&x[3..]).is_some() => {
                let v = ndi_version(&x[3..]).unwrap_or_default();
                push(
                    &mut out,
                    var(
                        AvStandard::Ndi,
                        format!("NDI {v}"),
                        src(&text_snip(text, "ndi")),
                    ),
                );
                continue;
            }
            _ => (false, None),
        };
        if !is_ndi {
            continue;
        }
        let next = glued_hx
            .map(|g| format!("hx{g}"))
            .or_else(|| w.get(i + 1).map(|s| s.to_string()));
        let Some(next) = next else { continue };
        if let Some(h) = next.strip_prefix("hx") {
            let label = match h {
                "2" => "NDI|HX2",
                "3" => "NDI|HX3",
                "" => match w.get(i + 2) {
                    Some(&"2") => "NDI|HX2",
                    Some(&"3") => "NDI|HX3",
                    _ => "NDI|HX",
                },
                _ => continue,
            };
            push(
                &mut out,
                var(AvStandard::Ndi, label, src(&text_snip(text, "hx"))),
            );
        } else if next == "bridge" {
            push(
                &mut out,
                var(AvStandard::Ndi, "NDI Bridge", src("NDI Bridge")),
            );
        } else if next == "discovery" {
            push(
                &mut out,
                var(
                    AvStandard::Ndi,
                    "NDI Discovery Server",
                    src("NDI Discovery"),
                ),
            );
        } else if next == "router" {
            push(
                &mut out,
                var(AvStandard::Ndi, "NDI Router", src("NDI Router")),
            );
        } else if next == "remote" {
            push(
                &mut out,
                var(AvStandard::Ndi, "NDI Remote", src("NDI Remote")),
            );
        } else if let Some(v) = ndi_version(&next) {
            // „NDI 4K …“ ist keine Version (ndi_version lehnt Suffixe ab)
            push(
                &mut out,
                var(
                    AvStandard::Ndi,
                    format!("NDI {v}"),
                    src(&text_snip(text, "ndi")),
                ),
            );
        }
    }
    if ndi_ctx || has_ndi {
        for x in &w {
            let l = match *x {
                "hx2" => "NDI|HX2",
                "hx3" => "NDI|HX3",
                _ => continue,
            };
            push(&mut out, var(AvStandard::Ndi, l, src(x)));
        }
        if let Some(v) = ndi_sdk(&n) {
            push(
                &mut out,
                var(
                    AvStandard::Ndi,
                    format!("NDI {v}"),
                    format!("{source}: NDI-SDK {v}"),
                ),
            );
        }
    }
    // --- AVB / Milan -------------------------------------------------------
    if w.contains(&"milan") {
        push(&mut out, var(AvStandard::Avb, "Milan", src("Milan")));
    }
    // --- RDM ----------------------------------------------------------------
    if w.contains(&"rdmnet") || w.contains(&"e1.33") {
        push(
            &mut out,
            var(AvStandard::Rdm, "RDMnet (E1.33)", src("RDMnet")),
        );
    }
    if w.contains(&"e1.20") {
        push(&mut out, var(AvStandard::Rdm, "RDM (E1.20)", src("E1.20")));
    }
    // --- ST 2110 ------------------------------------------------------------
    for (i, x) in w.iter().enumerate() {
        let part = if let Some(p) = x.strip_prefix("2110") {
            // „2110-20“ wird durch norm zu „2110 20“; „st2110“ bleibt zusammen
            if p.is_empty() {
                w.get(i + 1).copied()
            } else {
                None
            }
        } else if let Some(p) = x.strip_prefix("st2110") {
            if p.is_empty() {
                w.get(i + 1).copied()
            } else {
                None
            }
        } else {
            None
        };
        if let Some(l) = part.and_then(st2110_part) {
            push(
                &mut out,
                var(
                    AvStandard::St2110,
                    l,
                    src(&format!("2110-{}", part.unwrap_or(""))),
                ),
            );
        }
    }
    // --- Art-Net ------------------------------------------------------------
    for (i, x) in w.iter().enumerate() {
        let next = match *x {
            "artnet" => w.get(i + 1).copied(),
            "art" if w.get(i + 1) == Some(&"net") => w.get(i + 2).copied(),
            _ => None,
        };
        match next {
            Some("4") | Some("iv") => push(
                &mut out,
                var(AvStandard::Artnet, "Art-Net 4", src("Art-Net 4")),
            ),
            Some("3") | Some("iii") => push(
                &mut out,
                var(AvStandard::Artnet, "Art-Net 3", src("Art-Net 3")),
            ),
            _ => {}
        }
    }
    // --- Dante --------------------------------------------------------------
    if n.contains("dante domain manager") {
        push(
            &mut out,
            var(
                AvStandard::Dante,
                "Dante Domain Manager",
                src("Dante Domain Manager"),
            ),
        );
    }
    // --- PJLink -------------------------------------------------------------
    for (i, x) in w.iter().enumerate() {
        if *x == "pjlink" && w.get(i + 1) == Some(&"class") {
            match w.get(i + 2) {
                Some(&"1") => push(
                    &mut out,
                    var(AvStandard::Pjlink, "Class 1", src("PJLink Class 1")),
                ),
                Some(&"2") => push(
                    &mut out,
                    var(AvStandard::Pjlink, "Class 2", src("PJLink Class 2")),
                ),
                _ => {}
            }
        }
    }
    out
}

/// Originaltext rund um ein Stichwort (für die Quellenangabe, max. 24 Zeichen).
fn text_snip(text: &str, kw: &str) -> String {
    let low = text.to_ascii_lowercase();
    match low.find(kw) {
        Some(i) if text.is_char_boundary(i) => {
            let start = text[..i]
                .char_indices()
                .rev()
                .take(4)
                .last()
                .map(|(p, _)| p)
                .unwrap_or(i);
            text[start..]
                .chars()
                .take(24)
                .collect::<String>()
                .trim()
                .to_string()
        }
        _ => kw.to_string(),
    }
}

/// Teil-Norm von ST 2110 → Anzeige.
pub fn st2110_part(p: &str) -> Option<&'static str> {
    Some(match p {
        "20" => "ST 2110-20 (Video unkomprimiert)",
        "22" => "ST 2110-22 (Video komprimiert)",
        "30" => "ST 2110-30 (Audio PCM)",
        "31" => "ST 2110-31 (AES3-Audio)",
        "40" => "ST 2110-40 (Daten/ANC)",
        "41" => "ST 2110-41 (Metadaten)",
        "43" => "ST 2110-43 (Untertitel/TTML)",
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// SDP (SAP-Ankündigungen) → ST 2110-Teile
// ---------------------------------------------------------------------------

/// Teil-Normen von ST 2110 aus einer SDP-Beschreibung (rtpmap je Medienzeile).
pub fn from_sdp(sdp: &str) -> Vec<Variant> {
    let low = sdp.to_ascii_lowercase();
    let mut out = Vec::new();
    let ptp = low.contains("a=ts-refclk:ptp");
    let st2110 = low.contains("smpte2110") || low.contains("2110tpn") || low.contains("ssn=st2110");
    let mut media = "";
    for line in low.lines() {
        let line = line.trim();
        if let Some(m) = line.strip_prefix("m=") {
            media = m.split_whitespace().next().unwrap_or("");
            continue;
        }
        let Some(r) = line.strip_prefix("a=rtpmap:") else {
            continue;
        };
        let enc = r.split_whitespace().nth(1).unwrap_or("");
        let part = match (media, enc.split('/').next().unwrap_or("")) {
            ("video", "raw") => Some("20"),
            ("video", "jxsv") => Some("22"),
            ("audio", "l24") | ("audio", "l16") if ptp && st2110 => Some("30"),
            ("audio", "am824") => Some("31"),
            ("video", "smpte291") => Some("40"),
            _ => None,
        };
        if let Some(l) = part.and_then(st2110_part) {
            push(
                &mut out,
                var(AvStandard::St2110, l, format!("SDP {media} {}", enc)),
            );
        }
    }
    out
}

// ---------------------------------------------------------------------------
// mDNS (Dienste, Instanznamen, TXT)
// ---------------------------------------------------------------------------

/// TXT-Wert einer der Schlüssel (Groß-/Kleinschreibung egal).
fn txt<'a>(m: &'a MdnsInfo, keys: &[&str]) -> Option<&'a str> {
    m.txt
        .iter()
        .find(|(k, _)| keys.iter().any(|x| k.eq_ignore_ascii_case(x)))
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.trim().is_empty())
}

/// Höchste und niedrigste Version aus „v1.0,v1.1,v1.3“.
fn version_span(list: &str) -> Option<String> {
    let mut v: Vec<(u32, u32, String)> = list
        .split(',')
        .filter_map(|x| {
            let x = x.trim().trim_end_matches('/');
            let s = x.strip_prefix('v')?;
            let (a, b) = s.split_once('.')?;
            Some((a.parse().ok()?, b.parse().ok()?, x.to_string()))
        })
        .collect();
    v.sort();
    match (v.first(), v.last()) {
        (Some(a), Some(b)) if a.2 == b.2 => Some(a.2.clone()),
        (Some(a), Some(b)) => Some(format!("{}–{}", a.2, b.2)),
        _ => None,
    }
}

pub fn from_mdns(m: &MdnsInfo) -> Vec<Variant> {
    let mut out = Vec::new();
    let has = |s: &str| m.services.iter().any(|x| x == s);
    // NDI: Instanznamen „HOST (Quelle)“ und TXT-Werte
    if has("_ndi._tcp.local") {
        for inst in &m.instances {
            extend(&mut out, from_text(inst, "mDNS-Name", true));
        }
        for (k, v) in &m.txt {
            extend(&mut out, from_text(&format!("{k}={v}"), "mDNS-TXT", true));
        }
    }
    // Dante: Firmware/Plattform aus _netaudio-arc (router_vers, router_info), DDM-Server
    if m.services.iter().any(|s| s.starts_with("_netaudio-")) {
        if let Some(v) = txt(m, &["router_vers"]) {
            push(
                &mut out,
                var(
                    AvStandard::Dante,
                    format!("Firmware {v}"),
                    "mDNS-TXT router_vers",
                ),
            );
        }
        if let Some(i) = txt(m, &["router_info"]) {
            let i = i.replace('_', " ");
            let low = i.to_ascii_lowercase();
            // Plattformnamen von Audinate; sonst ist router_info oft nur das Modell
            for (kw, label) in [
                ("brooklyn ii", "Brooklyn II"),
                ("brooklyn 3", "Brooklyn 3"),
                ("brooklyn", "Brooklyn"),
                ("broadway", "Broadway"),
                ("ultimo", "Ultimo"),
                ("dvs", "Dante Virtual Soundcard"),
                ("via", "Dante Via"),
                ("avio", "Dante AVIO"),
                ("hc", "Dante HC"),
            ] {
                if low == kw
                    || low.starts_with(&format!("{kw} "))
                    || (kw.len() > 3 && low.contains(kw))
                {
                    push(
                        &mut out,
                        var(
                            AvStandard::Dante,
                            label,
                            format!("mDNS-TXT router_info „{i}“"),
                        ),
                    );
                    break;
                }
            }
        }
    }
    if has("_dante-ddm-c._tcp.local") || has("_dante-ddm-d._udp.local") {
        push(
            &mut out,
            var(
                AvStandard::Dante,
                "Dante Domain Manager (Server)",
                "mDNS _dante-ddm",
            ),
        );
    }
    // RDMnet-Broker
    if has("_rdmnet._tcp.local") {
        push(
            &mut out,
            var(AvStandard::Rdm, "RDMnet (E1.33)", "mDNS _rdmnet._tcp"),
        );
    }
    // NMOS: Rolle aus dem Diensttyp, IS-04-Versionen aus TXT api_ver, HTTPS/Autorisierung
    let nmos = m.services.iter().any(|s| s.starts_with("_nmos-"));
    if nmos {
        if has("_nmos-node._tcp.local") {
            push(
                &mut out,
                var(AvStandard::Nmos, "IS-04 Node", "mDNS _nmos-node._tcp"),
            );
        }
        if has("_nmos-register._tcp.local") || has("_nmos-registration._tcp.local") {
            push(
                &mut out,
                var(
                    AvStandard::Nmos,
                    "IS-04 Registry",
                    "mDNS _nmos-register._tcp",
                ),
            );
        }
        if has("_nmos-query._tcp.local") {
            push(
                &mut out,
                var(AvStandard::Nmos, "IS-04 Query", "mDNS _nmos-query._tcp"),
            );
        }
        if let Some(span) = txt(m, &["api_ver"]).and_then(version_span) {
            push(
                &mut out,
                var(
                    AvStandard::Nmos,
                    format!("IS-04 {span}"),
                    "mDNS-TXT api_ver",
                ),
            );
        }
        if txt(m, &["api_proto"]).map(|p| p.eq_ignore_ascii_case("https")) == Some(true) {
            push(
                &mut out,
                var(
                    AvStandard::Nmos,
                    "HTTPS (BCP-003-01)",
                    "mDNS-TXT api_proto=https",
                ),
            );
        }
        if txt(m, &["api_auth"]).map(|p| p.eq_ignore_ascii_case("true")) == Some(true) {
            push(
                &mut out,
                var(
                    AvStandard::Nmos,
                    "IS-10 (Autorisierung)",
                    "mDNS-TXT api_auth=true",
                ),
            );
        }
    }
    out
}

// ---------------------------------------------------------------------------
// NMOS IS-04-Node-API: unterstützte Spezifikationen (IS-05, IS-07 …) und Versionen
// ---------------------------------------------------------------------------

/// Steuer-Endpunkte („controls“) der IS-04-Devices → Spezifikationen.
pub fn nmos_controls(body: &str) -> Vec<Variant> {
    let low = body.to_ascii_lowercase();
    let mut out = Vec::new();
    for (urn, spec) in [
        ("urn:x-nmos:control:sr-ctrl/", "IS-05"),
        ("urn:x-nmos:control:events/", "IS-07"),
        ("urn:x-nmos:control:cm-ctrl/", "IS-08"),
        ("urn:x-nmos:control:stream-compat/", "IS-11"),
        ("urn:x-nmos:control:ncp/", "IS-12"),
        ("urn:x-nmos:control:configuration/", "IS-14"),
    ] {
        let mut start = 0;
        let mut vers = BTreeSet::new();
        while let Some(i) = low[start..].find(urn) {
            let at = start + i + urn.len();
            let v: String = low[at..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.')
                .take(8)
                .collect();
            if !v.is_empty() {
                vers.insert(v);
            }
            start = at;
        }
        if let Some(v) = vers.iter().next_back() {
            push(
                &mut out,
                var(
                    AvStandard::Nmos,
                    format!("{spec} {v}"),
                    format!("IS-04 Device-Control {urn}{v}"),
                ),
            );
        }
    }
    // Medienformate der Flows/Sender → ST 2110-Teil
    for (needle, part) in [
        ("\"video/raw\"", "20"),
        ("\"video/jxsv\"", "22"),
        ("\"audio/l24\"", "30"),
        ("\"audio/l16\"", "30"),
        ("\"video/smpte291\"", "40"),
    ] {
        if low.contains(needle) {
            if let Some(l) = st2110_part(part) {
                push(
                    &mut out,
                    var(
                        AvStandard::St2110,
                        l,
                        format!("IS-04 media_type {}", needle.trim_matches('"')),
                    ),
                );
            }
        }
    }
    out
}

/// Liste der Versionen aus `/x-nmos/node/` (JSON-Array wie ["v1.2/","v1.3/"]).
pub fn nmos_versions(body: &str) -> Vec<String> {
    let mut v: Vec<(u32, u32, String)> = body
        .split('"')
        .filter_map(|x| {
            let x = x.trim().trim_end_matches('/');
            let s = x.strip_prefix('v')?;
            let (a, b) = s.split_once('.')?;
            Some((a.parse().ok()?, b.parse().ok()?, x.to_string()))
        })
        .collect();
    v.sort();
    v.dedup();
    v.into_iter().map(|x| x.2).collect()
}

/// Spezifikationen aus der API-Liste `/x-nmos/` (z. B. ["node/","connection/","events/"]).
pub fn nmos_apis(body: &str) -> Vec<Variant> {
    let mut out = Vec::new();
    for (api, spec) in [
        ("\"connection/\"", "IS-05"),
        ("\"events/\"", "IS-07"),
        ("\"channelmapping/\"", "IS-08"),
        ("\"system/\"", "IS-09"),
        ("\"streamcompatibility/\"", "IS-11"),
    ] {
        if body.contains(api) {
            push(
                &mut out,
                var(
                    AvStandard::Nmos,
                    spec,
                    format!("Node /x-nmos/{}", api.trim_matches('"')),
                ),
            );
        }
    }
    out
}

// ---------------------------------------------------------------------------
// NDI: Discovery Server (TCP 5959) und Bridge (TCP 5990) an NDI-Hosts
// ---------------------------------------------------------------------------

async fn tcp_open(ip: IpAddr, port: u16, iface: Option<&str>, ms: u64) -> bool {
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    };
    let Ok(sock) = sock else { return false };
    if let Some(dev) = iface {
        if crate::netif::bind_tcp(&sock, dev, ip.is_ipv6()).is_err() {
            return false;
        }
    }
    matches!(
        tokio::time::timeout(
            Duration::from_millis(ms),
            sock.connect(SocketAddr::new(ip, port))
        )
        .await,
        Ok(Ok(_))
    )
}

/// Prüft an einem NDI-Host die Ports des Discovery Servers (5959) und der NDI Bridge (5990).
pub async fn probe_ndi(ip: IpAddr, iface: Option<String>, wlan: bool) -> Vec<Variant> {
    let ms = if wlan { 1200 } else { 600 };
    let (ds, br) = tokio::join!(
        tcp_open(ip, 5959, iface.as_deref(), ms),
        tcp_open(ip, 5990, iface.as_deref(), ms)
    );
    let mut out = Vec::new();
    if ds {
        push(
            &mut out,
            var(AvStandard::Ndi, "NDI Discovery Server", "TCP 5959 offen"),
        );
    }
    if br {
        push(
            &mut out,
            var(
                AvStandard::Ndi,
                "NDI Bridge",
                "TCP 5990 offen (Bridge-Host)",
            ),
        );
    }
    out
}

// ---------------------------------------------------------------------------
// Zusammenführen: abgeleitete Varianten und Filter auf erkannte Standards
// ---------------------------------------------------------------------------

/// Leitet Varianten aus der Gesamtheit der Hinweise ab (Dante + AES67 = AES67-Modus,
/// AVB ohne Milan-Hinweis, RDM über Art-Net) und behält nur Varianten erkannter Standards.
pub fn finish(mut list: Vec<Variant>, evidence: &[Evidence]) -> Vec<Variant> {
    let stds: BTreeSet<AvStandard> = evidence.iter().map(|e| e.standard).collect();
    let has_src = |std: AvStandard, needle: &str| {
        evidence
            .iter()
            .any(|e| e.standard == std && e.source.contains(needle))
    };
    if stds.contains(&AvStandard::Dante) && stds.contains(&AvStandard::Aes67) {
        let src = evidence
            .iter()
            .find(|e| e.standard == AvStandard::Aes67)
            .map(|e| format!("Dante-Gerät mit AES67-Hinweis ({})", e.source))
            .unwrap_or_default();
        push(&mut list, var(AvStandard::Dante, "AES67-Modus aktiv", src));
    }
    if stds.contains(&AvStandard::Avb)
        && !list
            .iter()
            .any(|v| v.standard == AvStandard::Avb && v.label == "Milan")
    {
        if evidence.iter().any(|e| {
            e.standard == AvStandard::Avb && e.source.to_ascii_lowercase().contains("milan")
        }) {
            push(&mut list, var(AvStandard::Avb, "Milan", "Hinweis „Milan“"));
        } else {
            push(
                &mut list,
                var(
                    AvStandard::Avb,
                    "AVB (ohne Milan-Hinweis)",
                    "kein Milan-Merkmal gefunden",
                ),
            );
        }
    }
    if stds.contains(&AvStandard::Rdm)
        && (has_src(AvStandard::Rdm, "ArtPollReply") || has_src(AvStandard::Rdm, "ArtTodData"))
    {
        push(
            &mut list,
            var(
                AvStandard::Rdm,
                "RDM über Art-Net",
                "Art-Net (RDM-fähig/ArtTodData)",
            ),
        );
    }
    if stds.contains(&AvStandard::Rdm) && has_src(AvStandard::Rdm, "_rdmnet") {
        push(
            &mut list,
            var(AvStandard::Rdm, "RDMnet (E1.33)", "mDNS _rdmnet._tcp"),
        );
    }
    list.retain(|v| stds.contains(&v.standard));
    // „NDI 5“ und „NDI 5.6“ zugleich: die genauere Angabe behalten
    let snapshot = list.clone();
    list.retain(|v| {
        !(v.standard == AvStandard::Ndi
            && !v.label.contains('.')
            && v.label.starts_with("NDI ")
            && v.label[4..].chars().all(|c| c.is_ascii_digit())
            && snapshot.iter().any(|o| {
                o.standard == AvStandard::Ndi && o.label.starts_with(&format!("{}.", v.label))
            }))
    });
    // „NDI|HX“ neben „NDI|HX2/3“ ist überflüssig
    let has_hx_n = list
        .iter()
        .any(|v| v.label == "NDI|HX2" || v.label == "NDI|HX3");
    list.retain(|v| !(has_hx_n && v.label == "NDI|HX"));
    // NMOS: „IS-05“ (aus der API-Liste) neben „IS-05 v1.1“ (aus den Controls) ist überflüssig
    let snapshot = list.clone();
    list.retain(|v| {
        !(v.standard == AvStandard::Nmos
            && !v.label.contains(' ')
            && snapshot.iter().any(|o| {
                o.standard == AvStandard::Nmos && o.label.starts_with(&format!("{} ", v.label))
            }))
    });
    // IS-04-Versionen: die Liste der Node-API gilt vor der mDNS-Ankündigung
    let api_is04 = list.iter().any(|v| {
        v.standard == AvStandard::Nmos
            && v.label.starts_with("IS-04 v")
            && v.source.starts_with("Node-API")
    });
    if api_is04 {
        list.retain(|v| {
            !(v.standard == AvStandard::Nmos
                && v.label.starts_with("IS-04 v")
                && v.source.starts_with("mDNS"))
        });
    }
    // AVB: „ohne Milan“ entfällt, sobald Milan bekannt ist
    if list
        .iter()
        .any(|v| v.standard == AvStandard::Avb && v.label == "Milan")
    {
        list.retain(|v| !(v.standard == AvStandard::Avb && v.label.starts_with("AVB (ohne")));
    }
    list.sort_by(|a, b| a.standard.cmp(&b.standard).then(a.label.cmp(&b.label)));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(v: &[Variant]) -> Vec<&str> {
        v.iter().map(|x| x.label.as_str()).collect()
    }

    #[test]
    fn ndi_text_variants() {
        let v = from_text("BIRDDOG-P200 (NDI®|HX3 Cam)", "mDNS-Name", false);
        assert_eq!(labels(&v), vec!["NDI|HX3"]);
        let v = from_text("PTZOptics Move 4K NDI|HX", "Modell", false);
        assert_eq!(labels(&v), vec!["NDI|HX"]);
        let v = from_text("Encoder NDI-HX2 firmware", "sysDescr", false);
        assert_eq!(labels(&v), vec!["NDI|HX2"]);
        let v = from_text("Studio NDI 5.6 Converter", "sysDescr", false);
        assert_eq!(labels(&v), vec!["NDI 5.6"]);
        let v = from_text("NDI v6 Monitor", "Name", false);
        assert_eq!(labels(&v), vec!["NDI 6"]);
        // „NDI 4K“ ist keine Version
        assert!(from_text("Camera NDI 4K", "Name", false).is_empty());
        let v = from_text("SERVER (NDI Bridge 1)", "mDNS-Name", true);
        assert_eq!(labels(&v), vec!["NDI Bridge"]);
        let v = from_text("Kamera HX2", "Modell", true);
        assert_eq!(labels(&v), vec!["NDI|HX2"]);
        assert!(from_text("Kamera HX2", "Modell", false).is_empty());
        let v = from_text(
            "<ndi_version text=\"3\" sdk=\"5.6.1\" platform=\"LINUX\"/>",
            "Banner Port 5960",
            true,
        );
        assert_eq!(labels(&v), vec!["NDI 5.6"]);
        let v = from_text("NDI6 Tools", "Name", false);
        assert_eq!(labels(&v), vec!["NDI 6"]);
    }

    #[test]
    fn other_text_variants() {
        assert_eq!(
            labels(&from_text("Milan certified endpoint", "sysDescr", false)),
            vec!["Milan"]
        );
        assert_eq!(
            labels(&from_text("RDMnet broker", "Name", false)),
            vec!["RDMnet (E1.33)"]
        );
        assert_eq!(
            labels(&from_text(
                "Gateway SMPTE ST 2110-30/-31",
                "sysDescr",
                false
            )),
            vec!["ST 2110-30 (Audio PCM)"]
        );
        assert_eq!(
            labels(&from_text("st2110-20 sender", "x", false)),
            vec!["ST 2110-20 (Video unkomprimiert)"]
        );
        assert_eq!(
            labels(&from_text("Node supports Art-Net 4", "x", false)),
            vec!["Art-Net 4"]
        );
        assert_eq!(
            labels(&from_text("PJLink Class 2 projector", "x", false)),
            vec!["Class 2"]
        );
    }

    #[test]
    fn sdp_parts() {
        let sdp = "v=0\r\ns=Cam 1\r\nm=video 5000 RTP/AVP 96\r\na=rtpmap:96 raw/90000\r\na=fmtp:96 sampling=YCbCr-4:2:2; SSN=ST2110-20:2017\r\na=ts-refclk:ptp=IEEE1588-2008:00-11-22-ff-fe-33-44-55:127\r\nm=audio 5002 RTP/AVP 97\r\na=rtpmap:97 L24/48000/2\r\nm=video 5004 RTP/AVP 100\r\na=rtpmap:100 smpte291/90000\r\n";
        let v = from_sdp(sdp);
        assert_eq!(
            labels(&v),
            vec![
                "ST 2110-20 (Video unkomprimiert)",
                "ST 2110-30 (Audio PCM)",
                "ST 2110-40 (Daten/ANC)"
            ]
        );
        // reines AES67 (ohne 2110-Kennung) zählt nicht als ST 2110-30
        let aes = "v=0\r\nm=audio 5004 RTP/AVP 98\r\na=rtpmap:98 L24/48000/8\r\na=ts-refclk:ptp=IEEE1588-2008:00-1d-c1-ff-fe-00-00-01:0\r\n";
        assert!(from_sdp(aes).is_empty());
        let jxs = "m=video 5000 RTP/AVP 112\r\na=rtpmap:112 jxsv/90000\r\n";
        assert_eq!(
            labels(&from_sdp(jxs)),
            vec!["ST 2110-22 (Video komprimiert)"]
        );
    }

    #[test]
    fn mdns_variants() {
        let mut m = MdnsInfo::default();
        m.services.insert("_netaudio-arc._udp.local".into());
        m.txt.insert("router_vers".into(), "4.2.6".into());
        m.txt.insert("router_info".into(), "Brooklyn_II".into());
        let v = from_mdns(&m);
        assert_eq!(labels(&v), vec!["Firmware 4.2.6", "Brooklyn II"]);

        let mut m = MdnsInfo::default();
        m.services.insert("_nmos-node._tcp.local".into());
        m.txt.insert("api_ver".into(), "v1.0,v1.1,v1.2,v1.3".into());
        m.txt.insert("api_proto".into(), "https".into());
        let v = from_mdns(&m);
        assert_eq!(
            labels(&v),
            vec!["IS-04 Node", "IS-04 v1.0–v1.3", "HTTPS (BCP-003-01)"]
        );

        let mut m = MdnsInfo::default();
        m.services.insert("_ndi._tcp.local".into());
        m.instances.insert("CAM-7 (NDI HX3)".into());
        assert_eq!(labels(&from_mdns(&m)), vec!["NDI|HX3"]);
    }

    #[test]
    fn nmos_bodies() {
        let devs = r#"[{"controls":[{"type":"urn:x-nmos:control:sr-ctrl/v1.0","href":"x"},{"type":"urn:x-nmos:control:sr-ctrl/v1.1","href":"y"},{"type":"urn:x-nmos:control:events/v1.0","href":"z"}]}]"#;
        assert_eq!(
            labels(&nmos_controls(devs)),
            vec!["IS-05 v1.1", "IS-07 v1.0"]
        );
        assert_eq!(
            nmos_versions(r#"["v1.3/","v1.0/","v1.2/"]"#),
            vec!["v1.0", "v1.2", "v1.3"]
        );
        assert_eq!(
            labels(&nmos_apis(r#"["node/","connection/","channelmapping/"]"#)),
            vec!["IS-05", "IS-08"]
        );
        let flows = r#"[{"media_type":"video/raw"},{"media_type":"audio/L24"}]"#;
        assert_eq!(
            labels(&nmos_controls(flows)),
            vec!["ST 2110-20 (Video unkomprimiert)", "ST 2110-30 (Audio PCM)"]
        );
    }

    #[test]
    fn finish_derives_and_filters() {
        let ev = vec![
            Evidence {
                standard: AvStandard::Dante,
                source: "mDNS _netaudio-arc._udp".into(),
            },
            Evidence {
                standard: AvStandard::Aes67,
                source: "SDP (PTP-Referenztakt + L16/L24)".into(),
            },
            Evidence {
                standard: AvStandard::Avb,
                source: "sysDescr: „avb“".into(),
            },
        ];
        let v = finish(
            vec![
                var(AvStandard::Ndi, "NDI 5", "x"),
                var(AvStandard::Dante, "Firmware 4.2.6", "y"),
            ],
            &ev,
        );
        // NDI nicht erkannt → Variante fällt weg
        assert_eq!(
            labels(&v),
            vec![
                "AES67-Modus aktiv",
                "Firmware 4.2.6",
                "AVB (ohne Milan-Hinweis)"
            ]
        );

        let ev = vec![Evidence {
            standard: AvStandard::Ndi,
            source: "mDNS _ndi._tcp".into(),
        }];
        let v = finish(
            vec![
                var(AvStandard::Ndi, "NDI 5", "a"),
                var(AvStandard::Ndi, "NDI 5.6", "b"),
                var(AvStandard::Ndi, "NDI|HX", "c"),
                var(AvStandard::Ndi, "NDI|HX3", "d"),
            ],
            &ev,
        );
        assert_eq!(labels(&v), vec!["NDI 5.6", "NDI|HX3"]);

        let ev = vec![Evidence {
            standard: AvStandard::Nmos,
            source: "mDNS _nmos-node._tcp".into(),
        }];
        let v = finish(
            vec![
                var(AvStandard::Nmos, "IS-04 v1.0–v1.3", "mDNS-TXT api_ver"),
                var(
                    AvStandard::Nmos,
                    "IS-04 v1.2–v1.3",
                    "Node-API /x-nmos/node/",
                ),
            ],
            &ev,
        );
        assert_eq!(labels(&v), vec!["IS-04 v1.2–v1.3"]);
    }
}
