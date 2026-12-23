//! AV-Erkennung: ordnet gefundene Geräte AV-Standards zu (NDI, Dante, AES67, RAVENNA,
//! SMPTE ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay) sowie Lichtsteuerungs-Standards
//! (sACN/E1.31, Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net) – anhand von mDNS/DNS-SD-Diensten,
//! SAP/SDP-Ankündigungen, Q-SYS-Discovery (QDP), sACN-Multicast, Art-Net-ArtPoll, offenen
//! Ports, MAC-OUI und SNMP (sysDescr/sysObjectID).
//!
//! Alle Proben sind passiv bzw. reine Abfragen (mDNS-Query, ArtPoll, Multicast-Mithören),
//! es werden keine Konfigurationen an Geräten verändert.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

/// Kennung eines eigenen (vom Admin angelegten) Standards: Kleinbuchstaben, Ziffern, „_“,
/// max. 20 Zeichen. Fest eingebettet, damit `AvStandard` `Copy` bleibt.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomId {
    len: u8,
    b: [u8; CustomId::MAX],
}

impl CustomId {
    pub const MAX: usize = 20;

    pub fn new(s: &str) -> Option<Self> {
        let by = s.as_bytes();
        if by.is_empty() || by.len() > Self::MAX || !by[0].is_ascii_alphanumeric() {
            return None;
        }
        if !by
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
        {
            return None;
        }
        let mut b = [0u8; Self::MAX];
        b[..by.len()].copy_from_slice(by);
        Some(Self {
            len: by.len() as u8,
            b,
        })
    }

    pub fn as_str(&self) -> &str {
        // nur ASCII (geprüft in new)
        std::str::from_utf8(&self.b[..self.len as usize]).unwrap_or("")
    }
}

impl std::fmt::Debug for CustomId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Präfix eigener Standards in der API („c_<id>“).
pub const CUSTOM_PREFIX: &str = "c_";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
    // Lichtsteuerung (Theater, Bühne, Event)
    Sacn,
    Artnet,
    Rdm,
    Osc,
    Kinet,
    Manet,
    // Hersteller-Plattformen für AV-over-IP-Codecs und Mediensteuerungen (siehe platforms.rs)
    Crestron,
    Amx,
    Matrox,
    Lightware,
    // weitere Standards (v1.78): Steuerung, Kameras, Takt, Streaming, Gebäude, Netz
    Aes70,
    Ptp,
    St2022,
    JpegXs,
    Srt,
    Onvif,
    Pjlink,
    Visca,
    GoogleCast,
    Ssdp,
    Lldp,
    Psn,
    RtpMidi,
    EmberPlus,
    Mvr,
    Knx,
    /// vom Admin angelegter Standard (siehe customstd.rs)
    Custom(CustomId),
}

impl AvStandard {
    pub const ALL: [AvStandard; 37] = [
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
        AvStandard::Sacn,
        AvStandard::Artnet,
        AvStandard::Rdm,
        AvStandard::Osc,
        AvStandard::Kinet,
        AvStandard::Manet,
        AvStandard::Crestron,
        AvStandard::Amx,
        AvStandard::Matrox,
        AvStandard::Lightware,
        AvStandard::Aes70,
        AvStandard::Ptp,
        AvStandard::St2022,
        AvStandard::JpegXs,
        AvStandard::Srt,
        AvStandard::Onvif,
        AvStandard::Pjlink,
        AvStandard::Visca,
        AvStandard::GoogleCast,
        AvStandard::Ssdp,
        AvStandard::Lldp,
        AvStandard::Psn,
        AvStandard::RtpMidi,
        AvStandard::EmberPlus,
        AvStandard::Mvr,
        AvStandard::Knx,
    ];

    /// Schlüssel in der API/JSON (snake_case bzw. „c_<id>“ für eigene Standards).
    pub fn key(&self) -> std::borrow::Cow<'static, str> {
        use std::borrow::Cow::Borrowed;
        match self {
            AvStandard::Ndi => Borrowed("ndi"),
            AvStandard::Dante => Borrowed("dante"),
            AvStandard::Aes67 => Borrowed("aes67"),
            AvStandard::Ravenna => Borrowed("ravenna"),
            AvStandard::St2110 => Borrowed("st2110"),
            AvStandard::Nmos => Borrowed("nmos"),
            AvStandard::Ipmx => Borrowed("ipmx"),
            AvStandard::Sdvoe => Borrowed("sdvoe"),
            AvStandard::Avb => Borrowed("avb"),
            AvStandard::Qsys => Borrowed("qsys"),
            AvStandard::Airplay => Borrowed("airplay"),
            AvStandard::Sacn => Borrowed("sacn"),
            AvStandard::Artnet => Borrowed("artnet"),
            AvStandard::Rdm => Borrowed("rdm"),
            AvStandard::Osc => Borrowed("osc"),
            AvStandard::Kinet => Borrowed("kinet"),
            AvStandard::Manet => Borrowed("manet"),
            AvStandard::Crestron => Borrowed("crestron"),
            AvStandard::Amx => Borrowed("amx"),
            AvStandard::Matrox => Borrowed("matrox"),
            AvStandard::Lightware => Borrowed("lightware"),
            AvStandard::Aes70 => Borrowed("aes70"),
            AvStandard::Ptp => Borrowed("ptp"),
            AvStandard::St2022 => Borrowed("st2022"),
            AvStandard::JpegXs => Borrowed("jpegxs"),
            AvStandard::Srt => Borrowed("srt"),
            AvStandard::Onvif => Borrowed("onvif"),
            AvStandard::Pjlink => Borrowed("pjlink"),
            AvStandard::Visca => Borrowed("visca"),
            AvStandard::GoogleCast => Borrowed("googlecast"),
            AvStandard::Ssdp => Borrowed("ssdp"),
            AvStandard::Lldp => Borrowed("lldp"),
            AvStandard::Psn => Borrowed("psn"),
            AvStandard::RtpMidi => Borrowed("rtpmidi"),
            AvStandard::EmberPlus => Borrowed("emberplus"),
            AvStandard::Mvr => Borrowed("mvr"),
            AvStandard::Knx => Borrowed("knx"),
            AvStandard::Custom(id) => {
                std::borrow::Cow::Owned(format!("{CUSTOM_PREFIX}{}", id.as_str()))
            }
        }
    }

    pub fn from_key(k: &str) -> Option<Self> {
        if let Some(id) = k.strip_prefix(CUSTOM_PREFIX) {
            return CustomId::new(id).map(AvStandard::Custom);
        }
        Self::ALL.iter().copied().find(|s| s.key() == k)
    }

    /// eigene ID, falls es ein vom Admin angelegter Standard ist
    pub fn custom_id(&self) -> Option<CustomId> {
        match self {
            AvStandard::Custom(id) => Some(*id),
            _ => None,
        }
    }

    /// Standards der Lichtsteuerung (für Gerätetyp „lighting“).
    pub fn is_lighting(self) -> bool {
        matches!(
            self,
            AvStandard::Sacn
                | AvStandard::Artnet
                | AvStandard::Rdm
                | AvStandard::Kinet
                | AvStandard::Manet
                | AvStandard::Psn
                | AvStandard::Mvr
        )
    }

    /// Hersteller-Plattformen (Crestron, AMX/SVSI, Matrox, Lightware): Codecs und Steuerungen.
    pub fn is_platform(self) -> bool {
        matches!(
            self,
            AvStandard::Crestron | AvStandard::Amx | AvStandard::Matrox | AvStandard::Lightware
        )
    }
}

impl Serialize for AvStandard {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.key())
    }
}

impl<'de> Deserialize<'de> for AvStandard {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let k = std::borrow::Cow::<'de, str>::deserialize(d)?;
        AvStandard::from_key(&k)
            .ok_or_else(|| serde::de::Error::custom(format!("unbekannter AV-Standard: {k}")))
    }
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
    // Dante Domain Manager (Server für Controller bzw. Geräte)
    ("_dante-ddm-c._tcp.local", AvStandard::Dante),
    ("_dante-ddm-d._udp.local", AvStandard::Dante),
    ("_ravenna._sub._rtsp._tcp.local", AvStandard::Ravenna),
    ("_ravenna._sub._http._tcp.local", AvStandard::Ravenna),
    (
        "_ravenna_session._sub._rtsp._tcp.local",
        AvStandard::Ravenna,
    ),
    ("_nmos-node._tcp.local", AvStandard::Nmos),
    ("_nmos-register._tcp.local", AvStandard::Nmos),
    ("_nmos-registration._tcp.local", AvStandard::Nmos),
    ("_nmos-query._tcp.local", AvStandard::Nmos),
    ("_airplay._tcp.local", AvStandard::Airplay),
    ("_raop._tcp.local", AvStandard::Airplay),
    // RDMnet-Broker (ANSI E1.33) melden sich per DNS-SD an
    ("_rdmnet._tcp.local", AvStandard::Rdm),
    // OSC-Server (Open Sound Control) und QLab (Show-Steuerung per OSC)
    ("_osc._udp.local", AvStandard::Osc),
    ("_osc._tcp.local", AvStandard::Osc),
    ("_qlab._tcp.local", AvStandard::Osc),
    // AES70/OCA (Gerätesteuerung Audio), auch per WebSocket
    ("_oca._tcp.local", AvStandard::Aes70),
    ("_oca._udp.local", AvStandard::Aes70),
    ("_ocaws._tcp.local", AvStandard::Aes70),
    // Google Cast (TXT md = Modell, fn = Name)
    ("_googlecast._tcp.local", AvStandard::GoogleCast),
    // RTP-MIDI / AppleMIDI (RFC 6295)
    ("_apple-midi._udp.local", AvStandard::RtpMidi),
    // MVR-xchange (GDTF/MVR, DIN SPEC 15801), TCP-Modus
    ("_mvrxchange._tcp.local", AvStandard::Mvr),
];

/// TCP-Ports, die einen Standard nahelegen (schwacher Hinweis).
pub const PORT_HINTS: &[(u16, AvStandard, &str)] = &[
    (5960, AvStandard::Ndi, "TCP 5960 (NDI-Messaging)"),
    (1710, AvStandard::Qsys, "TCP 1710 (Q-SYS QRC)"),
    // BlueRiver Control Server (SDVoE-API, TCI-Protokoll)
    (6970, AvStandard::Sdvoe, "TCP 6970 (SDVoE-API-Server)"),
    // OSC über TCP: ETC Eos (3032) und QLab (53000)
    (3032, AvStandard::Osc, "TCP 3032 (OSC, ETC Eos)"),
    (53000, AvStandard::Osc, "TCP 53000 (OSC, QLab)"),
    // Hersteller-Steuerprotokolle
    (41794, AvStandard::Crestron, "TCP 41794 (Crestron CIP)"),
    (
        41796,
        AvStandard::Crestron,
        "TCP 41796 (Crestron Secure CIP)",
    ),
    (1319, AvStandard::Amx, "TCP 1319 (AMX ICSP/NetLinx)"),
    (50002, AvStandard::Amx, "TCP 50002 (SVSI N-Series API)"),
    (6107, AvStandard::Lightware, "TCP 6107 (Lightware LW3)"),
    (4352, AvStandard::Pjlink, "TCP 4352 (PJLink)"),
    (8009, AvStandard::GoogleCast, "TCP 8009 (Google Cast)"),
    (554, AvStandard::Onvif, "TCP 554 (RTSP)"),
    (42424, AvStandard::Mvr, "TCP 42424 (MVR-xchange, grandMA3)"),
];

/// MAC-Präfixe (OUI) bekannter AV-Hersteller: (Präfix, Hersteller, Standard-Hinweis).
pub const OUI_TABLE: &[(&str, &str, Option<AvStandard>)] = &[
    ("00:1d:c1", "Audinate", Some(AvStandard::Dante)),
    ("00:60:74", "QSC", Some(AvStandard::Qsys)),
    ("00:0e:dd", "Shure", None),
    ("00:a0:de", "Yamaha", None),
    ("00:10:7f", "Crestron", Some(AvStandard::Crestron)),
    ("00:60:9f", "AMX", Some(AvStandard::Amx)),
    ("00:19:0b", "SVSI (AMX N-Series)", Some(AvStandard::Amx)),
    ("00:20:fc", "Matrox", Some(AvStandard::Matrox)),
    ("7c:2e:0d", "Blackmagic Design", None),
    // Lichttechnik
    ("00:06:a6", "Artistic Licence", Some(AvStandard::Artnet)),
    ("00:0a:c5", "Color Kinetics", Some(AvStandard::Kinet)),
    ("e4:4f:29", "MA Lighting", Some(AvStandard::Manet)),
    ("00:c0:16", "ETC", None),
    ("00:04:a1", "Pathway Connectivity", None),
    ("00:d0:c7", "Pathway", None),
    ("00:e0:01", "Strand Lighting", None),
    ("00:12:b2", "Avolites", None),
    ("00:03:43", "Martin Professional", None),
    ("00:0d:19", "Robe", None),
    ("00:90:a1", "High End Systems", None),
    ("c0:22:42", "Chauvet", None),
    ("f8:91:2a", "GLP", None),
    ("fc:e2:3f", "Clay Paky", None),
];

pub fn oui_vendor(mac: &str) -> Option<(&'static str, Option<AvStandard>)> {
    let m = mac.to_ascii_lowercase().replace('-', ":");
    OUI_TABLE
        .iter()
        .find(|(p, _, _)| m.starts_with(p))
        .map(|(_, v, s)| (*v, *s))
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
    ("sacn", AvStandard::Sacn),
    ("e1.31", AvStandard::Sacn),
    ("streaming acn", AvStandard::Sacn),
    ("net3", AvStandard::Sacn),
    ("art-net", AvStandard::Artnet),
    ("artnet", AvStandard::Artnet),
    ("rdm", AvStandard::Rdm),
    ("rdmnet", AvStandard::Rdm),
    ("e1.20", AvStandard::Rdm),
    ("e1.33", AvStandard::Rdm),
    ("osc", AvStandard::Osc),
    ("open sound control", AvStandard::Osc),
    ("kinet", AvStandard::Kinet),
    ("color kinetics", AvStandard::Kinet),
    ("ma-net", AvStandard::Manet),
    ("manet", AvStandard::Manet),
    ("grandma2", AvStandard::Manet),
    ("grandma3", AvStandard::Manet),
    ("crestron", AvStandard::Crestron),
    ("dm-nvx", AvStandard::Crestron),
    ("nvx", AvStandard::Crestron),
    ("amx", AvStandard::Amx),
    ("svsi", AvStandard::Amx),
    ("netlinx", AvStandard::Amx),
    ("matrox", AvStandard::Matrox),
    ("maevex", AvStandard::Matrox),
    ("convertip", AvStandard::Matrox),
    ("mtxcip", AvStandard::Matrox),
    ("lightware", AvStandard::Lightware),
    ("ubex", AvStandard::Lightware),
    ("vinx", AvStandard::Lightware),
    ("lw3", AvStandard::Lightware),
    ("aes70", AvStandard::Aes70),
    ("ocp.1", AvStandard::Aes70),
    ("ptp", AvStandard::Ptp),
    ("ptpv2", AvStandard::Ptp),
    ("ieee 1588", AvStandard::Ptp),
    ("st 2059", AvStandard::Ptp),
    ("st2059", AvStandard::Ptp),
    ("st2022", AvStandard::St2022),
    ("st 2022", AvStandard::St2022),
    ("2022-6", AvStandard::St2022),
    ("2022-7", AvStandard::St2022),
    ("jpeg xs", AvStandard::JpegXs),
    ("jpeg-xs", AvStandard::JpegXs),
    ("jpegxs", AvStandard::JpegXs),
    ("srt", AvStandard::Srt),
    ("secure reliable transport", AvStandard::Srt),
    ("onvif", AvStandard::Onvif),
    ("pjlink", AvStandard::Pjlink),
    ("visca", AvStandard::Visca),
    ("chromecast", AvStandard::GoogleCast),
    ("google cast", AvStandard::GoogleCast),
    ("googlecast", AvStandard::GoogleCast),
    ("upnp", AvStandard::Ssdp),
    ("dlna", AvStandard::Ssdp),
    ("lldp", AvStandard::Lldp),
    ("posistagenet", AvStandard::Psn),
    ("rtp-midi", AvStandard::RtpMidi),
    ("rtpmidi", AvStandard::RtpMidi),
    ("applemidi", AvStandard::RtpMidi),
    ("ember+", AvStandard::EmberPlus),
    ("emberplus", AvStandard::EmberPlus),
    ("mvr-xchange", AvStandard::Mvr),
    ("mvrxchange", AvStandard::Mvr),
    ("knx", AvStandard::Knx),
    ("knxnet", AvStandard::Knx),
];

/// Erkennt Standards in einem Freitext (ganze Wörter bzw. Wortbestandteile mit Grenzen).
pub fn text_hints(text: &str, source: &str) -> Vec<Evidence> {
    let low = text.to_ascii_lowercase();
    let mut out = Vec::new();
    for (kw, std) in TEXT_HINTS {
        if contains_word(&low, kw) {
            out.push(Evidence {
                standard: *std,
                source: format!("{source}: „{kw}“"),
            });
        }
    }
    // Stichwörter eigener Standards
    out.extend(crate::customstd::text_matches(&low, source));
    out
}

/// `kw` muss ASCII sein (eigene Stichwörter werden beim Speichern darauf geprüft).
pub(crate) fn contains_word(hay: &str, kw: &str) -> bool {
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
    if low.contains("smpte2110")
        || low.contains("2110tpn")
        || low.contains("raw/90000")
        || low.contains("smpte291")
    {
        out.push(Evidence {
            standard: AvStandard::St2110,
            source: "SDP (ST 2110-Parameter)".into(),
        });
    }
    if ptp && audio {
        out.push(Evidence {
            standard: AvStandard::Aes67,
            source: "SDP (PTP-Referenztakt + L16/L24)".into(),
        });
    }
    // IPMX (VSF TR-10-5 HKEP / TR-10-13 Privacy, AMWA BCP-005-02/-03; USB: TR-10-14, BCP-007-02)
    if low.contains("a=hkep") {
        out.push(Evidence {
            standard: AvStandard::Ipmx,
            source: "SDP a=hkep (IPMX HDCP)".into(),
        });
    }
    if low.contains("a=privacy") {
        out.push(Evidence {
            standard: AvStandard::Ipmx,
            source: "SDP a=privacy (IPMX PEP)".into(),
        });
    }
    if low.contains("tcp usb") {
        out.push(Evidence {
            standard: AvStandard::Ipmx,
            source: "SDP m=application … usb (IPMX USB)".into(),
        });
    }
    if low.contains("a=clock-domain:ptpv2") {
        out.push(Evidence {
            standard: AvStandard::Ravenna,
            source: "SDP (a=clock-domain)".into(),
        });
    }
    // Sender mit PTP-Referenztakt (RFC 7273) nimmt an PTP teil
    if ptp {
        out.push(Evidence {
            standard: AvStandard::Ptp,
            source: "SDP a=ts-refclk:ptp".into(),
        });
    }
    // SMPTE ST 2022-6 (SDI über IP) und ST 2022-7 (Duplikat-Pfade, RFC 7104)
    if low.contains("smpte2022-6/") {
        out.push(Evidence {
            standard: AvStandard::St2022,
            source: "SDP SMPTE2022-6/27000000".into(),
        });
    }
    if low.contains("a=group:dup") {
        out.push(Evidence {
            standard: AvStandard::St2022,
            source: "SDP a=group:DUP (ST 2022-7)".into(),
        });
    }
    // JPEG XS über RTP (RFC 9134)
    if low.contains("jxsv/") {
        out.push(Evidence {
            standard: AvStandard::JpegXs,
            source: "SDP jxsv/90000 (JPEG XS)".into(),
        });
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

/// Alle abgefragten DNS-SD-Diensttypen: eingebaute + die eigener Standards.
pub fn mdns_service_types() -> Vec<String> {
    let mut v: Vec<String> = MDNS_SERVICES.iter().map(|(s, _)| s.to_string()).collect();
    for s in crate::customstd::mdns_services() {
        if !v.contains(&s) {
            v.push(s);
        }
    }
    v.truncate(200);
    v
}

/// Standards zu einem DNS-SD-Diensttyp (eingebaut + eigene).
pub fn mdns_standards(svc: &str) -> Vec<AvStandard> {
    let mut v: Vec<AvStandard> = MDNS_SERVICES
        .iter()
        .filter(|(s, _)| *s == svc)
        .map(|(_, st)| *st)
        .collect();
    v.extend(crate::customstd::mdns_lookup(svc));
    v
}

/// mDNS-Anfrage (PTR) für alle bekannten Diensttypen.
pub fn build_mdns_query() -> Vec<u8> {
    let types = mdns_service_types();
    let mut q = vec![0, 0, 0, 0, 0, types.len() as u8, 0, 0, 0, 0, 0, 0];
    for svc in &types {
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
        let l = buf
            .get(pos + 1..pos + 1 + len)
            .ok_or_else(|| anyhow!("DNS: Label"))?;
        labels.push(String::from_utf8_lossy(l).to_string());
        pos += 1 + len;
        if labels.len() > 64 {
            return Err(anyhow!("DNS: zu viele Labels"));
        }
    }
    Ok((labels.join("."), end.unwrap_or(pos)))
}

/// mDNS-Antwort auswerten (alle Abschnitte).
pub fn parse_mdns(
    buf: &[u8],
    info: &mut MdnsInfo,
    addrs: &mut HashMap<String, IpAddr>,
) -> Result<()> {
    if buf.len() < 12 {
        return Err(anyhow!("DNS: zu kurz"));
    }
    let qd = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let rr = (u16::from_be_bytes([buf[6], buf[7]]) as usize)
        + (u16::from_be_bytes([buf[8], buf[9]]) as usize)
        + (u16::from_be_bytes([buf[10], buf[11]]) as usize);
    let types = mdns_service_types();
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
        let rdata = buf
            .get(rd_start..rd_start + rdlen)
            .ok_or_else(|| anyhow!("DNS: RDATA"))?;
        let lname = name.to_ascii_lowercase();
        match typ {
            12 => {
                // PTR: Diensttyp → Instanz
                let (target, _) = read_name(buf, rd_start)?;
                if types.contains(&lname) {
                    info.services.insert(lname.clone());
                    let inst = target
                        .strip_suffix(&format!(".{name}"))
                        .unwrap_or(&target)
                        .to_string();
                    if info.instances.len() < 32 {
                        info.instances.insert(inst.chars().take(120).collect());
                    }
                }
            }
            33 if rdlen > 6 => {
                // SRV: Instanz → Host
                let (target, _) = read_name(buf, rd_start + 6)?;
                info.hostname
                    .get_or_insert(target.trim_end_matches('.').to_string());
                if let Some(svc) = types.iter().find(|s| lname.ends_with(s.as_str())) {
                    info.services.insert(svc.clone());
                    let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                    if port > 0 {
                        info.ports.entry(svc.clone()).or_insert(port);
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
                addrs.insert(
                    lname.trim_end_matches('.').to_string(),
                    IpAddr::V4(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3])),
                );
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
    sdp.lines()
        .find_map(|l| l.strip_prefix("s="))
        .map(|s| s.trim().chars().take(80).collect())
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
                let v: String = text[s + open.len()..s + e]
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(80)
                    .collect();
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
    /// SDP-Texte der SAP-Ankündigungen (je Sitzungsname einmal, max. 16)
    pub sap_sdp: Vec<String>,
    pub qdp: Option<BTreeMap<String, String>>,
    pub light: Option<LightInfo>,
    /// Crestron-Autodiscovery bzw. AMX-Beacon (siehe platforms.rs)
    pub platform: Option<crate::platforms::PlatformInfo>,
    pub evidence: Vec<Evidence>,
    /// Versionen/Varianten (siehe avvar.rs)
    pub variants: Vec<crate::avvar::Variant>,
}

/// IPv4-Adresse einer Schnittstelle (für IP_MULTICAST_IF / Gruppenbeitritt).
pub(crate) fn iface_v4(iface: Option<&str>) -> Option<Ipv4Addr> {
    let name = iface?;
    crate::netif::list().into_iter().find_map(|n| {
        if n.name == name {
            n.addr.parse::<Ipv4Addr>().ok()
        } else {
            None
        }
    })
}

/// Eigene IPv4-Adressen für Multicast ohne gewählte Schnittstelle: alle LAN-
/// und WLAN-Schnittstellen (ohne Loopback und virtuelle Brücken), damit Geräte
/// in beiden Netzen gefunden werden – nicht nur an der Default-Route.
pub(crate) fn mcast_locals(iface: Option<&str>) -> Vec<Ipv4Addr> {
    if let Some(a) = iface_v4(iface) {
        return vec![a];
    }
    if iface.is_some() {
        return vec![Ipv4Addr::UNSPECIFIED];
    }
    let mut v: Vec<Ipv4Addr> = crate::netif::v4_nets()
        .into_iter()
        .filter(|(_, _, _, k)| {
            matches!(
                k,
                crate::netif::IfKind::Wired | crate::netif::IfKind::Wireless
            )
        })
        .map(|(_, a, _, _)| a)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Multicast-Gruppe auf allen passenden Schnittstellen beitreten (mindestens
/// einer muss klappen; sonst Kernel-Standard wie bisher).
fn join_group(s: &socket2::Socket, group: &Ipv4Addr, iface: Option<&str>) -> std::io::Result<()> {
    let mut ok = false;
    let mut last = None;
    for local in mcast_locals(iface) {
        match s.join_multicast_v4(group, &local) {
            Ok(()) => ok = true,
            Err(e) => last = Some(e),
        }
    }
    if ok {
        return Ok(());
    }
    match s.join_multicast_v4(group, &Ipv4Addr::UNSPECIFIED) {
        Ok(()) => Ok(()),
        Err(e) => Err(last.unwrap_or(e)),
    }
}

/// mDNS-Query senden – ohne gewählte Schnittstelle einmal je LAN/WLAN-Netz
/// (IP_MULTICAST_IF umschalten), sonst ginge sie nur über die Default-Route.
pub(crate) async fn send_mdns(
    s: &tokio::net::UdpSocket,
    query: &[u8],
    dst: SocketAddr,
    iface: Option<&str>,
) {
    if iface.is_some() {
        let _ = s.send_to(query, dst).await;
        return;
    }
    let locals = mcast_locals(None);
    if locals.len() <= 1 {
        let _ = s.send_to(query, dst).await;
        return;
    }
    for a in locals {
        if socket2::SockRef::from(s).set_multicast_if_v4(&a).is_ok() {
            let _ = s.send_to(query, dst).await;
        }
    }
}

pub(crate) fn mcast_listener(
    port: u16,
    group: Ipv4Addr,
    iface: Option<&str>,
) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    crate::netif::reuse_port(&s);
    if let Some(dev) = iface {
        crate::netif::bind_socket(&s, dev, false, false)?;
    }
    let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, port).into();
    s.bind(&bind.into())?;
    join_group(&s, &group, iface)?;
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

fn mdns_socket(iface: Option<&str>) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    if let Some(dev) = iface {
        crate::netif::bind_socket(&s, dev, false, false)?;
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

/// Optionen der Lichtproben: sACN mithören und ArtPoll an diese Adressen senden
/// (Broadcast der gescannten lokalen Netze bzw. Unicast an geroutete Ziele).
#[derive(Debug, Clone, Default)]
pub struct LightProbe {
    pub artpoll_to: Vec<Ipv4Addr>,
}

/// Optionen der Plattform-Proben: Crestron-Autodiscovery an diese Adressen senden
/// (wie ArtPoll: Broadcast der gescannten lokalen Netze bzw. Unicast), AMX-Beacons mithören.
#[derive(Debug, Clone, Default)]
pub struct PlatformProbe {
    pub crestron_to: Vec<Ipv4Addr>,
}

async fn send_crestron(s: &tokio::net::UdpSocket, to: &[Ipv4Addr]) {
    let q = crate::platforms::crestron_query("avpilot");
    for (i, a) in to.iter().enumerate() {
        let _ = s
            .send_to(&q, SocketAddr::from((*a, crate::platforms::CRESTRON_PORT)))
            .await;
        if i % 64 == 63 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn record_platform(f: &mut PassiveFinding, p: crate::platforms::PlatformInfo) {
    if let Some(std) = p.platform {
        f.evidence.push(Evidence {
            standard: std,
            source: p.source.clone(),
        });
    }
    match &mut f.platform {
        Some(x) => x.merge(p),
        None => f.platform = Some(p),
    }
}

async fn send_artpolls(s: &tokio::net::UdpSocket, to: &[Ipv4Addr]) {
    let poll = build_artpoll();
    for (i, a) in to.iter().enumerate() {
        let _ = s.send_to(&poll, SocketAddr::from((*a, ARTNET_PORT))).await;
        // Unicast-Serien leicht drosseln (max. ~1000 Pakete/s)
        if i % 64 == 63 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

/// Lauscht `dur` lang (mit `av`) auf mDNS-Antworten (Legacy-Unicast-Query), SAP und QDP,
/// mit `light` zusätzlich auf sACN und Art-Net (inkl. ArtPoll-Abfrage).
/// Fehler einzelner Proben (z. B. Port belegt) werden still übergangen.
pub async fn passive_probe(
    iface: Option<String>,
    dur: Duration,
    av: bool,
    light: Option<LightProbe>,
    plat: Option<PlatformProbe>,
) -> HashMap<IpAddr, PassiveFinding> {
    let iface_ref = iface.as_deref();
    let mdns = if av {
        mdns_socket(iface_ref).ok()
    } else {
        None
    };
    let sap = if av {
        mcast_listener(9875, Ipv4Addr::new(239, 255, 255, 255), iface_ref).ok()
    } else {
        None
    };
    let qdp = if av {
        mcast_listener(2467, Ipv4Addr::new(224, 0, 23, 175), iface_ref).ok()
    } else {
        None
    };
    let sacn = light.as_ref().and_then(|_| sacn_listener(iface_ref).ok());
    let artnet = light.as_ref().and_then(|_| artnet_socket(iface_ref).ok());
    let artpoll_to = light.map(|l| l.artpoll_to).unwrap_or_default();
    let crestron = plat
        .as_ref()
        .and_then(|_| crate::platforms::crestron_socket(iface_ref, true).ok());
    let amx = plat.as_ref().and_then(|_| {
        mcast_listener(
            crate::platforms::AMX_BEACON_PORT,
            crate::platforms::AMX_BEACON_GROUP,
            iface_ref,
        )
        .ok()
    });
    let svsi_disc = plat.as_ref().and_then(|_| {
        mcast_listener(
            crate::platforms::SVSI_DISCOVERY_PORT,
            crate::platforms::SVSI_DISCOVERY_GROUP,
            iface_ref,
        )
        .ok()
    });
    let crestron_to = plat.map(|p| p.crestron_to).unwrap_or_default();
    let own = local_v4_addrs();
    let mut found: HashMap<IpAddr, PassiveFinding> = HashMap::new();
    let mdns_dst: SocketAddr = (Ipv4Addr::new(224, 0, 0, 251), 5353).into();
    let query = build_mdns_query();
    if let Some(s) = &mdns {
        send_mdns(s, &query, mdns_dst, iface_ref).await;
    }
    if let Some(s) = &artnet {
        send_artpolls(s, &artpoll_to).await;
    }
    if let Some(s) = &crestron {
        send_crestron(s, &crestron_to).await;
    }
    let deadline = tokio::time::Instant::now() + dur;
    let mut resent = false;
    let (mut b1, mut b2, mut b3) = (vec![0u8; 9000], vec![0u8; 9000], vec![0u8; 9000]);
    let (mut b4, mut b5) = (vec![0u8; 2048], vec![0u8; 2048]);
    let (mut b6, mut b7, mut b8) = (vec![0u8; 4096], vec![0u8; 2048], vec![0u8; 4096]);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() || found.len() > 2048 {
            break;
        }
        // Query nach der Hälfte der Zeit einmal wiederholen (verlorene Pakete)
        if !resent && left < dur / 2 {
            resent = true;
            if let Some(s) = &mdns {
                send_mdns(s, &query, mdns_dst, iface_ref).await;
            }
            if let Some(s) = &artnet {
                send_artpolls(s, &artpoll_to).await;
            }
            if let Some(s) = &crestron {
                send_crestron(s, &crestron_to).await;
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
                            for std in mdns_standards(svc) {
                                f.evidence.push(Evidence { standard: std, source: format!("mDNS {}", svc.trim_end_matches(".local")) });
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
                            if f.sap_sessions.len() < 16 && !f.sap_sessions.contains(&name) {
                                f.sap_sessions.push(name);
                                if sdp.len() <= crate::streams::MAX_SDP { f.sap_sdp.push(sdp.clone()); }
                            }
                        }
                        f.evidence.extend(sdp_hints(&sdp));
                        crate::avvar::extend(&mut f.variants, crate::avvar::from_sdp(&sdp));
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
            r = async { match &sacn { Some(s) => s.recv_from(&mut b4).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    if let Some(p) = parse_sacn(&b4[..n]) {
                        record_sacn(found.entry(from.ip()).or_default(), p);
                    }
                }
            }
            r = async { match &artnet { Some(s) => s.recv_from(&mut b5).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    if !own.contains(&from.ip()) {
                        if let Some(p) = parse_artnet(&b5[..n]) {
                            // ArtPollReply nennt die Knoten-IP (z. B. bei Bind-Index-Antworten)
                            let ip = match &p { ArtPacket::PollReply(ArtNode { ip: Some(a), .. }) => IpAddr::V4(*a), _ => from.ip() };
                            record_artnet(found.entry(ip).or_default(), p);
                        }
                    }
                }
            }
            r = async { match &crestron { Some(s) => s.recv_from(&mut b6).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    if !own.contains(&from.ip()) {
                        if let Some(p) = crate::platforms::parse_crestron_reply(&b6[..n]) {
                            record_platform(found.entry(from.ip()).or_default(), p);
                        }
                    }
                }
            }
            r = async { match &amx { Some(s) => s.recv_from(&mut b7).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    if let Some(p) = crate::platforms::parse_amx_beacon(&b7[..n]) {
                        record_platform(found.entry(from.ip()).or_default(), p);
                    }
                }
            }
            r = async { match &svsi_disc { Some(s) => s.recv_from(&mut b8).await, None => std::future::pending().await } } => {
                if let Ok((n, from)) = r {
                    if !own.contains(&from.ip()) {
                        let p = crate::platforms::parse_svsi_discovery(&b8[..n]);
                        record_platform(found.entry(from.ip()).or_default(), p);
                    }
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
// Lichtsteuerung: sACN (ANSI E1.31) und Art-Net
// ---------------------------------------------------------------------------

/// sACN-Port und Universe-Discovery-Universum (E1.31-2018, Abschnitt 8/9).
pub const SACN_PORT: u16 = 5568;
pub const SACN_DISCOVERY_UNIVERSE: u16 = 64214;
/// Mitgehörte sACN-Universen (1..=N). Linux erlaubt standardmäßig 20
/// Multicast-Mitgliedschaften pro Socket (igmp_max_memberships).
pub const SACN_LISTEN_UNIVERSES: u16 = 16;
pub const ARTNET_PORT: u16 = 6454;

const ACN_ID: &[u8; 12] = b"ASC-E1.17\0\0\0";

/// Multicast-Gruppe eines sACN-Universums: 239.255.<hi>.<lo>.
pub fn sacn_group(universe: u16) -> Ipv4Addr {
    Ipv4Addr::new(239, 255, (universe >> 8) as u8, (universe & 0xff) as u8)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SacnKind {
    Data { universe: u16, priority: u8 },
    Discovery { universes: Vec<u16> },
    Sync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SacnPacket {
    pub source: String,
    pub kind: SacnKind,
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end])
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>()
        .trim()
        .to_string()
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// sACN-Paket (E1.31 Data, Universe Discovery oder Sync) auswerten.
pub fn parse_sacn(buf: &[u8]) -> Option<SacnPacket> {
    if buf.len() < 49 || buf[0..2] != [0x00, 0x10] || &buf[4..16] != ACN_ID {
        return None;
    }
    let root = be32(buf, 18)?;
    let framing = be32(buf, 40)?;
    match (root, framing) {
        // VECTOR_ROOT_E131_DATA / VECTOR_E131_DATA_PACKET
        (0x0000_0004, 0x0000_0002) if buf.len() >= 115 => Some(SacnPacket {
            source: cstr(&buf[44..108]),
            kind: SacnKind::Data {
                universe: u16::from_be_bytes([buf[113], buf[114]]),
                priority: buf[108],
            },
        }),
        // VECTOR_ROOT_E131_EXTENDED / VECTOR_E131_EXTENDED_DISCOVERY
        (0x0000_0008, 0x0000_0002) if buf.len() >= 120 => {
            let universes = buf[120..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .filter(|u| (1..=63999).contains(u))
                .take(512)
                .collect();
            Some(SacnPacket {
                source: cstr(&buf[44..108]),
                kind: SacnKind::Discovery { universes },
            })
        }
        // VECTOR_E131_EXTENDED_SYNCHRONIZATION (ohne Quellnamen)
        (0x0000_0008, 0x0000_0001) => Some(SacnPacket {
            source: String::new(),
            kind: SacnKind::Sync,
        }),
        _ => None,
    }
}

/// Art-Net-Knoten aus einer ArtPollReply (Art-Net 4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ArtNode {
    pub ip: Option<Ipv4Addr>,
    pub short_name: String,
    pub long_name: String,
    pub report: String,
    pub firmware: u16,
    pub oem: u16,
    pub esta: u16,
    pub ports: u8,
    /// 15-Bit-Port-Adressen (Net:Sub-Net:Universe) der Ein-/Ausgänge
    pub port_addresses: Vec<u16>,
    pub rdm: bool,
    pub mac: Option<String>,
    /// Art-Net-Fassung aus Status2/Status3: 4 = Art-Net 4, 3 = Art-Net 3 oder 4
    /// (15-Bit-Port-Adressen), 2 = Art-Net I/II (8-Bit), 0 = unbekannt
    pub rev: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtPacket {
    Poll,
    PollReply(ArtNode),
    Dmx { port_address: u16 },
    TodData,
    Other(u16),
}

const ARTNET_ID: &[u8; 8] = b"Art-Net\0";

/// ArtPoll (Art-Net 4, Protokollversion 14). Flags = 0: keine Abo-Antworten
/// bei Änderungen, keine Diagnosemeldungen – reine einmalige Abfrage.
pub fn build_artpoll() -> Vec<u8> {
    let mut p = ARTNET_ID.to_vec();
    p.extend_from_slice(&[0x00, 0x20, 0, 14, 0x00, 0x00]);
    p
}

/// Art-Net-Paket auswerten (ArtPoll, ArtPollReply, ArtDmx, ArtTodData).
pub fn parse_artnet(buf: &[u8]) -> Option<ArtPacket> {
    if buf.len() < 10 || &buf[0..8] != ARTNET_ID {
        return None;
    }
    let op = u16::from_le_bytes([buf[8], buf[9]]);
    Some(match op {
        0x2000 => ArtPacket::Poll,
        0x2100 if buf.len() >= 207 => {
            let ip = Ipv4Addr::new(buf[10], buf[11], buf[12], buf[13]);
            let (net, sub) = (buf[18] as u16 & 0x7f, buf[19] as u16 & 0x0f);
            let ports = buf[173].min(4);
            let mut port_addresses = Vec::new();
            for i in 0..ports as usize {
                let ptype = buf[174 + i];
                // Bit 7 = Ausgang, Bit 6 = Eingang; SwOut bzw. SwIn liefern das Universum
                let sw = if ptype & 0x80 != 0 {
                    buf[190 + i]
                } else {
                    buf[186 + i]
                } as u16
                    & 0x0f;
                let pa = (net << 8) | (sub << 4) | sw;
                if ptype & 0xc0 != 0 && !port_addresses.contains(&pa) {
                    port_addresses.push(pa);
                }
            }
            let mac = &buf[201..207];
            // Status2 (Byte 212): Bit 3 = 15-Bit-Port-Adresse (Art-Net 3/4), Bit 4 = Umschaltung
            // Art-Net/sACN (Art-Net 4); Status3 (Byte 217) gibt es erst ab Art-Net 4.
            let rev = match (buf.get(212), buf.get(217)) {
                (Some(s2), s3) if s2 & 0x08 != 0 => {
                    if s2 & 0x10 != 0 || s3.is_some_and(|x| *x != 0) {
                        4
                    } else {
                        3
                    }
                }
                (Some(_), _) => 2,
                (None, _) => 0,
            };
            ArtPacket::PollReply(ArtNode {
                rev,
                ip: if ip.is_unspecified() { None } else { Some(ip) },
                short_name: cstr(&buf[26..44]),
                long_name: cstr(&buf[44..108]),
                report: cstr(&buf[108..172]),
                firmware: u16::from_be_bytes([buf[16], buf[17]]),
                oem: u16::from_be_bytes([buf[20], buf[21]]),
                esta: u16::from_le_bytes([buf[24], buf[25]]),
                ports,
                port_addresses,
                // Status1 Bit 1: RDM-fähig
                rdm: buf[23] & 0x02 != 0,
                mac: if mac.iter().all(|b| *b == 0) {
                    None
                } else {
                    Some(
                        mac.iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<Vec<_>>()
                            .join(":"),
                    )
                },
            })
        }
        0x5000 if buf.len() >= 18 => ArtPacket::Dmx {
            port_address: u16::from_le_bytes([buf[14], buf[15]]) & 0x7fff,
        },
        0x8100 => ArtPacket::TodData,
        o => ArtPacket::Other(o),
    })
}

/// Was die Lichtproben über einen Host herausgefunden haben.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LightInfo {
    /// sACN-Quellname (E1.31 Source Name)
    pub sacn_source: Option<String>,
    /// gesendete sACN-Universen (aus Datenpaketen und Universe Discovery)
    pub sacn_universes: BTreeSet<u16>,
    /// Art-Net-Knoten (Antwort auf ArtPoll)
    pub artnet: Option<ArtNode>,
    /// Host sendet selbst ArtPoll (Lichtpult/Controller)
    pub artnet_controller: bool,
    /// per ArtDmx gesendete Port-Adressen (Broadcast-DMX)
    pub artnet_dmx: BTreeSet<u16>,
}

/// Ziele für ArtPoll: Broadcast-Adressen der lokalen Netze, in denen gescannt
/// wird (bei gewählter Schnittstelle nur deren Netze). Liegt kein Ziel in einem
/// lokalen Netz (geroutet), werden die Ziele einzeln per Unicast befragt.
pub fn artpoll_targets(iface: Option<&str>, targets: &[IpAddr]) -> Vec<Ipv4Addr> {
    let nets: Vec<(u32, u32)> = crate::netif::list()
        .into_iter()
        .filter(|n| iface.is_none_or(|i| i == n.name))
        .filter_map(|n| {
            let addr = n.addr.parse::<Ipv4Addr>().ok()?;
            let prefix = n.prefix?;
            if addr.is_loopback() || !(1..=30).contains(&prefix) {
                return None;
            }
            let mask = u32::MAX << (32 - prefix as u32);
            Some((u32::from(addr) & mask, mask))
        })
        .collect();
    artpoll_targets_for(&nets, targets)
}

/// Kern von [`artpoll_targets`] (testbar): `nets` = (Netzadresse, Maske).
pub fn artpoll_targets_for(nets: &[(u32, u32)], targets: &[IpAddr]) -> Vec<Ipv4Addr> {
    let mut out: BTreeSet<Ipv4Addr> = BTreeSet::new();
    let mut unicast = 0;
    for t in targets {
        let IpAddr::V4(a) = t else { continue };
        let a = u32::from(*a);
        match nets.iter().find(|(net, mask)| a & mask == *net) {
            Some((net, mask)) => {
                out.insert(Ipv4Addr::from(net | !mask));
            }
            None if unicast < 1024 => {
                unicast += 1;
                out.insert(Ipv4Addr::from(a));
            }
            None => {}
        }
    }
    out.into_iter().collect()
}

fn sacn_listener(iface: Option<&str>) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    crate::netif::reuse_port(&s);
    if let Some(dev) = iface {
        crate::netif::bind_socket(&s, dev, false, false)?;
    }
    let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, SACN_PORT).into();
    s.bind(&bind.into())?;
    join_group(&s, &sacn_group(SACN_DISCOVERY_UNIVERSE), iface)?;
    for u in 1..=SACN_LISTEN_UNIVERSES {
        let _ = join_group(&s, &sacn_group(u), iface);
    }
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

fn artnet_socket(iface: Option<&str>) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let make = |port: u16| -> Result<Socket> {
        let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        s.set_reuse_address(true)?;
        crate::netif::reuse_port(&s);
        s.set_broadcast(true)?;
        if let Some(dev) = iface {
            crate::netif::bind_socket(&s, dev, false, false)?;
        }
        let bind: SocketAddr = (Ipv4Addr::UNSPECIFIED, port).into();
        s.bind(&bind.into())?;
        Ok(s)
    };
    // Art-Net-4-Knoten antworten an Port 6454 des Pollers; ist er belegt,
    // wenigstens von einem freien Port aus fragen (ältere Knoten antworten dorthin)
    let s = make(ARTNET_PORT).or_else(|_| make(0))?;
    s.set_nonblocking(true)?;
    Ok(tokio::net::UdpSocket::from_std(s.into())?)
}

pub(crate) fn local_v4_addrs() -> BTreeSet<IpAddr> {
    crate::netif::list()
        .into_iter()
        .filter_map(|n| n.addr.parse::<IpAddr>().ok())
        .collect()
}

fn record_sacn(f: &mut PassiveFinding, p: SacnPacket) {
    let l = f.light.get_or_insert_with(LightInfo::default);
    if !p.source.is_empty() && l.sacn_source.is_none() {
        l.sacn_source = Some(p.source.clone());
    }
    match p.kind {
        SacnKind::Data { universe, .. } => {
            if l.sacn_universes.len() < 512 {
                l.sacn_universes.insert(universe);
            }
            f.evidence.push(Evidence {
                standard: AvStandard::Sacn,
                source: "sACN-Datenstrom (E1.31)".into(),
            });
        }
        SacnKind::Discovery { universes } => {
            for u in universes {
                if l.sacn_universes.len() < 512 {
                    l.sacn_universes.insert(u);
                }
            }
            f.evidence.push(Evidence {
                standard: AvStandard::Sacn,
                source: "sACN Universe Discovery (E1.31)".into(),
            });
        }
        SacnKind::Sync => {
            f.evidence.push(Evidence {
                standard: AvStandard::Sacn,
                source: "sACN-Synchronisation (E1.31)".into(),
            });
        }
    }
}

fn record_artnet(f: &mut PassiveFinding, p: ArtPacket) {
    let l = f.light.get_or_insert_with(LightInfo::default);
    match p {
        ArtPacket::Poll => {
            l.artnet_controller = true;
            f.evidence.push(Evidence {
                standard: AvStandard::Artnet,
                source: "Art-Net ArtPoll (Controller/Pult)".into(),
            });
        }
        ArtPacket::PollReply(node) => {
            let label = match node.rev {
                4 => Some("Art-Net 4"),
                3 => Some("Art-Net 3/4"),
                2 => Some("Art-Net I/II (8-Bit-Port-Adressen)"),
                _ => None,
            };
            if let Some(l) = label {
                crate::avvar::push(
                    &mut f.variants,
                    crate::avvar::var(AvStandard::Artnet, l, "ArtPollReply Status2/Status3"),
                );
            }
            crate::avvar::extend(
                &mut f.variants,
                crate::avvar::from_text(&node.long_name, "Art-Net-Name", false),
            );
            if node.rdm {
                f.evidence.push(Evidence {
                    standard: AvStandard::Rdm,
                    source: "ArtPollReply: RDM-fähig".into(),
                });
            }
            f.evidence.extend(
                text_hints(
                    &format!("{} {}", node.short_name, node.long_name),
                    "Art-Net-Name",
                )
                .into_iter()
                .filter(|e| e.standard != AvStandard::Artnet),
            );
            f.evidence.push(Evidence {
                standard: AvStandard::Artnet,
                source: "Art-Net ArtPollReply".into(),
            });
            // mehrere Antworten (Bind-Index) eines Geräts: Ports zusammenführen
            match &mut l.artnet {
                Some(n) => {
                    for pa in node.port_addresses {
                        if !n.port_addresses.contains(&pa) && n.port_addresses.len() < 64 {
                            n.port_addresses.push(pa);
                        }
                    }
                    // wiederholte Antworten (zweiter ArtPoll) nicht doppelt zählen
                    n.ports = n
                        .ports
                        .max(node.ports)
                        .max(n.port_addresses.len().min(255) as u8);
                    n.rdm |= node.rdm;
                }
                None => l.artnet = Some(node),
            }
        }
        ArtPacket::Dmx { port_address } => {
            if l.artnet_dmx.len() < 64 {
                l.artnet_dmx.insert(port_address);
            }
            f.evidence.push(Evidence {
                standard: AvStandard::Artnet,
                source: "Art-Net ArtDmx".into(),
            });
        }
        ArtPacket::TodData => {
            f.evidence.push(Evidence {
                standard: AvStandard::Rdm,
                source: "Art-Net ArtTodData (RDM)".into(),
            });
        }
        ArtPacket::Other(_) => {
            f.evidence.push(Evidence {
                standard: AvStandard::Artnet,
                source: "Art-Net-Paket".into(),
            });
        }
    }
}

/// Port-Adresse als Net:Sub-Net:Universe (Art-Net-Schreibweise; im Frontend: portAddr()).
#[cfg(test)]
pub fn port_address_str(pa: u16) -> String {
    format!("{}:{}:{}", (pa >> 8) & 0x7f, (pa >> 4) & 0x0f, pa & 0x0f)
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
        (
            "urn:x-nmos:cap:transport:hkep",
            "IS-04 Capability transport:hkep",
        ),
        (
            "urn:x-nmos:cap:transport:privacy",
            "IS-04 Capability transport:privacy",
        ),
        (
            "urn:x-nmos:cap:transport:usb_class",
            "IS-04 Capability transport:usb_class",
        ),
        (
            "urn:x-nmos:transport:usb",
            "IS-04 Transport urn:x-nmos:transport:usb",
        ),
        ("application/usb", "IS-04 media_type application/usb"),
        ("\"hkep\"", "IS-04 Sender-Attribut hkep"),
        ("\"privacy\"", "IS-04 Sender-Attribut privacy"),
        ("urn:x-matrox:hkep", "IS-04 Sender-Attribut hkep"),
        ("urn:x-matrox:privacy", "IS-04 Sender-Attribut privacy"),
        ("urn:x-matrox:info_block", "IS-04 IPMX-Info-Block"),
    ];
    for (needle, label) in checks {
        if low.contains(needle) && !out.iter().any(|e: &Evidence| e.source == *label) {
            out.push(Evidence {
                standard: AvStandard::Ipmx,
                source: label.to_string(),
            });
        }
    }
    if contains_word(&low, "ipmx") {
        out.push(Evidence {
            standard: AvStandard::Ipmx,
            source: "IS-04: „IPMX“".into(),
        });
    }
    // Medienformate der Flows/Sender: ST 2110 (-20/-30/-40), JPEG XS und ST 2022-6
    for (needle, std, label) in [
        (
            "\"video/raw\"",
            AvStandard::St2110,
            "IS-04 media_type video/raw (ST 2110-20)",
        ),
        (
            "\"audio/l24\"",
            AvStandard::St2110,
            "IS-04 media_type audio/L24 (ST 2110-30)",
        ),
        (
            "\"video/smpte291\"",
            AvStandard::St2110,
            "IS-04 media_type video/smpte291 (ST 2110-40)",
        ),
        (
            "video/jxsv",
            AvStandard::JpegXs,
            "IS-04 media_type video/jxsv",
        ),
        (
            "video/smpte2022-6",
            AvStandard::St2022,
            "IS-04 media_type video/SMPTE2022-6",
        ),
    ] {
        if low.contains(needle) {
            out.push(Evidence {
                standard: std,
                source: label.into(),
            });
        }
    }
    out
}

/// Minimaler HTTP/1.0-GET (nur lesend, max. 512 KiB, kurze Timeouts), optional an
/// eine Schnittstelle gebunden. Liefert den Body bei Status 200.
pub(crate) async fn http_get(
    ip: IpAddr,
    port: u16,
    path: &str,
    iface: Option<&str>,
) -> Option<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let sock = match ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4().ok()?,
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6().ok()?,
    };
    if let Some(dev) = iface {
        crate::netif::bind_tcp(&sock, dev, ip.is_ipv6()).ok()?;
    }
    let addr = SocketAddr::new(ip, port);
    let mut s = tokio::time::timeout(Duration::from_millis(800), sock.connect(addr))
        .await
        .ok()?
        .ok()?;
    let host = match ip {
        IpAddr::V6(v6) => format!("[{v6}]:{port}"),
        IpAddr::V4(v4) => format!("{v4}:{port}"),
    };
    let req = format!("GET {path} HTTP/1.0\r\nHost: {host}\r\nAccept: application/json\r\nConnection: close\r\n\r\n");
    tokio::time::timeout(Duration::from_millis(800), s.write_all(req.as_bytes()))
        .await
        .ok()?
        .ok()?;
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
    let status_ok = head
        .lines()
        .next()
        .map(|l| l.split_whitespace().nth(1) == Some("200"))
        .unwrap_or(false);
    if status_ok {
        Some(body.to_string())
    } else {
        None
    }
}

/// Fragt die IS-04-Node-API nach Senders/Receivers/Devices/Flows ab und sucht IPMX-Merkmale;
/// dazu Versionen/Spezifikationen (IS-04-Versionen, IS-05/-07/-08/-11/-12 aus den
/// Device-Controls, ST 2110-Teile aus den Medienformaten). Höchste angebotene Version,
/// sonst v1.3 (von IPMX vorausgesetzt).
pub async fn probe_nmos_ipmx(
    ip: IpAddr,
    port: u16,
    iface: Option<String>,
) -> (Vec<Evidence>, Vec<crate::avvar::Variant>) {
    let mut out: Vec<Evidence> = Vec::new();
    let mut vars = Vec::new();
    let ifr = iface.as_deref();
    let mut ver = "v1.3".to_string();
    if let Some(body) = http_get(ip, port, "/x-nmos/node/", ifr).await {
        let list = crate::avvar::nmos_versions(&body);
        if let (Some(lo), Some(hi)) = (list.first(), list.last()) {
            let label = if lo == hi {
                format!("IS-04 {hi}")
            } else {
                format!("IS-04 {lo}–{hi}")
            };
            crate::avvar::push(
                &mut vars,
                crate::avvar::var(AvStandard::Nmos, label, "Node-API /x-nmos/node/"),
            );
            ver = hi.clone();
        }
    }
    if let Some(body) = http_get(ip, port, "/x-nmos/", ifr).await {
        crate::avvar::extend(&mut vars, crate::avvar::nmos_apis(&body));
    }
    for res in ["senders/", "receivers/", "self/", "flows/", "devices/"] {
        let path = format!("/x-nmos/node/{ver}/{res}");
        if let Some(body) = http_get(ip, port, &path, ifr).await {
            for e in nmos_ipmx_hints(&body) {
                if !out.contains(&e) {
                    out.push(e);
                }
            }
            crate::avvar::extend(&mut vars, crate::avvar::nmos_controls(&body));
        }
    }
    (out, vars)
}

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
        // Enterprise-Nummern (IANA) der Hersteller-Plattformen
        let o = o.trim_start_matches('.');
        if o == "1.3.6.1.4.1.3212" || o.starts_with("1.3.6.1.4.1.3212.") {
            out.push(Evidence {
                standard: AvStandard::Crestron,
                source: "sysObjectID (Crestron 3212)".into(),
            });
        }
        out.extend(crate::customstd::oid_matches(o));
    }
    out
}

/// Evidenzen zu einer sortierten, eindeutigen Standardliste zusammenfassen.
/// Eigene Standards zählen nur, solange sie existieren, aktiv sind und (bei „alle Merkmale“)
/// jede angegebene Merkmalsart einen Treffer hat (siehe customstd::accepted).
pub fn standards_of(ev: &[Evidence]) -> Vec<AvStandard> {
    let set: BTreeSet<AvStandard> = ev.iter().map(|e| e.standard).collect();
    set.into_iter()
        .filter(|s| match s.custom_id() {
            Some(id) => crate::customstd::accepted(id, ev),
            None => true,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mdns_query_and_response_roundtrip() {
        let q = build_mdns_query();
        // eigene Standards (customstd) können parallel laufende Tests ergänzt haben
        assert!(q[5] as usize >= MDNS_SERVICES.len());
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
    fn mdns_custom_service_type() {
        // eigener Standard mit mDNS-Typ: in der Anfrage enthalten, Antwort wird zugeordnet
        crate::customstd::install(&[crate::customstd::CustomStandard {
            id: "mdnstest".into(),
            name: "mDNS-Test".into(),
            enabled: true,
            mdns_services: vec!["_avpilot-test._tcp.local".into()],
            ..Default::default()
        }]);
        assert!(mdns_service_types()
            .iter()
            .any(|s| s == "_avpilot-test._tcp.local"));
        let mut r = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        dns_name(&mut r, "_avpilot-test._tcp.local");
        r.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 120]);
        let mut rd = Vec::new();
        dns_name(&mut rd, "Wand 1._avpilot-test._tcp.local");
        r.extend_from_slice(&(rd.len() as u16).to_be_bytes());
        r.extend_from_slice(&rd);
        let mut info = MdnsInfo::default();
        parse_mdns(&r, &mut info, &mut HashMap::new()).unwrap();
        assert!(info.services.contains("_avpilot-test._tcp.local"));
        let st = mdns_standards("_avpilot-test._tcp.local");
        assert_eq!(
            st,
            vec![AvStandard::Custom(CustomId::new("mdnstest").unwrap())]
        );
        let ev = vec![Evidence {
            standard: st[0],
            source: "mDNS _avpilot-test._tcp".into(),
        }];
        assert_eq!(standards_of(&ev), st);
        crate::customstd::install(&[]);
        assert!(standards_of(&ev).is_empty()); // gelöschte Standards zählen nicht mehr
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
        assert_eq!(
            standards_of(&sdp_hints(&body)),
            vec![AvStandard::Aes67, AvStandard::Ptp]
        );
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
        assert!(text_hints("Q-SYS Core 110f", "x")
            .iter()
            .any(|e| e.standard == AvStandard::Qsys));
        assert_eq!(
            oui_vendor("00-1D-C1-12-34-56"),
            Some(("Audinate", Some(AvStandard::Dante)))
        );
        assert_eq!(oui_vendor("aa:bb:cc:00:00:00"), None);
    }

    #[test]
    fn sdvoe_detection() {
        assert_eq!(
            standards_of(&text_hints("Lightware HDMI-TPN-TX SDVoE 10G encoder", "x")),
            vec![AvStandard::Sdvoe, AvStandard::Lightware]
        );
        assert_eq!(
            standards_of(&text_hints("BlueRiver NT2000 transmitter", "x")),
            vec![AvStandard::Sdvoe]
        );
        assert!(text_hints("riverside office", "x").is_empty());
        assert!(PORT_HINTS
            .iter()
            .any(|(p, s, _)| *p == 6970 && *s == AvStandard::Sdvoe));
    }

    #[test]
    fn ipmx_detection() {
        let sdp = "v=0\r\ns=Desk 4K\r\na=hkep:5000 IN IP4 10.0.0.5 1 0\r\nm=video 5004 RTP/AVP 96\r\na=rtpmap:96 raw/90000\r\na=privacy:protocol=RTP;mode=AES-128-CTR\r\n";
        let st = standards_of(&sdp_hints(sdp));
        assert!(st.contains(&AvStandard::Ipmx) && st.contains(&AvStandard::St2110));
        // reines ST 2110 ist kein IPMX
        assert!(!standards_of(&sdp_hints(
            "m=video 5004 RTP/AVP 96\r\na=rtpmap:96 raw/90000\r\n"
        ))
        .contains(&AvStandard::Ipmx));
        let senders = r#"[{"id":"x","transport":"urn:x-nmos:transport:rtp.mcast","caps":{"constraint_sets":[{"urn:x-nmos:cap:transport:hkep":{"enum":[true]}}]}}]"#;
        assert_eq!(
            standards_of(&nmos_ipmx_hints(senders)),
            vec![AvStandard::Ipmx]
        );
        assert!(nmos_ipmx_hints(r#"[{"transport":"urn:x-nmos:transport:rtp"}]"#).is_empty());
        assert!(!nmos_ipmx_hints(
            r#"[{"transport":"urn:x-nmos:transport:usb","media_type":"application/usb"}]"#
        )
        .is_empty());
    }

    #[tokio::test]
    async fn nmos_probe_against_fake_node() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            for _ in 0..7 {
                let (mut s, _) = l.accept().await.unwrap();
                let mut b = [0u8; 1024];
                let n = s.read(&mut b).await.unwrap();
                let req = String::from_utf8_lossy(&b[..n]).to_string();
                let body = if req.starts_with("GET /x-nmos/node/v1.3/senders/") {
                    r#"[{"hkep":true}]"#
                } else if req.starts_with("GET /x-nmos/node/ ") {
                    r#"["v1.2/","v1.3/"]"#
                } else if req.starts_with("GET /x-nmos/ ") {
                    r#"["node/","connection/"]"#
                } else if req.starts_with("GET /x-nmos/node/v1.3/devices/") {
                    r#"[{"controls":[{"type":"urn:x-nmos:control:sr-ctrl/v1.1"}]}]"#
                } else if req.starts_with("GET /x-nmos/node/v1.3/flows/") {
                    r#"[{"media_type":"video/raw"}]"#
                } else {
                    "[]"
                };
                let _ = s
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{body}")
                            .as_bytes(),
                    )
                    .await;
            }
        });
        let (ev, vars) = probe_nmos_ipmx("127.0.0.1".parse().unwrap(), port, None).await;
        // Flow video/raw zählt als ST 2110 (-20)
        assert_eq!(
            standards_of(&ev),
            vec![AvStandard::St2110, AvStandard::Ipmx]
        );
        let labels: Vec<&str> = vars.iter().map(|v| v.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "IS-04 v1.2–v1.3",
                "IS-05",
                "ST 2110-20 (Video unkomprimiert)",
                "IS-05 v1.1"
            ]
        );
    }

    fn sacn_packet(root: u32, framing: u32, name: &str, tail: &[u8]) -> Vec<u8> {
        let mut p = vec![0x00, 0x10, 0x00, 0x00];
        p.extend_from_slice(b"ASC-E1.17\0\0\0");
        p.extend_from_slice(&[0x72, 0x6e]);
        p.extend_from_slice(&root.to_be_bytes());
        p.extend_from_slice(&[0xab; 16]); // CID
        p.extend_from_slice(&[0x72, 0x58]);
        p.extend_from_slice(&framing.to_be_bytes());
        let mut n = [0u8; 64];
        n[..name.len()].copy_from_slice(name.as_bytes());
        p.extend_from_slice(&n);
        p.extend_from_slice(tail);
        p
    }

    #[test]
    fn sacn_data_and_discovery() {
        // Data: Priorität 100, Sync 0, Seq 1, Optionen 0, Universum 3, dann DMP
        let mut tail = vec![100, 0, 0, 1, 0, 0, 3];
        tail.extend_from_slice(&[0x72, 0x0b, 0x02, 0xa1, 0, 0, 0, 1, 0, 2, 0, 0, 0]);
        let p = parse_sacn(&sacn_packet(4, 2, "Eos Ti", &tail)).unwrap();
        assert_eq!(p.source, "Eos Ti");
        assert_eq!(
            p.kind,
            SacnKind::Data {
                universe: 3,
                priority: 100
            }
        );
        // Universe Discovery: reserviert (4), Layer (flags+len 2, Vektor 4), Seite 0/0, Universen 1, 2, 100
        let mut tail = vec![0, 0, 0, 0, 0x70, 0x0e, 0, 0, 0, 1, 0, 0];
        tail.extend_from_slice(&[0, 1, 0, 2, 0, 100]);
        let p = parse_sacn(&sacn_packet(8, 2, "grandMA3 onPC", &tail)).unwrap();
        assert_eq!(
            p.kind,
            SacnKind::Discovery {
                universes: vec![1, 2, 100]
            }
        );
        assert!(parse_sacn(b"Art-Net\0\x00\x20\x00\x0e\x00\x00").is_none());
        assert_eq!(sacn_group(1), Ipv4Addr::new(239, 255, 0, 1));
        assert_eq!(
            sacn_group(SACN_DISCOVERY_UNIVERSE),
            Ipv4Addr::new(239, 255, 250, 214)
        );
    }

    #[test]
    fn artnet_poll_and_reply() {
        let poll = build_artpoll();
        assert_eq!(poll.len(), 14);
        assert_eq!(parse_artnet(&poll), Some(ArtPacket::Poll));
        let mut r = vec![0u8; 239];
        r[..8].copy_from_slice(b"Art-Net\0");
        r[8..10].copy_from_slice(&[0x00, 0x21]);
        r[10..14].copy_from_slice(&[2, 0, 0, 10]);
        r[14..16].copy_from_slice(&[0x36, 0x19]);
        r[18] = 0; // Net
        r[19] = 1; // Sub-Net
        r[23] = 0b1100_0010; // Status1: normal, RDM-fähig
        r[24..26].copy_from_slice(&[0x50, 0x4c]);
        r[26..32].copy_from_slice(b"Node 1");
        r[44..58].copy_from_slice(b"DMX Node 4 Out");
        r[173] = 2;
        r[174] = 0x80; // Ausgang DMX
        r[175] = 0x80;
        r[190] = 0;
        r[191] = 1;
        r[201..207].copy_from_slice(&[0x00, 0x06, 0xa6, 1, 2, 3]);
        let Some(ArtPacket::PollReply(n)) = parse_artnet(&r) else {
            panic!("keine Reply")
        };
        assert_eq!(n.ip, Some(Ipv4Addr::new(2, 0, 0, 10)));
        assert_eq!(n.short_name, "Node 1");
        assert_eq!(n.long_name, "DMX Node 4 Out");
        assert!(n.rdm);
        assert_eq!(n.port_addresses, vec![0x10, 0x11]);
        assert_eq!(port_address_str(0x11), "0:1:1");
        assert_eq!(n.mac.as_deref(), Some("00:06:a6:01:02:03"));
        // Status2 = 0: Art-Net I/II (8-Bit-Port-Adressen)
        assert_eq!(n.rev, 2);
        let mut f = PassiveFinding::default();
        record_artnet(&mut f, ArtPacket::PollReply(n));
        let st = standards_of(&f.evidence);
        assert!(st.contains(&AvStandard::Artnet) && st.contains(&AvStandard::Rdm));
        assert_eq!(f.variants[0].label, "Art-Net I/II (8-Bit-Port-Adressen)");
        // Status2 Bit 3 (15-Bit) → Art-Net 3/4, dazu Bit 4 (sACN-Umschaltung) → Art-Net 4
        r[212] = 0x08;
        let Some(ArtPacket::PollReply(n)) = parse_artnet(&r) else {
            panic!()
        };
        assert_eq!(n.rev, 3);
        r[212] = 0x18;
        let Some(ArtPacket::PollReply(n)) = parse_artnet(&r) else {
            panic!()
        };
        assert_eq!(n.rev, 4);
        r[212] = 0x08;
        r[217] = 0x20; // Status3 (nur Art-Net 4)
        let Some(ArtPacket::PollReply(n)) = parse_artnet(&r) else {
            panic!()
        };
        assert_eq!(n.rev, 4);
        // zu kurze (alte) Antwort ohne Status2
        let Some(ArtPacket::PollReply(n)) = parse_artnet(&r[..207]) else {
            panic!()
        };
        assert_eq!(n.rev, 0);
        // ArtDmx: SubUni 0x12, Net 0 → Port-Adresse 0:1:2
        let mut d = b"Art-Net\0\x00\x50\x00\x0e\x01\x00".to_vec();
        d.extend_from_slice(&[0x12, 0x00, 0x00, 0x02, 255, 0]);
        assert_eq!(
            parse_artnet(&d),
            Some(ArtPacket::Dmx { port_address: 0x12 })
        );
    }

    #[test]
    fn artpoll_targets_broadcast_or_unicast() {
        let net = (u32::from(Ipv4Addr::new(2, 0, 0, 0)), u32::MAX << 24);
        let lan = (u32::from(Ipv4Addr::new(192, 168, 1, 0)), u32::MAX << 8);
        let t: Vec<IpAddr> = vec![
            "2.0.0.10".parse().unwrap(),
            "2.0.0.11".parse().unwrap(),
            "10.9.0.5".parse().unwrap(),
        ];
        assert_eq!(
            artpoll_targets_for(&[net, lan], &t),
            vec![Ipv4Addr::new(2, 255, 255, 255), Ipv4Addr::new(10, 9, 0, 5)]
        );
        assert!(artpoll_targets_for(&[lan], &[]).is_empty());
    }

    #[test]
    fn lighting_text_and_mdns_hints() {
        assert_eq!(
            standards_of(&text_hints("ETC Response Gateway sACN E1.31", "x")),
            vec![AvStandard::Sacn]
        );
        assert_eq!(
            standards_of(&text_hints("Art-Net DMX node with RDM", "x")),
            vec![AvStandard::Artnet, AvStandard::Rdm]
        );
        assert_eq!(
            standards_of(&text_hints("grandMA3 processing unit MA-Net", "x")),
            vec![AvStandard::Manet]
        );
        assert_eq!(
            standards_of(&text_hints("Color Kinetics sPDS-480ca KiNET", "x")),
            vec![AvStandard::Kinet]
        );
        // keine Fehltreffer in Wortteilen
        assert!(text_hints("Oscilloscope rdmx artnetwork", "x").is_empty());
        assert!(MDNS_SERVICES
            .iter()
            .any(|(s, st)| *s == "_rdmnet._tcp.local" && *st == AvStandard::Rdm));
        assert!(MDNS_SERVICES
            .iter()
            .any(|(s, st)| *s == "_osc._udp.local" && *st == AvStandard::Osc));
        assert_eq!(
            oui_vendor("e4:4f:29:00:00:01"),
            Some(("MA Lighting", Some(AvStandard::Manet)))
        );
        assert!(AvStandard::Sacn.is_lighting() && !AvStandard::Osc.is_lighting());
    }

    #[test]
    fn new_standards_sdp_mdns_text() {
        let sdp = "v=0\r\ns=Cam 1\r\nm=video 5000 RTP/AVP 98\r\na=rtpmap:98 jxsv/90000\r\na=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-00-00-01:0\r\na=group:DUP primary secondary\r\nm=video 5002 RTP/AVP 99\r\na=rtpmap:99 SMPTE2022-6/27000000\r\n";
        let st = standards_of(&sdp_hints(sdp));
        for s in [AvStandard::JpegXs, AvStandard::Ptp, AvStandard::St2022] {
            assert!(st.contains(&s), "{s:?} fehlt");
        }
        for (svc, s) in [
            ("_oca._tcp.local", AvStandard::Aes70),
            ("_googlecast._tcp.local", AvStandard::GoogleCast),
            ("_apple-midi._udp.local", AvStandard::RtpMidi),
            ("_mvrxchange._tcp.local", AvStandard::Mvr),
        ] {
            assert_eq!(mdns_standards(svc), vec![s]);
        }
        let t = standards_of(&text_hints(
            "Sony SRG-X400 VISCA over IP, ONVIF Profile S, SRT",
            "x",
        ));
        assert_eq!(
            t,
            vec![AvStandard::Srt, AvStandard::Onvif, AvStandard::Visca]
        );
        assert!(
            standards_of(&text_hints("Lawo Ember+ provider", "x")).contains(&AvStandard::EmberPlus)
        );
        assert!(standards_of(&text_hints("released 2022-06", "x")).is_empty());
        assert!(AvStandard::Psn.is_lighting() && AvStandard::Mvr.is_lighting());
        assert_eq!(
            AvStandard::from_key("googlecast"),
            Some(AvStandard::GoogleCast)
        );
        assert_eq!(AvStandard::ALL.len(), 37);
        let ev =
            nmos_ipmx_hints(r#"[{"media_type":"video/jxsv"},{"media_type":"video/SMPTE2022-6"}]"#);
        assert_eq!(
            standards_of(&ev),
            vec![AvStandard::St2022, AvStandard::JpegXs]
        );
    }

    #[test]
    fn qdp_fields() {
        let m = parse_qdp(b"<QDP><device><name>Core-1</name><type>Core</type></device></QDP>");
        assert_eq!(m.get("name").map(String::as_str), Some("Core-1"));
        assert_eq!(m.get("type").map(String::as_str), Some("Core"));
    }
}
