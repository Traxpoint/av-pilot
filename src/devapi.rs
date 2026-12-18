//! Hersteller-APIs als Ziel in Multi-Exec: Nachrichten an Geräte senden und die
//! Antworten anzeigen (seit v1.57).
//!
//! Unterstützt (Protokolle laut Herstellerdokumentation):
//! - `lw3`: Lightware LW3, TCP 6107, Zeilen mit CR LF; jede Nachricht bekommt eine
//!   Signatur (`1A00#GET /.ProductName`), die Antwort steht zwischen `{1A00` und `}`.
//! - `svsi`: AMX/Harman SVSI N-Series Direct Control API, TCP 50002, Befehle mit CR
//!   (`getStatus`, `set:12`); das Gerät erlaubt nur eine Verbindung gleichzeitig.
//! - `crestron`: Crestron DM NVX/CresNext REST-API über HTTPS: Anmeldung per
//!   `/userlogin.html` (TRACKID-Cookie, Origin/Referer), danach `GET /Device/...` bzw.
//!   `POST /Device` mit JSON; Abmelden per `/logout`. Braucht eingeschaltete
//!   Authentifizierung am Gerät.
//! - `http`: allgemeine HTTP(S)-/REST-Schnittstelle (z. B. NMOS IS-04/IS-05 bei Matrox
//!   ConvertIP), optional Basic-Auth mit den Zugangsdaten des Geräts.
//! - `tcp`: einfache Text-Schnittstelle auf einem frei gewählten TCP-Port (CR LF).
//!
//! Nachrichten an HTTP-Ziele: `GET /pfad`, `POST /pfad {json}`, `PUT`, `PATCH`,
//! `DELETE`; ohne Methode = GET.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::av::AvStandard;
use crate::devices::Device;

pub const KINDS: &[&str] = &["lw3", "svsi", "crestron", "http", "tcp"];
pub const MAX_DEVICES: usize = 20;
pub const MAX_MESSAGES: usize = 50;
const MAX_REPLY: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const REPLY_TIMEOUT: Duration = Duration::from_secs(4);
const IDLE: Duration = Duration::from_millis(400);

/// API-Einstellungen eines Geräts (im Inventar gespeichert).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiSettings {
    /// "" = automatisch aus der erkannten Plattform, "off" = keine API,
    /// sonst einer aus KINDS
    pub kind: String,
    pub port: Option<u16>,
    /// HTTPS statt HTTP (nur crestron/http); None = Standard der Art
    pub tls: Option<bool>,
    /// Zeitpunkt der letzten automatischen Einrichtung (Unix-Zeit)
    pub configured: i64,
}

/// Wirksames Profil eines Geräts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Profile {
    pub kind: &'static str,
    pub port: u16,
    pub tls: bool,
    /// aus der Plattform abgeleitet (nicht eingestellt)
    pub auto: bool,
}

fn kind_static(k: &str) -> Option<&'static str> {
    KINDS.iter().copied().find(|x| *x == k)
}

pub fn default_port(kind: &str, tls: bool) -> Option<u16> {
    match kind {
        "lw3" => Some(crate::platforms::LW3_PORT),
        "svsi" => Some(crate::platforms::SVSI_PORT),
        "crestron" | "http" => Some(if tls { 443 } else { 80 }),
        _ => None,
    }
}

fn default_tls(kind: &str) -> bool {
    kind == "crestron"
}

/// Art aus der erkannten Plattform bzw. den Standards ableiten.
pub fn auto_kind(d: &Device) -> Option<&'static str> {
    let stds = d.standards();
    match crate::platforms::platform_of(&stds) {
        Some(AvStandard::Lightware) => return Some("lw3"),
        Some(AvStandard::Crestron) => {
            // nur Geräte mit CresNext-Weboberfläche (NVX u. a.), nicht reine Steuerprozessoren
            let ctrl = d
                .platform
                .as_ref()
                .map(|p| p.role == "control")
                .unwrap_or(false);
            return if ctrl { None } else { Some("crestron") };
        }
        Some(AvStandard::Amx) => {
            // nur echte SVSI-Encoder/-Decoder (nicht z. B. Projektoren mit AMX-Beacon)
            let svsi = d
                .platform
                .as_ref()
                .map(|i| {
                    let named = [&i.source, &i.make, &i.model]
                        .iter()
                        .any(|x| x.to_ascii_uppercase().contains("SVSI"));
                    named
                        || (i.platform == Some(AvStandard::Amx)
                            && matches!(i.role.as_str(), "encoder" | "decoder"))
                })
                .unwrap_or(false);
            return svsi.then_some("svsi");
        }
        Some(AvStandard::Matrox) => return Some("http"),
        _ => {}
    }
    if stds
        .iter()
        .any(|s| matches!(s, AvStandard::Nmos | AvStandard::Ipmx))
    {
        return Some("http");
    }
    None
}

/// Wirksames Profil oder None (keine API).
pub fn profile(d: &Device) -> Option<Profile> {
    let a = &d.api;
    if a.kind == "off" {
        return None;
    }
    let (kind, auto) = if a.kind.is_empty() {
        (auto_kind(d)?, true)
    } else {
        (kind_static(&a.kind)?, false)
    };
    let tls = a.tls.unwrap_or_else(|| default_tls(kind));
    let port = a.port.or_else(|| default_port(kind, tls))?;
    Some(Profile {
        kind,
        port,
        tls,
        auto,
    })
}

/// Eingaben für die API-Einstellungen prüfen.
pub fn validate(a: &mut ApiSettings) -> Result<(), String> {
    a.kind = a.kind.trim().to_ascii_lowercase();
    if !(a.kind.is_empty() || a.kind == "off" || KINDS.contains(&a.kind.as_str())) {
        return Err("Unbekannte API-Art".into());
    }
    if a.port == Some(0) {
        a.port = None;
    }
    if a.kind == "tcp" && a.port.is_none() {
        return Err("Für eine TCP-Text-Schnittstelle ist ein Port nötig".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Ausführung
// ---------------------------------------------------------------------------

/// Eine gesendete Nachricht mit Antwort.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Exchange {
    pub sent: String,
    pub received: String,
    pub ok: bool,
}

/// Fehler mit Code (für passende Einrichtungshinweise im Frontend).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ApiFail {
    /// connect | auth_disabled | auth_failed | no_credentials | busy | protocol | bad_message
    /// | cert_changed | insecure_http
    pub code: &'static str,
    pub message: String,
}

fn fail(code: &'static str, message: impl Into<String>) -> ApiFail {
    ApiFail {
        code,
        message: message.into(),
    }
}

pub struct Target {
    /// Datenverzeichnis (gemerkte Zertifikate der Geräte-APIs)
    pub data_dir: std::path::PathBuf,
    pub ip: IpAddr,
    pub iface: Option<String>,
    pub profile: Profile,
    pub username: String,
    pub password: Option<String>,
}

async fn connect(t: &Target) -> Result<tokio::net::TcpStream, ApiFail> {
    let sock = match t.ip {
        IpAddr::V4(_) => tokio::net::TcpSocket::new_v4(),
        IpAddr::V6(_) => tokio::net::TcpSocket::new_v6(),
    }
    .map_err(|e| fail("connect", e.to_string()))?;
    if let Some(dev) = &t.iface {
        // Nicht stillschweigend über eine andere Schnittstelle senden: das Gerät im
        // gewählten Netz wäre dann nicht erreichbar oder ein anderes würde antworten.
        crate::netif::bind_tcp(&sock, dev, t.ip.is_ipv6()).map_err(|e| {
            fail(
                "connect",
                format!("Schnittstelle {dev} lässt sich nicht verwenden: {e}"),
            )
        })?;
    }
    match tokio::time::timeout(
        CONNECT_TIMEOUT,
        sock.connect(SocketAddr::new(t.ip, t.profile.port)),
    )
    .await
    {
        Ok(Ok(s)) => Ok(s),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => Err(fail(
            "connect",
            format!("Port {} abgelehnt (Dienst aus?)", t.profile.port),
        )),
        Ok(Err(e)) => Err(fail("connect", e.to_string())),
        Err(_) => Err(fail(
            "connect",
            format!(
                "keine Antwort auf Port {} (Zeitüberschreitung)",
                t.profile.port
            ),
        )),
    }
}

/// Liest, bis `done` erfüllt ist, nach den ersten Daten `IDLE` lang nichts mehr kommt
/// oder `REPLY_TIMEOUT` abläuft.
async fn read_reply(s: &mut tokio::net::TcpStream, done: impl Fn(&str) -> bool) -> (String, bool) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let deadline = tokio::time::Instant::now() + REPLY_TIMEOUT;
    let mut closed = false;
    while buf.len() < MAX_REPLY {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            break;
        }
        let wait = if buf.is_empty() { left } else { IDLE.min(left) };
        match tokio::time::timeout(wait, s.read(&mut chunk)).await {
            Ok(Ok(0)) | Ok(Err(_)) => {
                closed = true;
                break;
            }
            Err(_) => break,
            Ok(Ok(n)) => {
                buf.extend_from_slice(&chunk[..n]);
                if done(&String::from_utf8_lossy(&buf)) {
                    break;
                }
            }
        }
    }
    (String::from_utf8_lossy(&buf).to_string(), closed)
}

fn clean(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// LW3: Antwort innerhalb der Signatur-Klammern auswerten.
pub fn lw3_unwrap(sig: &str, raw: &str) -> Option<(String, bool)> {
    let open = format!("{{{sig}");
    let start = raw.find(&open)?;
    let rest = &raw[start + open.len()..];
    let mut lines = Vec::new();
    let mut closed = false;
    for l in rest.split(['\r', '\n']) {
        let l = l.trim_end();
        if l == "}" {
            closed = true;
            break;
        }
        if !l.is_empty() {
            lines.push(l.to_string());
        }
    }
    if !closed {
        return None;
    }
    // Fehlerzeilen beginnen mit pE, nE, mE, -E, mF …
    let err = lines.iter().any(|l| {
        let p: Vec<char> = l.chars().take(3).collect();
        p.len() >= 2 && (p[1] == 'E' || p[1] == 'F') && (p.len() == 2 || p[2] == ' ')
    });
    Some((lines.join("\n"), !err))
}

async fn run_lw3(t: &Target, msgs: &[String]) -> Result<Vec<Exchange>, ApiFail> {
    let mut s = connect(t).await?;
    let mut out = Vec::new();
    for (i, m) in msgs.iter().enumerate() {
        let own_sig = m.len() > 5 && m.as_bytes()[4] == b'#';
        let sig = if own_sig {
            m[..4].to_string()
        } else {
            format!("{:04X}", 0x1A00 + i)
        };
        let line = if own_sig {
            m.clone()
        } else {
            format!("{sig}#{m}")
        };
        s.write_all(format!("{line}\r\n").as_bytes())
            .await
            .map_err(|e| fail("connect", e.to_string()))?;
        let closing = format!("{{{sig}");
        let (raw, closed) = read_reply(&mut s, |b| {
            b.find(&closing)
                .map(|p| b[p..].lines().any(|l| l.trim_end() == "}"))
                .unwrap_or(false)
        })
        .await;
        let (received, ok) = match lw3_unwrap(&sig, &raw) {
            Some(r) => r,
            None if raw.trim().is_empty() => ("(keine Antwort)".into(), false),
            None => (clean(&raw), false),
        };
        // Cleartext Login aktiv: Gerät verweigert alles außer Typ/Seriennummer
        if !ok && received.to_ascii_lowercase().contains("login") {
            return Err(fail(
                "auth_failed",
                format!("Gerät verlangt eine Anmeldung (Cleartext Login): {received}"),
            ));
        }
        out.push(Exchange {
            sent: m.clone(),
            received,
            ok,
        });
        if closed {
            break;
        }
    }
    Ok(out)
}

async fn run_line_proto(t: &Target, msgs: &[String], eol: &str) -> Result<Vec<Exchange>, ApiFail> {
    let mut s = connect(t).await?;
    let mut out = Vec::new();
    for m in msgs {
        s.write_all(format!("{m}{eol}").as_bytes())
            .await
            .map_err(|e| fail("connect", e.to_string()))?;
        let (raw, closed) = read_reply(&mut s, |_| false).await;
        if closed && raw.is_empty() && out.is_empty() && t.profile.kind == "svsi" {
            return Err(fail(
                "busy",
                "Verbindung sofort geschlossen – Port 50002 ist evtl. von einer anderen Steuerung belegt (nur eine Verbindung erlaubt) oder nur per SSL erlaubt",
            ));
        }
        let received = clean(&raw);
        let ok = !received.is_empty();
        out.push(Exchange {
            sent: m.clone(),
            received: if ok {
                received
            } else {
                "(keine Antwort)".into()
            },
            ok,
        });
        if closed {
            break;
        }
    }
    Ok(out)
}

/// `METHODE /pfad [Inhalt]` zerlegen; ohne Methode = GET.
pub fn parse_http_message(m: &str) -> Result<(reqwest::Method, String, Option<String>), String> {
    let m = m.trim();
    let (first, rest) = m.split_once(char::is_whitespace).unwrap_or((m, ""));
    let upper = first.to_ascii_uppercase();
    let (method, rest) = match upper.as_str() {
        "GET" => (reqwest::Method::GET, rest),
        "POST" => (reqwest::Method::POST, rest),
        "PUT" => (reqwest::Method::PUT, rest),
        "PATCH" => (reqwest::Method::PATCH, rest),
        "DELETE" => (reqwest::Method::DELETE, rest),
        _ => (reqwest::Method::GET, m),
    };
    let rest = rest.trim();
    let (path, body) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if !path.starts_with('/') || path.contains("://") || path.chars().any(|c| c.is_control()) {
        return Err("Pfad muss mit / beginnen, z. B. GET /Device/DeviceInfo".into());
    }
    let body = body.trim();
    Ok((
        method,
        path.to_string(),
        (!body.is_empty()).then(|| body.to_string()),
    ))
}

/// Was die Zertifikatsprüfung der letzten HTTPS-Verbindung ergab.
type PinState = Arc<std::sync::Mutex<Option<Result<crate::hostkeys::ApiCertCheck, String>>>>;

/// Zertifikatsprüfung für Geräte-APIs: AV-Geräte haben fast immer selbstsignierte
/// Zertifikate, eine Prüfung gegen Zertifizierungsstellen scheidet aus. Stattdessen
/// wird das Zertifikat beim ersten Kontakt gemerkt (wie SSH-Host-Keys und RDP) und
/// jede Änderung abgelehnt, BEVOR Benutzername und Passwort gesendet werden. Die
/// Signatur des Handshakes wird geprüft: Die Gegenstelle muss den privaten Schlüssel
/// zum gemerkten Zertifikat besitzen.
#[derive(Debug)]
struct PinVerifier {
    data_dir: std::path::PathBuf,
    host: String,
    port: u16,
    state: PinState,
    algs: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl rustls::client::danger::ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        let r = crate::hostkeys::check_api(&self.data_dir, &self.host, self.port, end_entity)
            .map_err(|e| format!("{e:#}"));
        let verdict = match &r {
            Ok(crate::hostkeys::ApiCertCheck::Changed { .. }) => Err(rustls::Error::General(
                "Zertifikat des Geräts hat sich geändert".into(),
            )),
            Ok(_) => Ok(rustls::client::danger::ServerCertVerified::assertion()),
            Err(e) => Err(rustls::Error::General(e.clone())),
        };
        *self.state.lock().unwrap_or_else(|p| p.into_inner()) = Some(r);
        verdict
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algs.supported_schemes()
    }
}

fn http_client(t: &Target) -> Result<(reqwest::Client, PinState), ApiFail> {
    let state: PinState = Arc::new(std::sync::Mutex::new(None));
    #[allow(unused_mut)]
    let mut b = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent(concat!("AV-Pilot/", env!("CARGO_PKG_VERSION")));
    if t.profile.tls {
        let provider = rustls::crypto::CryptoProvider::get_default()
            .cloned()
            .ok_or_else(|| fail("connect", "TLS-Bibliothek nicht bereit"))?;
        let verifier = PinVerifier {
            data_dir: t.data_dir.clone(),
            host: t.ip.to_string(),
            port: t.profile.port,
            state: state.clone(),
            algs: provider.signature_verification_algorithms,
        };
        let cfg = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| fail("connect", e.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        b = b.use_preconfigured_tls(cfg);
    }
    #[cfg(target_os = "linux")]
    if let Some(i) = t.iface.as_deref() {
        b = b.interface(i);
    }
    let c = b.build().map_err(|e| fail("connect", e.to_string()))?;
    Ok((c, state))
}

/// Hat die Zertifikatsprüfung die Verbindung abgelehnt? Dann diese Ursache melden
/// statt des allgemeinen Verbindungsfehlers.
fn cert_failure(t: &Target, pin: &PinState) -> Option<ApiFail> {
    match pin.lock().unwrap_or_else(|p| p.into_inner()).as_ref()? {
        Ok(crate::hostkeys::ApiCertCheck::Changed { known, now }) => Some(fail(
            "cert_changed",
            format!(
                "Das Zertifikat von {}:{} hat sich geändert – es wurden keine Zugangsdaten gesendet. \
                 Gemerkt: {known}, jetzt: {now}. Wurde das Zertifikat am Gerät erneuert (z. B. nach \
                 Firmware-Update oder Werksreset), das gemerkte Zertifikat in den API-Einstellungen \
                 des Geräts verwerfen; sonst kann jemand im Netz die Verbindung umleiten.",
                t.ip, t.profile.port
            ),
        )),
        Err(e) => Some(fail("connect", e.clone())),
        Ok(_) => None,
    }
}

/// Antworttext lesen, höchstens `MAX_REPLY` Bytes (der Rest wird nicht mehr abgeholt).
async fn read_limited(mut r: reqwest::Response) -> String {
    let mut buf: Vec<u8> = Vec::new();
    while buf.len() < MAX_REPLY {
        match r.chunk().await {
            Ok(Some(c)) => {
                let room = MAX_REPLY - buf.len();
                buf.extend_from_slice(&c[..c.len().min(room)]);
            }
            _ => break,
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn base_url(t: &Target) -> String {
    let scheme = if t.profile.tls { "https" } else { "http" };
    let default = if t.profile.tls { 443 } else { 80 };
    let host = match t.ip {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    if t.profile.port == default {
        format!("{scheme}://{host}")
    } else {
        format!("{scheme}://{host}:{}", t.profile.port)
    }
}

/// Cookies aus Set-Cookie übernehmen (Name=Wert vor dem ersten `;`).
fn take_cookies(jar: &mut Vec<(String, String)>, h: &reqwest::header::HeaderMap) {
    for v in h.get_all(reqwest::header::SET_COOKIE) {
        let Ok(s) = v.to_str() else { continue };
        let Some((nv, _)) = s.split_once(';').or(Some((s, ""))) else {
            continue;
        };
        if let Some((n, val)) = nv.split_once('=') {
            let n = n.trim().to_string();
            jar.retain(|(k, _)| *k != n);
            if !val.trim().is_empty() {
                jar.push((n, val.trim().to_string()));
            }
        }
    }
}

fn cookie_header(jar: &[(String, String)]) -> String {
    jar.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn fmt_body(text: &str) -> String {
    let t: String = text.chars().take(MAX_REPLY).collect();
    match serde_json::from_str::<serde_json::Value>(&t) {
        Ok(v) => serde_json::to_string_pretty(&v).unwrap_or(t),
        Err(_) => clean(&t),
    }
}

fn url_enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Crestron CresNext: Anmeldung (siehe Modulbeschreibung).
async fn crestron_login(
    c: &reqwest::Client,
    t: &Target,
    base: &str,
) -> Result<(Vec<(String, String)>, Option<String>), ApiFail> {
    let pass = t
        .password
        .as_deref()
        .ok_or_else(|| fail("no_credentials", "Kein Passwort für das Gerät hinterlegt"))?;
    if t.username.is_empty() {
        return Err(fail(
            "no_credentials",
            "Kein Benutzername für das Gerät hinterlegt",
        ));
    }
    let r = c
        .get(format!("{base}/userlogin.html"))
        .send()
        .await
        .map_err(|e| fail("connect", e.to_string()))?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(fail(
            "auth_disabled",
            "Keine Anmeldeseite – Authentifizierung am Gerät ist aus (REST-API braucht sie)",
        ));
    }
    let mut jar = Vec::new();
    take_cookies(&mut jar, r.headers());
    let origin = base.to_string();
    let r = c
        .post(format!("{base}/userlogin.html"))
        .header(reqwest::header::COOKIE, cookie_header(&jar))
        .header(reqwest::header::ORIGIN, &origin)
        .header(reqwest::header::REFERER, format!("{base}/userlogin.html"))
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(format!(
            "login={}&passwd={}",
            url_enc(&t.username),
            url_enc(pass)
        ))
        .send()
        .await
        .map_err(|e| fail("connect", e.to_string()))?;
    let status = r.status();
    take_cookies(&mut jar, r.headers());
    let xsrf = r
        .headers()
        .get("CREST-XSRF-TOKEN")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(fail(
            "auth_failed",
            "Anmeldung abgelehnt (Benutzer/Passwort prüfen)",
        ));
    }
    if !status.is_success() && !status.is_redirection() {
        return Err(fail("protocol", format!("Anmeldung: HTTP {status}")));
    }
    if !jar
        .iter()
        .any(|(k, _)| k == "userstr" || k == "AuthByPasswd")
    {
        return Err(fail(
            "auth_failed",
            "Anmeldung ohne Sitzungs-Cookie (Benutzer/Passwort prüfen)",
        ));
    }
    Ok((jar, xsrf))
}

async fn run_http(t: &Target, msgs: &[String]) -> Result<Vec<Exchange>, ApiFail> {
    let (c, pin) = http_client(t)?;
    let base = base_url(t);
    let crestron = t.profile.kind == "crestron";
    let (mut jar, xsrf) = if crestron {
        match crestron_login(&c, t, &base).await {
            Ok(x) => x,
            Err(e) => return Err(cert_failure(t, &pin).unwrap_or(e)),
        }
    } else {
        (Vec::new(), None)
    };
    let r = http_exchanges(&c, t, &base, &mut jar, xsrf.as_deref(), msgs).await;
    // Die Crestron-Sitzung immer beenden, auch wenn eine Nachricht ungültig war oder
    // das Gerät abgelehnt hat: offene Sitzungen belegen am Gerät Plätze.
    if crestron {
        let _ = c
            .get(format!("{base}/logout"))
            .header(reqwest::header::COOKIE, cookie_header(&jar))
            .send()
            .await;
    }
    if let Some(f) = cert_failure(t, &pin) {
        return Err(f);
    }
    if let Some(Ok(crate::hostkeys::ApiCertCheck::Learned(fp))) =
        pin.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
    {
        crate::applog::app(
            crate::applog::Level::Info,
            "devices",
            "devapi.cert.learned",
            &format!(
                "Zertifikat der Geräte-API {}:{} gemerkt ({fp})",
                t.ip, t.profile.port
            ),
            None,
        );
    }
    r
}

async fn http_exchanges(
    c: &reqwest::Client,
    t: &Target,
    base: &str,
    jar: &mut Vec<(String, String)>,
    xsrf: Option<&str>,
    msgs: &[String],
) -> Result<Vec<Exchange>, ApiFail> {
    let crestron = t.profile.kind == "crestron";
    let mut out = Vec::new();
    for m in msgs {
        let (method, path, body) = parse_http_message(m).map_err(|e| fail("bad_message", e))?;
        let mut rq = c.request(method, format!("{base}{path}"));
        if crestron {
            rq = rq
                .header(reqwest::header::COOKIE, cookie_header(jar))
                .header(reqwest::header::ORIGIN, base)
                .header(reqwest::header::REFERER, format!("{base}/"));
            if let Some(x) = xsrf {
                rq = rq.header("CREST-XSRF-TOKEN", x);
            }
        } else if !t.username.is_empty() {
            if let Some(p) = &t.password {
                rq = rq.basic_auth(&t.username, Some(p));
            }
        }
        if let Some(b) = body {
            let json = serde_json::from_str::<serde_json::Value>(&b).is_ok();
            rq = rq
                .header(
                    reqwest::header::CONTENT_TYPE,
                    if json {
                        "application/json"
                    } else {
                        "text/plain"
                    },
                )
                .body(b);
        }
        match rq.send().await {
            Ok(r) => {
                let st = r.status();
                take_cookies(jar, r.headers());
                let text = read_limited(r).await;
                if crestron && st == reqwest::StatusCode::FORBIDDEN && out.is_empty() {
                    return Err(fail("auth_failed", "Sitzung abgelehnt (403)"));
                }
                if !crestron && st == reqwest::StatusCode::UNAUTHORIZED {
                    return Err(fail(
                        if t.password.is_some() {
                            "auth_failed"
                        } else {
                            "no_credentials"
                        },
                        "HTTP 401 – Zugangsdaten nötig oder falsch",
                    ));
                }
                let body = fmt_body(&text);
                out.push(Exchange {
                    sent: m.clone(),
                    received: if body.is_empty() {
                        format!("HTTP {st}")
                    } else {
                        format!("HTTP {st}\n{body}")
                    },
                    ok: st.is_success(),
                });
            }
            Err(e) => out.push(Exchange {
                sent: m.clone(),
                received: e.to_string(),
                ok: false,
            }),
        }
    }
    Ok(out)
}

/// Nachrichten an ein Gerät senden (nacheinander über eine Verbindung bzw. Sitzung).
pub async fn run(t: &Target, msgs: &[String]) -> Result<Vec<Exchange>, ApiFail> {
    let fut = async {
        match t.profile.kind {
            "lw3" => run_lw3(t, msgs).await,
            "svsi" => run_line_proto(t, msgs, "\r").await,
            "tcp" => run_line_proto(t, msgs, "\r\n").await,
            _ => run_http(t, msgs).await,
        }
    };
    tokio::time::timeout(Duration::from_secs(60), fut)
        .await
        .unwrap_or_else(|_| Err(fail("connect", "Zeitüberschreitung (60 s)")))
}

/// Harmlose Lese-Abfrage je Art (für „Verbindung prüfen“).
pub fn probe_message(kind: &str) -> &'static str {
    match kind {
        "lw3" => "GET /.ProductName",
        "svsi" => "getStatus",
        "crestron" => "GET /Device/DeviceInfo",
        "http" => "GET /",
        _ => "",
    }
}

/// Kandidaten für die automatische Einrichtung: (Port, TLS).
pub fn setup_candidates(kind: &str) -> Vec<(u16, bool)> {
    match kind {
        "lw3" => vec![(crate::platforms::LW3_PORT, false)],
        "svsi" => vec![(crate::platforms::SVSI_PORT, false)],
        "crestron" => vec![(443, true), (80, false)],
        // verschlüsselt zuerst: unverschlüsselte Ports nur, wenn 443 geschlossen ist
        "http" => vec![(443, true), (80, false), (8080, false)],
        _ => Vec::new(),
    }
}

pub async fn port_open(ip: IpAddr, port: u16, iface: Option<&str>) -> bool {
    crate::platforms::tcp_open(ip, port, iface).await
}

/// Platzhalter {host}, {port}, {username} je Gerät ersetzen.
pub fn substitute(msg: &str, d: &Device, p: &Profile) -> String {
    msg.replace("{host}", &d.host)
        .replace("{port}", &p.port.to_string())
        .replace("{username}", &d.access.username)
}

// ---------------------------------------------------------------------------
// Simulierte Antworten für Demo-Geräte (Demo-Szenarien haben keine echten Adressen)
// ---------------------------------------------------------------------------

/// Plausible Antwort eines Demo-Geräts.
pub fn demo_reply(kind: &str, msg: &str, d: &Device) -> (String, bool) {
    let model = d.model.clone().unwrap_or_else(|| "Demo".into());
    let fw = d
        .platform
        .as_ref()
        .map(|p| p.firmware.clone())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "1.0.0".into());
    match kind {
        "lw3" => {
            let path = msg
                .split_whitespace()
                .nth(1)
                .unwrap_or("/")
                .trim()
                .to_string();
            let verb = msg
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_uppercase();
            match verb.as_str() {
                "GET" if path.ends_with(".ProductName") => (format!("pr {path}={model}"), true),
                "GET" if path.ends_with(".FirmwareVersion") => (format!("pr {path}={fw}"), true),
                "GET" => (format!("pw {path}=1"), true),
                "SET" => (
                    format!("pw {}", path.split('=').next().unwrap_or(&path)),
                    true,
                ),
                "CALL" => (
                    format!("mO {}", path.split('(').next().unwrap_or(&path)),
                    true,
                ),
                _ => (format!("-E {msg} %E004:Invalid command"), false),
            }
        }
        "svsi" => {
            let m = msg.trim();
            if m.eq_ignore_ascii_case("getStatus") {
                (
                    format!(
                        "SVSI_RXGEN2:{}\nNAME:{}\nMAC:{}\nIP:{}\nSWVER:{fw}\nSTREAM:12\nPLAYMODE:live\nMUTE:0\nVOLUME:50",
                        model,
                        d.name,
                        d.mac.clone().unwrap_or_default(),
                        d.host
                    ),
                    true,
                )
            } else {
                (format!("{m} OK"), true)
            }
        }
        _ => {
            let (method, path, _) = match parse_http_message(msg) {
                Ok(x) => x,
                Err(e) => return (e, false),
            };
            if method == reqwest::Method::GET && path.starts_with("/Device/DeviceInfo") {
                let v = serde_json::json!({"Device":{"DeviceInfo":{
                    "Name": d.name, "Model": model, "DeviceVersion": fw,
                    "MacAddress": d.mac.clone().unwrap_or_default()}}});
                (
                    format!(
                        "HTTP 200 OK\n{}",
                        serde_json::to_string_pretty(&v).unwrap_or_default()
                    ),
                    true,
                )
            } else if method == reqwest::Method::GET {
                (
                    format!(
                        "HTTP 200 OK\n{}",
                        serde_json::to_string_pretty(
                            &serde_json::json!({"path": path, "label": d.name})
                        )
                        .unwrap_or_default()
                    ),
                    true,
                )
            } else {
                (
                    "HTTP 200 OK\n{\n  \"Actions\": [{\"Results\": [{\"StatusId\": 0}]}]\n}".into(),
                    true,
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP-Schnittstelle (nur Admins)
// ---------------------------------------------------------------------------

use axum::extract::{Path as AxPath, State};
use axum::Json;
use serde_json::json;

use crate::api::ApiError;
use crate::state::AppState;

async fn resolve(host: &str) -> Result<IpAddr, ApiFail> {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    if h.is_empty() {
        return Err(fail("connect", "Keine Adresse eingetragen"));
    }
    if let Ok(ip) = h.parse() {
        return Ok(ip);
    }
    match tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((h, 0u16))).await {
        Ok(Ok(mut it)) => it
            .next()
            .map(|sa| sa.ip())
            .ok_or_else(|| fail("connect", format!("Name {h} nicht auflösbar"))),
        _ => Err(fail("connect", format!("Name {h} nicht auflösbar"))),
    }
}

async fn target_for(state: &AppState, d: &Device, p: Profile) -> Result<Target, ApiFail> {
    Ok(Target {
        data_dir: state.data_dir.clone(),
        ip: resolve(&d.host).await?,
        iface: d.interface.clone(),
        profile: p,
        username: d.access.username.clone(),
        password: crate::devices::login_password(&state.data_dir, &d.id),
    })
}

/// Nachrichten an ein Gerät (Demo-Geräte werden simuliert).
async fn exec_one(
    state: &AppState,
    d: &Device,
    p: Profile,
    msgs: &[String],
) -> Result<Vec<Exchange>, ApiFail> {
    let msgs: Vec<String> = msgs.iter().map(|m| substitute(m, d, &p)).collect();
    if crate::demo::is_demo(&d.id) {
        return Ok(msgs
            .iter()
            .map(|m| {
                let (received, ok) = demo_reply(p.kind, m, d);
                Exchange {
                    sent: m.clone(),
                    received,
                    ok,
                }
            })
            .collect());
    }
    let t = target_for(state, d, p).await?;
    run(&t, &msgs).await
}

fn target_json(state: &AppState, d: &Device) -> serde_json::Value {
    let p = profile(d);
    json!({
        "id": d.id,
        "name": d.name,
        "host": d.host,
        "group": d.group,
        "vendor": d.vendor,
        "model": d.model,
        "username": d.access.username,
        "has_password": crate::devices::login_password(&state.data_dir, &d.id).is_some(),
        "api": d.api,
        "auto_kind": auto_kind(d),
        "profile": p,
        // gemerktes TLS-Zertifikat der API (nur bei IP-Adresse als Host ohne Namensauflösung)
        "cert_fingerprint": p_cert_fingerprint(state, d),
        "demo": crate::demo::is_demo(&d.id),
        "online": state.devices.status_online(&d.id),
    })
}

fn p_cert_fingerprint(state: &AppState, d: &Device) -> Option<String> {
    let p = profile(d).filter(|p| p.tls)?;
    let host = d.host.trim().trim_start_matches('[').trim_end_matches(']');
    let ip: IpAddr = host.parse().ok()?;
    crate::hostkeys::api_fingerprint(&state.data_dir, &ip.to_string(), p.port)
}

/// DELETE /api/devapi/{id}/cert – gemerktes TLS-Zertifikat der Geräte-API verwerfen
/// (nach erneuertem Zertifikat am Gerät). Der nächste Kontakt merkt das neue.
pub async fn forget_cert(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let d = state
        .devices
        .device(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let p = profile(&d).ok_or_else(|| ApiError::bad_request("Keine API eingerichtet"))?;
    let ip = resolve(&d.host)
        .await
        .map_err(|e| ApiError::bad_request(e.message))?;
    let removed = crate::hostkeys::forget_api(&state.data_dir, &ip.to_string(), p.port)
        .map_err(ApiError::internal)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "devapi.cert.forget",
        &format!(
            "{} ({}:{}): gemerktes Zertifikat {}",
            d.name,
            d.host,
            p.port,
            if removed {
                "verworfen"
            } else {
                "war nicht vorhanden"
            }
        ),
    );
    Ok(Json(
        json!({"ok": true, "removed": removed, "device": target_json(&state, &d)}),
    ))
}

/// GET /api/devapi/targets – alle Geräte mit (möglicher) API.
pub async fn list_targets(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let list: Vec<serde_json::Value> = state
        .devices
        .all()
        .iter()
        .map(|d| target_json(&state, d))
        .collect();
    Ok(Json(json!({ "devices": list, "kinds": KINDS })))
}

#[derive(Deserialize)]
pub struct ExecBody {
    pub device_ids: Vec<String>,
    pub messages: Vec<String>,
}

fn check_messages(msgs: &[String]) -> Result<Vec<String>, ApiError> {
    let msgs: Vec<String> = msgs
        .iter()
        .map(|m| m.trim_end_matches(['\r', '\n']).to_string())
        .filter(|m| !m.trim().is_empty())
        .collect();
    if msgs.is_empty() {
        return Err(ApiError::bad_request("Keine Nachricht angegeben"));
    }
    if msgs.len() > MAX_MESSAGES {
        return Err(ApiError::bad_request(format!(
            "Höchstens {MAX_MESSAGES} Nachrichten auf einmal"
        )));
    }
    if msgs.iter().any(|m| m.len() > 16 * 1024) {
        return Err(ApiError::bad_request("Nachricht zu lang (max. 16 KB)"));
    }
    Ok(msgs)
}

/// POST /api/devapi/exec – Nachrichten an mehrere Geräte senden.
pub async fn exec(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(b): Json<ExecBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let msgs = check_messages(&b.messages)?;
    let mut ids = b.device_ids.clone();
    ids.dedup();
    if ids.is_empty() {
        return Err(ApiError::bad_request("Kein Gerät ausgewählt"));
    }
    if ids.len() > MAX_DEVICES {
        return Err(ApiError::bad_request(format!(
            "Höchstens {MAX_DEVICES} Geräte auf einmal"
        )));
    }
    let mut devs = Vec::new();
    for id in &ids {
        let d = state
            .devices
            .device(id)
            .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
        let p = profile(&d)
            .ok_or_else(|| ApiError::bad_request(format!("{}: keine API eingerichtet", d.name)))?;
        devs.push((d, p));
    }
    let names: Vec<String> = devs.iter().map(|(d, _)| d.name.clone()).collect();
    crate::api::audit_pub(
        &state,
        &headers,
        "devapi.exec",
        &format!(
            "{} Nachricht(en) an {}: {}",
            msgs.len(),
            names.join(", "),
            msgs.first()
                .map(|m| m.chars().take(80).collect::<String>())
                .unwrap_or_default()
        ),
    );
    let futs = devs.into_iter().map(|(d, p)| {
        let state = state.clone();
        let msgs = msgs.clone();
        async move {
            let r = exec_one(&state, &d, p.clone(), &msgs).await;
            let (ok, exchanges, error) = match r {
                Ok(x) => (x.iter().all(|e| e.ok), x, None),
                Err(e) => (false, Vec::new(), Some(e)),
            };
            json!({
                "id": d.id, "name": d.name, "host": d.host, "kind": p.kind,
                "port": p.port, "ok": ok, "exchanges": exchanges, "error": error,
            })
        }
    });
    let results = futures_util::future::join_all(futs).await;
    Ok(Json(json!({ "results": results })))
}

/// POST /api/devapi/{id}/test – harmlose Lese-Abfrage.
pub async fn test(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let d = state
        .devices
        .device(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let p = profile(&d).ok_or_else(|| ApiError::bad_request("Keine API eingerichtet"))?;
    let msg = probe_message(p.kind);
    if msg.is_empty() {
        // TCP-Text: nur den Port prüfen
        let ok = if crate::demo::is_demo(&d.id) {
            true
        } else {
            match resolve(&d.host).await {
                Ok(ip) => port_open(ip, p.port, d.interface.as_deref()).await,
                Err(_) => false,
            }
        };
        return Ok(Json(json!({
            "ok": ok, "profile": p, "exchanges": [],
            "error": if ok { None } else { Some(fail("connect", format!("Port {} nicht erreichbar", p.port))) },
        })));
    }
    let r = exec_one(&state, &d, p.clone(), &[msg.to_string()]).await;
    Ok(Json(match r {
        Ok(x) => json!({"ok": x.iter().all(|e| e.ok), "profile": p, "exchanges": x, "error": null}),
        Err(e) => json!({"ok": false, "profile": p, "exchanges": [], "error": e}),
    }))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct SettingsBody {
    pub api: ApiSettings,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Automatische Einrichtung: unverschlüsseltes HTTP ausdrücklich zulassen, obwohl
    /// dabei Zugangsdaten im Klartext über das Netz gehen
    pub allow_http: bool,
}

fn check_creds(b: &SettingsBody) -> Result<(), ApiError> {
    if b.username.as_deref().map(|u| u.len() > 64).unwrap_or(false)
        || b.password
            .as_deref()
            .map(|p| p.len() > 256)
            .unwrap_or(false)
    {
        return Err(ApiError::bad_request("Benutzer oder Passwort zu lang"));
    }
    Ok(())
}

/// PUT /api/devapi/{id} – API-Einstellungen von Hand setzen.
pub async fn update(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(mut b): Json<SettingsBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_creds(&b)?;
    validate(&mut b.api).map_err(ApiError::bad_request)?;
    let old = state
        .devices
        .device(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    b.api.configured = old.api.configured;
    let creds = b.password.is_some();
    let d = crate::devices::set_device_api(&state, &id, b.api, b.username, b.password)?;
    crate::api::audit_pub(
        &state,
        &headers,
        "devapi.settings",
        &format!(
            "{} ({}): {}{}",
            d.name,
            d.host,
            if d.api.kind.is_empty() {
                "automatisch"
            } else {
                &d.api.kind
            },
            if creds {
                " [Zugangsdaten geändert]"
            } else {
                ""
            }
        ),
    );
    Ok(Json(target_json(&state, &d)))
}

/// POST /api/devapi/{id}/setup – automatische Einrichtung in der App: Art bestimmen,
/// Port/TLS durchprobieren, Zugangsdaten übernehmen und die Verbindung prüfen.
/// Am Gerät selbst wird nichts verändert.
pub async fn setup(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(b): Json<SettingsBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    check_creds(&b)?;
    let d = state
        .devices
        .device(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let wanted = b.api.kind.trim().to_ascii_lowercase();
    let kind: &'static str = match kind_static(&wanted) {
        Some(k) => k,
        None => match kind_static(&d.api.kind).or_else(|| auto_kind(&d)) {
            Some(k) => k,
            None => {
                return Err(ApiError::bad_request(
                    "Für dieses Gerät ist keine API bekannt – bitte die Art von Hand wählen",
                ))
            }
        },
    };
    let mut steps: Vec<String> = Vec::new();
    let demo = crate::demo::is_demo(&d.id);
    let ip = if demo {
        None
    } else {
        Some(
            resolve(&d.host)
                .await
                .map_err(|e| ApiError::bad_request(e.message))?,
        )
    };
    // 1. Port/TLS suchen
    let mut cands = setup_candidates(kind);
    if let Some(p) = b.api.port.filter(|p| *p > 0) {
        cands.insert(0, (p, b.api.tls.unwrap_or_else(|| default_tls(kind))));
    }
    let mut found = None;
    for (port, tls) in cands.iter().copied() {
        let open = match ip {
            None => true,
            Some(ip) => port_open(ip, port, d.interface.as_deref()).await,
        };
        steps.push(format!(
            "port:{port}:{}",
            if open { "open" } else { "closed" }
        ));
        if open {
            found = Some((port, tls));
            break;
        }
    }
    let Some((port, tls)) = found else {
        return Ok(Json(json!({
            "ok": false, "steps": steps,
            "error": fail("connect", "Kein API-Port des Geräts erreichbar"),
        })));
    };
    // Kein stiller Rückfall auf unverschlüsseltes HTTP, wenn dabei Zugangsdaten
    // gesendet würden: nur nach ausdrücklicher Bestätigung (oder wenn Port und
    // „ohne TLS“ von Hand vorgegeben sind).
    let chosen_by_hand = b.api.port == Some(port) && b.api.tls == Some(false);
    let sends_creds = kind == "crestron"
        || b.password.as_deref().is_some_and(|p| !p.is_empty())
        || (b.password.is_none()
            && crate::devices::login_password(&state.data_dir, &d.id).is_some());
    if matches!(kind, "crestron" | "http")
        && !tls
        && sends_creds
        && !b.allow_http
        && !chosen_by_hand
    {
        steps.push("insecure".into());
        return Ok(Json(json!({
            "ok": false, "steps": steps, "port": port,
            "error": fail(
                "insecure_http",
                format!("Am Gerät ist nur Port {port} ohne Verschlüsselung erreichbar. Benutzername und Passwort gingen im Klartext über das Netz."),
            ),
        })));
    }
    // 2. speichern (Port nur, wenn er vom Standard abweicht)
    let api = ApiSettings {
        kind: if auto_kind(&d) == Some(kind) && d.api.kind.is_empty() {
            String::new()
        } else {
            kind.to_string()
        },
        port: (default_port(kind, tls) != Some(port)).then_some(port),
        tls: (default_tls(kind) != tls).then_some(tls),
        configured: chrono_now(),
    };
    let creds = b.password.is_some();
    let d =
        crate::devices::set_device_api(&state, &id, api, b.username.clone(), b.password.clone())?;
    steps.push("saved".into());
    // 3. prüfen
    let p = profile(&d).ok_or_else(|| ApiError::internal(anyhow::anyhow!("kein Profil")))?;
    let probe = probe_message(kind);
    let (ok, exchanges, error) = if probe.is_empty() {
        (true, Vec::new(), None)
    } else {
        match exec_one(&state, &d, p.clone(), &[probe.to_string()]).await {
            Ok(x) => (x.iter().all(|e| e.ok), x, None),
            Err(e) => (false, Vec::new(), Some(e)),
        }
    };
    steps.push(if ok {
        "test:ok".into()
    } else {
        "test:failed".into()
    });
    crate::api::audit_pub(
        &state,
        &headers,
        "devapi.setup",
        &format!(
            "{} ({}): {kind} Port {port}{} – {}{}",
            d.name,
            d.host,
            if tls { " TLS" } else { "" },
            if ok {
                "Verbindung OK"
            } else {
                "Prüfung fehlgeschlagen"
            },
            if creds {
                " [Zugangsdaten geändert]"
            } else {
                ""
            }
        ),
    );
    Ok(Json(json!({
        "ok": ok, "steps": steps, "profile": p, "exchanges": exchanges, "error": error,
        "device": target_json(&state, &d),
    })))
}

// ---------------------------------------------------------------------------
// Einrichtung am Gerät (nur nach Bestätigung im Frontend)
// ---------------------------------------------------------------------------

/// Crestron: Authentifizierung über die SSH-Konsole einschalten und dabei das
/// Administratorkonto anlegen (Ablauf wie im Crestron-Beispielskript „Enable
/// Authentication“: `AUTH` → `AUTH ON` → Benutzer → Passwort → Bestätigung).
/// Rückgabe: "enabled" oder "already" (war schon an) und das Konsolenprotokoll.
pub fn crestron_enable_auth(
    conn: &crate::models::Connection,
    data_dir: &std::path::Path,
    user: &str,
    pass: &str,
    reboot: bool,
) -> anyhow::Result<(&'static str, String)> {
    let mut c = crate::ssh_client::Console::open(conn, data_dir)?;
    let r = (|| -> anyhow::Result<&'static str> {
        c.expect(&[">"], Duration::from_secs(10))?;
        c.send("AUTH", false)?;
        let st = c.expect(&[">"], Duration::from_secs(8))?;
        match crestron_auth_state(&st, "AUTH") {
            Some(false) => {}
            Some(true) => return Ok("already"),
            None => anyhow::bail!("Unerwartete Antwort auf AUTH: {}", st.trim()),
        }
        c.send("AUTH ON", false)?;
        let r = c.expect(&["username:", "error", "invalid"], Duration::from_secs(10))?;
        if !r.to_ascii_lowercase().contains("username:") {
            anyhow::bail!("Gerät fragt nicht nach einem Benutzer: {}", r.trim());
        }
        c.send(user, false)?;
        c.expect(&["password:"], Duration::from_secs(8))?;
        c.send(pass, true)?;
        // Bestätigung („Verify password:“)
        c.expect(&["password:"], Duration::from_secs(8))?;
        c.send(pass, true)?;
        // bis zur nächsten Eingabeaufforderung lesen, dann auswerten
        let r = c.expect(&[">"], Duration::from_secs(15))?;
        let low = r.to_ascii_lowercase();
        if ["error", "invalid", "fail", "must", "not match"]
            .iter()
            .any(|w| low.contains(w))
        {
            anyhow::bail!("Gerät hat abgelehnt: {}", r.trim());
        }
        // Erfolg nicht aus dem Text raten: den Zustand noch einmal abfragen
        c.send("AUTH", false)?;
        let st = c.expect(&[">"], Duration::from_secs(8))?;
        if crestron_auth_state(&st, "AUTH") != Some(true) {
            anyhow::bail!(
                "Authentifizierung ist nach der Einrichtung nicht eingeschaltet: {}",
                st.trim()
            );
        }
        if reboot {
            c.send("REBOOT", false)?;
            let _ = c.expect(&["reboot", "restart"], Duration::from_secs(5));
        }
        Ok("enabled")
    })();
    let transcript = c.transcript.replace(pass, "***");
    c.close();
    r.map(|s| (s, transcript))
        .map_err(|e| anyhow::anyhow!("{e:#}"))
}

/// Zustand der Authentifizierung aus der Antwort auf `AUTH` lesen: Some(true) = an,
/// Some(false) = aus, None = nicht erkennbar. Ausgewertet werden nur ganze Wörter
/// (ON/OFF, ENABLED/DISABLED) in den Antwortzeilen; das Echo des Befehls und die
/// Eingabeaufforderung zählen nicht, sonst verfälscht ein Gerätename wie „NVX-CONF“
/// oder „OFFICE“ das Ergebnis.
pub fn crestron_auth_state(output: &str, command: &str) -> Option<bool> {
    let (mut on, mut off) = (false, false);
    for line in output.lines() {
        let line = line.trim();
        // Eingabeaufforderung („NAME>“), auch mit angehängtem Befehlsecho
        let line = match line.rfind('>') {
            Some(p) => line[p + 1..].trim(),
            None => line,
        };
        if line.is_empty() || line.eq_ignore_ascii_case(command) {
            continue;
        }
        for word in line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            match word.to_ascii_uppercase().as_str() {
                "ON" | "ENABLED" => on = true,
                "OFF" | "DISABLED" => off = true,
                _ => {}
            }
        }
    }
    match (on, off) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

#[derive(Deserialize)]
pub struct DeviceSetupBody {
    pub connection_id: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub reboot: bool,
}

/// POST /api/devapi/{id}/device-setup – ändert das Gerät (Crestron: Authentifizierung
/// einschalten, Administrator anlegen). Das Frontend fragt vorher ausdrücklich nach.
pub async fn device_setup(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(b): Json<DeviceSetupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let d = state
        .devices
        .device(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let p = profile(&d).ok_or_else(|| ApiError::bad_request("Keine API eingerichtet"))?;
    if p.kind != "crestron" {
        return Err(ApiError::bad_request(
            "Für diese API-Art gibt es keine automatische Einrichtung am Gerät – siehe Hinweise",
        ));
    }
    let user = b.username.trim().to_string();
    if user.is_empty()
        || user.len() > 64
        || user.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(ApiError::bad_request(
            "Benutzername ungültig (ohne Leerzeichen, max. 64)",
        ));
    }
    if b.password.chars().count() < 6
        || b.password.len() > 128
        || b.password.chars().any(|c| c.is_control())
    {
        return Err(ApiError::bad_request(
            "Passwort: mindestens 6 Zeichen (Crestron-Vorgabe)",
        ));
    }
    let conn = crate::api::visible_conn_for_use(&state, &headers, &b.connection_id)?;
    if conn.protocol != crate::models::Protocol::Ssh {
        return Err(ApiError::bad_request("Nur SSH-Verbindungen"));
    }
    if !conn.host.trim().eq_ignore_ascii_case(d.host.trim()) {
        return Err(ApiError::bad_request(
            "Die SSH-Verbindung zeigt auf eine andere Adresse als das Gerät",
        ));
    }
    crate::api::audit_pub(
        &state,
        &headers,
        "devapi.device_setup",
        &format!(
            "{} ({}): Authentifizierung einschalten, Administrator {user} anlegen{} – über {}",
            d.name,
            d.host,
            if b.reboot { ", Neustart" } else { "" },
            conn.name
        ),
    );
    if crate::demo::is_demo(&d.id) {
        return Err(ApiError::bad_request("Demo-Gerät: keine Änderung möglich"));
    }
    let data_dir = state.data_dir.clone();
    let (u, pw, rb) = (user.clone(), b.password.clone(), b.reboot);
    let r =
        tokio::task::spawn_blocking(move || crestron_enable_auth(&conn, &data_dir, &u, &pw, rb))
            .await
            .map_err(|e| ApiError::internal(e.into()))?;
    match r {
        Ok((status, transcript)) => {
            // Zugangsdaten für die API übernehmen (nur wenn neu angelegt)
            if status == "enabled" {
                crate::devices::set_device_api(
                    &state,
                    &id,
                    d.api.clone(),
                    Some(user),
                    Some(b.password),
                )?;
            }
            Ok(Json(
                json!({"ok": true, "status": status, "transcript": transcript}),
            ))
        }
        Err(e) => Ok(Json(json!({"ok": false, "error": format!("{e:#}")}))),
    }
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev_with(stds: &[AvStandard], role: &str) -> Device {
        let mut d = Device {
            standards_manual: stds.to_vec(),
            ..Default::default()
        };
        if !role.is_empty() {
            d.platform = Some(crate::platforms::PlatformInfo {
                role: role.into(),
                source: if stds.contains(&AvStandard::Amx) {
                    "SVSI-API getStatus (TCP 50002)".into()
                } else {
                    String::new()
                },
                ..Default::default()
            });
        }
        d
    }

    #[test]
    fn auto_profiles() {
        let p = profile(&dev_with(&[AvStandard::Lightware], "switcher")).unwrap();
        assert_eq!((p.kind, p.port, p.tls, p.auto), ("lw3", 6107, false, true));
        let p = profile(&dev_with(&[AvStandard::Crestron], "encoder")).unwrap();
        assert_eq!((p.kind, p.port, p.tls), ("crestron", 443, true));
        assert!(profile(&dev_with(&[AvStandard::Crestron], "control")).is_none());
        let p = profile(&dev_with(&[AvStandard::Amx], "encoder")).unwrap();
        assert_eq!((p.kind, p.port), ("svsi", 50002));
        assert!(
            profile(&dev_with(&[AvStandard::Amx], "")).is_none(),
            "Projektor mit AMX-Beacon"
        );
        let p = profile(&dev_with(&[AvStandard::Nmos], "")).unwrap();
        assert_eq!((p.kind, p.port), ("http", 80));
        assert!(profile(&dev_with(&[], "")).is_none());
        // Einstellungen gehen vor
        let mut d = dev_with(&[AvStandard::Lightware], "switcher");
        d.api = ApiSettings {
            kind: "off".into(),
            ..Default::default()
        };
        assert!(profile(&d).is_none());
        d.api = ApiSettings {
            kind: "crestron".into(),
            port: Some(8443),
            tls: Some(true),
            configured: 0,
        };
        let p = profile(&d).unwrap();
        assert_eq!(
            (p.kind, p.port, p.tls, p.auto),
            ("crestron", 8443, true, false)
        );
        d.api = ApiSettings {
            kind: "http".into(),
            tls: Some(true),
            ..Default::default()
        };
        assert_eq!(profile(&d).unwrap().port, 443);
    }

    #[test]
    fn validate_settings() {
        let mut a = ApiSettings {
            kind: " LW3 ".into(),
            ..Default::default()
        };
        validate(&mut a).unwrap();
        assert_eq!(a.kind, "lw3");
        let mut a = ApiSettings {
            kind: "tcp".into(),
            ..Default::default()
        };
        assert!(validate(&mut a).is_err());
        let mut a = ApiSettings {
            kind: "telnet".into(),
            ..Default::default()
        };
        assert!(validate(&mut a).is_err());
    }

    #[test]
    fn lw3_reply_parsing() {
        let raw = "{1A00\r\npr /.ProductName=UBEX-PRO20-HDMI-F110\r\n}\r\n";
        assert_eq!(
            lw3_unwrap("1A00", raw),
            Some(("pr /.ProductName=UBEX-PRO20-HDMI-F110".into(), true))
        );
        let raw = "{1A01\r\npE /MEDIA/X.Foo %E001:Not exists\r\n}\r\n";
        assert!(!lw3_unwrap("1A01", raw).unwrap().1);
        let raw = "{1A02\r\nmO /MEDIA/VIDEO/XP:switch\r\n}\r\n";
        assert!(lw3_unwrap("1A02", raw).unwrap().1);
        assert!(
            lw3_unwrap("1A03", "{1A03\r\npr /x=1\r\n").is_none(),
            "noch nicht vollständig"
        );
    }

    #[test]
    fn crestron_auth_state_ignores_prompt_and_echo() {
        // Gerätename enthält „ON“ bzw. „OFF“: zählt nicht
        assert_eq!(
            crestron_auth_state("AUTH\r\nAuthentication is OFF\r\nNVX-CONF>", "AUTH"),
            Some(false)
        );
        assert_eq!(
            crestron_auth_state("OFFICE>AUTH\r\nAuthentication: ON\r\nOFFICE>", "AUTH"),
            Some(true)
        );
        assert_eq!(
            crestron_auth_state("Authentication is currently enabled.\nDM-NVX>", "AUTH"),
            Some(true)
        );
        assert_eq!(
            crestron_auth_state("authentication disabled\nX>", "AUTH"),
            Some(false)
        );
        // nichts Erkennbares oder Widersprüchliches
        assert_eq!(
            crestron_auth_state("AUTH\r\nBad or Incomplete Command\r\nOFFICE>", "AUTH"),
            None
        );
        assert_eq!(crestron_auth_state("ON or OFF\nX>", "AUTH"), None);
        assert_eq!(
            crestron_auth_state("CONFIRMATION pending\nX>", "AUTH"),
            None
        );
        assert_eq!(crestron_auth_state("", "AUTH"), None);
    }

    #[test]
    fn setup_prefers_encrypted_ports() {
        assert_eq!(setup_candidates("crestron")[0], (443, true));
        assert_eq!(setup_candidates("http")[0], (443, true));
    }

    #[test]
    fn http_messages() {
        let (m, p, b) = parse_http_message("GET /Device/DeviceInfo").unwrap();
        assert_eq!(
            (m, p.as_str(), b),
            (reqwest::Method::GET, "/Device/DeviceInfo", None)
        );
        let (m, p, b) =
            parse_http_message(r#"post /Device {"Device":{"XioSubscription":{}}}"#).unwrap();
        assert_eq!(m, reqwest::Method::POST);
        assert_eq!(p, "/Device");
        assert_eq!(b.as_deref(), Some(r#"{"Device":{"XioSubscription":{}}}"#));
        let (m, p, _) = parse_http_message("/x-nmos/node/v1.3/self").unwrap();
        assert_eq!(
            (m, p.as_str()),
            (reqwest::Method::GET, "/x-nmos/node/v1.3/self")
        );
        assert!(parse_http_message("GET http://evil/").is_err());
        assert!(parse_http_message("hallo").is_err());
    }

    #[test]
    fn cookies_and_encoding() {
        let mut h = reqwest::header::HeaderMap::new();
        h.append(
            reqwest::header::SET_COOKIE,
            "TRACKID=abc; Path=/; Secure".parse().unwrap(),
        );
        h.append(
            reqwest::header::SET_COOKIE,
            "userstr=u1; Path=/".parse().unwrap(),
        );
        let mut jar = vec![("TRACKID".to_string(), "alt".to_string())];
        take_cookies(&mut jar, &h);
        assert_eq!(cookie_header(&jar), "TRACKID=abc; userstr=u1");
        assert_eq!(url_enc("a b&c=ü"), "a%20b%26c%3D%C3%BC");
    }
}
