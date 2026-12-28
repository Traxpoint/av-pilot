//! Streams je Gerät ansehen (seit v1.84): Stream-Adressen (RTSP, SRT, RTP/UDP, HTTP …)
//! und SDP-Beschreibungen (SAP, NMOS IS-04, manuell) sammeln, prüfen, ob VLC sie
//! abspielen kann, und sie über den Player-Helfer auf dem Rechner des Benutzers öffnen.
//!
//! Der Browser kann keinen Player starten. Darum gibt es den Player-Helfer: ein kleines
//! Skript je System (Windows, macOS, Linux), das die Adressen `avpilot-play:<Daten>`
//! übernimmt, prüft und VLC startet (sonst mpv/ffplay bzw. VLC zum Herunterladen
//! anbietet). Die Helfer liefert AV Pilot selbst als ZIP mit Installer aus
//! (`GET /api/player-helper/{os}`, Quellen in packaging/player-helper/).
//!
//! `<Daten>` = Base64url (ohne Auffüllung) von `AVP1\n<url|sdp>\n<Name>\n<Adresse bzw. SDP>`.
//! Zugangsdaten stehen nie in Stream-Adressen (VLC fragt selbst danach).

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path as AxPath, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64ct::Encoding;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::devices::Device;
use crate::state::AppState;
use crate::sync::RwLockExt;

/// höchstens so viele Streams je Gerät
pub const MAX_STREAMS: usize = 32;
/// SDP-Text höchstens 16 KiB
pub const MAX_SDP: usize = 16 * 1024;
/// Stream-Adresse höchstens 1024 Zeichen
pub const MAX_URL: usize = 1024;
/// Schemata, die der Player-Helfer öffnet (gleiche Liste in packaging/player-helper/)
pub const SCHEMES: &[&str] = &[
    "rtsp", "rtsps", "rtmp", "rtmps", "srt", "rtp", "udp", "http", "https", "mms",
];

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Stream {
    pub id: String,
    pub name: String,
    /// manual | sap | nmos | onvif | ndi
    pub source: String,
    /// Stream-Adresse (rtsp://…, srt://…) – oder leer bei SDP/NDI
    pub url: String,
    /// SDP-Beschreibung (SAP, NMOS-Manifest, manuell)
    pub sdp: String,
    pub updated: i64,
}

/// Ergebnis der Prüfung „kann VLC das abspielen?“
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Playable {
    /// yes | partly | no
    pub vlc: &'static str,
    /// Kurzbeschreibung (Transport, Formate)
    pub format: String,
    /// Grund-Code bei partly/no (Frontend übersetzt stream.why.<code>)
    pub why: Option<&'static str>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn new_id() -> String {
    let mut b = [0u8; 6];
    crate::rng::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn clip(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(n)
        .collect::<String>()
        .trim()
        .to_string()
}

// ---------------------------------------------------------------------------
// Prüfen
// ---------------------------------------------------------------------------

/// Stream-Adresse prüfen: erlaubtes Schema, keine Leerzeichen/Steuerzeichen, keine Zugangsdaten.
pub fn check_url(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Bitte eine Stream-Adresse angeben".into());
    }
    if s.len() > MAX_URL {
        return Err(format!("Adresse zu lang (max. {MAX_URL} Zeichen)"));
    }
    if !s.bytes().all(|b| (0x21..0x7f).contains(&b)) || !pct_ok(s) {
        return Err("Die Adresse darf keine Leer- oder Sonderzeichen enthalten".into());
    }
    let (scheme, rest) = s
        .split_once(':')
        .ok_or_else(|| "Adresse ohne Schema (z. B. rtsp://)".to_string())?;
    let scheme_l = scheme.to_ascii_lowercase();
    if !SCHEMES.contains(&scheme_l.as_str()) {
        return Err(format!(
            "Schema {scheme}: wird nicht unterstützt (erlaubt: {})",
            SCHEMES.join(", ")
        ));
    }
    let Some(after) = rest.strip_prefix("//") else {
        return Err("Adresse ohne Host (z. B. rtsp://10.0.0.5/stream)".into());
    };
    let authority = after.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err("Zugangsdaten gehören nicht in die Adresse – VLC fragt selbst danach".into());
    }
    // udp/rtp: Gruppe oder Host, auch „@239.1.1.1:5004“ (ohne Host) wäre VLC-Syntax –
    // die Prüfung oben lehnt „@“ ab; Multicast ohne @ öffnet VLC ebenso.
    if authority.is_empty() {
        return Err("Adresse ohne Host".into());
    }
    Ok(format!("{scheme_l}:{rest}"))
}

/// Prozentkodierung (%41) ist erlaubt, einzelne „%“ ohne zwei Hex-Ziffern nicht;
/// Anführungszeichen und „^“ nie (Windows-Befehlszeile).
fn pct_ok(s: &str) -> bool {
    if s.contains(['"', '^']) {
        return false;
    }
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if !(b.get(i + 1).is_some_and(|c| c.is_ascii_hexdigit())
                && b.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit()))
            {
                return false;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    true
}

/// SDP prüfen und normalisieren (CRLF → LF, Leerzeilen am Ende weg).
pub fn check_sdp(s: &str) -> Result<String, String> {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    let s = s.trim_matches(|c: char| c.is_whitespace()).to_string();
    if !s.starts_with("v=0") {
        return Err("Eine SDP-Beschreibung beginnt mit „v=0“".into());
    }
    if s.len() > MAX_SDP {
        return Err(format!("SDP zu groß (max. {} KiB)", MAX_SDP / 1024));
    }
    if s.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err("SDP enthält Steuerzeichen".into());
    }
    if !s.lines().any(|l| l.starts_with("m=")) {
        return Err("SDP ohne Medienzeile (m=)".into());
    }
    Ok(s)
}

/// Formate, die VLC (3.x, live555) aus SDP abspielt
const VLC_RTP: &[&str] = &[
    "L8",
    "L16",
    "L20",
    "L24",
    "PCMU",
    "PCMA",
    "DAT12",
    "MPA",
    "MPA-ROBUST",
    "AC3",
    "OPUS",
    "VORBIS",
    "SPEEX",
    "AMR",
    "AMR-WB",
    "MP4A-LATM",
    "MPEG4-GENERIC",
    "H261",
    "H263",
    "H263-1998",
    "H263-2000",
    "H264",
    "H265",
    "JPEG",
    "MP4V-ES",
    "MPV",
    "MP2T",
    "MP1S",
    "MP2P",
    "THEORA",
    "VP8",
    "DV",
];

/// Statische RTP-Nutzlasttypen (RFC 3551) → Name
fn static_pt(pt: u32) -> Option<&'static str> {
    Some(match pt {
        0 => "PCMU",
        8 => "PCMA",
        10 | 11 => "L16",
        14 => "MPA",
        26 => "JPEG",
        31 => "H261",
        32 => "MPV",
        33 => "MP2T",
        34 => "H263",
        _ => return None,
    })
}

/// Lesbarer Name eines RTP-Formats (ST 2110 u. a.)
fn label_of(enc: &str) -> String {
    match enc {
        "RAW" => "ST 2110-20 (raw)".into(),
        "JXSV" => "JPEG XS".into(),
        "SMPTE291" => "ST 2110-40 (ANC)".into(),
        "AM824" => "AES3 (AM824)".into(),
        _ => enc.to_string(),
    }
}

/// Formate der Medienzeilen einer SDP: (Medium, Format-Name, von VLC abspielbar)
pub fn sdp_formats(sdp: &str) -> Vec<(String, String, bool)> {
    let mut out: Vec<(String, String, bool)> = Vec::new();
    let mut cur: Option<(String, Vec<u32>, Option<String>)> = None;
    let flush = |c: Option<(String, Vec<u32>, Option<String>)>,
                 out: &mut Vec<(String, String, bool)>| {
        if let Some((media, pts, enc)) = c {
            let name = enc.or_else(|| pts.first().and_then(|p| static_pt(*p)).map(String::from));
            let name = name.unwrap_or_else(|| "?".into()).to_ascii_uppercase();
            let ok = VLC_RTP.contains(&name.as_str());
            out.push((media, label_of(&name), ok));
        }
    };
    for l in sdp.lines() {
        let l = l.trim_end();
        if let Some(m) = l.strip_prefix("m=") {
            flush(cur.take(), &mut out);
            let mut it = m.split_whitespace();
            let media = it.next().unwrap_or("").to_string();
            let _port = it.next();
            let _proto = it.next();
            let pts: Vec<u32> = it.filter_map(|p| p.parse().ok()).collect();
            cur = Some((media, pts, None));
        } else if let Some(r) = l.strip_prefix("a=rtpmap:") {
            if let Some((media, pts, enc)) = cur.as_mut() {
                let _ = media;
                let mut it = r.split_whitespace();
                let pt: Option<u32> = it.next().and_then(|p| p.parse().ok());
                let e = it.next().unwrap_or("").split('/').next().unwrap_or("");
                if enc.is_none() && pt.is_some_and(|p| pts.first() == Some(&p)) && !e.is_empty() {
                    *enc = Some(e.to_string());
                }
            }
        }
    }
    flush(cur.take(), &mut out);
    out
}

/// Kann VLC diesen Stream abspielen?
pub fn playable(s: &Stream) -> Playable {
    if s.source == "ndi" {
        return Playable {
            vlc: "no",
            format: "NDI".into(),
            why: Some("ndi"),
        };
    }
    if !s.url.is_empty() {
        let scheme = s.url.split(':').next().unwrap_or("").to_ascii_uppercase();
        return Playable {
            vlc: "yes",
            format: scheme,
            why: None,
        };
    }
    if s.sdp.is_empty() {
        return Playable {
            vlc: "no",
            format: String::new(),
            why: Some("empty"),
        };
    }
    let f = sdp_formats(&s.sdp);
    let mut names: Vec<String> = Vec::new();
    for (_, n, _) in &f {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    let n_ok = f.iter().filter(|x| x.2).count();
    let (vlc, why) = if f.is_empty() {
        ("no", Some("no_media"))
    } else if n_ok == f.len() {
        ("yes", None)
    } else if n_ok > 0 {
        ("partly", Some("some_formats"))
    } else if f
        .iter()
        .any(|x| x.1.contains("2110-20") || x.1 == "JPEG XS")
    {
        ("no", Some("uncompressed"))
    } else {
        ("no", Some("format"))
    };
    Playable {
        vlc,
        format: format!("SDP · {}", names.join(", ")),
        why,
    }
}

/// Adresse für den Player-Helfer (`avpilot-play:…`) – None, wenn nicht abspielbar
/// oder zu groß für eine Adresse.
pub fn play_link(s: &Stream) -> Option<String> {
    let (kind, data) = if !s.url.is_empty() {
        ("url", s.url.as_str())
    } else if !s.sdp.is_empty() {
        ("sdp", s.sdp.as_str())
    } else {
        return None;
    };
    if playable(s).vlc == "no" {
        return None;
    }
    let name: String = s
        .name
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    let text = format!("AVP1\n{kind}\n{name}\n{data}");
    if text.len() > 12 * 1024 {
        return None;
    }
    Some(format!(
        "avpilot-play:{}",
        base64ct::Base64UrlUnpadded::encode_string(text.as_bytes())
    ))
}

/// Stream als JSON für die Oberfläche (mit Prüfung und Helfer-Adresse)
pub fn stream_json(s: &Stream) -> serde_json::Value {
    let mut v = serde_json::to_value(s).unwrap_or_default();
    v["playable"] = json!(playable(s));
    v["play"] = json!(play_link(s));
    v
}

// ---------------------------------------------------------------------------
// Übernahme aus der Discovery (SAP/SDP) und aus mDNS (NDI)
// ---------------------------------------------------------------------------

/// Automatisch gefundene Streams einer Quelle ersetzen die alten derselben Quelle,
/// gleiche Namen werden aktualisiert; manuelle Streams bleiben.
pub fn merge_auto(list: &mut Vec<Stream>, source: &str, found: Vec<(String, String, String)>) {
    // found: (Name, url, sdp)
    let t = now();
    let mut next: Vec<Stream> = Vec::new();
    for (name, url, sdp) in found {
        if next.iter().any(|x| x.name == name && x.url == url) {
            continue;
        }
        let id = list
            .iter()
            .find(|x| x.source == source && x.name == name)
            .map(|x| x.id.clone())
            .unwrap_or_else(new_id);
        next.push(Stream {
            id,
            name,
            source: source.into(),
            url,
            sdp,
            updated: t,
        });
    }
    list.retain(|x| x.source != source);
    for s in next {
        if list.len() >= MAX_STREAMS {
            break;
        }
        list.push(s);
    }
}

/// SAP-Ankündigungen (SDP-Texte) aus der Discovery als Streams übernehmen
/// (ergänzt/aktualisiert, entfernt keine früher gesehenen Sitzungen).
pub fn add_sap(list: &mut Vec<Stream>, sdps: &[String]) {
    let t = now();
    for raw in sdps {
        let Ok(sdp) = check_sdp(raw) else { continue };
        let name = crate::av::sdp_session_name(&sdp)
            .filter(|n| !n.trim().is_empty() && n.trim() != "-")
            .unwrap_or_else(|| "SAP".into());
        if let Some(x) = list
            .iter_mut()
            .find(|x| x.source == "sap" && x.name == name)
        {
            x.sdp = sdp;
            x.updated = t;
        } else if list.len() < MAX_STREAMS {
            list.push(Stream {
                id: new_id(),
                name,
                source: "sap".into(),
                url: String::new(),
                sdp,
                updated: t,
            });
        }
    }
}

/// NDI-Quellen aus den mDNS-Namen (…._ndi._tcp.local)
pub fn ndi_sources(mdns_names: &[String]) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for n in mdns_names {
        if let Some(i) = n.find("._ndi._tcp") {
            let name = clip(&n[..i], 120);
            if !name.is_empty()
                && !out
                    .iter()
                    .any(|(x, _, _): &(String, String, String)| *x == name)
            {
                out.push((name, String::new(), String::new()));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Suche am Gerät: NMOS IS-04 (Sender + SDP-Manifest), ONVIF (Profile + RTSP-Adressen)
// ---------------------------------------------------------------------------

/// Ports, auf denen die NMOS-Node-API bzw. ONVIF gesucht wird
fn http_ports(d: &Device) -> Vec<u16> {
    let mut p: Vec<u16> = vec![80];
    for s in &d.services {
        if !p.contains(&s.port) && ![22, 23, 161, 443, 554, 5960, 3389, 5900].contains(&s.port) {
            p.push(s.port);
        }
    }
    for x in [8080u16, 3000, 8000] {
        if !p.contains(&x) {
            p.push(x);
        }
    }
    p.truncate(8);
    p
}

/// NMOS-Sender mit SDP-Manifest einsammeln
pub async fn scan_nmos(
    ip: IpAddr,
    ports: &[u16],
    iface: Option<&str>,
) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for &port in ports {
        let Some(body) = crate::av::http_get(ip, port, "/x-nmos/node/", iface).await else {
            continue;
        };
        let vers = crate::avvar::nmos_versions(&body);
        let ver = vers.last().cloned().unwrap_or_else(|| "v1.3".into());
        let Some(list) =
            crate::av::http_get(ip, port, &format!("/x-nmos/node/{ver}/senders/"), iface).await
        else {
            continue;
        };
        let Ok(senders) = serde_json::from_str::<Vec<serde_json::Value>>(&list) else {
            continue;
        };
        for s in senders.iter().take(MAX_STREAMS) {
            let label = s["label"].as_str().unwrap_or("").to_string();
            let id = s["id"].as_str().unwrap_or("");
            let name = clip(if label.is_empty() { id } else { &label }, 120);
            let Some(href) = s["manifest_href"].as_str() else {
                continue;
            };
            let Ok(u) = reqwest::Url::parse(href) else {
                continue;
            };
            // nur Manifeste desselben Geräts per HTTP (keine Anfragen an fremde Hosts)
            let same = u
                .host_str()
                .and_then(|h| h.trim_matches(['[', ']']).parse::<IpAddr>().ok())
                == Some(ip);
            if u.scheme() != "http" || !same {
                continue;
            }
            let mut path = u.path().to_string();
            if let Some(q) = u.query() {
                path = format!("{path}?{q}");
            }
            let mport = u.port().unwrap_or(80);
            if let Some(sdp) = crate::av::http_get(ip, mport, &path, iface).await {
                if let Ok(sdp) = check_sdp(&sdp) {
                    out.push((name, String::new(), sdp));
                }
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

fn xml_text_after<'a>(body: &'a str, from: usize, tag: &str) -> Option<(&'a str, usize)> {
    // sucht <…:tag> oder <tag> ab `from`, liefert Inhalt bis zum nächsten '<'
    let mut i = from;
    while let Some(p) = body[i..].find(tag) {
        let at = i + p;
        let before = body[..at].chars().last();
        let after = body[at + tag.len()..].chars().next();
        if matches!(before, Some(':') | Some('<')) && matches!(after, Some('>') | Some(' ')) {
            let gt = body[at..].find('>')? + at + 1;
            let end = body[gt..].find('<')? + gt;
            return Some((body[gt..end].trim(), end));
        }
        i = at + tag.len();
    }
    None
}

fn wsse_header(user: &str, pass: &str) -> String {
    if user.is_empty() {
        return String::new();
    }
    use sha1::Digest;
    let mut nonce = [0u8; 16];
    crate::rng::OsRng.fill_bytes(&mut nonce);
    let created = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let mut h = sha1::Sha1::new();
    h.update(nonce);
    h.update(created.as_bytes());
    h.update(pass.as_bytes());
    let digest = base64ct::Base64::encode_string(&h.finalize());
    let nonce_b64 = base64ct::Base64::encode_string(&nonce);
    format!(
        "<Security s:mustUnderstand=\"1\" xmlns=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd\">\
<UsernameToken><Username>{}</Username>\
<Password Type=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest\">{digest}</Password>\
<Nonce EncodingType=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-soap-message-security-1.0#Base64Binary\">{nonce_b64}</Nonce>\
<Created xmlns=\"http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd\">{created}</Created>\
</UsernameToken></Security>",
        xml_escape(user)
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

async fn soap(c: &reqwest::Client, url: &str, sec: &str, body: &str) -> Option<String> {
    let env = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\">\
<s:Header>{sec}</s:Header><s:Body>{body}</s:Body></s:Envelope>"
    );
    let r = c
        .post(url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .body(env)
        .send()
        .await
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    // beim Lesen begrenzen statt die ganze Antwort zu laden
    Some(crate::fwjobs::read_text_limited(r, 512 * 1024).await)
}

/// Zugangsdaten aus einer Adresse entfernen (manche Kameras liefern rtsp://user:pass@…)
fn strip_userinfo(u: &str) -> String {
    if let Some((scheme, rest)) = u.split_once("://") {
        let (auth, tail) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        if let Some(at) = auth.rfind('@') {
            return format!("{scheme}://{}{tail}", &auth[at + 1..]);
        }
    }
    u.to_string()
}

/// ONVIF: Media-Dienst suchen, Profile lesen, je Profil die RTSP-Adresse
pub async fn scan_onvif(
    ip: IpAddr,
    ports: &[u16],
    iface: Option<&str>,
    user: &str,
    pass: &str,
) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    #[allow(unused_mut)]
    let mut b = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_millis(1500))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent(concat!("AV-Pilot/", env!("CARGO_PKG_VERSION")));
    #[cfg(target_os = "linux")]
    if let Some(i) = iface {
        b = b.interface(i);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = iface;
    let Ok(c) = b.build() else { return out };
    let host = match ip {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    for &port in ports.iter().take(3) {
        let dev = format!("http://{host}:{port}/onvif/device_service");
        let caps = soap(
            &c,
            &dev,
            &wsse_header(user, pass),
            "<GetCapabilities xmlns=\"http://www.onvif.org/ver10/device/wsdl\"><Category>Media</Category></GetCapabilities>",
        )
        .await;
        let Some(caps) = caps else { continue };
        let media = caps
            .find("Media>")
            .and_then(|i| xml_text_after(&caps, i, "XAddr"))
            .map(|(x, _)| x.to_string())
            .filter(|x| x.starts_with("http://"))
            .unwrap_or_else(|| format!("http://{host}:{port}/onvif/media_service"));
        // nur derselbe Host (keine Anfragen an fremde Adressen)
        let same = reqwest::Url::parse(&media)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.trim_matches(['[', ']']).to_string()))
            .and_then(|h| h.parse::<IpAddr>().ok())
            == Some(ip);
        let media = if same {
            media
        } else {
            format!("http://{host}:{port}/onvif/media_service")
        };
        let Some(profiles) = soap(
            &c,
            &media,
            &wsse_header(user, pass),
            "<GetProfiles xmlns=\"http://www.onvif.org/ver10/media/wsdl\"/>",
        )
        .await
        else {
            continue;
        };
        let mut i = 0;
        let mut seen = 0;
        while let Some(p) = profiles[i..].find("Profiles ") {
            let at = i + p;
            i = at + 9;
            let head_end = profiles[at..]
                .find('>')
                .map(|x| x + at)
                .unwrap_or(profiles.len());
            let head = &profiles[at..head_end];
            let Some(tok) = head
                .split("token=\"")
                .nth(1)
                .and_then(|r| r.split('"').next())
            else {
                continue;
            };
            let name = xml_text_after(&profiles, head_end, "Name")
                .map(|(n, _)| clip(n, 80))
                .unwrap_or_else(|| tok.to_string());
            let req = format!(
                "<GetStreamUri xmlns=\"http://www.onvif.org/ver10/media/wsdl\"><StreamSetup>\
<Stream xmlns=\"http://www.onvif.org/ver10/schema\">RTP-Unicast</Stream>\
<Transport xmlns=\"http://www.onvif.org/ver10/schema\"><Protocol>RTSP</Protocol></Transport>\
</StreamSetup><ProfileToken>{}</ProfileToken></GetStreamUri>",
                xml_escape(tok)
            );
            if let Some(r) = soap(&c, &media, &wsse_header(user, pass), &req).await {
                if let Some((uri, _)) = xml_text_after(&r, 0, "Uri") {
                    let uri = strip_userinfo(&uri.replace("&amp;", "&"));
                    if let Ok(u) = check_url(&uri) {
                        out.push((name, u, String::new()));
                    }
                }
            }
            seen += 1;
            if seen >= 8 {
                break;
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// API
// ---------------------------------------------------------------------------

fn device_of(state: &AppState, id: &str) -> Result<Device, ApiError> {
    state
        .devices
        .get(id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))
}

fn list_json(d: &Device) -> serde_json::Value {
    json!(d.streams.iter().map(stream_json).collect::<Vec<_>>())
}

/// Streams eines Geräts ändern und speichern
fn update_streams(
    state: &AppState,
    id: &str,
    f: impl FnOnce(&mut Vec<Stream>) -> Result<(), ApiError>,
) -> Result<Device, ApiError> {
    let d = {
        let mut store = state.devices.store.wr();
        let d = store
            .devices
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
        f(&mut d.streams)?;
        d.updated = now();
        d.clone()
    };
    state
        .devices
        .save()
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok(d)
}

/// GET /api/devices/{id}/streams – jeder Angemeldete
pub async fn api_list(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let admin = crate::devices::require_viewer(&state, &headers)?;
    let d = device_of(&state, &id)?;
    Ok(Json(json!({
        "streams": list_json(&d),
        "admin": admin,
        "max": MAX_STREAMS,
        "schemes": SCHEMES,
        "can_scan": !crate::demo::is_demo(&d.id),
    })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StreamInput {
    pub name: String,
    pub url: String,
    pub sdp: String,
}

/// POST /api/devices/{id}/streams – Stream von Hand eintragen (Admin)
pub async fn api_add(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(b): Json<StreamInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let (url, sdp) = match (b.url.trim().is_empty(), b.sdp.trim().is_empty()) {
        (false, true) => (
            check_url(&b.url).map_err(ApiError::bad_request)?,
            String::new(),
        ),
        (true, false) => (
            String::new(),
            check_sdp(&b.sdp).map_err(ApiError::bad_request)?,
        ),
        (true, true) => {
            return Err(ApiError::bad_request(
                "Bitte eine Stream-Adresse oder SDP angeben",
            ))
        }
        (false, false) => {
            return Err(ApiError::bad_request(
                "Entweder Adresse oder SDP, nicht beides",
            ))
        }
    };
    let mut name = clip(&b.name, 120);
    if name.is_empty() {
        name = if sdp.is_empty() {
            url.split("://")
                .nth(1)
                .unwrap_or(&url)
                .chars()
                .take(60)
                .collect()
        } else {
            crate::av::sdp_session_name(&sdp).unwrap_or_else(|| "SDP".into())
        };
    }
    let s = Stream {
        id: new_id(),
        name: name.clone(),
        source: "manual".into(),
        url: url.clone(),
        sdp,
        updated: now(),
    };
    let d = update_streams(&state, &id, |list| {
        if list.len() >= MAX_STREAMS {
            return Err(ApiError::bad_request(format!(
                "Höchstens {MAX_STREAMS} Streams je Gerät"
            )));
        }
        list.push(s);
        Ok(())
    })?;
    crate::api::audit_pub(
        &state,
        &headers,
        "device.stream.add",
        &format!("{} ({}): {name} {url}", d.name, d.host),
    );
    Ok(Json(json!({"ok": true, "streams": list_json(&d)})))
}

/// DELETE /api/devices/{id}/streams/{sid} (Admin)
pub async fn api_delete(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath((id, sid)): AxPath<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut gone = String::new();
    let d = update_streams(&state, &id, |list| {
        let i = list
            .iter()
            .position(|x| x.id == sid)
            .ok_or_else(|| ApiError::not_found("Stream nicht gefunden"))?;
        gone = list.remove(i).name;
        Ok(())
    })?;
    crate::api::audit_pub(
        &state,
        &headers,
        "device.stream.delete",
        &format!("{} ({}): {gone}", d.name, d.host),
    );
    Ok(Json(json!({"ok": true, "streams": list_json(&d)})))
}

/// POST /api/devices/{id}/streams/scan – NMOS-Sender, ONVIF-Profile und NDI-Quellen
/// am Gerät suchen (Admin). Ersetzt die Einträge dieser Quellen.
pub async fn api_scan(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let d = device_of(&state, &id)?;
    if crate::demo::is_demo(&d.id) {
        return Err(ApiError::bad_request(
            "Demo-Geräte werden nicht über das Netz abgefragt",
        ));
    }
    let ip: IpAddr = d
        .host
        .parse()
        .map_err(|_| ApiError::bad_request("Gerät ohne IP-Adresse"))?;
    let ports = http_ports(&d);
    let iface = d.interface.clone().filter(|s| !s.is_empty());
    let user = d.access.username.clone();
    let (st, did) = (state.clone(), d.id.clone());
    let pass =
        tokio::task::spawn_blocking(move || crate::devices::login_password(&st.data_dir, &did))
            .await
            .map_err(|e| ApiError::internal(e.into()))?
            .unwrap_or_default();
    let (nmos, onvif) = tokio::join!(
        scan_nmos(ip, &ports, iface.as_deref()),
        scan_onvif(ip, &ports, iface.as_deref(), &user, &pass)
    );
    let ndi = ndi_sources(&d.mdns_names);
    let counts = json!({"nmos": nmos.len(), "onvif": onvif.len(), "ndi": ndi.len()});
    let d = update_streams(&state, &id, move |list| {
        merge_auto(list, "nmos", nmos);
        merge_auto(list, "onvif", onvif);
        merge_auto(list, "ndi", ndi);
        Ok(())
    })?;
    crate::api::audit_pub(
        &state,
        &headers,
        "device.stream.scan",
        &format!("{} ({}): {counts}", d.name, d.host),
    );
    Ok(Json(
        json!({"ok": true, "found": counts, "streams": list_json(&d)}),
    ))
}

fn file_name(name: &str, ext: &str) -> String {
    let base: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    let base = base.trim_matches('_');
    format!("{}.{ext}", if base.is_empty() { "stream" } else { base })
}

/// GET /api/devices/{id}/streams/{sid}/file – SDP-Datei bzw. M3U-Wiedergabeliste
/// (öffnet sich mit dem zugeordneten Player, auch ohne Helfer)
pub async fn api_file(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath((id, sid)): AxPath<(String, String)>,
) -> Result<Response, ApiError> {
    crate::devices::require_viewer(&state, &headers)?;
    let d = device_of(&state, &id)?;
    let s = d
        .streams
        .iter()
        .find(|x| x.id == sid)
        .ok_or_else(|| ApiError::not_found("Stream nicht gefunden"))?;
    let (ct, fname, body) = if !s.sdp.is_empty() {
        (
            "application/sdp",
            file_name(&s.name, "sdp"),
            format!("{}\r\n", s.sdp.replace('\n', "\r\n")),
        )
    } else if !s.url.is_empty() {
        let title: String = s.name.chars().filter(|c| !c.is_control()).collect();
        (
            "audio/x-mpegurl",
            file_name(&s.name, "m3u"),
            format!("#EXTM3U\r\n#EXTINF:-1,{title}\r\n{}\r\n", s.url),
        )
    } else {
        return Err(ApiError::not_found("Für diesen Stream gibt es keine Datei"));
    };
    Ok((
        [
            (header::CONTENT_TYPE, ct.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{fname}\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Player-Helfer als ZIP
// ---------------------------------------------------------------------------

/// Dateien eines Helfer-Pakets: (Name im ZIP, Inhalt, ausführbar)
fn helper_files(os: &str) -> Option<Vec<(&'static str, String, bool)>> {
    const PLAY_SH: &str = include_str!("../packaging/player-helper/unix/avpilot-play.sh");
    // Windows: CRLF für .cmd; .ps1 mit BOM (Windows PowerShell 5.1 liest sonst ANSI)
    let crlf = |s: &str| s.replace("\r\n", "\n").replace('\n', "\r\n");
    Some(match os {
        "linux" => vec![
            (
                "install.sh",
                include_str!("../packaging/player-helper/linux/install.sh").into(),
                true,
            ),
            (
                "uninstall.sh",
                include_str!("../packaging/player-helper/linux/uninstall.sh").into(),
                true,
            ),
            ("avpilot-play.sh", PLAY_SH.into(), true),
            (
                "LIESMICH-README.txt",
                include_str!("../packaging/player-helper/linux/LIESMICH.txt").into(),
                false,
            ),
        ],
        "macos" => vec![
            (
                "Install AV Pilot Player.command",
                include_str!("../packaging/player-helper/macos/Install AV Pilot Player.command")
                    .into(),
                true,
            ),
            (
                "Uninstall AV Pilot Player.command",
                include_str!("../packaging/player-helper/macos/Uninstall AV Pilot Player.command")
                    .into(),
                true,
            ),
            ("avpilot-play.sh", PLAY_SH.into(), true),
            (
                "LIESMICH-README.txt",
                include_str!("../packaging/player-helper/macos/LIESMICH.txt").into(),
                false,
            ),
        ],
        "windows" => vec![
            (
                "Install AV Pilot Player.cmd",
                crlf(include_str!(
                    "../packaging/player-helper/windows/Install AV Pilot Player.cmd"
                )),
                false,
            ),
            (
                "Uninstall AV Pilot Player.cmd",
                crlf(include_str!(
                    "../packaging/player-helper/windows/Uninstall AV Pilot Player.cmd"
                )),
                false,
            ),
            (
                "avpilot-play.ps1",
                format!(
                    "\u{feff}{}",
                    crlf(include_str!(
                        "../packaging/player-helper/windows/avpilot-play.ps1"
                    ))
                ),
                false,
            ),
            (
                "LIESMICH-README.txt",
                crlf(include_str!(
                    "../packaging/player-helper/windows/LIESMICH.txt"
                )),
                false,
            ),
        ],
        _ => return None,
    })
}

/// Einfaches ZIP (Deflate) mit Unix-Rechten, damit Skripte nach dem Entpacken
/// unter Linux/macOS ausführbar sind. Alle Einträge in einem Ordner `dir/`.
pub fn build_zip(dir: &str, files: &[(&str, String, bool)]) -> Vec<u8> {
    use std::io::Write;
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    // feste Zeit (1.1.2025 0:00) → gleiche Bytes bei gleichem Inhalt
    let (dtime, ddate): (u16, u16) = (0, ((2025 - 1980) << 9) | (1 << 5) | 1);
    let mut entries: Vec<(String, Vec<u8>, u32)> = vec![(format!("{dir}/"), Vec::new(), 0o40755)];
    for (name, content, exec) in files {
        entries.push((
            format!("{dir}/{name}"),
            content.as_bytes().to_vec(),
            if *exec { 0o100755 } else { 0o100644 },
        ));
    }
    let n = entries.len() as u16;
    for (name, data, mode) in entries {
        let mut crc = flate2::Crc::new();
        crc.update(&data);
        let crc = crc.sum();
        let (method, comp) = if data.is_empty() {
            (0u16, Vec::new())
        } else {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            let _ = e.write_all(&data);
            (8u16, e.finish().unwrap_or_default())
        };
        let offset = out.len() as u32;
        let nb = name.as_bytes();
        // Bit 11: Name in UTF-8
        let flags: u16 = 1 << 11;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&dtime.to_le_bytes());
        out.extend_from_slice(&ddate.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&comp);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        // erstellt unter Unix (3), Version 2.0
        central.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&flags.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&dtime.to_le_bytes());
        central.extend_from_slice(&ddate.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // Kommentar
        central.extend_from_slice(&0u16.to_le_bytes()); // Disk
        central.extend_from_slice(&0u16.to_le_bytes()); // interne Attribute
        let dos_dir: u32 = if mode & 0o40000 != 0 && mode & 0o100000 == 0 {
            0x10
        } else {
            0
        };
        central.extend_from_slice(&((mode << 16) | dos_dir).to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd_off = out.len() as u32;
    let cd_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// ZIP-Datei des Helfers für ein System
pub fn helper_zip(os: &str) -> Option<(String, Vec<u8>)> {
    let files = helper_files(os)?;
    let dir = format!("AV-Pilot-Player-{os}");
    Some((format!("{dir}.zip"), build_zip(&dir, &files)))
}

/// GET /api/player-helper/{os} – Player-Helfer als ZIP (windows | macos | linux), jeder Angemeldete
pub async fn api_helper(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(os): AxPath<String>,
) -> Result<Response, ApiError> {
    crate::devices::require_viewer(&state, &headers)?;
    let os = os.trim_end_matches(".zip").to_ascii_lowercase();
    let (fname, bytes) = helper_zip(&os)
        .ok_or_else(|| ApiError::not_found("Unbekanntes System (windows, macos, linux)"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{fname}\""),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        bytes,
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const AES67: &str = "v=0\no=- 1 1 IN IP4 10.0.0.9\ns=Stage L/R\nc=IN IP4 239.69.1.1/32\nt=0 0\nm=audio 5004 RTP/AVP 96\na=rtpmap:96 L24/48000/2\na=ptime:1";
    const ST2110: &str = "v=0\no=- 1 1 IN IP4 10.0.0.7\ns=Cam 1\nt=0 0\nm=video 5000 RTP/AVP 96\na=rtpmap:96 raw/90000\na=fmtp:96 sampling=YCbCr-4:2:2\nm=audio 5002 RTP/AVP 97\na=rtpmap:97 L24/48000/8\nm=video 5004 RTP/AVP 100\na=rtpmap:100 smpte291/90000";

    fn sdp(s: &str) -> Stream {
        Stream {
            id: "a".into(),
            name: "x".into(),
            source: "manual".into(),
            sdp: s.into(),
            ..Default::default()
        }
    }

    #[test]
    fn urls_are_checked() {
        assert_eq!(
            check_url(" RTSP://10.0.0.5:554/s1 ").unwrap(),
            "rtsp://10.0.0.5:554/s1"
        );
        assert!(check_url("srt://10.0.0.5:9000?mode=caller").is_ok());
        assert!(check_url("udp://239.1.1.1:5004").is_ok());
        assert!(check_url("https://cam/live/a%20b.m3u8").is_ok());
        for bad in [
            "file:///etc/passwd",
            "smb://x/y",
            "rtsp://user:pw@10.0.0.5/s",
            "rtsp://a b/c",
            "rtsp:10.0.0.5",
            "--extraintf=lua",
            "rtsp://x/\"y",
            "rtsp://x/%zz",
            "",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sdp_is_checked() {
        assert!(check_sdp(AES67).is_ok());
        assert_eq!(check_sdp(&AES67.replace('\n', "\r\n")).unwrap(), AES67);
        assert!(check_sdp("hello").is_err());
        assert!(check_sdp("v=0\ns=x").is_err());
        assert!(check_sdp(&format!("{AES67}\u{7}")).is_err());
    }

    #[test]
    fn vlc_playability() {
        let p = playable(&sdp(AES67));
        assert_eq!((p.vlc, p.format.as_str()), ("yes", "SDP · L24"));
        let p = playable(&sdp(ST2110));
        assert_eq!(p.vlc, "partly");
        assert!(p.format.contains("ST 2110-20 (raw)"));
        let p = playable(&sdp(
            "v=0\ns=x\nm=video 5000 RTP/AVP 96\na=rtpmap:96 raw/90000",
        ));
        assert_eq!((p.vlc, p.why), ("no", Some("uncompressed")));
        let p = playable(&sdp("v=0\ns=x\nm=video 5000 RTP/AVP 33"));
        assert_eq!((p.vlc, p.format.as_str()), ("yes", "SDP · MP2T"));
        let mut s = sdp("");
        s.url = "rtsp://10.0.0.5/s".into();
        assert_eq!(playable(&s).vlc, "yes");
        s.url.clear();
        s.source = "ndi".into();
        assert_eq!(playable(&s).why, Some("ndi"));
    }

    #[test]
    fn play_link_roundtrip() {
        let mut s = sdp(AES67);
        s.name = "Bühne\nL/R".into();
        let l = play_link(&s).unwrap();
        let data = l.strip_prefix("avpilot-play:").unwrap();
        assert!(data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        let text =
            String::from_utf8(base64ct::Base64UrlUnpadded::decode_vec(data).unwrap()).unwrap();
        assert!(text.starts_with("AVP1\nsdp\nBühneL/R\nv=0\n"));
        assert!(play_link(&sdp(
            "v=0\ns=x\nm=video 5000 RTP/AVP 96\na=rtpmap:96 raw/90000"
        ))
        .is_none());
    }

    #[test]
    fn sap_and_auto_merge() {
        let mut list = vec![Stream {
            id: "m1".into(),
            name: "Hand".into(),
            source: "manual".into(),
            url: "rtsp://a/b".into(),
            ..Default::default()
        }];
        add_sap(&mut list, &[AES67.to_string(), "kaputt".into()]);
        add_sap(&mut list, &[AES67.replace("ptime:1", "ptime:0.125")]);
        assert_eq!(list.len(), 2);
        assert!(list[1].sdp.contains("0.125"));
        merge_auto(
            &mut list,
            "onvif",
            vec![("Main".into(), "rtsp://c/1".into(), String::new())],
        );
        let id = list[2].id.clone();
        merge_auto(
            &mut list,
            "onvif",
            vec![("Main".into(), "rtsp://c/2".into(), String::new())],
        );
        assert_eq!(list.len(), 3);
        assert_eq!(
            (list[2].id.as_str(), list[2].url.as_str()),
            (id.as_str(), "rtsp://c/2")
        );
        merge_auto(&mut list, "onvif", vec![]);
        assert_eq!(list.len(), 2);
        let ndi = ndi_sources(&[
            "STUDIO (Cam 1)._ndi._tcp.local".into(),
            "x._http._tcp.local".into(),
        ]);
        assert_eq!(ndi[0].0, "STUDIO (Cam 1)");
        assert_eq!(ndi.len(), 1);
    }

    #[test]
    fn onvif_parsing_helpers() {
        let r = "<env:Body><trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>rtsp://admin:pw@10.0.0.9:554/Streaming/1?a=1&amp;b=2</tt:Uri></trt:MediaUri></trt:GetStreamUriResponse></env:Body>";
        let (u, _) = xml_text_after(r, 0, "Uri").unwrap();
        assert_eq!(
            strip_userinfo(&u.replace("&amp;", "&")),
            "rtsp://10.0.0.9:554/Streaming/1?a=1&b=2"
        );
        let caps = "<tds:Capabilities><tt:Media><tt:XAddr>http://10.0.0.9/onvif/Media</tt:XAddr></tt:Media></tds:Capabilities>";
        let i = caps.find("Media>").unwrap();
        assert_eq!(
            xml_text_after(caps, i, "XAddr").unwrap().0,
            "http://10.0.0.9/onvif/Media"
        );
        assert!(wsse_header("admin", "pw").contains("PasswordDigest"));
        assert_eq!(wsse_header("", ""), "");
    }

    #[test]
    fn helper_zips() {
        for os in ["windows", "macos", "linux"] {
            let (name, z) = helper_zip(os).unwrap();
            assert_eq!(name, format!("AV-Pilot-Player-{os}.zip"));
            assert_eq!(&z[..4], b"PK\x03\x04");
            // Ende des zentralen Verzeichnisses mit Anzahl Einträge
            let eocd = &z[z.len() - 22..];
            assert_eq!(&eocd[..4], b"PK\x05\x06");
            let n = u16::from_le_bytes([eocd[10], eocd[11]]);
            assert_eq!(n as usize, helper_files(os).unwrap().len() + 1);
        }
        assert!(helper_zip("android").is_none());
        let w = helper_files("windows").unwrap();
        assert!(w[0].1.contains("\r\n") && !w[0].1.replace("\r\n", "").contains('\n'));
        assert!(w[2].1.starts_with('\u{feff}'));
    }
}
