//! Eigene Zertifizierungsstelle für TLS-Zertifikate (X.509, seit v1.50.0).
//!
//! Aufbau (siehe docs/referenz/zertifizierungsstelle.md):
//!
//! - **Root-CA** (ECDSA P-256, 10 Jahre). Ihr privater Schlüssel liegt nur verschlüsselt in
//!   `ca/root.key.enc` (AES-256-GCM, Schlüssel = PBKDF2-SHA256 mit 600.000 Runden aus der
//!   CA-Passphrase). Die Passphrase wird nie gespeichert; die Root wird nur gebraucht, um die
//!   Zwischen-CA auszustellen oder zu erneuern.
//! - **Zwischen-CA** (3 Jahre) signiert alle Zertifikate im Alltag, auch automatisch das
//!   Zertifikat der eigenen Weboberfläche. Ihr Schlüssel liegt in `ca/intermediate.key` (0600).
//! - **Namensbeschränkung** (Name Constraints) auf Root und Zwischen-CA: Zertifikate gelten nur
//!   für die erlaubten Netze und Domains. Wird ein Schlüssel gestohlen, taugt er nicht für
//!   beliebige Internetseiten. Fehlt ein Namenstyp (IP oder DNS) in der Liste, wird dieser Typ
//!   ganz gesperrt (sonst wäre er nach RFC 5280 unbeschränkt).
//! - **Ausgestellte Zertifikate**: per Formular (Schlüssel wird erzeugt, einmal ausgeliefert und
//!   nicht gespeichert) oder per CSR (Schlüssel bleibt auf dem Gerät). Liste mit Ablaufdatum in
//!   `ca/ca.json`, Ablaufwarnung über die Selbstüberwachung (Prüfung `certs`).
//! - **App-Zertifikat**: Ist es eingeschaltet und TLS_CERT/TLS_KEY nicht gesetzt, bezieht die
//!   Weboberfläche ihr Zertifikat von der Zwischen-CA (`ca/app.crt`, `ca/app.key`) statt
//!   selbstsigniert. Es wird erneuert, wenn sich Adressen ändern oder es in 30 Tagen abläuft,
//!   und ohne Neustart nachgeladen.
//!
//!
//! Stufe 2 (seit v1.71.0):
//!
//! - **Sperren** ausgestellter Zertifikate mit Sperrliste (CRL) je Zwischen-CA, signiert von
//!   der Zwischen-CA selbst und täglich erneuert (gültig 7 Tage). Abrufbar unter
//!   `/ca.crl` (aktuelle Zwischen-CA) und `/ca/crl/<Seriennummer>.crl`, auch per Klartext-HTTP
//!   auf dem HTTPS-Port (siehe `https_redirect.rs`). Mit eingetragenen Sperrlisten-Adressen
//!   (`crl_urls`) bekommen neue Zertifikate den Verweis (CRL Distribution Point).
//!   Zwischen-CAs (alte eigene, die des Partners) sperrt die Root mit eigener Sperrliste
//!   (`/ca/crl/root.crl`, 1 Jahr gültig, Erneuerung braucht die Passphrase).
//!   Alte Zwischen-CAs bleiben mit Schlüssel in `ca/old/` bis zu ihrem Ablauf, damit ihre
//!   Zertifikate weiter gesperrt werden können.
//! - **Sicherung**: die ganze CA als mit eigenem Passwort verschlüsselte Datei
//!   (`.avpca`, AES-256-GCM, PBKDF2 600.000 Runden) und Wiederherstellung daraus.
//! - **Import** einer Firmen-CA: Root mit Schlüssel (dann eigene Zwischen-CA darunter) oder
//!   eine von der Firmen-CA ausgestellte Zwischen-CA (Schlüssel importiert oder hier per CSR
//!   erzeugt). Ohne Root-Schlüssel kann die Zwischen-CA hier nicht erneuert werden.
//! - **Active-Active**: Der Partner bekommt eine eigene Zwischen-CA unter derselben Root
//!   (der Partner erzeugt Schlüssel + CSR, die Root signiert nach Eingabe der Passphrase).
//!   Abgeglichen werden nur öffentliche Daten (Zwischen-CA, Liste, Sperrliste) in
//!   `ca/partner.json`; Schlüssel verlassen das Gerät nicht. Mit beiderseitigem
//!   App-Zertifikat prüfen die Knoten das TLS-Zertifikat des Partners gegen die Root
//!   (`PEER_TLS_VERIFY`, siehe peer.rs).

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::rng::OsRng;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use anyhow::{anyhow, bail, Context, Result};
use axum::extract::{Path as AxPath, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rcgen::{
    BasicConstraints, CertificateParams, CertificateRevocationListParams,
    CertificateSigningRequestParams, CidrSubnet, CrlDistributionPoint, DnType,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer, KeyIdMethod, KeyPair, KeyUsagePurpose,
    NameConstraints, PublicKeyData, RevocationReason, RevokedCertParams, SanType, SerialNumber,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Digest;
use time::OffsetDateTime;

use crate::api::ApiError;
use crate::state::AppState;

const DIR: &str = "ca";
const META: &str = "ca.json";
const ROOT_KEY: &str = "root.key.enc";
const INT_KEY: &str = "intermediate.key";
const APP_CRT: &str = "app.crt";
const APP_KEY: &str = "app.key";
const ROOT_FORMAT: &str = "avpilot-ca-root-v1";
/// PBKDF2-Runden für den Root-Schlüssel (deutlich mehr als der Tresor, nur selten gebraucht)
const ROOT_KDF_ITER: u32 = 600_000;
const MIN_PASSPHRASE: usize = 12;
const DAY: i64 = 86_400;
const ROOT_DAYS: i64 = 3653;
const INT_DAYS: i64 = 1096;
/// Apple akzeptiert höchstens 825 Tage; Standard wie öffentliche CAs 397 Tage
pub const MAX_LEAF_DAYS: i64 = 825;
const DEFAULT_LEAF_DAYS: i64 = 397;
/// App-Zertifikat erneuern, wenn es in so vielen Tagen abläuft
const APP_RENEW_DAYS: i64 = 30;
/// Ausgestellte Zertifikate: Warnung so viele Tage vor Ablauf
const WARN_DAYS: i64 = 30;
/// Root/Zwischen-CA: Warnung so viele Tage vor Ablauf
const CA_WARN_DAYS: i64 = 60;
const MAX_SANS: usize = 50;
const MAX_CONSTRAINTS: usize = 50;
const MAX_ISSUED: usize = 2000;
const PENDING_KEY: &str = "pending.key";
const PARTNER: &str = "partner.json";
const OLD_DIR: &str = "old";
const CRL_DIR: &str = "crl";
const BACKUP_FORMAT: &str = "avpilot-ca-backup-v1";
/// Sperrliste der Zwischen-CA: gültig 7 Tage, erneuert, wenn weniger als 2 Tage übrig sind
const CRL_DAYS: i64 = 7;
const CRL_RENEW_DAYS: i64 = 2;
/// Sperrliste der Root: 1 Jahr (Erneuerung braucht die Passphrase), Warnung 30 Tage vorher
const ROOT_CRL_DAYS: i64 = 365;
const ROOT_CRL_WARN_DAYS: i64 = 30;
const MAX_CRL_URLS: usize = 4;
/// Höchstgröße einer Sicherungsdatei (Text)
pub const MAX_BACKUP: usize = 8 * 1024 * 1024;
/// Gründe für das Sperren (RFC 5280), in der Oberfläche auswählbar
pub const REASONS: &[&str] = &[
    "unspecified",
    "keyCompromise",
    "affiliationChanged",
    "superseded",
    "cessationOfOperation",
];

/// Standard-Namensbeschränkung: private Netze und lokale Domains
pub const DEFAULT_CONSTRAINTS: &[&str] = &[
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
    "127.0.0.0/8",
    "fc00::/7",
    "fe80::/10",
    "::1/128",
    "localhost",
    "local",
    "lan",
    "internal",
    "home.arpa",
    "av-pilot",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CaCert {
    pub pem: String,
    pub subject: String,
    pub serial: String,
    pub fingerprint: String,
    pub not_before: i64,
    pub not_after: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Issued {
    pub serial: String,
    pub common_name: String,
    pub sans: Vec<String>,
    /// server | client | both
    pub usage: String,
    /// form | csr | app
    pub source: String,
    pub not_before: i64,
    pub not_after: i64,
    pub created_at: i64,
    pub created_by: String,
    pub fingerprint: String,
    pub pem: String,
    /// Seriennummer der ausstellenden Zwischen-CA (leer bei Einträgen vor v1.71.0)
    #[serde(default)]
    pub issuer: String,
    /// gesperrt (Zeitpunkt), Grund und von wem
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revoke_reason: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revoked_by: String,
}

/// Von der Root gesperrte Zwischen-CA (eigene alte oder die eines Partners)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RevokedCa {
    pub serial: String,
    pub subject: String,
    pub fingerprint: String,
    pub not_after: i64,
    pub revoked_at: i64,
    pub reason: String,
    pub revoked_by: String,
}

/// Zwischen-CA, die diese Root für einen Partnerknoten ausgestellt hat
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeCa {
    pub node: String,
    pub cert: CaCert,
    pub created_at: i64,
    pub created_by: String,
}

/// Wartender Schlüssel für eine Zwischen-CA (Import per CSR oder vom Partner)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pending {
    /// import | partner
    pub purpose: String,
    pub name: String,
    pub csr: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CaMeta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub root: Option<CaCert>,
    #[serde(default)]
    pub intermediate: Option<CaCert>,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub app_cert: bool,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub created_by: String,
    #[serde(default)]
    pub issued: Vec<Issued>,
    /// letzter Fehler beim automatischen Ausstellen des App-Zertifikats
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_error: Option<String>,
    /// own (hier angelegt) | import-root | import-int | partner (leer = own)
    #[serde(default)]
    pub origin: String,
    /// Zertifikate zwischen Zwischen-CA und Root (nur bei importierter Zwischen-CA)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chain: String,
    /// frühere eigene Zwischen-CAs (Schlüssel in ca/old/), bis zu ihrem Ablauf
    #[serde(default)]
    pub retired: Vec<CaCert>,
    /// Basisadressen für den Verweis auf die Sperrliste (z. B. http://192.168.1.250:8080)
    #[serde(default)]
    pub crl_urls: Vec<String>,
    #[serde(default)]
    pub crl_number: u64,
    /// nächste fällige Erneuerung der Sperrlisten der Zwischen-CAs
    #[serde(default)]
    pub crl_next: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crl_error: Option<String>,
    /// von der Root gesperrte Zwischen-CAs
    #[serde(default)]
    pub revoked_cas: Vec<RevokedCa>,
    /// Ablauf der Root-Sperrliste (0 = keine)
    #[serde(default)]
    pub root_crl_next: i64,
    /// für Partnerknoten ausgestellte Zwischen-CAs
    #[serde(default)]
    pub nodes: Vec<NodeCa>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<Pending>,
    /// Änderungszähler (für den Abgleich mit dem Partner)
    #[serde(default)]
    pub rev: u64,
}

impl CaMeta {
    pub fn exists(&self) -> bool {
        self.root.is_some() && self.intermediate.is_some()
    }

    pub fn origin(&self) -> &str {
        if self.origin.is_empty() {
            "own"
        } else {
            &self.origin
        }
    }

    /// Zertifikat einer Zwischen-CA dieser Installation (aktuell oder früher)
    fn own_ca(&self, serial: &str) -> Option<&CaCert> {
        self.intermediate
            .iter()
            .chain(self.retired.iter())
            .find(|c| c.serial == serial)
    }
}

/// Öffentliche CA-Daten des Active-Active-Partners (ca/partner.json)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PartnerCa {
    pub node: String,
    pub root_fingerprint: String,
    pub intermediate: Option<CaCert>,
    #[serde(default)]
    pub issued: Vec<Issued>,
    /// Sperrliste der Zwischen-CA des Partners (DER, Base64)
    #[serde(default)]
    pub crl: String,
    pub rev: u64,
    pub fetched_at: i64,
}

/// Eine Sperre für alle schreibenden CA-Operationen (selten, kurz bis auf PBKDF2)
static LOCK: Mutex<()> = Mutex::new(());
/// Zwischenspeicher je Datenverzeichnis (die Selbstüberwachung liest oft)
static CACHE: OnceLock<Mutex<HashMap<PathBuf, CaMeta>>> = OnceLock::new();
/// TLS-Konfiguration des laufenden Servers (zum Nachladen ohne Neustart)
static TLS: OnceLock<axum_server::tls_rustls::RustlsConfig> = OnceLock::new();
/// Datenverzeichnis des laufenden Servers (für Klartext-Abrufe und den Partner-Abgleich)
static DATA: OnceLock<PathBuf> = OnceLock::new();

/// Datenverzeichnis merken (main.rs beim Start).
pub fn init(data_dir: &Path) {
    let _ = DATA.set(data_dir.to_path_buf());
}

pub fn data_dir() -> Option<&'static Path> {
    DATA.get().map(|p| p.as_path())
}

fn cache() -> &'static Mutex<HashMap<PathBuf, CaMeta>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

fn ts(t: i64) -> Result<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(t).map_err(|e| anyhow!("Zeitangabe ungültig: {e}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn fingerprint(der: &[u8]) -> String {
    let d = sha2::Sha256::digest(der);
    d.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Zufällige, positive 128-Bit-Seriennummer (keine Kollisionen zwischen Knoten)
fn new_serial() -> (SerialNumber, String) {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    b[0] &= 0x7f;
    b[0] |= 0x01;
    (SerialNumber::from_slice(&b), hex(&b).to_uppercase())
}

/// Metadaten laden (Zwischenspeicher, sonst Datei).
pub fn load(data_dir: &Path) -> CaMeta {
    let d = dir(data_dir);
    if let Some(m) = cache().lk().get(&d) {
        return m.clone();
    }
    let m = match crate::fsutil::load_json(&d.join(META), |t| {
        serde_json::from_str::<CaMeta>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(m)) => m,
        Ok(crate::fsutil::Loaded::Missing) => CaMeta::default(),
        Err(e) => {
            tracing::error!("Zertifizierungsstelle nicht lesbar: {e}");
            CaMeta::default()
        }
    };
    cache().lk().insert(d, m.clone());
    m
}

fn save(data_dir: &Path, m: &CaMeta) -> Result<()> {
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    let mut m = m.clone();
    let cached = cache().lk().get(&d).map(|c| c.rev).unwrap_or(0);
    m.rev = m.rev.max(cached) + 1;
    let m = &m;
    let json = serde_json::to_string_pretty(m)?;
    crate::fsutil::atomic_write(&d.join(META), json.as_bytes())?;
    cache().lk().insert(d, m.clone());
    Ok(())
}

// ---------------------------------------------------------------------------
// Namensbeschränkung
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Constraint {
    Net(IpAddr, u8),
    Dns(String),
}

fn valid_dns(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

fn parse_constraint(s: &str) -> Result<Constraint> {
    let s = s.trim();
    if let Some((a, p)) = s.split_once('/') {
        let ip: IpAddr = a
            .trim()
            .parse()
            .map_err(|_| anyhow!("Ungültiges Netz: {s}"))?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let p: u8 = p
            .trim()
            .parse()
            .ok()
            .filter(|p| *p <= max)
            .ok_or_else(|| anyhow!("Ungültige Präfixlänge: {s}"))?;
        return Ok(Constraint::Net(ip, p));
    }
    if let Ok(ip) = s.parse::<IpAddr>() {
        return Ok(Constraint::Net(ip, if ip.is_ipv4() { 32 } else { 128 }));
    }
    let d = s.trim_start_matches('.').to_ascii_lowercase();
    if !valid_dns(&d) {
        bail!("Ungültiger Eintrag (Netz wie 10.0.0.0/8 oder Domain wie firma.local): {s}");
    }
    Ok(Constraint::Dns(d))
}

/// Liste prüfen und normalisieren (leere Zeilen weg, Doppelte weg).
pub fn normalize_constraints(list: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for s in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let n = match parse_constraint(s)? {
            Constraint::Net(ip, p) => format!("{ip}/{p}"),
            Constraint::Dns(d) => d,
        };
        if !out.contains(&n) {
            out.push(n);
        }
    }
    if out.len() > MAX_CONSTRAINTS {
        bail!("Höchstens {MAX_CONSTRAINTS} Einträge in der Namensbeschränkung");
    }
    Ok(out)
}

fn ip_in(ip: IpAddr, net: IpAddr, p: u8) -> bool {
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(n)) => {
            let m = if p == 0 { 0 } else { u32::MAX << (32 - p) };
            (u32::from(a) & m) == (u32::from(n) & m)
        }
        (IpAddr::V6(a), IpAddr::V6(n)) => {
            let m = if p == 0 { 0 } else { u128::MAX << (128 - p) };
            (u128::from(a) & m) == (u128::from(n) & m)
        }
        _ => false,
    }
}

/// Ist der Name (IP oder DNS) durch die Namensbeschränkung erlaubt? Leere Liste = alles.
pub fn permitted(name: &str, constraints: &[String]) -> bool {
    if constraints.is_empty() {
        return true;
    }
    let cs: Vec<Constraint> = constraints
        .iter()
        .filter_map(|c| parse_constraint(c).ok())
        .collect();
    if let Ok(ip) = name.parse::<IpAddr>() {
        return cs
            .iter()
            .any(|c| matches!(c, Constraint::Net(n, p) if ip_in(ip, *n, *p)));
    }
    let n = name.trim_end_matches('.').to_ascii_lowercase();
    let n = n.strip_prefix("*.").unwrap_or(&n);
    cs.iter().any(|c| match c {
        Constraint::Dns(d) => n == d || n.ends_with(&format!(".{d}")),
        _ => false,
    })
}

fn name_constraints(constraints: &[String]) -> Result<Option<NameConstraints>> {
    if constraints.is_empty() {
        return Ok(None);
    }
    let mut permitted = Vec::new();
    let (mut has_ip, mut has_dns) = (false, false);
    for c in constraints {
        match parse_constraint(c)? {
            Constraint::Net(ip, p) => {
                has_ip = true;
                permitted.push(GeneralSubtree::IpAddress(CidrSubnet::from_addr_prefix(
                    ip, p,
                )));
            }
            Constraint::Dns(d) => {
                has_dns = true;
                permitted.push(GeneralSubtree::DnsName(d));
            }
        }
    }
    // Fehlt ein Typ, wäre er nach RFC 5280 unbeschränkt: dann ganz sperren.
    if !has_dns {
        permitted.push(GeneralSubtree::DnsName("invalid".into()));
    }
    if !has_ip {
        permitted.push(GeneralSubtree::IpAddress(CidrSubnet::from_v4_prefix(
            [0, 0, 0, 0],
            32,
        )));
        permitted.push(GeneralSubtree::IpAddress(CidrSubnet::from_v6_prefix(
            [0; 16], 128,
        )));
    }
    Ok(Some(NameConstraints {
        permitted_subtrees: permitted,
        excluded_subtrees: Vec::new(),
    }))
}

// ---------------------------------------------------------------------------
// Root-Schlüssel verschlüsseln
// ---------------------------------------------------------------------------

fn kdf(pass: &str, salt: &[u8], iter: u32) -> [u8; 32] {
    crate::auth::pbkdf2_sha256(pass.as_bytes(), salt, iter)
}

fn encrypt_root(key_pem: &str, pass: &str) -> Result<String> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);
    let k = kdf(pass, &salt, ROOT_KDF_ITER);
    let ct = Aes256Gcm::new(&k.into())
        .encrypt(
            crate::vault::nonce_of(&nonce),
            Payload {
                msg: key_pem.as_bytes(),
                aad: ROOT_FORMAT.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("Verschlüsselung fehlgeschlagen"))?;
    Ok(serde_json::to_string_pretty(&json!({
        "format": ROOT_FORMAT,
        "kdf": "pbkdf2-sha256",
        "iter": ROOT_KDF_ITER,
        "salt": hex(&salt),
        "nonce": hex(&nonce),
        "ct": hex(&ct),
    }))?)
}

fn decrypt_root(data_dir: &Path, pass: &str) -> Result<KeyPair> {
    let raw = std::fs::read_to_string(dir(data_dir).join(ROOT_KEY))
        .context("Root-Schlüssel nicht vorhanden")?;
    let v: serde_json::Value = serde_json::from_str(&raw).context("Root-Schlüssel beschädigt")?;
    let get = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
    if get("format") != ROOT_FORMAT {
        bail!("Root-Schlüssel: unbekanntes Format");
    }
    let iter = v
        .get("iter")
        .and_then(|x| x.as_u64())
        .filter(|i| (100_000..=10_000_000).contains(i))
        .ok_or_else(|| anyhow!("Root-Schlüssel: ungültige Parameter"))? as u32;
    let salt = unhex(get("salt")).ok_or_else(|| anyhow!("Root-Schlüssel beschädigt"))?;
    let nonce = unhex(get("nonce")).filter(|n| n.len() == 12);
    let nonce = nonce.ok_or_else(|| anyhow!("Root-Schlüssel beschädigt"))?;
    let ct = unhex(get("ct")).ok_or_else(|| anyhow!("Root-Schlüssel beschädigt"))?;
    let k = kdf(pass, &salt, iter);
    let plain = Aes256Gcm::new(&k.into())
        .decrypt(
            crate::vault::nonce_of(&nonce),
            Payload {
                msg: &ct,
                aad: ROOT_FORMAT.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("Falsche CA-Passphrase"))?;
    let pem = String::from_utf8(plain).map_err(|_| anyhow!("Root-Schlüssel beschädigt"))?;
    KeyPair::from_pem(&pem).map_err(|e| anyhow!("Root-Schlüssel unlesbar: {e}"))
}

fn int_key(data_dir: &Path) -> Result<KeyPair> {
    let pem = std::fs::read_to_string(dir(data_dir).join(INT_KEY))
        .context("Schlüssel der Zwischen-CA fehlt")?;
    KeyPair::from_pem(&pem).map_err(|e| anyhow!("Schlüssel der Zwischen-CA unlesbar: {e}"))
}

// ---------------------------------------------------------------------------
// Anlegen, Erneuern, Löschen
// ---------------------------------------------------------------------------

fn ca_params(
    cn: &str,
    org: &str,
    days: i64,
    path_len: u8,
    constraints: &[String],
) -> Result<(CertificateParams, String, i64, i64)> {
    let mut p = CertificateParams::default();
    p.distinguished_name = rcgen::DistinguishedName::new();
    p.distinguished_name.push(DnType::CommonName, cn);
    p.distinguished_name.push(DnType::OrganizationName, org);
    p.is_ca = IsCa::Ca(BasicConstraints::Constrained(path_len));
    p.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    p.name_constraints = name_constraints(constraints)?;
    // eine Stunde zurückdatieren: leicht falsch gehende Uhren sehen sonst „noch nicht gültig“
    let nb = now() - 3600;
    let na = now() + days * DAY;
    p.not_before = ts(nb)?;
    p.not_after = ts(na)?;
    let (sn, serial) = new_serial();
    p.serial_number = Some(sn);
    Ok((p, serial, nb, na))
}

fn ca_cert(pem: String, subject: &str, serial: String, der: &[u8], nb: i64, na: i64) -> CaCert {
    CaCert {
        pem,
        subject: subject.to_string(),
        serial,
        fingerprint: fingerprint(der),
        not_before: nb,
        not_after: na,
    }
}

fn check_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 64 || n.chars().any(|c| c.is_control()) {
        bail!("Name der CA: 1–64 Zeichen");
    }
    Ok(n.to_string())
}

fn check_passphrase(pass: &str) -> Result<()> {
    if pass.chars().count() < MIN_PASSPHRASE {
        bail!("Die CA-Passphrase braucht mindestens {MIN_PASSPHRASE} Zeichen");
    }
    Ok(())
}

/// Zwischen-CA mit dem Root-Schlüssel ausstellen.
fn make_intermediate(
    name: &str,
    root_pem: &str,
    root_key: &KeyPair,
    constraints: &[String],
    crl_urls: &[String],
) -> Result<(CaCert, KeyPair)> {
    let key = KeyPair::generate()?;
    let cn = format!("{name} Zwischen-CA");
    let (mut p, serial, nb, na) = ca_params(&cn, name, INT_DAYS, 0, constraints)?;
    p.use_authority_key_identifier_extension = true;
    p.crl_distribution_points = cdp(crl_urls, "root");
    let issuer = Issuer::from_ca_cert_pem(root_pem, root_key)
        .map_err(|e| anyhow!("Root-Zertifikat unlesbar: {e}"))?;
    let cert = p.signed_by(&key, &issuer)?;
    Ok((ca_cert(cert.pem(), &cn, serial, cert.der(), nb, na), key))
}

/// Neue CA anlegen (Root + Zwischen-CA).
pub fn create(
    data_dir: &Path,
    name: &str,
    pass: &str,
    constraints: &[String],
    user: &str,
) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let name = check_name(name)?;
    check_passphrase(pass)?;
    let constraints = normalize_constraints(constraints)?;
    let mut m = load(data_dir);
    if m.exists() {
        bail!("Es gibt bereits eine Zertifizierungsstelle");
    }
    let root_key = KeyPair::generate()?;
    let cn = format!("{name} Root-CA");
    let (p, serial, nb, na) = ca_params(&cn, &name, ROOT_DAYS, 1, &constraints)?;
    let root = p.self_signed(&root_key)?;
    let root = ca_cert(root.pem(), &cn, serial, root.der(), nb, na);
    let (int, int_key) = make_intermediate(&name, &root.pem, &root_key, &constraints, &[])?;
    let d = dir(data_dir);
    // Reste einer früheren CA (alte Schlüssel, Sperrlisten) verwerfen
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    let enc = encrypt_root(&root_key.serialize_pem(), pass)?;
    crate::fsutil::atomic_write(&d.join(ROOT_KEY), enc.as_bytes())?;
    crate::fsutil::atomic_write(&d.join(INT_KEY), int_key.serialize_pem().as_bytes())?;
    m = CaMeta {
        name,
        root: Some(root),
        intermediate: Some(int),
        constraints,
        app_cert: m.app_cert,
        created_at: now(),
        created_by: user.to_string(),
        issued: Vec::new(),
        app_error: None,
        origin: "own".into(),
        rev: m.rev,
        ..Default::default()
    };
    write_root_crl(data_dir, &mut m, &root_key)?;
    let _ = refresh_crls(data_dir, &mut m);
    save(data_dir, &m)?;
    Ok(m)
}

/// Zwischen-CA neu ausstellen (braucht die Passphrase). Bereits ausgestellte Zertifikate
/// bleiben gültig, solange die alte Zwischen-CA gilt (sie bleibt zum Sperren erhalten),
/// außer `revoke_old`: dann sperrt die Root die alte Zwischen-CA samt ihrer Zertifikate.
/// Das App-Zertifikat wird erneuert.
pub fn renew_intermediate(
    data_dir: &Path,
    pass: &str,
    revoke_old: bool,
    user: &str,
) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    let root = m
        .root
        .clone()
        .filter(|_| m.exists())
        .ok_or_else(|| anyhow!("Keine Zertifizierungsstelle vorhanden"))?;
    match m.origin() {
        "import-int" => bail!("Die Zwischen-CA stammt von der Firmen-CA: dort eine neue ausstellen lassen und importieren"),
        "partner" => bail!("Die Zwischen-CA dieses Knotens stellt der Partner aus: dort „Zwischen-CA für den Partner ausstellen“ wählen"),
        _ => {}
    }
    let root_key = decrypt_root(data_dir, pass)?;
    let (int, key) = make_intermediate(&m.name, &root.pem, &root_key, &m.constraints, &m.crl_urls)?;
    let d = dir(data_dir);
    if let Some(old) = m.intermediate.take() {
        std::fs::create_dir_all(d.join(OLD_DIR))?;
        if let Ok(k) = std::fs::read(d.join(INT_KEY)) {
            crate::fsutil::atomic_write(&d.join(OLD_DIR).join(format!("{}.key", old.serial)), &k)?;
        }
        if revoke_old {
            m.revoked_cas.push(RevokedCa {
                serial: old.serial.clone(),
                subject: old.subject.clone(),
                fingerprint: old.fingerprint.clone(),
                not_after: old.not_after,
                revoked_at: now(),
                reason: "superseded".into(),
                revoked_by: user.to_string(),
            });
        }
        m.retired.push(old);
    }
    crate::fsutil::atomic_write(&d.join(INT_KEY), key.serialize_pem().as_bytes())?;
    m.intermediate = Some(int);
    write_root_crl(data_dir, &mut m, &root_key)?;
    let _ = refresh_crls(data_dir, &mut m);
    save(data_dir, &m)?;
    // App-Zertifikat beim nächsten Lauf neu ausstellen
    let _ = std::fs::remove_file(dir(data_dir).join(APP_CRT));
    Ok(m)
}

/// CA vollständig löschen (Passphrase als Bestätigung). Die Weboberfläche fällt auf das
/// selbstsignierte Zertifikat zurück.
pub fn delete(data_dir: &Path, pass: &str) -> Result<()> {
    let _g = LOCK.lk();
    let m = load(data_dir);
    if !m.exists() {
        bail!("Keine Zertifizierungsstelle vorhanden");
    }
    // ohne Root-Schlüssel hier (importierte Zwischen-CA, Partner) gibt es keine Passphrase
    if root_key_present(data_dir) {
        decrypt_root(data_dir, pass)?;
    }
    let d = dir(data_dir);
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_file(crate::fsutil::backup_path(&d.join(META)));
    cache().lk().insert(d, CaMeta::default());
    Ok(())
}

pub fn set_app_cert(data_dir: &Path, on: bool) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if on && !m.exists() {
        bail!("Keine Zertifizierungsstelle vorhanden");
    }
    m.app_cert = on;
    m.app_error = None;
    save(data_dir, &m)?;
    Ok(m)
}

// ---------------------------------------------------------------------------
// Ausstellen
// ---------------------------------------------------------------------------

fn eku(usage: &str) -> Result<Vec<ExtendedKeyUsagePurpose>> {
    Ok(match usage {
        "server" => vec![ExtendedKeyUsagePurpose::ServerAuth],
        "client" => vec![ExtendedKeyUsagePurpose::ClientAuth],
        "both" => vec![
            ExtendedKeyUsagePurpose::ServerAuth,
            ExtendedKeyUsagePurpose::ClientAuth,
        ],
        _ => bail!("Verwendung: server, client oder both"),
    })
}

fn clean_sans(sans: &[String], constraints: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for s in sans.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let s = if s.parse::<IpAddr>().is_ok() {
            s.to_string()
        } else {
            let d = s.trim_end_matches('.').to_ascii_lowercase();
            let base = d.strip_prefix("*.").unwrap_or(&d);
            if !valid_dns(base) {
                bail!("Ungültiger Name: {s}");
            }
            d
        };
        if !permitted(&s, constraints) {
            bail!("{s} liegt außerhalb der Namensbeschränkung der CA");
        }
        if !out.contains(&s) {
            out.push(s);
        }
    }
    if out.len() > MAX_SANS {
        bail!("Höchstens {MAX_SANS} Namen je Zertifikat");
    }
    Ok(out)
}

fn san_types(sans: &[String]) -> Result<Vec<SanType>> {
    sans.iter()
        .map(|s| match s.parse::<IpAddr>() {
            Ok(ip) => Ok(SanType::IpAddress(ip)),
            Err(_) => Ok(SanType::DnsName(
                s.as_str()
                    .try_into()
                    .map_err(|e| anyhow!("Ungültiger Name {s}: {e}"))?,
            )),
        })
        .collect()
}

pub struct IssueOut {
    pub issued: Issued,
    /// Zertifikat + Zwischen-CA (PEM)
    pub chain_pem: String,
    /// nur beim Ausstellen per Formular / App
    pub key: Option<KeyPair>,
}

/// Zertifikat für einen öffentlichen Schlüssel ausstellen und in die Liste eintragen.
#[allow(clippy::too_many_arguments)]
fn sign_leaf(
    m: &mut CaMeta,
    data_dir: &Path,
    cn: &str,
    sans: &[String],
    usage: &str,
    days: i64,
    public_key: &impl rcgen::PublicKeyData,
    source: &str,
    user: &str,
) -> Result<(Issued, String)> {
    let int = m
        .intermediate
        .clone()
        .ok_or_else(|| anyhow!("Keine Zertifizierungsstelle vorhanden"))?;
    if !(1..=MAX_LEAF_DAYS).contains(&days) {
        bail!("Laufzeit: 1 bis {MAX_LEAF_DAYS} Tage");
    }
    let na = now() + days * DAY;
    if na > int.not_after {
        bail!("Die Zwischen-CA läuft vorher ab – erst die Zwischen-CA erneuern oder kürzere Laufzeit wählen");
    }
    if sans.is_empty() {
        bail!("Mindestens ein Name oder eine IP-Adresse angeben");
    }
    let mut p = CertificateParams::default();
    p.distinguished_name = rcgen::DistinguishedName::new();
    p.distinguished_name.push(DnType::CommonName, cn);
    p.subject_alt_names = san_types(sans)?;
    p.is_ca = IsCa::ExplicitNoCa;
    p.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    p.extended_key_usages = eku(usage)?;
    p.use_authority_key_identifier_extension = true;
    p.crl_distribution_points = cdp(&m.crl_urls, &int.serial);
    let nb = now() - 3600;
    p.not_before = ts(nb)?;
    p.not_after = ts(na)?;
    let (sn, serial) = new_serial();
    p.serial_number = Some(sn);
    let key = int_key(data_dir)?;
    let issuer = Issuer::from_ca_cert_pem(&int.pem, &key)
        .map_err(|e| anyhow!("Zwischen-CA unlesbar: {e}"))?;
    let cert = p.signed_by(public_key, &issuer)?;
    let issued = Issued {
        serial,
        common_name: cn.to_string(),
        sans: sans.to_vec(),
        usage: usage.to_string(),
        source: source.to_string(),
        not_before: nb,
        not_after: na,
        created_at: now(),
        created_by: user.to_string(),
        fingerprint: fingerprint(cert.der()),
        pem: cert.pem(),
        issuer: int.serial.clone(),
        ..Default::default()
    };
    if source == "app" {
        // frühere App-Zertifikate nur behalten, solange sie gesperrt in der Sperrliste stehen
        m.issued
            .retain(|i| i.source != "app" || i.revoked_at.is_some());
    }
    m.issued.push(issued.clone());
    if m.issued.len() > MAX_ISSUED {
        // älteste abgelaufene zuerst verwerfen
        m.issued.sort_by_key(|i| i.not_after);
        let over = m.issued.len() - MAX_ISSUED;
        m.issued.drain(0..over);
        m.issued.sort_by_key(|i| i.created_at);
    }
    let chain = format!("{}{}{}", issued.pem, int.pem, m.chain);
    Ok((issued, chain))
}

fn check_cn(cn: &str, sans: &[String]) -> Result<String> {
    let cn = cn.trim();
    let cn = if cn.is_empty() {
        sans.first().cloned().unwrap_or_default()
    } else {
        cn.to_string()
    };
    if cn.is_empty() || cn.chars().count() > 64 || cn.chars().any(|c| c.is_control()) {
        bail!("Name (CN): 1–64 Zeichen");
    }
    Ok(cn)
}

/// Per Formular: Schlüssel erzeugen und Zertifikat ausstellen.
pub fn issue(
    data_dir: &Path,
    cn: &str,
    sans: &[String],
    usage: &str,
    days: i64,
    user: &str,
) -> Result<IssueOut> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    let sans = clean_sans(sans, &m.constraints)?;
    let cn = check_cn(cn, &sans)?;
    let key = KeyPair::generate()?;
    let (issued, chain_pem) = sign_leaf(
        &mut m, data_dir, &cn, &sans, usage, days, &key, "form", user,
    )?;
    save(data_dir, &m)?;
    Ok(IssueOut {
        issued,
        chain_pem,
        key: Some(key),
    })
}

/// CSR signieren: Name und Adressen aus dem CSR, alle übrigen Felder legt die CA fest.
pub fn sign_csr(
    data_dir: &Path,
    csr_pem: &str,
    extra_sans: &[String],
    usage: &str,
    days: i64,
    user: &str,
) -> Result<IssueOut> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    let csr = CertificateSigningRequestParams::from_pem(csr_pem.trim()).map_err(|e| match e {
        rcgen::Error::InvalidCertificationRequestSignature => {
            anyhow!("Die Signatur des CSR ist ungültig")
        }
        rcgen::Error::UnsupportedExtension => {
            anyhow!("Der CSR enthält eine nicht unterstützte Erweiterung")
        }
        e => anyhow!("CSR nicht lesbar (PEM „BEGIN CERTIFICATE REQUEST“ erwartet): {e}"),
    })?;
    let cn = csr
        .params
        .distinguished_name
        .get(&DnType::CommonName)
        .map(|v| match v {
            rcgen::DnValue::PrintableString(s) => s.as_str().to_string(),
            rcgen::DnValue::Utf8String(s) => s.clone(),
            rcgen::DnValue::Ia5String(s) => s.as_str().to_string(),
            other => format!("{other:?}"),
        })
        .unwrap_or_default();
    let mut names: Vec<String> = csr
        .params
        .subject_alt_names
        .iter()
        .filter_map(|s| match s {
            SanType::DnsName(d) => Some(d.as_str().to_string()),
            SanType::IpAddress(ip) => Some(ip.to_string()),
            _ => None,
        })
        .collect();
    names.extend(extra_sans.iter().cloned());
    if names.iter().all(|s| s.trim().is_empty()) && !cn.is_empty() {
        names.push(cn.clone());
    }
    let sans = clean_sans(&names, &m.constraints)?;
    let cn = check_cn(&cn, &sans)?;
    let (issued, chain_pem) = sign_leaf(
        &mut m,
        data_dir,
        &cn,
        &sans,
        usage,
        days,
        &csr.public_key,
        "csr",
        user,
    )?;
    save(data_dir, &m)?;
    Ok(IssueOut {
        issued,
        chain_pem,
        key: None,
    })
}

/// Zertifikat + Kette eines ausgestellten Zertifikats.
pub fn issued_chain(data_dir: &Path, serial: &str) -> Option<(Issued, String)> {
    let m = load(data_dir);
    let i = m.issued.iter().find(|i| i.serial == serial)?;
    let int = m.own_ca(&issuer_of(&m, i)).or(m.intermediate.as_ref())?;
    Some((i.clone(), format!("{}{}{}", i.pem, int.pem, m.chain)))
}

pub fn remove_issued(data_dir: &Path, serial: &str) -> Result<bool> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if m.issued
        .iter()
        .any(|i| i.serial == serial && i.revoked_at.is_some() && i.not_after > now())
    {
        bail!("Gesperrte Zertifikate bleiben bis zu ihrem Ablauf in der Liste (Sperrliste)");
    }
    let n = m.issued.len();
    m.issued.retain(|i| i.serial != serial);
    if m.issued.len() == n {
        return Ok(false);
    }
    save(data_dir, &m)?;
    Ok(true)
}

pub fn root_pem(data_dir: &Path) -> Option<String> {
    load(data_dir).root.map(|r| r.pem)
}

/// PKCS#12 (.pfx) mit Schlüssel, Zertifikat und Kette.
pub fn pkcs12(out: &IssueOut, root_pem: &str, password: &str, legacy: bool) -> Result<Vec<u8>> {
    use p12_keystore::{
        Certificate, EncryptionAlgorithm, KeyStore, KeyStoreEntry, MacAlgorithm, PrivateKey,
        PrivateKeyChain,
    };
    let key = out
        .key
        .as_ref()
        .ok_or_else(|| anyhow!("Kein privater Schlüssel vorhanden"))?;
    let mut certs = Vec::new();
    for pem in pems(&format!("{}{}", out.chain_pem, root_pem)) {
        certs.push(Certificate::from_der(&pem).map_err(|e| anyhow!("PKCS#12: {e}"))?);
    }
    let pk = PrivateKey::from_der(&key.serialize_der()).map_err(|e| anyhow!("PKCS#12: {e}"))?;
    let chain = PrivateKeyChain::new(out.issued.serial.as_bytes().to_vec(), pk, certs);
    let mut ks = KeyStore::new();
    ks.add_entry(
        &out.issued.common_name,
        KeyStoreEntry::PrivateKeyChain(chain),
    );
    let w = ks.writer(password);
    let w = if legacy {
        w.encryption_algorithm(EncryptionAlgorithm::PbeWithShaAnd3KeyTripleDesCbc)
            .mac_algorithm(MacAlgorithm::HmacSha1)
            .encryption_iterations(2048)
            .mac_iterations(2048)
    } else {
        w.encryption_algorithm(EncryptionAlgorithm::PbeWithHmacSha256AndAes256)
            .mac_algorithm(MacAlgorithm::HmacSha256)
    };
    w.write().map_err(|e| anyhow!("PKCS#12: {e}"))
}

/// Alle Zertifikate aus einem PEM-Text (DER).
fn pems(text: &str) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Ok((r, pem)) = x509_parser::pem::parse_x509_pem(rest) {
        if pem.label == "CERTIFICATE" {
            out.push(pem.contents);
        }
        if r.len() == rest.len() {
            break;
        }
        rest = r;
    }
    out
}

// ---------------------------------------------------------------------------
// Zertifikate lesen und prüfen (x509-parser)
// ---------------------------------------------------------------------------

fn parse_der(der: &[u8]) -> Result<x509_parser::certificate::X509Certificate<'_>> {
    x509_parser::parse_x509_certificate(der)
        .map(|(_, c)| c)
        .map_err(|e| anyhow!("Zertifikat nicht lesbar: {e}"))
}

/// Erstes Zertifikat eines PEM-Textes (DER).
fn first_der(pem: &str) -> Result<Vec<u8>> {
    pems(pem)
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Kein Zertifikat gefunden (PEM „BEGIN CERTIFICATE“ erwartet)"))
}

fn der_to_pem(der: &[u8]) -> String {
    let b = b64(der);
    let mut out = String::from("-----BEGIN CERTIFICATE-----\n");
    for chunk in b.as_bytes().chunks(64) {
        out.push_str(&String::from_utf8_lossy(chunk));
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE-----\n");
    out
}

/// `child` wurde von `parent` ausgestellt (Name passt und Signatur stimmt).
fn issued_by(child_der: &[u8], parent_der: &[u8]) -> bool {
    let (Ok(c), Ok(p)) = (parse_der(child_der), parse_der(parent_der)) else {
        return false;
    };
    c.issuer().as_raw() == p.subject().as_raw() && c.verify_signature(Some(p.public_key())).is_ok()
}

fn self_signed(der: &[u8]) -> bool {
    issued_by(der, der)
}

/// Lesbarer Name eines Zertifikats: CN, sonst der ganze Name.
fn subject_of(c: &x509_parser::certificate::X509Certificate<'_>) -> String {
    c.subject()
        .iter_common_name()
        .next()
        .and_then(|cn| cn.as_str().ok())
        .map(String::from)
        .unwrap_or_else(|| c.subject().to_string())
}

/// CaCert aus einem Zertifikat (DER).
fn cert_info(der: &[u8]) -> Result<CaCert> {
    let c = parse_der(der)?;
    Ok(CaCert {
        pem: der_to_pem(der),
        subject: subject_of(&c),
        serial: hex(c.raw_serial()).to_uppercase(),
        fingerprint: fingerprint(der),
        not_before: c.validity().not_before.timestamp(),
        not_after: c.validity().not_after.timestamp(),
    })
}

/// Gehört der Schlüssel zum Zertifikat?
fn key_matches(key: &KeyPair, der: &[u8]) -> bool {
    parse_der(der).is_ok_and(|c| c.public_key().subject_public_key.data.as_ref() == key.der_bytes())
}

/// Seriennummer der Zwischen-CA, die ein Zertifikat ausgestellt hat (auch für Einträge vor
/// v1.71.0 ohne `issuer`).
fn issuer_of(m: &CaMeta, i: &Issued) -> String {
    if !i.issuer.is_empty() {
        return i.issuer.clone();
    }
    let Ok(leaf) = first_der(&i.pem) else {
        return String::new();
    };
    m.intermediate
        .iter()
        .chain(m.retired.iter())
        .find(|c| first_der(&c.pem).is_ok_and(|d| issued_by(&leaf, &d)))
        .map(|c| c.serial.clone())
        .unwrap_or_default()
}

fn root_key_present(data_dir: &Path) -> bool {
    dir(data_dir).join(ROOT_KEY).exists()
}

// ---------------------------------------------------------------------------
// Sperrlisten (CRL)
// ---------------------------------------------------------------------------

fn reason_of(s: &str) -> Option<RevocationReason> {
    Some(match s {
        "keyCompromise" => RevocationReason::KeyCompromise,
        "affiliationChanged" => RevocationReason::AffiliationChanged,
        "superseded" => RevocationReason::Superseded,
        "cessationOfOperation" => RevocationReason::CessationOfOperation,
        "caCompromise" => RevocationReason::CaCompromise,
        _ => return None,
    })
}

fn check_reason(s: &str) -> Result<String> {
    let s = if s.trim().is_empty() {
        "unspecified"
    } else {
        s.trim()
    };
    if REASONS.contains(&s) || s == "caCompromise" {
        Ok(s.to_string())
    } else {
        bail!("Unbekannter Sperrgrund")
    }
}

fn serial_number(s: &str) -> Result<SerialNumber> {
    unhex(s)
        .filter(|b| !b.is_empty())
        .map(|b| SerialNumber::from_slice(&b))
        .ok_or_else(|| anyhow!("Ungültige Seriennummer"))
}

fn crl_path(data_dir: &Path, name: &str) -> PathBuf {
    dir(data_dir).join(CRL_DIR).join(format!("{name}.crl"))
}

/// Verweis auf die Sperrliste (CRL Distribution Point) für ein neues Zertifikat.
fn cdp(urls: &[String], name: &str) -> Vec<CrlDistributionPoint> {
    if urls.is_empty() {
        return Vec::new();
    }
    vec![CrlDistributionPoint {
        uris: urls
            .iter()
            .map(|b| format!("{b}/ca/crl/{name}.crl"))
            .collect(),
    }]
}

/// Basisadressen für den Sperrlisten-Verweis prüfen: http(s)://host[:port], ohne Pfad.
pub fn normalize_crl_urls(list: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for raw in list {
        let u = raw.trim().trim_end_matches('/');
        if u.is_empty() {
            continue;
        }
        let rest = u
            .strip_prefix("http://")
            .or_else(|| u.strip_prefix("https://"))
            .ok_or_else(|| anyhow!("Sperrlisten-Adresse {u}: muss mit http:// beginnen"))?;
        if rest.is_empty()
            || rest.len() > 200
            || !rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
        {
            bail!("Sperrlisten-Adresse {u}: nur http://Adresse[:Port] ohne Pfad");
        }
        if !out.iter().any(|x| x == u) {
            out.push(u.to_string());
        }
    }
    if out.len() > MAX_CRL_URLS {
        bail!("Höchstens {MAX_CRL_URLS} Sperrlisten-Adressen");
    }
    Ok(out)
}

/// Schlüssel einer eigenen Zwischen-CA (aktuell oder früher).
fn ca_key(data_dir: &Path, m: &CaMeta, serial: &str) -> Result<KeyPair> {
    if m.intermediate.as_ref().is_some_and(|c| c.serial == serial) {
        return int_key(data_dir);
    }
    if !valid_serial(serial) {
        bail!("Ungültige Seriennummer");
    }
    let pem = std::fs::read_to_string(dir(data_dir).join(OLD_DIR).join(format!("{serial}.key")))
        .context("Schlüssel der früheren Zwischen-CA fehlt")?;
    KeyPair::from_pem(&pem).map_err(|e| anyhow!("Schlüssel unlesbar: {e}"))
}

fn sign_crl(
    issuer_pem: &str,
    key: &KeyPair,
    number: u64,
    next: i64,
    revoked: Vec<RevokedCertParams>,
) -> Result<Vec<u8>> {
    let issuer = Issuer::from_ca_cert_pem(issuer_pem, key)
        .map_err(|e| anyhow!("CA-Zertifikat unlesbar: {e}"))?;
    let t = now();
    let p = CertificateRevocationListParams {
        this_update: ts(t - 60)?,
        next_update: ts(next)?,
        crl_number: SerialNumber::from(number),
        issuing_distribution_point: None,
        revoked_certs: revoked,
        key_identifier_method: KeyIdMethod::Sha256,
    };
    let crl = p
        .signed_by(&issuer)
        .map_err(|e| anyhow!("Sperrliste nicht signierbar: {e}"))?;
    Ok(crl.der().to_vec())
}

/// Sperrliste einer eigenen Zwischen-CA schreiben.
fn write_crl(data_dir: &Path, m: &mut CaMeta, ca: &CaCert) -> Result<()> {
    let t = now();
    let mut revoked = Vec::new();
    for i in &m.issued {
        if let Some(at) = i.revoked_at {
            if i.not_after > t && issuer_of(m, i) == ca.serial {
                revoked.push(RevokedCertParams {
                    serial_number: serial_number(&i.serial)?,
                    revocation_time: ts(at)?,
                    reason_code: reason_of(&i.revoke_reason),
                    invalidity_date: None,
                });
            }
        }
    }
    let key = ca_key(data_dir, m, &ca.serial)?;
    m.crl_number += 1;
    let next = (t + CRL_DAYS * DAY).min(ca.not_after.max(t + DAY));
    let der = sign_crl(&ca.pem, &key, m.crl_number, next, revoked)?;
    std::fs::create_dir_all(dir(data_dir).join(CRL_DIR))?;
    crate::fsutil::atomic_write(&crl_path(data_dir, &ca.serial), &der)?;
    Ok(())
}

/// Sperrlisten aller eigenen Zwischen-CAs erneuern; abgelaufene frühere Zwischen-CAs
/// samt Schlüssel entfernen.
fn refresh_crls(data_dir: &Path, m: &mut CaMeta) -> Result<()> {
    let t = now();
    let d = dir(data_dir);
    for old in m.retired.iter().filter(|c| c.not_after <= t) {
        let _ = std::fs::remove_file(d.join(OLD_DIR).join(format!("{}.key", old.serial)));
        let _ = std::fs::remove_file(crl_path(data_dir, &old.serial));
    }
    m.retired.retain(|c| c.not_after > t);
    let cas: Vec<CaCert> = m
        .intermediate
        .iter()
        .chain(m.retired.iter())
        .cloned()
        .collect();
    let mut errs = Vec::new();
    for ca in &cas {
        if let Err(e) = write_crl(data_dir, m, ca) {
            errs.push(format!("{}: {e:#}", ca.subject));
        }
    }
    m.crl_next = t + (CRL_DAYS - CRL_RENEW_DAYS) * DAY;
    if errs.is_empty() {
        m.crl_error = None;
        Ok(())
    } else {
        let e = errs.join("; ");
        m.crl_error = Some(e.clone());
        Err(anyhow!("Sperrliste nicht erstellt: {e}"))
    }
}

/// Sperrliste der Root (gesperrte Zwischen-CAs) mit dem entschlüsselten Root-Schlüssel.
fn write_root_crl(data_dir: &Path, m: &mut CaMeta, root_key: &KeyPair) -> Result<()> {
    let root = m
        .root
        .clone()
        .ok_or_else(|| anyhow!("Keine Zertifizierungsstelle vorhanden"))?;
    let t = now();
    let mut revoked = Vec::new();
    for r in m.revoked_cas.iter().filter(|r| r.not_after > t) {
        revoked.push(RevokedCertParams {
            serial_number: serial_number(&r.serial)?,
            revocation_time: ts(r.revoked_at)?,
            reason_code: reason_of(&r.reason),
            invalidity_date: None,
        });
    }
    m.crl_number += 1;
    let next = (t + ROOT_CRL_DAYS * DAY).min(root.not_after);
    let der = sign_crl(&root.pem, root_key, m.crl_number, next, revoked)?;
    std::fs::create_dir_all(dir(data_dir).join(CRL_DIR))?;
    crate::fsutil::atomic_write(&crl_path(data_dir, "root"), &der)?;
    m.root_crl_next = next;
    Ok(())
}

/// Stündlich: Sperrlisten erneuern, wenn fällig oder Dateien fehlen.
pub fn crl_tick(data_dir: &Path) {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if !m.exists() {
        return;
    }
    let missing = m
        .intermediate
        .as_ref()
        .is_some_and(|c| !crl_path(data_dir, &c.serial).exists());
    if m.crl_next > now() && !missing {
        return;
    }
    if let Err(e) = refresh_crls(data_dir, &mut m) {
        tracing::warn!("{e:#}");
    }
    if let Err(e) = save(data_dir, &m) {
        tracing::warn!("Zertifizierungsstelle nicht speicherbar: {e:#}");
    }
}

/// Ausgestelltes Zertifikat sperren und Sperrliste neu erstellen.
pub fn revoke(data_dir: &Path, serial: &str, reason: &str, user: &str) -> Result<Issued> {
    let _g = LOCK.lk();
    let reason = check_reason(reason)?;
    if reason == "caCompromise" {
        bail!("Unbekannter Sperrgrund");
    }
    let mut m = load(data_dir);
    let idx = m
        .issued
        .iter()
        .position(|i| i.serial == serial)
        .ok_or_else(|| anyhow!("Zertifikat nicht gefunden"))?;
    if m.issued[idx].revoked_at.is_some() {
        bail!("Das Zertifikat ist bereits gesperrt");
    }
    let iss = issuer_of(&m, &m.issued[idx]);
    if iss.is_empty() || m.own_ca(&iss).is_none() {
        bail!("Die ausstellende Zwischen-CA ist nicht mehr vorhanden – Sperren nicht möglich");
    }
    let i = &mut m.issued[idx];
    i.issuer = iss;
    i.revoked_at = Some(now());
    i.revoke_reason = reason;
    i.revoked_by = user.to_string();
    let out = i.clone();
    if out.source == "app" {
        // App-Zertifikat beim nächsten Lauf neu ausstellen
        let _ = std::fs::remove_file(dir(data_dir).join(APP_CRT));
    }
    let r = refresh_crls(data_dir, &mut m);
    save(data_dir, &m)?;
    r.map(|_| out)
}

/// Zwischen-CA (frühere eigene oder die eines Partners) in der Root-Sperrliste sperren.
pub fn revoke_ca(
    data_dir: &Path,
    serial: &str,
    reason: &str,
    pass: &str,
    user: &str,
) -> Result<RevokedCa> {
    let _g = LOCK.lk();
    let reason = check_reason(reason)?;
    let mut m = load(data_dir);
    if m.intermediate.as_ref().is_some_and(|c| c.serial == serial) {
        bail!("Die aktuelle Zwischen-CA kann nicht gesperrt werden – erst erneuern (mit „alte sperren“)");
    }
    if m.revoked_cas.iter().any(|r| r.serial == serial) {
        bail!("Diese Zwischen-CA ist bereits gesperrt");
    }
    let cert = m
        .retired
        .iter()
        .find(|c| c.serial == serial)
        .cloned()
        .or_else(|| {
            m.nodes
                .iter()
                .find(|n| n.cert.serial == serial)
                .map(|n| n.cert.clone())
        })
        .ok_or_else(|| anyhow!("Zwischen-CA nicht gefunden"))?;
    let root_key = decrypt_root(data_dir, pass)?;
    let r = RevokedCa {
        serial: cert.serial.clone(),
        subject: cert.subject.clone(),
        fingerprint: cert.fingerprint.clone(),
        not_after: cert.not_after,
        revoked_at: now(),
        reason,
        revoked_by: user.to_string(),
    };
    m.revoked_cas.push(r.clone());
    write_root_crl(data_dir, &mut m, &root_key)?;
    save(data_dir, &m)?;
    Ok(r)
}

/// Root-Sperrliste erneuern (Passphrase).
pub fn renew_root_crl(data_dir: &Path, pass: &str) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if !m.exists() {
        bail!("Keine Zertifizierungsstelle vorhanden");
    }
    let root_key = decrypt_root(data_dir, pass)?;
    write_root_crl(data_dir, &mut m, &root_key)?;
    save(data_dir, &m)?;
    Ok(m)
}

/// Sperrliste lesen: `root`, Seriennummer einer eigenen Zwischen-CA oder der des Partners.
pub fn crl_der(data_dir: &Path, name: &str) -> Option<Vec<u8>> {
    if name != "root" && !valid_serial(name) {
        return None;
    }
    if let Ok(d) = std::fs::read(crl_path(data_dir, name)) {
        return Some(d);
    }
    let p = partner(data_dir)?;
    if p.intermediate.as_ref()?.serial == name && !p.crl.is_empty() {
        return unb64(&p.crl);
    }
    None
}

fn unb64(s: &str) -> Option<Vec<u8>> {
    use base64ct::Encoding;
    base64ct::Base64::decode_vec(s.trim()).ok()
}

// ---------------------------------------------------------------------------
// Import einer Firmen-CA
// ---------------------------------------------------------------------------

/// Schlüssel + CSR für eine Zwischen-CA erzeugen (Import per CSR oder für den Partner).
/// Ein vorhandener wartender Schlüssel desselben Zwecks wird wiederverwendet.
fn make_pending(data_dir: &Path, m: &mut CaMeta, purpose: &str, name: &str) -> Result<String> {
    let d = dir(data_dir);
    if let Some(p) = &m.pending {
        if p.purpose == purpose && p.name == name && d.join(PENDING_KEY).exists() {
            return Ok(p.csr.clone());
        }
    }
    let key = KeyPair::generate()?;
    let mut p = CertificateParams::default();
    p.distinguished_name = rcgen::DistinguishedName::new();
    p.distinguished_name
        .push(DnType::CommonName, format!("{name} Zwischen-CA"));
    p.distinguished_name.push(DnType::OrganizationName, name);
    p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    p.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let csr = p
        .serialize_request(&key)
        .and_then(|c| c.pem())
        .map_err(|e| anyhow!("CSR nicht erstellbar: {e}"))?;
    std::fs::create_dir_all(&d)?;
    crate::fsutil::atomic_write(&d.join(PENDING_KEY), key.serialize_pem().as_bytes())?;
    m.pending = Some(Pending {
        purpose: purpose.to_string(),
        name: name.to_string(),
        csr: csr.clone(),
        created_at: now(),
    });
    Ok(csr)
}

/// `POST /api/ca/import/csr`: Schlüssel + CSR für eine Zwischen-CA der Firmen-CA.
pub fn import_csr(data_dir: &Path, name: &str) -> Result<String> {
    let _g = LOCK.lk();
    let name = check_name(name)?;
    let mut m = load(data_dir);
    if m.exists() {
        bail!("Es gibt bereits eine Zertifizierungsstelle");
    }
    let csr = make_pending(data_dir, &mut m, "import", &name)?;
    save(data_dir, &m)?;
    Ok(csr)
}

#[derive(Debug, Default, Deserialize)]
pub struct ImportBody {
    /// root | intermediate
    pub kind: String,
    #[serde(default)]
    pub name: String,
    /// Zertifikat der Root bzw. der Zwischen-CA (PEM)
    pub cert: String,
    /// privater Schlüssel (PEM, PKCS#8); leer = wartender Schlüssel aus dem CSR
    #[serde(default)]
    pub key: String,
    /// übrige Kette bis zur Root (PEM), nur bei Zwischen-CA
    #[serde(default)]
    pub chain: String,
    /// neue CA-Passphrase (nur Root)
    #[serde(default)]
    pub passphrase: String,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub app_cert: bool,
}

fn import_key(pem: &str) -> Result<KeyPair> {
    if pem.contains("ENCRYPTED") {
        bail!("Verschlüsselte Schlüssel werden nicht unterstützt – vorher entschlüsseln (openssl pkcs8 -topk8 -nocrypt)");
    }
    KeyPair::from_pem(pem.trim()).map_err(|e| {
        anyhow!("Schlüssel nicht lesbar (PEM „BEGIN PRIVATE KEY“, PKCS#8 erwartet; ECDSA P-256/P-384 oder RSA): {e}")
    })
}

/// CA-Zertifikat prüfen: CA-Erweiterung, gültig, darf Zertifikate signieren.
fn check_ca_cert(der: &[u8]) -> Result<CaCert> {
    let c = parse_der(der)?;
    if !c.is_ca() {
        bail!("Das Zertifikat ist keine Zertifizierungsstelle (Basic Constraints CA fehlt)");
    }
    if let Ok(Some(ku)) = c.key_usage() {
        if !ku.value.key_cert_sign() {
            bail!("Das Zertifikat darf keine Zertifikate signieren (Key Usage keyCertSign fehlt)");
        }
    }
    let info = cert_info(der)?;
    if info.not_after <= now() + DAY {
        bail!("Das Zertifikat ist abgelaufen oder läuft in weniger als einem Tag ab");
    }
    if info.not_before > now() + 3600 {
        bail!("Das Zertifikat ist noch nicht gültig (Uhrzeit prüfen)");
    }
    Ok(info)
}

/// Vorhandene CA importieren.
pub fn import(data_dir: &Path, b: &ImportBody, user: &str) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if m.exists() {
        bail!("Es gibt bereits eine Zertifizierungsstelle");
    }
    let constraints = normalize_constraints(&b.constraints)?;
    let cert_der = first_der(&b.cert)?;
    let info = check_ca_cert(&cert_der)?;
    let name = if b.name.trim().is_empty() {
        check_name(&info.subject)?
    } else {
        check_name(&b.name)?
    };
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    match b.kind.as_str() {
        "root" => {
            check_passphrase(&b.passphrase)?;
            if !self_signed(&cert_der) {
                bail!("Das Zertifikat ist keine Root (nicht selbst signiert) – als Zwischen-CA importieren");
            }
            let key = import_key(&b.key)?;
            if !key_matches(&key, &cert_der) {
                bail!("Schlüssel und Zertifikat passen nicht zusammen");
            }
            let (int, int_key) =
                make_intermediate(&name, &info.pem, &key, &constraints, &m.crl_urls)?;
            let enc = encrypt_root(&key.serialize_pem(), &b.passphrase)?;
            crate::fsutil::atomic_write(&d.join(ROOT_KEY), enc.as_bytes())?;
            crate::fsutil::atomic_write(&d.join(INT_KEY), int_key.serialize_pem().as_bytes())?;
            m.root = Some(info);
            m.intermediate = Some(int);
            m.origin = "import-root".into();
            m.chain.clear();
            write_root_crl(data_dir, &mut m, &key)?;
        }
        "intermediate" => {
            if self_signed(&cert_der) {
                bail!("Das ist eine Root – als Root mit Schlüssel importieren oder die von ihr ausgestellte Zwischen-CA wählen");
            }
            let key = if b.key.trim().is_empty() {
                let p = m
                    .pending
                    .as_ref()
                    .filter(|p| p.purpose == "import")
                    .ok_or_else(|| anyhow!("Schlüssel fehlt (oder zuerst einen CSR erzeugen)"))?;
                let _ = p;
                let pem = std::fs::read_to_string(d.join(PENDING_KEY))
                    .context("Der Schlüssel zum CSR fehlt – CSR neu erzeugen")?;
                KeyPair::from_pem(&pem).map_err(|e| anyhow!("Schlüssel unlesbar: {e}"))?
            } else {
                import_key(&b.key)?
            };
            if !key_matches(&key, &cert_der) {
                bail!("Schlüssel und Zertifikat passen nicht zusammen (gehört das Zertifikat zum CSR?)");
            }
            // Kette bis zur Root aufbauen (Zertifikat aus dem Kettenfeld oder der Zertifikatsdatei)
            let mut pool = pems(&b.chain);
            pool.extend(pems(&b.cert).into_iter().skip(1));
            let mut path: Vec<Vec<u8>> = Vec::new();
            let mut cur = cert_der.clone();
            let root_der = loop {
                if path.len() > 5 {
                    bail!("Kette zu lang");
                }
                let parent = pool
                    .iter()
                    .find(|p| **p != cur && issued_by(&cur, p))
                    .cloned()
                    .ok_or_else(|| {
                        anyhow!(
                            "Kette unvollständig: das ausstellende Zertifikat (bis zur Root) fehlt"
                        )
                    })?;
                if self_signed(&parent) {
                    break parent;
                }
                check_ca_cert(&parent)?;
                path.push(parent.clone());
                cur = parent;
            };
            let root = cert_info(&root_der)?;
            crate::fsutil::atomic_write(&d.join(INT_KEY), key.serialize_pem().as_bytes())?;
            let _ = std::fs::remove_file(d.join(PENDING_KEY));
            let _ = std::fs::remove_file(d.join(ROOT_KEY));
            m.root = Some(root);
            m.intermediate = Some(info);
            m.origin = "import-int".into();
            m.chain = path.iter().map(|d| der_to_pem(d)).collect();
            m.pending = None;
        }
        _ => bail!("Art des Imports: root oder intermediate"),
    }
    m.name = name;
    m.constraints = constraints;
    m.created_at = now();
    m.created_by = user.to_string();
    m.issued.clear();
    m.app_error = None;
    let _ = refresh_crls(data_dir, &mut m);
    save(data_dir, &m)?;
    Ok(m)
}

// ---------------------------------------------------------------------------
// Sicherung und Wiederherstellung
// ---------------------------------------------------------------------------

/// Alle Dateien der CA (relativ zu ca/), ohne Partner-Daten.
fn collect_files(base: &Path, rel: &str, out: &mut BTreeMap<String, String>) -> Result<()> {
    for e in std::fs::read_dir(base.join(rel))? {
        let e = e?;
        let name = e.file_name().to_string_lossy().to_string();
        let r = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let ft = e.file_type()?;
        if ft.is_dir() {
            if rel.is_empty() && (name == OLD_DIR || name == CRL_DIR) {
                collect_files(base, &r, out)?;
            }
        } else if ft.is_file() && name != PARTNER && safe_rel(&r) {
            out.insert(r, b64(&std::fs::read(e.path())?));
        }
    }
    Ok(())
}

/// Erlaubte Pfade in einer Sicherung: Datei in ca/, ca/old/ oder ca/crl/.
fn safe_rel(r: &str) -> bool {
    let parts: Vec<&str> = r.split('/').collect();
    let ok_name = |n: &str| {
        !n.is_empty()
            && n.len() <= 100
            && !n.starts_with('.')
            && n.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    };
    match parts.as_slice() {
        [f] => ok_name(f),
        [d, f] => (*d == OLD_DIR || *d == CRL_DIR) && ok_name(f),
        _ => false,
    }
}

/// Ganze CA als verschlüsselte Datei. Mit Root-Schlüssel muss die CA-Passphrase stimmen.
pub fn backup(data_dir: &Path, pass: &str, password: &str) -> Result<(String, String)> {
    let _g = LOCK.lk();
    let m = load(data_dir);
    if !m.exists() {
        bail!("Keine Zertifizierungsstelle vorhanden");
    }
    if root_key_present(data_dir) {
        decrypt_root(data_dir, pass)?;
    }
    if password.chars().count() < MIN_PASSPHRASE {
        bail!("Das Passwort der Sicherung braucht mindestens {MIN_PASSPHRASE} Zeichen");
    }
    let mut files = BTreeMap::new();
    collect_files(&dir(data_dir), "", &mut files)?;
    let plain = serde_json::to_vec(&json!({ "files": files }))?;
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);
    let k = kdf(password, &salt, ROOT_KDF_ITER);
    let ct = Aes256Gcm::new(&k.into())
        .encrypt(
            crate::vault::nonce_of(&nonce),
            Payload {
                msg: &plain,
                aad: BACKUP_FORMAT.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("Verschlüsselung fehlgeschlagen"))?;
    let root_fp = m
        .root
        .as_ref()
        .map(|r| r.fingerprint.clone())
        .unwrap_or_default();
    let out = serde_json::to_string_pretty(&json!({
        "format": BACKUP_FORMAT,
        "name": m.name,
        "root_fingerprint": root_fp,
        "created_at": now(),
        "app_version": env!("CARGO_PKG_VERSION"),
        "kdf": "pbkdf2-sha256",
        "iter": ROOT_KDF_ITER,
        "salt": hex(&salt),
        "nonce": hex(&nonce),
        "ct": hex(&ct),
    }))?;
    Ok((out, root_fp))
}

/// CA aus einer Sicherung wiederherstellen. Gibt es schon eine CA, muss `replace` gesetzt
/// sein (und mit Root-Schlüssel deren Passphrase stimmen).
pub fn restore(
    data_dir: &Path,
    text: &str,
    password: &str,
    replace: bool,
    current_pass: &str,
) -> Result<CaMeta> {
    let _g = LOCK.lk();
    if text.len() > MAX_BACKUP {
        bail!("Datei zu groß");
    }
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|_| anyhow!("Keine CA-Sicherung (JSON erwartet)"))?;
    let get = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
    if get("format") != BACKUP_FORMAT {
        bail!("Keine CA-Sicherung von AV Pilot (Format {BACKUP_FORMAT} erwartet)");
    }
    let iter = v
        .get("iter")
        .and_then(|x| x.as_u64())
        .filter(|i| (100_000..=10_000_000).contains(i))
        .ok_or_else(|| anyhow!("Sicherung: ungültige Parameter"))? as u32;
    let salt = unhex(get("salt")).ok_or_else(|| anyhow!("Sicherung beschädigt"))?;
    let nonce = unhex(get("nonce"))
        .filter(|n| n.len() == 12)
        .ok_or_else(|| anyhow!("Sicherung beschädigt"))?;
    let ct = unhex(get("ct")).ok_or_else(|| anyhow!("Sicherung beschädigt"))?;
    let k = kdf(password, &salt, iter);
    let plain = Aes256Gcm::new(&k.into())
        .decrypt(
            crate::vault::nonce_of(&nonce),
            Payload {
                msg: &ct,
                aad: BACKUP_FORMAT.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("Falsches Passwort der Sicherung"))?;
    let inner: serde_json::Value =
        serde_json::from_slice(&plain).map_err(|_| anyhow!("Sicherung beschädigt"))?;
    let files = inner
        .get("files")
        .and_then(|f| f.as_object())
        .ok_or_else(|| anyhow!("Sicherung beschädigt"))?;
    let mut decoded: Vec<(String, Vec<u8>)> = Vec::new();
    for (rel, data) in files {
        if !safe_rel(rel) {
            bail!("Sicherung enthält einen ungültigen Pfad");
        }
        let bytes = data
            .as_str()
            .and_then(unb64)
            .ok_or_else(|| anyhow!("Sicherung beschädigt"))?;
        decoded.push((rel.clone(), bytes));
    }
    let meta: CaMeta = decoded
        .iter()
        .find(|(r, _)| r == META)
        .and_then(|(_, b)| serde_json::from_slice(b).ok())
        .ok_or_else(|| anyhow!("Sicherung enthält keine Zertifizierungsstelle"))?;
    if !meta.exists() {
        bail!("Sicherung enthält keine Zertifizierungsstelle");
    }
    let cur = load(data_dir);
    if cur.exists() {
        if !replace {
            bail!("Es gibt bereits eine Zertifizierungsstelle – „Vorhandene ersetzen“ wählen");
        }
        if root_key_present(data_dir) {
            decrypt_root(data_dir, current_pass).map_err(|e| anyhow!("Vorhandene CA: {e}"))?;
        }
    }
    let d = dir(data_dir);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    for (rel, bytes) in &decoded {
        let p = d.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        crate::fsutil::atomic_write(&p, bytes)?;
    }
    cache().lk().remove(&d);
    let mut m = load(data_dir);
    m.app_error = None;
    // Sperrlisten sofort neu (Zeitstempel der Sicherung können alt sein)
    let _ = refresh_crls(data_dir, &mut m);
    save(data_dir, &m)?;
    Ok(m)
}

// ---------------------------------------------------------------------------
// Active-Active: Zwischen-CA je Knoten, Abgleich öffentlicher Daten
// ---------------------------------------------------------------------------

/// Öffentliche CA-Daten dieses Knotens für den Partner (`GET /api/peer/ca`).
pub fn peer_state(data_dir: &Path) -> serde_json::Value {
    let m = load(data_dir);
    let crl = m
        .intermediate
        .as_ref()
        .and_then(|c| std::fs::read(crl_path(data_dir, &c.serial)).ok())
        .map(|d| b64(&d))
        .unwrap_or_default();
    json!({
        "exists": m.exists(),
        "origin": m.origin(),
        "root_fingerprint": m.root.as_ref().map(|r| r.fingerprint.clone()).unwrap_or_default(),
        "root": m.root.as_ref().map(|r| r.pem.clone()).unwrap_or_default(),
        "intermediate": m.intermediate,
        "issued": m.issued,
        "crl": crl,
        "rev": m.rev,
        "pending": m.pending.as_ref().map(|p| p.purpose == "partner").unwrap_or(false),
    })
}

/// Fingerabdruck der Root und Änderungsstand (für den Heartbeat).
pub fn beat_info(data_dir: &Path) -> (String, u64, bool) {
    let m = load(data_dir);
    let fp = m
        .root
        .as_ref()
        .filter(|_| m.exists())
        .map(|r| r.fingerprint.clone())
        .unwrap_or_default();
    let tls = m.exists() && m.app_cert && m.app_error.is_none() && !tls_env();
    (fp, m.rev, tls)
}

/// Root-Zertifikat als Vertrauensanker für das Partner-TLS: (Fingerabdruck, PEM).
pub fn trust_root(data_dir: &Path) -> Option<(String, String)> {
    let m = load(data_dir);
    if !m.exists() {
        return None;
    }
    m.root.map(|r| (r.fingerprint, r.pem))
}

/// Partner fordert eine Zwischen-CA an: Schlüssel + CSR auf diesem Knoten erzeugen.
/// Erlaubt, wenn hier noch keine CA ist oder die bisherige vom Partner stammt.
pub fn peer_csr(data_dir: &Path, name: &str) -> Result<String> {
    let _g = LOCK.lk();
    let name = check_name(name)?;
    let mut m = load(data_dir);
    if m.exists() && m.origin() != "partner" {
        bail!("Der Partner hat bereits eine eigene Zertifizierungsstelle – dort zuerst löschen");
    }
    let csr = make_pending(data_dir, &mut m, "partner", &name)?;
    save(data_dir, &m)?;
    Ok(csr)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallBody {
    pub name: String,
    pub root: String,
    pub intermediate: String,
    pub constraints: Vec<String>,
    #[serde(default)]
    pub app_cert: bool,
    #[serde(default)]
    pub crl_urls: Vec<String>,
    #[serde(default)]
    pub by: String,
}

/// Zwischen-CA für den Partner mit dem Root-Schlüssel ausstellen.
pub fn partner_sign(
    data_dir: &Path,
    node: &str,
    csr_pem: &str,
    pass: &str,
    user: &str,
) -> Result<InstallBody> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if !m.exists() {
        bail!("Keine Zertifizierungsstelle vorhanden");
    }
    if !root_key_present(data_dir) {
        bail!("Der Root-Schlüssel liegt nicht auf diesem Knoten (CA importiert oder vom Partner) – auf dem Knoten mit Root-Schlüssel ausführen");
    }
    let root = m.root.clone().unwrap_or_default();
    let root_key = decrypt_root(data_dir, pass)?;
    let csr = CertificateSigningRequestParams::from_pem(csr_pem.trim())
        .map_err(|e| anyhow!("CSR des Partners ungültig: {e}"))?;
    let short: String = node
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect();
    let cn = format!("{} Zwischen-CA {short}", m.name);
    let (mut p, serial, nb, na) = ca_params(&cn, &m.name, INT_DAYS, 0, &m.constraints)?;
    p.use_authority_key_identifier_extension = true;
    p.crl_distribution_points = cdp(&m.crl_urls, "root");
    let issuer = Issuer::from_ca_cert_pem(&root.pem, &root_key)
        .map_err(|e| anyhow!("Root-Zertifikat unlesbar: {e}"))?;
    let cert = p.signed_by(&csr.public_key, &issuer)?;
    let cc = ca_cert(cert.pem(), &cn, serial, cert.der(), nb, na);
    m.nodes
        .retain(|n| n.node != node || n.cert.not_after > now());
    m.nodes.push(NodeCa {
        node: node.to_string(),
        cert: cc.clone(),
        created_at: now(),
        created_by: user.to_string(),
    });
    write_root_crl(data_dir, &mut m, &root_key)?;
    save(data_dir, &m)?;
    Ok(InstallBody {
        name: m.name.clone(),
        root: root.pem,
        intermediate: cc.pem,
        constraints: m.constraints.clone(),
        app_cert: m.app_cert,
        crl_urls: Vec::new(),
        by: user.to_string(),
    })
}

/// Vom Partner ausgestellte Zwischen-CA übernehmen (passt zum wartenden Schlüssel).
pub fn peer_install(data_dir: &Path, b: &InstallBody) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    let d = dir(data_dir);
    if m.exists() && m.origin() != "partner" {
        bail!("Hier gibt es bereits eine eigene Zertifizierungsstelle");
    }
    if !m.pending.as_ref().is_some_and(|p| p.purpose == "partner") {
        bail!("Keine Anforderung offen");
    }
    let key_pem =
        std::fs::read_to_string(d.join(PENDING_KEY)).context("Wartender Schlüssel fehlt")?;
    let key = KeyPair::from_pem(&key_pem).map_err(|e| anyhow!("Schlüssel unlesbar: {e}"))?;
    let root_der = first_der(&b.root)?;
    let int_der = first_der(&b.intermediate)?;
    if !self_signed(&root_der) || !issued_by(&int_der, &root_der) {
        bail!("Zwischen-CA ist nicht von der Root ausgestellt");
    }
    if !key_matches(&key, &int_der) {
        bail!("Zwischen-CA passt nicht zum Schlüssel der Anforderung");
    }
    if let Some(r) = &m.root {
        if m.exists() && r.fingerprint != fingerprint(&root_der) {
            bail!("Andere Root als bisher – erst die CA hier löschen");
        }
    }
    let int = check_ca_cert(&int_der)?;
    // bisherige Zwischen-CA (Erneuerung) aufheben, damit ihre Zertifikate sperrbar bleiben
    if let Some(old) = m.intermediate.take() {
        std::fs::create_dir_all(d.join(OLD_DIR))?;
        if let Ok(k) = std::fs::read(d.join(INT_KEY)) {
            crate::fsutil::atomic_write(&d.join(OLD_DIR).join(format!("{}.key", old.serial)), &k)?;
        }
        m.retired.push(old);
    }
    crate::fsutil::atomic_write(&d.join(INT_KEY), key_pem.as_bytes())?;
    let _ = std::fs::remove_file(d.join(PENDING_KEY));
    let _ = std::fs::remove_file(d.join(APP_CRT));
    if !m.exists() {
        m.created_at = now();
        m.created_by = format!("Partner: {}", b.by);
        m.app_cert = b.app_cert;
    }
    m.name = check_name(&b.name)?;
    m.root = Some(cert_info(&root_der)?);
    m.intermediate = Some(int);
    m.constraints = normalize_constraints(&b.constraints)?;
    m.origin = "partner".into();
    m.chain.clear();
    m.pending = None;
    let _ = refresh_crls(data_dir, &mut m);
    save(data_dir, &m)?;
    Ok(m)
}

pub fn partner(data_dir: &Path) -> Option<PartnerCa> {
    let raw = std::fs::read_to_string(dir(data_dir).join(PARTNER)).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Öffentliche Daten des Partners übernehmen (nur bei gleicher Root und gültiger Kette).
pub fn store_partner(data_dir: &Path, node: &str, v: &serde_json::Value) -> Result<()> {
    let m = load(data_dir);
    let my_root = m
        .root
        .as_ref()
        .filter(|_| m.exists())
        .ok_or_else(|| anyhow!("Keine eigene CA"))?;
    let theirs = v["root_fingerprint"].as_str().unwrap_or("");
    if theirs != my_root.fingerprint {
        let _ = std::fs::remove_file(dir(data_dir).join(PARTNER));
        bail!("Partner hat eine andere Root");
    }
    let int: Option<CaCert> = serde_json::from_value(v["intermediate"].clone())
        .ok()
        .flatten();
    let int = int.ok_or_else(|| anyhow!("Partner ohne Zwischen-CA"))?;
    let root_der = first_der(&my_root.pem)?;
    let int_der = first_der(&int.pem)?;
    let mut ok = issued_by(&int_der, &root_der);
    // Zwischen-CA über eine Kette (importierte Firmen-CA): eigene Kette nutzen
    if !ok {
        ok = pems(&m.chain).iter().any(|c| issued_by(&int_der, c));
    }
    if !ok {
        bail!("Zwischen-CA des Partners gehört nicht zur Root");
    }
    let mut issued: Vec<Issued> = serde_json::from_value(v["issued"].clone()).unwrap_or_default();
    issued.truncate(MAX_ISSUED);
    let crl = v["crl"].as_str().unwrap_or("").to_string();
    // Sperrliste nur übernehmen, wenn sie von der Zwischen-CA des Partners signiert ist
    let crl = match unb64(&crl) {
        Some(der) if crl_signed_by(&der, &int_der) => crl,
        _ => String::new(),
    };
    let p = PartnerCa {
        node: node.to_string(),
        root_fingerprint: theirs.to_string(),
        intermediate: Some(cert_info(&int_der)?),
        issued,
        crl,
        rev: v["rev"].as_u64().unwrap_or(0),
        fetched_at: now(),
    };
    crate::fsutil::atomic_write(
        &dir(data_dir).join(PARTNER),
        serde_json::to_string_pretty(&p)?.as_bytes(),
    )?;
    Ok(())
}

fn crl_signed_by(crl_der: &[u8], ca_der: &[u8]) -> bool {
    let Ok(ca) = parse_der(ca_der) else {
        return false;
    };
    x509_parser::parse_x509_crl(crl_der)
        .map(|(_, c)| {
            c.issuer().as_raw() == ca.subject().as_raw()
                && c.verify_signature(ca.public_key()).is_ok()
        })
        .unwrap_or(false)
}

/// Partner-Daten verwerfen (andere Root, CA gelöscht).
pub fn clear_partner(data_dir: &Path) {
    let _ = std::fs::remove_file(dir(data_dir).join(PARTNER));
}

// ---------------------------------------------------------------------------
// Zertifikat der Weboberfläche
// ---------------------------------------------------------------------------

/// Liefert Zertifikatskette + Schlüssel der Weboberfläche von der eigenen CA (None = CA
/// nicht eingeschaltet). Stellt neu aus, wenn Namen sich ändern, die Zwischen-CA gewechselt
/// hat oder das Zertifikat in 30 Tagen abläuft.
pub fn app_material(data_dir: &Path, names: &[String]) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if !m.app_cert || !m.exists() {
        return Ok(None);
    }
    let int = m.intermediate.clone().unwrap_or_default();
    let mut sans: Vec<String> = names
        .iter()
        .filter(|n| permitted(n, &m.constraints))
        .cloned()
        .collect();
    sans.sort();
    sans.dedup();
    let d = dir(data_dir);
    let current = m
        .issued
        .iter()
        .find(|i| i.source == "app" && i.revoked_at.is_none())
        .cloned();
    let fresh = current.as_ref().is_some_and(|c| {
        let mut cs = c.sans.clone();
        cs.sort();
        cs == sans && c.not_after - now() > APP_RENEW_DAYS * DAY
    }) && d.join(APP_CRT).exists()
        && d.join(APP_KEY).exists()
        && std::fs::read_to_string(d.join(APP_CRT))
            .map(|t| t.contains(int.pem.trim()))
            .unwrap_or(false);
    if !fresh {
        let r: Result<()> = (|| {
            if sans.is_empty() {
                bail!("Keine Adresse der Weboberfläche liegt in der Namensbeschränkung der CA");
            }
            let key = KeyPair::generate()?;
            let days = DEFAULT_LEAF_DAYS.min((int.not_after - now()) / DAY - 1);
            let (_, chain) = sign_leaf(
                &mut m, data_dir, "AV Pilot", &sans, "server", days, &key, "app", "system",
            )?;
            crate::fsutil::atomic_write(&d.join(APP_KEY), key.serialize_pem().as_bytes())?;
            crate::fsutil::atomic_write(&d.join(APP_CRT), chain.as_bytes())?;
            Ok(())
        })();
        match r {
            Ok(()) => {
                m.app_error = None;
                save(data_dir, &m)?;
                tracing::info!(
                    "TLS-Zertifikat der eigenen CA ausgestellt für {}",
                    sans.join(", ")
                );
            }
            Err(e) => {
                m.app_error = Some(format!("{e:#}"));
                save(data_dir, &m)?;
                return Err(e);
            }
        }
    }
    Ok(Some((
        std::fs::read(d.join(APP_CRT))?,
        std::fs::read(d.join(APP_KEY))?,
    )))
}

/// TLS-Konfiguration des laufenden Servers merken (main.rs).
pub fn remember_tls(cfg: axum_server::tls_rustls::RustlsConfig) {
    let _ = TLS.set(cfg);
}

/// Zertifikat der Weboberfläche neu bestimmen und ohne Neustart nachladen.
pub async fn reload_tls(state: &AppState) {
    let Some(cfg) = TLS.get() else { return };
    match crate::tls_material(state).await {
        Ok((cert, key)) => {
            if let Err(e) = cfg.reload_from_pem(cert, key).await {
                tracing::warn!("TLS-Zertifikat nicht nachladbar: {e}");
            }
        }
        Err(e) => tracing::warn!("TLS-Zertifikat nicht bestimmbar: {e:#}"),
    }
}

/// Hintergrund: stündlich prüfen, ob das App-Zertifikat erneuert werden muss.
/// Außerdem: Sperrlisten erneuern (beim Start und stündlich, wenn fällig).
pub fn spawn_renewal(state: Arc<AppState>) {
    init(&state.data_dir);
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            tick.tick().await;
            let dd = state.data_dir.clone();
            let _ = tokio::task::spawn_blocking(move || crl_tick(&dd)).await;
            if load(&state.data_dir).app_cert {
                reload_tls(&state).await;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Selbstüberwachung
// ---------------------------------------------------------------------------

/// Prüfung `certs`: None = keine CA. Nur ok/warn (Ablauf führt nie zu /healthz 503).
pub fn health(data_dir: &Path) -> Option<(&'static str, String, Vec<crate::health::Part>)> {
    use crate::health::part;
    use serde_json::json;
    let m = load(data_dir);
    if !m.exists() {
        return None;
    }
    let t = now();
    let mut warn = Vec::new();
    let mut parts = Vec::new();
    for (what, kind, c) in [
        ("Root-CA", "root", &m.root),
        ("Zwischen-CA", "int", &m.intermediate),
    ] {
        if let Some(c) = c {
            let left = (c.not_after - t) / DAY;
            if left < 0 {
                warn.push(format!("{what} abgelaufen"));
                parts.push(part(
                    if kind == "root" {
                        "ca.root_expired"
                    } else {
                        "ca.int_expired"
                    },
                    json!({}),
                ));
            } else if left < CA_WARN_DAYS {
                warn.push(format!("{what} läuft in {left} Tagen ab"));
                parts.push(part(
                    if kind == "root" {
                        "ca.root_expires"
                    } else {
                        "ca.int_expires"
                    },
                    json!({"d": left}),
                ));
            }
        }
    }
    if m.app_cert {
        if let Some(e) = &m.app_error {
            warn.push(format!("App-Zertifikat: {e}"));
            parts.push(part("ca.app_error", json!({"e": e})));
        }
    }
    if let Some(e) = &m.crl_error {
        warn.push(e.clone());
        parts.push(part("raw", json!({"t": e})));
    }
    if m.root_crl_next > 0 && root_key_present(data_dir) {
        let left = (m.root_crl_next - t) / DAY;
        if m.root_crl_next < t {
            warn.push("Sperrliste der Root abgelaufen – mit der Passphrase erneuern".into());
            parts.push(part("ca.rootcrl_expired", json!({})));
        } else if left < ROOT_CRL_WARN_DAYS {
            warn.push(format!(
                "Sperrliste der Root läuft in {left} Tagen ab – mit der Passphrase erneuern"
            ));
            parts.push(part("ca.rootcrl_expires", json!({"d": left})));
        }
    }
    let soon: Vec<(String, i64)> = m
        .issued
        .iter()
        .filter(|i| {
            i.source != "app" && i.revoked_at.is_none() && i.not_after - t < WARN_DAYS * DAY
        })
        .map(|i| (i.common_name.clone(), (i.not_after - t) / DAY))
        .collect();
    if !soon.is_empty() {
        let list: Vec<String> = soon
            .iter()
            .map(|(cn, left)| {
                if *left < 0 {
                    format!("{cn} (abgelaufen)")
                } else {
                    format!("{cn} ({left} Tage)")
                }
            })
            .collect();
        warn.push(format!("Zertifikate laufen ab: {}", list.join(", ")));
        for (cn, left) in &soon {
            if *left < 0 {
                parts.push(part("ca.cert_expired", json!({"cn": cn})));
            } else {
                parts.push(part("ca.cert_expires", json!({"cn": cn, "d": left})));
            }
        }
    }
    if warn.is_empty() {
        let until = date(m.intermediate.as_ref().map(|c| c.not_after).unwrap_or(0));
        Some((
            "ok",
            format!(
                "{} ausgestellt, Zwischen-CA gültig bis {until}",
                m.issued.len()
            ),
            vec![part("ca.ok", json!({"n": m.issued.len(), "date": until}))],
        ))
    } else {
        Some(("warn", warn.join("; "), parts))
    }
}

fn date(t: i64) -> String {
    OffsetDateTime::from_unix_timestamp(t)
        .map(|d| format!("{:04}-{:02}-{:02}", d.year(), d.month() as u8, d.day()))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// HTTP-API
// ---------------------------------------------------------------------------

fn ie(e: anyhow::Error) -> ApiError {
    ApiError::bad_request(format!("{e:#}"))
}

fn public_cert(c: &CaCert) -> serde_json::Value {
    json!({
        "subject": c.subject,
        "serial": c.serial,
        "fingerprint": c.fingerprint,
        "not_before": c.not_before,
        "not_after": c.not_after,
    })
}

fn issued_json(m: &CaMeta, i: &Issued, node: &str) -> serde_json::Value {
    json!({
        "serial": i.serial,
        "common_name": i.common_name,
        "sans": i.sans,
        "usage": i.usage,
        "source": i.source,
        "not_before": i.not_before,
        "not_after": i.not_after,
        "created_at": i.created_at,
        "created_by": i.created_by,
        "fingerprint": i.fingerprint,
        "issuer": if node.is_empty() { issuer_of(m, i) } else { i.issuer.clone() },
        "revoked_at": i.revoked_at,
        "revoke_reason": i.revoke_reason,
        "revoked_by": i.revoked_by,
        "node": node,
    })
}

fn status_json(data_dir: &Path, m: &CaMeta, admin: bool) -> serde_json::Value {
    let crl_at = |name: &str| {
        std::fs::metadata(crl_path(data_dir, name))
            .ok()
            .and_then(|md| md.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
    };
    let mut v = json!({
        "exists": m.exists(),
        "admin": admin,
        "name": m.name,
        "origin": m.origin(),
        "root": m.root.as_ref().map(public_cert),
        "intermediate": m.intermediate.as_ref().map(public_cert),
        "app_cert": m.app_cert,
        "defaults": DEFAULT_CONSTRAINTS,
        "max_days": MAX_LEAF_DAYS,
        "default_days": DEFAULT_LEAF_DAYS,
        "tls_env": tls_env(),
        "root_key": root_key_present(data_dir),
        "crl": m.intermediate.as_ref().map(|c| format!("/ca/crl/{}.crl", c.serial)),
        "reasons": REASONS,
        "pending_import": m.pending.as_ref().filter(|p| p.purpose == "import").map(|p| json!({"name": p.name, "csr": p.csr, "created_at": p.created_at})),
    });
    if admin {
        let mut issued: Vec<serde_json::Value> =
            m.issued.iter().map(|i| issued_json(m, i, "")).collect();
        let partner = partner(data_dir).filter(|p| {
            m.root
                .as_ref()
                .is_some_and(|r| r.fingerprint == p.root_fingerprint)
        });
        if let Some(p) = &partner {
            issued.extend(p.issued.iter().map(|i| issued_json(m, i, &p.node)));
        }
        let cas: Vec<serde_json::Value> = m
            .retired
            .iter()
            .map(|c| (c, "retired", ""))
            .chain(m.nodes.iter().map(|n| (&n.cert, "node", n.node.as_str())))
            .map(|(c, kind, node)| {
                let mut x = public_cert(c);
                x["kind"] = json!(kind);
                x["node"] = json!(node);
                x["revoked"] = json!(m.revoked_cas.iter().any(|r| r.serial == c.serial));
                x
            })
            .collect();
        v["constraints"] = json!(m.constraints);
        v["issued"] = json!(issued);
        v["app_error"] = json!(m.app_error);
        v["created_at"] = json!(m.created_at);
        v["created_by"] = json!(m.created_by);
        v["crl_urls"] = json!(m.crl_urls);
        v["crl_error"] = json!(m.crl_error);
        v["crl_updated"] = json!(m.intermediate.as_ref().and_then(|c| crl_at(&c.serial)));
        v["crl_next"] = json!(m.crl_next + CRL_RENEW_DAYS * DAY);
        v["root_crl_next"] = json!(m.root_crl_next);
        v["cas"] = json!(cas);
        v["revoked_cas"] = json!(m.revoked_cas);
        v["peer"] = peer_json(m, partner.as_ref());
    }
    v
}

/// Active-Active-Teil des Status (nur wenn PEER_URL eingerichtet ist).
fn peer_json(m: &CaMeta, partner: Option<&PartnerCa>) -> serde_json::Value {
    let Some(st) = crate::peer::status().filter(|s| s.enabled) else {
        return serde_json::Value::Null;
    };
    let node_ca = m
        .nodes
        .iter()
        .rev()
        .find(|n| st.peer_node.as_deref() == Some(n.node.as_str()));
    json!({
        "node": st.node,
        "peer_node": st.peer_node,
        "peer_host": st.peer_host,
        "peer_alive": st.peer_alive(),
        "peer_ca_root": st.peer_ca_root,
        "same_root": m.root.as_ref().is_some_and(|r| !st.peer_ca_root.is_empty() && r.fingerprint == st.peer_ca_root),
        "peer_tls_ca": st.peer_ca_tls,
        "tls_verified": st.tls_verified,
        "tls_mode": st.tls_mode,
        "partner_intermediate": partner.and_then(|p| p.intermediate.as_ref()).map(public_cert),
        "partner_fetched_at": partner.map(|p| p.fetched_at),
        "issued_for_partner": node_ca.map(|n| public_cert(&n.cert)),
        "can_issue": m.exists() && m.origin() != "partner" && m.origin() != "import-int",
    })
}

/// Eigenes Zertifikat per TLS_CERT/TLS_KEY? Dann wird das App-Zertifikat nicht benutzt.
pub fn tls_env() -> bool {
    crate::appcfg::var("TLS_CERT").is_ok_and(|s| !s.is_empty())
        && crate::appcfg::var("TLS_KEY").is_ok_and(|s| !s.is_empty())
}

fn is_admin(state: &AppState, headers: &HeaderMap) -> bool {
    crate::api::require_admin_pub(state, headers).is_ok()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| ApiError::internal(anyhow!(e)))?
        .map_err(ie)
}

/// `GET /api/ca`: Status (alle Angemeldeten; Liste und Einstellungen nur Admins).
pub async fn api_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    let m = load(&state.data_dir);
    Json(status_json(&state.data_dir, &m, is_admin(&state, &headers)))
}

#[derive(Deserialize)]
pub struct CreateBody {
    pub name: String,
    pub passphrase: String,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub app_cert: bool,
}

/// `POST /api/ca`: CA anlegen (Admin).
pub async fn api_create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<CreateBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let name = b.name.clone();
    let m = blocking(move || {
        create(&dd, &b.name, &b.passphrase, &b.constraints, &user)?;
        set_app_cert(&dd, b.app_cert)
    })
    .await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.create",
        &format!(
            "{name}; Root {}; Beschränkung: {}",
            m.root
                .as_ref()
                .map(|r| r.fingerprint.as_str())
                .unwrap_or(""),
            if m.constraints.is_empty() {
                "keine".to_string()
            } else {
                m.constraints.join(", ")
            }
        ),
    );
    if m.app_cert {
        reload_tls(&state).await;
    }
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct PassBody {
    #[serde(default)]
    pub passphrase: String,
    /// nur Erneuern: alte Zwischen-CA in der Root-Sperrliste sperren
    #[serde(default)]
    pub revoke_old: bool,
}

/// `DELETE /api/ca`: CA löschen (Admin, Passphrase).
pub async fn api_delete(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<PassBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let was_app = load(&dd).app_cert;
    blocking(move || delete(&dd, &b.passphrase)).await?;
    crate::api::audit_pub(&state, &headers, "ca.delete", "");
    if was_app {
        reload_tls(&state).await;
    }
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

/// `POST /api/ca/intermediate`: Zwischen-CA erneuern (Admin, Passphrase).
pub async fn api_renew(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<PassBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let revoke_old = b.revoke_old;
    let m = blocking(move || renew_intermediate(&dd, &b.passphrase, revoke_old, &user)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.intermediate.renew",
        &format!(
            "{}{}",
            m.intermediate
                .as_ref()
                .map(|c| c.fingerprint.as_str())
                .unwrap_or(""),
            if revoke_old {
                "; alte Zwischen-CA gesperrt"
            } else {
                ""
            }
        ),
    );
    if m.app_cert {
        reload_tls(&state).await;
    }
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct SettingsBody {
    #[serde(default)]
    pub app_cert: Option<bool>,
    /// Basisadressen für den Sperrlisten-Verweis
    #[serde(default)]
    pub crl_urls: Option<Vec<String>>,
}

pub fn set_crl_urls(data_dir: &Path, urls: &[String]) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let urls = normalize_crl_urls(urls)?;
    let mut m = load(data_dir);
    if !m.exists() {
        bail!("Keine Zertifizierungsstelle vorhanden");
    }
    m.crl_urls = urls;
    save(data_dir, &m)?;
    Ok(m)
}

/// `PUT /api/ca/settings`: App-Zertifikat ein/aus (Admin).
pub async fn api_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<SettingsBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    if let Some(urls) = b.crl_urls {
        let dd = state.data_dir.clone();
        let m = blocking(move || set_crl_urls(&dd, &urls)).await?;
        crate::api::audit_pub(
            &state,
            &headers,
            "ca.crl_urls",
            &if m.crl_urls.is_empty() {
                "keine".to_string()
            } else {
                m.crl_urls.join(", ")
            },
        );
    }
    if let Some(on) = b.app_cert {
        let dd = state.data_dir.clone();
        blocking(move || set_app_cert(&dd, on)).await?;
        crate::api::audit_pub(
            &state,
            &headers,
            "ca.app_cert",
            if on { "an" } else { "aus" },
        );
        reload_tls(&state).await;
    }
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct IssueBody {
    #[serde(default)]
    pub common_name: String,
    #[serde(default)]
    pub sans: Vec<String>,
    #[serde(default = "default_usage")]
    pub usage: String,
    #[serde(default)]
    pub days: Option<i64>,
    /// pem | p12 | p12-legacy
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub p12_password: String,
    /// nur für CSR
    #[serde(default)]
    pub csr: String,
}

fn default_usage() -> String {
    "server".into()
}

fn b64(data: &[u8]) -> String {
    use base64ct::Encoding;
    base64ct::Base64::encode_string(data)
}

/// Dateiname aus dem CN (nur sichere Zeichen).
fn file_stem(cn: &str) -> String {
    let s: String = cn
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim_matches(|c| c == '.' || c == '_').to_string();
    if s.is_empty() {
        "zertifikat".into()
    } else {
        s.chars().take(60).collect()
    }
}

fn out_json(out: &IssueOut, root: &str, format: &str, pw: &str) -> Result<serde_json::Value> {
    let stem = file_stem(&out.issued.common_name);
    let mut files = vec![json!({
        "name": format!("{stem}.crt"),
        "mime": "application/x-pem-file",
        "text": out.chain_pem,
    })];
    if let Some(key) = &out.key {
        match format {
            "p12" | "p12-legacy" => {
                if pw.chars().count() < 8 {
                    bail!("Das PKCS#12-Passwort braucht mindestens 8 Zeichen");
                }
                let der = pkcs12(out, root, pw, format == "p12-legacy")?;
                files = vec![json!({
                    "name": format!("{stem}.pfx"),
                    "mime": "application/x-pkcs12",
                    "b64": b64(&der),
                })];
            }
            _ => files.push(json!({
                "name": format!("{stem}.key"),
                "mime": "application/x-pem-file",
                "text": key.serialize_pem(),
            })),
        }
    }
    Ok(json!({
        "serial": out.issued.serial,
        "common_name": out.issued.common_name,
        "sans": out.issued.sans,
        "not_after": out.issued.not_after,
        "fingerprint": out.issued.fingerprint,
        "files": files,
    }))
}

/// `POST /api/ca/issue`: Schlüssel + Zertifikat erzeugen (Admin). Der Schlüssel wird nur
/// in dieser Antwort ausgeliefert und nicht gespeichert.
pub async fn api_issue(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<IssueBody>,
) -> Result<Response, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let v = blocking(move || {
        let out = issue(
            &dd,
            &b.common_name,
            &b.sans,
            &b.usage,
            b.days.unwrap_or(DEFAULT_LEAF_DAYS),
            &user,
        )?;
        let root = root_pem(&dd).unwrap_or_default();
        match out_json(&out, &root, &b.format, &b.p12_password) {
            Ok(v) => Ok(v),
            Err(e) => {
                // ohne auslieferbaren Schlüssel ist das Zertifikat nutzlos
                let _ = remove_issued(&dd, &out.issued.serial);
                Err(e)
            }
        }
    })
    .await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.issue",
        &format!(
            "{} [{}] Serien-Nr. {}",
            v["common_name"].as_str().unwrap_or(""),
            v["sans"]
                .as_array()
                .map(|a| a
                    .iter()
                    .filter_map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default(),
            v["serial"].as_str().unwrap_or("")
        ),
    );
    Ok(no_store(Json(v)))
}

/// `POST /api/ca/sign`: CSR signieren (Admin).
pub async fn api_sign(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<IssueBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let v = blocking(move || {
        let out = sign_csr(
            &dd,
            &b.csr,
            &b.sans,
            &b.usage,
            b.days.unwrap_or(DEFAULT_LEAF_DAYS),
            &user,
        )?;
        out_json(&out, "", "pem", "")
    })
    .await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.sign",
        &format!(
            "{} Serien-Nr. {}",
            v["common_name"].as_str().unwrap_or(""),
            v["serial"].as_str().unwrap_or("")
        ),
    );
    Ok(Json(v))
}

fn no_store<T: IntoResponse>(r: T) -> Response {
    let mut resp = r.into_response();
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    resp
}

fn valid_serial(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// `GET /api/ca/issued/{serial}`: Zertifikat + Kette herunterladen (Admin).
pub async fn api_issued_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(serial): AxPath<String>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    if !valid_serial(&serial) {
        return Err(ApiError::bad_request("Ungültige Seriennummer"));
    }
    let (i, chain) = issued_chain(&state.data_dir, &serial)
        .ok_or_else(|| ApiError::not_found("Zertifikat nicht gefunden"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-pem-file".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}.crt\"", file_stem(&i.common_name)),
            ),
        ],
        chain,
    )
        .into_response())
}

/// `DELETE /api/ca/issued/{serial}`: aus der Liste entfernen (kein Widerruf, Admin).
pub async fn api_issued_remove(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(serial): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    if !valid_serial(&serial) {
        return Err(ApiError::bad_request("Ungültige Seriennummer"));
    }
    let dd = state.data_dir.clone();
    let s = serial.clone();
    if !blocking(move || remove_issued(&dd, &s)).await? {
        return Err(ApiError::not_found("Zertifikat nicht gefunden"));
    }
    crate::api::audit_pub(&state, &headers, "ca.issued.remove", &serial);
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct RevokeBody {
    #[serde(default)]
    pub reason: String,
}

/// `POST /api/ca/issued/{serial}/revoke`: Zertifikat sperren (Admin). Zertifikate des
/// Partners sperrt der Partner selbst (Auftrag über die signierte Partnerverbindung).
pub async fn api_revoke(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(serial): AxPath<String>,
    Json(b): Json<RevokeBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    if !valid_serial(&serial) {
        return Err(ApiError::bad_request("Ungültige Seriennummer"));
    }
    let reason = check_reason(&b.reason).map_err(ie)?;
    let own = load(&state.data_dir)
        .issued
        .iter()
        .any(|i| i.serial == serial);
    if !own {
        let p = partner(&state.data_dir)
            .filter(|p| p.issued.iter().any(|i| i.serial == serial))
            .ok_or_else(|| ApiError::not_found("Zertifikat nicht gefunden"))?;
        let cn = p
            .issued
            .iter()
            .find(|i| i.serial == serial)
            .map(|i| i.common_name.clone())
            .unwrap_or_default();
        crate::peer::call_json(
            reqwest::Method::POST,
            "/api/peer/ca/revoke",
            &json!({"serial": serial, "reason": reason, "user": user}),
        )
        .await
        .map_err(|e| ApiError::bad_request(format!("Partner: {e:#}")))?;
        crate::api::audit_pub(
            &state,
            &headers,
            "ca.revoke",
            &format!("{cn} Serien-Nr. {serial} ({reason}) auf Partner {}", p.node),
        );
        crate::peer::ca_refresh(&state).await;
        return Ok(Json(status_json(
            &state.data_dir,
            &load(&state.data_dir),
            true,
        )));
    }
    let dd = state.data_dir.clone();
    let s2 = serial.clone();
    let r2 = reason.clone();
    let u2 = user.clone();
    let i = blocking(move || revoke(&dd, &s2, &r2, &u2)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.revoke",
        &format!("{} Serien-Nr. {serial} ({reason})", i.common_name),
    );
    if i.source == "app" {
        reload_tls(&state).await;
    }
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct RevokeCaBody {
    pub serial: String,
    #[serde(default)]
    pub reason: String,
    pub passphrase: String,
}

/// `POST /api/ca/revoke-ca`: frühere Zwischen-CA oder die des Partners sperren (Root).
pub async fn api_revoke_ca(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<RevokeCaBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let r = blocking(move || revoke_ca(&dd, &b.serial, &b.reason, &b.passphrase, &user)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.revoke_ca",
        &format!("{} Serien-Nr. {} ({})", r.subject, r.serial, r.reason),
    );
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

/// `POST /api/ca/root-crl`: Sperrliste der Root erneuern (Passphrase).
pub async fn api_root_crl(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<PassBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let m = blocking(move || renew_root_crl(&dd, &b.passphrase)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.root_crl",
        &format!("gültig bis {}", date(m.root_crl_next)),
    );
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct NameBody {
    #[serde(default)]
    pub name: String,
}

/// `POST /api/ca/import/csr`: Schlüssel + CSR für eine Zwischen-CA der Firmen-CA (Admin).
pub async fn api_import_csr(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<NameBody>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let name = if b.name.trim().is_empty() {
        "AV Pilot".to_string()
    } else {
        b.name.clone()
    };
    let n2 = name.clone();
    let csr = blocking(move || import_csr(&dd, &n2)).await?;
    crate::api::audit_pub(&state, &headers, "ca.import.csr", &name);
    Ok(no_store(Json(json!({
        "csr": csr,
        "file": format!("{}-zwischen-ca.csr", file_stem(&name)),
    }))))
}

/// `POST /api/ca/import`: Firmen-CA importieren (Admin).
pub async fn api_import(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<ImportBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let app = b.app_cert;
    let kind = b.kind.clone();
    let m = blocking(move || {
        import(&dd, &b, &user)?;
        set_app_cert(&dd, app)
    })
    .await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.import",
        &format!(
            "{} ({kind}); Root {}",
            m.name,
            m.root
                .as_ref()
                .map(|r| r.fingerprint.as_str())
                .unwrap_or("")
        ),
    );
    if m.app_cert {
        reload_tls(&state).await;
    }
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

#[derive(Deserialize)]
pub struct BackupBody {
    #[serde(default)]
    pub passphrase: String,
    pub password: String,
}

/// `POST /api/ca/backup`: verschlüsselte Sicherung der CA herunterladen (Admin).
pub async fn api_backup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<BackupBody>,
) -> Result<Response, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let (text, fp) = blocking(move || backup(&dd, &b.passphrase, &b.password)).await?;
    let name = file_stem(&format!("{}-ca", load(&state.data_dir).name));
    crate::api::audit_pub(&state, &headers, "ca.backup", &format!("Root {fp}"));
    Ok(no_store(Json(json!({
        "name": format!("{name}.avpca"),
        "mime": "application/json",
        "text": text,
    }))))
}

#[derive(Deserialize)]
pub struct RestoreBody {
    pub data: String,
    pub password: String,
    #[serde(default)]
    pub replace: bool,
    /// Passphrase der vorhandenen CA (nur beim Ersetzen)
    #[serde(default)]
    pub passphrase: String,
}

/// `POST /api/ca/restore`: CA aus einer Sicherung wiederherstellen (Admin).
pub async fn api_restore(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<RestoreBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let m = blocking(move || restore(&dd, &b.data, &b.password, b.replace, &b.passphrase)).await?;
    clear_partner(&state.data_dir);
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.restore",
        &format!(
            "{}; Root {}",
            m.name,
            m.root
                .as_ref()
                .map(|r| r.fingerprint.as_str())
                .unwrap_or("")
        ),
    );
    reload_tls(&state).await;
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

/// `POST /api/ca/partner`: Zwischen-CA für den Active-Active-Partner ausstellen (Admin,
/// Passphrase). Der Partner erzeugt Schlüssel + CSR, die Root signiert hier.
pub async fn api_partner(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<PassBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let m = load(&state.data_dir);
    if !m.exists() {
        return Err(ApiError::bad_request(
            "Keine Zertifizierungsstelle vorhanden",
        ));
    }
    if !root_key_present(&state.data_dir) {
        return Err(ApiError::bad_request(
            "Der Root-Schlüssel liegt nicht auf diesem Knoten – auf dem Knoten mit Root-Schlüssel ausführen",
        ));
    }
    // Passphrase vorab prüfen (sonst entstünde beim Partner ein Schlüssel ohne Zertifikat)
    {
        let dd = state.data_dir.clone();
        let pass = b.passphrase.clone();
        blocking(move || decrypt_root(&dd, &pass).map(|_| ())).await?;
    }
    let pe = |e: anyhow::Error| ApiError::bad_request(format!("Partner: {e:#}"));
    let r = crate::peer::call_json(
        reqwest::Method::POST,
        "/api/peer/ca/csr",
        &json!({"name": m.name}),
    )
    .await
    .map_err(pe)?;
    let csr = r["csr"].as_str().unwrap_or("").to_string();
    let node = r["node"].as_str().unwrap_or("").to_string();
    if csr.is_empty() || node.is_empty() {
        return Err(ApiError::bad_request("Partner: Antwort ohne CSR"));
    }
    let dd = state.data_dir.clone();
    let n2 = node.clone();
    let u2 = user.clone();
    let install = blocking(move || partner_sign(&dd, &n2, &csr, &b.passphrase, &u2)).await?;
    let mut install = install;
    install.crl_urls = Vec::new();
    crate::peer::call_json(
        reqwest::Method::POST,
        "/api/peer/ca/install",
        &serde_json::to_value(&install).map_err(|e| ApiError::internal(anyhow!(e)))?,
    )
    .await
    .map_err(pe)?;
    let fp = first_der(&install.intermediate)
        .map(|d| fingerprint(&d))
        .unwrap_or_default();
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.partner",
        &format!("Zwischen-CA für Partner {node} ausgestellt; {fp}"),
    );
    crate::peer::ca_refresh(&state).await;
    Ok(Json(status_json(
        &state.data_dir,
        &load(&state.data_dir),
        true,
    )))
}

/// `GET /ca.crl` (aktuelle Zwischen-CA) und `/ca/crl/{name}` (öffentlich): Sperrlisten (DER).
pub async fn public_crl(State(state): State<Arc<AppState>>) -> Response {
    let name = load(&state.data_dir)
        .intermediate
        .map(|c| format!("{}.crl", c.serial))
        .unwrap_or_default();
    crl_reply(&state.data_dir, &name)
}

pub async fn public_crl_named(
    State(state): State<Arc<AppState>>,
    AxPath(name): AxPath<String>,
) -> Response {
    crl_reply(&state.data_dir, &name)
}

fn crl_reply(data_dir: &Path, name: &str) -> Response {
    match crl_response(data_dir, name) {
        Some((ct, body)) => ([(header::CONTENT_TYPE, ct)], body).into_response(),
        None => (StatusCode::NOT_FOUND, "Keine Sperrliste").into_response(),
    }
}

fn crl_response(data_dir: &Path, file: &str) -> Option<(&'static str, Vec<u8>)> {
    let (stem, pem) = if let Some(s) = file.strip_suffix(".crl") {
        (s, false)
    } else {
        (file.strip_suffix(".pem")?, true)
    };
    let der = crl_der(data_dir, stem)?;
    if pem {
        let b = b64(&der);
        let mut out = String::from("-----BEGIN X509 CRL-----\n");
        for c in b.as_bytes().chunks(64) {
            out.push_str(&String::from_utf8_lossy(c));
            out.push('\n');
        }
        out.push_str("-----END X509 CRL-----\n");
        Some(("application/x-pem-file", out.into_bytes()))
    } else {
        Some(("application/pkix-crl", der))
    }
}

/// Öffentliche CA-Dateien für Klartext-HTTP auf dem HTTPS-Port (https_redirect.rs):
/// Clients holen Sperrlisten meist nur per http://. Liefert (Content-Type, Inhalt).
pub fn plain_get(path: &str) -> Option<(&'static str, Vec<u8>)> {
    let dd = data_dir()?;
    let path = path.split('?').next().unwrap_or(path);
    match path {
        "/ca.crt" => root_pem(dd).map(|p| ("application/x-x509-ca-cert", p.into_bytes())),
        "/ca.der" => root_pem(dd)
            .and_then(|p| pems(&p).into_iter().next())
            .map(|d| ("application/x-x509-ca-cert", d)),
        "/ca.crl" => {
            let s = load(dd).intermediate?.serial;
            crl_response(dd, &format!("{s}.crl"))
        }
        _ => crl_response(dd, path.strip_prefix("/ca/crl/")?),
    }
}

/// `GET /ca.crt` und `/ca.der` (öffentlich): Root-Zertifikat zum Installieren auf Clients.
pub async fn public_root(State(state): State<Arc<AppState>>, uri: axum::http::Uri) -> Response {
    let Some(pem) = root_pem(&state.data_dir) else {
        return (
            StatusCode::NOT_FOUND,
            "Keine Zertifizierungsstelle eingerichtet",
        )
            .into_response();
    };
    let name = file_stem(&format!("{}-root-ca", load(&state.data_dir).name));
    if uri.path().ends_with(".der") {
        let der = pems(&pem).into_iter().next().unwrap_or_default();
        return (
            [
                (
                    header::CONTENT_TYPE,
                    "application/x-x509-ca-cert".to_string(),
                ),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{name}.cer\""),
                ),
            ],
            der,
        )
            .into_response();
    }
    (
        [
            (
                header::CONTENT_TYPE,
                "application/x-x509-ca-cert".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}.crt\""),
            ),
        ],
        pem,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("avpilot-ca-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn defaults() -> Vec<String> {
        DEFAULT_CONSTRAINTS.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn constraints_parse_and_match() {
        let c = normalize_constraints(&[
            " 192.168.0.0/16 ".into(),
            ".Firma.Local".into(),
            "10.1.2.3".into(),
            "".into(),
        ])
        .unwrap();
        assert_eq!(c, vec!["192.168.0.0/16", "firma.local", "10.1.2.3/32"]);
        assert!(permitted("192.168.10.5", &c));
        assert!(!permitted("192.169.0.1", &c));
        assert!(permitted("10.1.2.3", &c));
        assert!(!permitted("10.1.2.4", &c));
        assert!(permitted("nvx1.firma.local", &c));
        assert!(permitted("firma.local", &c));
        assert!(!permitted("evilfirma.local", &c));
        assert!(!permitted("google.com", &c));
        assert!(!permitted("2001:db8::1", &c));
        assert!(permitted("anything.example", &[]));
        assert!(normalize_constraints(&["10.0.0.0/33".into()]).is_err());
        assert!(normalize_constraints(&["bad_name".into()]).is_err());
    }

    #[test]
    fn missing_type_is_blocked() {
        let nc = name_constraints(&["10.0.0.0/8".into()]).unwrap().unwrap();
        assert!(nc
            .permitted_subtrees
            .contains(&GeneralSubtree::DnsName("invalid".into())));
        let nc = name_constraints(&["firma.local".into()]).unwrap().unwrap();
        assert!(nc
            .permitted_subtrees
            .iter()
            .any(|s| matches!(s, GeneralSubtree::IpAddress(_))));
        assert!(name_constraints(&[]).unwrap().is_none());
    }

    #[test]
    fn create_issue_sign_and_verify_chain() {
        let d = tmp();
        assert!(create(&d, "Test", "zu kurz", &defaults(), "admin").is_err());
        let m = create(&d, "Test", "geheim-geheim-123", &defaults(), "admin").unwrap();
        assert!(m.exists());
        assert!(create(&d, "Test", "geheim-geheim-123", &defaults(), "admin").is_err());
        // Root-Schlüssel nur verschlüsselt
        let enc = std::fs::read_to_string(d.join("ca").join(ROOT_KEY)).unwrap();
        assert!(!enc.contains("PRIVATE KEY"));
        assert!(decrypt_root(&d, "falsch-falsch-falsch").is_err());
        assert!(decrypt_root(&d, "geheim-geheim-123").is_ok());
        // Formular
        let out = issue(
            &d,
            "nvx-1",
            &["192.168.1.10".into(), "nvx-1.local".into()],
            "server",
            397,
            "admin",
        )
        .unwrap();
        assert!(out.key.is_some());
        assert_eq!(pems(&out.chain_pem).len(), 2);
        // außerhalb der Beschränkung
        assert!(issue(&d, "x", &["8.8.8.8".into()], "server", 30, "admin").is_err());
        assert!(issue(&d, "x", &["example.com".into()], "server", 30, "admin").is_err());
        assert!(issue(&d, "x", &["10.0.0.1".into()], "server", 900, "admin").is_err());
        // Kette mit x509-parser prüfen
        let root = pems(&m.root.unwrap().pem).remove(0);
        let ders = pems(&out.chain_pem);
        let (_, leaf) = x509_parser::parse_x509_certificate(&ders[0]).unwrap();
        let (_, int) = x509_parser::parse_x509_certificate(&ders[1]).unwrap();
        let (_, rootc) = x509_parser::parse_x509_certificate(&root).unwrap();
        leaf.verify_signature(Some(int.public_key())).unwrap();
        int.verify_signature(Some(rootc.public_key())).unwrap();
        rootc.verify_signature(None).unwrap();
        assert!(int.name_constraints().unwrap().is_some());
        assert!(!leaf.is_ca());
        // CSR eines Geräts signieren
        let dev_key = KeyPair::generate().unwrap();
        let mut p = CertificateParams::new(vec!["matrox.local".to_string()]).unwrap();
        p.distinguished_name = rcgen::DistinguishedName::new();
        p.distinguished_name.push(DnType::CommonName, "matrox");
        let csr = p.serialize_request(&dev_key).unwrap().pem().unwrap();
        let out = sign_csr(&d, &csr, &["192.168.1.20".into()], "server", 100, "admin").unwrap();
        assert!(out.key.is_none());
        assert_eq!(out.issued.sans, vec!["matrox.local", "192.168.1.20"]);
        assert!(sign_csr(&d, "kein csr", &[], "server", 100, "admin").is_err());
        // PKCS#12
        let form = issue(&d, "pfx", &["10.0.0.5".into()], "both", 30, "admin").unwrap();
        let rp = root_pem(&d).unwrap();
        for legacy in [false, true] {
            let p12 = pkcs12(&form, &rp, "passwort123", legacy).unwrap();
            let ks = p12_keystore::KeyStore::from_pkcs12(
                &p12,
                "passwort123",
                p12_keystore::Pkcs12ImportPolicy::Relaxed,
            )
            .unwrap();
            assert_eq!(ks.private_key_chain().unwrap().1.certs().len(), 3);
        }
        assert_eq!(load(&d).issued.len(), 3);
        // Liste / Entfernen
        let s = form.issued.serial.clone();
        assert!(issued_chain(&d, &s).is_some());
        assert!(remove_issued(&d, &s).unwrap());
        assert!(!remove_issued(&d, &s).unwrap());
        // Zwischen-CA erneuern
        let old = load(&d).intermediate.unwrap().fingerprint;
        assert!(renew_intermediate(&d, "falsch-falsch-falsch", false, "admin").is_err());
        let m = renew_intermediate(&d, "geheim-geheim-123", false, "admin").unwrap();
        assert_ne!(m.intermediate.unwrap().fingerprint, old);
        // Löschen
        assert!(delete(&d, "falsch-falsch-falsch").is_err());
        delete(&d, "geheim-geheim-123").unwrap();
        assert!(!load(&d).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn app_certificate_and_health() {
        let d = tmp();
        assert!(app_material(&d, &["192.168.1.2".into()]).unwrap().is_none());
        assert!(health(&d).is_none());
        create(&d, "App", "geheim-geheim-123", &defaults(), "admin").unwrap();
        assert!(app_material(&d, &["192.168.1.2".into()]).unwrap().is_none());
        set_app_cert(&d, true).unwrap();
        let names: Vec<String> = vec![
            "192.168.1.2".into(),
            "localhost".into(),
            "3f2a9c1b7d4e".into(), // Container-Hostname: außerhalb, wird weggelassen
        ];
        let (c1, k1) = app_material(&d, &names).unwrap().unwrap();
        let (c2, k2) = app_material(&d, &names).unwrap().unwrap();
        assert_eq!(
            (c1.clone(), k1),
            (c2, k2),
            "unverändert = kein neues Zertifikat"
        );
        let m = load(&d);
        let app = m.issued.iter().find(|i| i.source == "app").unwrap();
        assert_eq!(app.sans, vec!["192.168.1.2", "localhost"]);
        // neue Adresse → neu ausstellen, nur ein App-Eintrag in der Liste
        let (c3, _) = app_material(&d, &["192.168.1.3".into()]).unwrap().unwrap();
        assert_ne!(c1, c3);
        assert_eq!(
            load(&d).issued.iter().filter(|i| i.source == "app").count(),
            1
        );
        // rustls muss die Kette laden können
        assert_eq!(pems(&String::from_utf8(c3).unwrap()).len(), 2);
        assert_eq!(health(&d).unwrap().0, "ok");
        // bald ablaufendes Gerätezertifikat → Warnung
        issue(&d, "kurz", &["10.0.0.9".into()], "server", 10, "admin").unwrap();
        let (lvl, detail, _) = health(&d).unwrap();
        assert_eq!(lvl, "warn");
        assert!(detail.contains("kurz"), "{detail}");
        let _ = std::fs::remove_dir_all(&d);
    }

    const PASS: &str = "geheim-geheim-123";

    fn crl_serials(der: &[u8]) -> Vec<String> {
        let (_, crl) = x509_parser::parse_x509_crl(der).unwrap();
        crl.iter_revoked_certificates()
            .map(|r| hex(r.raw_serial()).to_uppercase())
            .collect()
    }

    fn crl_verifies(der: &[u8], ca_pem: &str) -> bool {
        crl_signed_by(der, &first_der(ca_pem).unwrap())
    }

    #[test]
    fn revoke_and_crl() {
        let d = tmp();
        let m = create(&d, "Sperr", PASS, &defaults(), "admin").unwrap();
        let int1 = m.intermediate.clone().unwrap();
        // Sperrlisten von Anfang an vorhanden (leer), Root-Sperrliste auch
        let crl = crl_der(&d, &int1.serial).unwrap();
        assert!(crl_serials(&crl).is_empty());
        assert!(crl_verifies(&crl, &int1.pem));
        assert!(crl_der(&d, "root").is_some());
        assert!(crl_der(&d, "../auth").is_none());
        // Verweis auf die Sperrliste in neuen Zertifikaten
        assert!(set_crl_urls(&d, &["ftp://x".into()]).is_err());
        assert!(set_crl_urls(&d, &["http://10.0.0.1:8080/pfad".into()]).is_err());
        set_crl_urls(&d, &["http://10.0.0.1:8080/".into()]).unwrap();
        let a = issue(&d, "a", &["10.0.0.11".into()], "server", 30, "admin").unwrap();
        let der = first_der(&a.issued.pem).unwrap();
        let (_, leaf) = x509_parser::parse_x509_certificate(&der).unwrap();
        let cdp = leaf
            .extensions()
            .iter()
            .any(|e| e.oid.to_id_string() == "2.5.29.31");
        assert!(cdp, "CRL Distribution Point fehlt");
        assert!(String::from_utf8_lossy(&der)
            .contains(&format!("http://10.0.0.1:8080/ca/crl/{}.crl", int1.serial)));
        // Sperren
        assert!(revoke(&d, &a.issued.serial, "erfunden", "admin").is_err());
        let r = revoke(&d, &a.issued.serial, "keyCompromise", "admin").unwrap();
        assert_eq!(r.revoke_reason, "keyCompromise");
        assert!(
            revoke(&d, &a.issued.serial, "", "admin").is_err(),
            "doppelt"
        );
        let crl = crl_der(&d, &int1.serial).unwrap();
        assert_eq!(crl_serials(&crl), vec![a.issued.serial.clone()]);
        assert!(crl_verifies(&crl, &int1.pem));
        // gesperrt bleibt bis zum Ablauf in der Liste
        assert!(remove_issued(&d, &a.issued.serial).is_err());
        // Zwischen-CA erneuern: alte bleibt zum Sperren erhalten
        let b = issue(&d, "b", &["10.0.0.12".into()], "server", 30, "admin").unwrap();
        let m = renew_intermediate(&d, PASS, false, "admin").unwrap();
        assert_eq!(m.retired.len(), 1);
        revoke(&d, &b.issued.serial, "superseded", "admin").unwrap();
        let crl = crl_der(&d, &int1.serial).unwrap();
        assert_eq!(crl_serials(&crl).len(), 2);
        let int2 = load(&d).intermediate.unwrap();
        assert!(crl_serials(&crl_der(&d, &int2.serial).unwrap()).is_empty());
        // alte Zwischen-CA mit der Root sperren
        assert!(
            revoke_ca(&d, &int2.serial, "", PASS, "admin").is_err(),
            "aktuelle nicht"
        );
        assert!(revoke_ca(&d, &int1.serial, "", "falsch-falsch-falsch", "admin").is_err());
        revoke_ca(&d, &int1.serial, "superseded", PASS, "admin").unwrap();
        let root = load(&d).root.unwrap();
        let rc = crl_der(&d, "root").unwrap();
        assert_eq!(crl_serials(&rc), vec![int1.serial.clone()]);
        assert!(crl_verifies(&rc, &root.pem));
        // Erneuern mit „alte sperren“
        renew_intermediate(&d, PASS, true, "admin").unwrap();
        assert!(crl_serials(&crl_der(&d, "root").unwrap()).contains(&int2.serial));
        // Selbstüberwachung: Sperrlisten-Erneuerung, gesperrte Zertifikate ohne Ablaufwarnung
        let mut m = load(&d);
        m.crl_next = 0;
        save(&d, &m).unwrap();
        crl_tick(&d);
        assert!(load(&d).crl_next > now());
        assert_eq!(health(&d).unwrap().0, "ok", "{:?}", health(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn backup_and_restore() {
        let d = tmp();
        assert!(backup(&d, PASS, "backup-passwort-1").is_err());
        create(&d, "Sicher", PASS, &defaults(), "admin").unwrap();
        let a = issue(&d, "a", &["10.0.0.11".into()], "server", 30, "admin").unwrap();
        revoke(&d, &a.issued.serial, "", "admin").unwrap();
        assert!(backup(&d, "falsch-falsch-falsch", "backup-passwort-1").is_err());
        assert!(backup(&d, PASS, "kurz").is_err());
        let (text, fp) = backup(&d, PASS, "backup-passwort-1").unwrap();
        assert!(!text.contains("PRIVATE KEY"), "verschlüsselt");
        assert!(text.contains(&fp));
        // über eine vorhandene CA nur mit „ersetzen“ und deren Passphrase
        assert!(restore(&d, &text, "backup-passwort-1", false, "").is_err());
        assert!(restore(&d, &text, "backup-passwort-1", true, "falsch-falsch-falsch").is_err());
        delete(&d, PASS).unwrap();
        assert!(restore(&d, &text, "falsches-passwort", false, "").is_err());
        assert!(restore(&d, "{}", "backup-passwort-1", false, "").is_err());
        let m = restore(&d, &text, "backup-passwort-1", false, "").unwrap();
        assert_eq!(m.root.as_ref().unwrap().fingerprint, fp);
        assert_eq!(m.issued.len(), 1);
        assert!(decrypt_root(&d, PASS).is_ok());
        let int = m.intermediate.unwrap();
        assert_eq!(
            crl_serials(&crl_der(&d, &int.serial).unwrap()),
            vec![a.issued.serial]
        );
        // ausstellen funktioniert mit dem wiederhergestellten Schlüssel
        issue(&d, "b", &["10.0.0.12".into()], "server", 30, "admin").unwrap();
        // ersetzen mit richtiger Passphrase
        restore(&d, &text, "backup-passwort-1", true, PASS).unwrap();
        // manipulierte Pfade werden abgewiesen
        assert!(!safe_rel("../auth.json"));
        assert!(!safe_rel("old/../../x"));
        assert!(!safe_rel("tls/key.pem"));
        assert!(safe_rel("old/ABCD.key"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Firmen-Root (selbstsigniert) mit rcgen
    fn company_root() -> (String, KeyPair) {
        let key = KeyPair::generate().unwrap();
        let (p, _, _, _) = ca_params("Firma Root", "Firma", 3000, 2, &[]).unwrap();
        (p.self_signed(&key).unwrap().pem(), key)
    }

    fn sign_ca_csr(csr: &str, issuer_pem: &str, issuer_key: &KeyPair, path_len: u8) -> String {
        let csr = CertificateSigningRequestParams::from_pem(csr).unwrap();
        let (mut p, _, _, _) = ca_params("AV Zwischen", "Firma", 1000, path_len, &[]).unwrap();
        p.use_authority_key_identifier_extension = true;
        let issuer = Issuer::from_ca_cert_pem(issuer_pem, issuer_key).unwrap();
        p.signed_by(&csr.public_key, &issuer).unwrap().pem()
    }

    #[test]
    fn import_company_ca() {
        // Root mit Schlüssel
        let d = tmp();
        let (root_pem, root_key) = company_root();
        let mut b = ImportBody {
            kind: "root".into(),
            cert: root_pem.clone(),
            key: root_key.serialize_pem(),
            passphrase: PASS.into(),
            constraints: defaults(),
            ..Default::default()
        };
        assert!(import(
            &d,
            &ImportBody {
                passphrase: "kurz".into(),
                ..ImportBody {
                    kind: b.kind.clone(),
                    cert: b.cert.clone(),
                    key: b.key.clone(),
                    ..Default::default()
                }
            },
            "admin"
        )
        .is_err());
        let other = KeyPair::generate().unwrap();
        assert!(import(
            &d,
            &ImportBody {
                key: other.serialize_pem(),
                ..ImportBody {
                    kind: "root".into(),
                    cert: root_pem.clone(),
                    passphrase: PASS.into(),
                    ..Default::default()
                }
            },
            "admin"
        )
        .is_err());
        let m = import(&d, &b, "admin").unwrap();
        assert_eq!(m.origin(), "import-root");
        assert_eq!(m.name, "Firma Root");
        assert_eq!(
            m.root.as_ref().unwrap().fingerprint,
            fingerprint(&first_der(&root_pem).unwrap())
        );
        assert!(decrypt_root(&d, PASS).is_ok());
        let out = issue(&d, "x", &["10.0.0.5".into()], "server", 30, "admin").unwrap();
        let ders = pems(&out.chain_pem);
        assert!(issued_by(&ders[0], &ders[1]));
        assert!(issued_by(&ders[1], &first_der(&root_pem).unwrap()));
        assert!(import(&d, &b, "admin").is_err(), "schon vorhanden");
        let _ = std::fs::remove_dir_all(&d);

        // Zwischen-CA per CSR, Kette über eine Firmen-Zwischenstufe
        let d = tmp();
        let sub_key = KeyPair::generate().unwrap();
        let mut sp = CertificateParams::default();
        sp.distinguished_name.push(DnType::CommonName, "Firma Sub");
        let sub_csr = sp.serialize_request(&sub_key).unwrap().pem().unwrap();
        let sub_pem = sign_ca_csr(&sub_csr, &root_pem, &root_key, 1);
        let csr = import_csr(&d, "AV").unwrap();
        assert_eq!(
            import_csr(&d, "AV").unwrap(),
            csr,
            "wartender Schlüssel wird wiederverwendet"
        );
        let int_pem = sign_ca_csr(&csr, &sub_pem, &sub_key, 0);
        b = ImportBody {
            kind: "intermediate".into(),
            cert: int_pem.clone(),
            chain: sub_pem.clone(),
            constraints: defaults(),
            ..Default::default()
        };
        assert!(import(&d, &b, "admin").is_err(), "Root fehlt in der Kette");
        b.chain = format!("{sub_pem}{root_pem}");
        assert!(import(
            &d,
            &ImportBody {
                kind: "intermediate".into(),
                cert: root_pem.clone(),
                ..Default::default()
            },
            "admin"
        )
        .is_err());
        let m = import(&d, &b, "admin").unwrap();
        assert_eq!(m.origin(), "import-int");
        assert!(!root_key_present(&d));
        assert_eq!(pems(&m.chain).len(), 1);
        let out = issue(&d, "y", &["10.0.0.6".into()], "server", 30, "admin").unwrap();
        let ders = pems(&out.chain_pem);
        assert_eq!(ders.len(), 3, "Blatt + Zwischen-CA + Firmen-Sub");
        assert!(issued_by(&ders[0], &ders[1]));
        assert!(issued_by(&ders[1], &ders[2]));
        assert!(renew_intermediate(&d, PASS, false, "admin").is_err());
        assert!(crl_der(&d, &m.intermediate.unwrap().serial).is_some());
        // Löschen ohne Root-Schlüssel braucht keine Passphrase
        delete(&d, "").unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn partner_intermediate_and_sync() {
        let a = tmp();
        let b = tmp();
        create(&a, "AA", PASS, &defaults(), "admin").unwrap();
        // ohne Anforderung keine Übernahme
        let csr = peer_csr(&b, "AA").unwrap();
        assert!(partner_sign(&a, "node-b", &csr, "falsch-falsch-falsch", "admin").is_err());
        let inst = partner_sign(&a, "node-b", &csr, PASS, "admin").unwrap();
        let mut bad = inst.clone();
        bad.intermediate = load(&a).intermediate.unwrap().pem;
        assert!(peer_install(&b, &bad).is_err(), "fremder Schlüssel");
        let mb = peer_install(&b, &inst).unwrap();
        assert_eq!(mb.origin(), "partner");
        assert!(!root_key_present(&b));
        assert_eq!(
            mb.root.as_ref().unwrap().fingerprint,
            load(&a).root.unwrap().fingerprint
        );
        assert_eq!(load(&a).nodes.len(), 1);
        // B stellt selbst aus, Kette führt zur Root von A
        let out = issue(&b, "b-cert", &["10.0.0.30".into()], "server", 30, "admin").unwrap();
        let ders = pems(&out.chain_pem);
        let root_a = first_der(&load(&a).root.unwrap().pem).unwrap();
        assert!(issued_by(&ders[1], &root_a));
        // Abgleich der öffentlichen Daten B → A
        revoke(&b, &out.issued.serial, "", "admin").unwrap();
        let v = peer_state(&b);
        assert!(!v.to_string().contains("PRIVATE KEY"));
        store_partner(&a, "node-b", &v).unwrap();
        let p = partner(&a).unwrap();
        assert_eq!(p.issued.len(), 1);
        let bint = p.intermediate.unwrap();
        let crl = crl_der(&a, &bint.serial).expect("Sperrliste des Partners auf A");
        assert_eq!(crl_serials(&crl), vec![out.issued.serial.clone()]);
        // Status auf A zeigt die Zertifikate des Partners
        let st = status_json(&a, &load(&a), true);
        assert_eq!(st["issued"].as_array().unwrap().len(), 1);
        assert_eq!(st["cas"].as_array().unwrap().len(), 1);
        // Erneuerung über den Partner: alte Zwischen-CA wird aufgehoben
        let csr2 = peer_csr(&b, "AA").unwrap();
        let inst2 = partner_sign(&a, "node-b", &csr2, PASS, "admin").unwrap();
        let mb = peer_install(&b, &inst2).unwrap();
        assert_eq!(mb.retired.len(), 1);
        // fremde Root wird nicht übernommen; eigene CA auf B verhindert Anforderung
        let c = tmp();
        create(&c, "CC", PASS, &defaults(), "admin").unwrap();
        assert!(store_partner(&c, "node-b", &peer_state(&b)).is_err());
        assert!(peer_csr(&c, "AA").is_err());
        assert!(
            partner_sign(&b, "x", &csr2, PASS, "admin").is_err(),
            "B hat keinen Root-Schlüssel"
        );
        for x in [a, b, c] {
            let _ = std::fs::remove_dir_all(&x);
        }
    }
}
