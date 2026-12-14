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
//! Nicht abgeglichen mit dem Active-Active-Partner (Schlüssel verlassen das Gerät nicht).

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use anyhow::{anyhow, bail, Context, Result};
use axum::extract::{Path as AxPath, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, CidrSubnet, DnType,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    NameConstraints, SanType, SerialNumber,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Digest;
use ssh_key::rand_core::{OsRng, RngCore};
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
}

impl CaMeta {
    pub fn exists(&self) -> bool {
        self.root.is_some() && self.intermediate.is_some()
    }
}

/// Eine Sperre für alle schreibenden CA-Operationen (selten, kurz bis auf PBKDF2)
static LOCK: Mutex<()> = Mutex::new(());
/// Zwischenspeicher je Datenverzeichnis (die Selbstüberwachung liest oft)
static CACHE: OnceLock<Mutex<HashMap<PathBuf, CaMeta>>> = OnceLock::new();
/// TLS-Konfiguration des laufenden Servers (zum Nachladen ohne Neustart)
static TLS: OnceLock<axum_server::tls_rustls::RustlsConfig> = OnceLock::new();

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
) -> Result<(CaCert, KeyPair)> {
    let key = KeyPair::generate()?;
    let cn = format!("{name} Zwischen-CA");
    let (mut p, serial, nb, na) = ca_params(&cn, name, INT_DAYS, 0, constraints)?;
    p.use_authority_key_identifier_extension = true;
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
    let (int, int_key) = make_intermediate(&name, &root.pem, &root_key, &constraints)?;
    let d = dir(data_dir);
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
    };
    save(data_dir, &m)?;
    Ok(m)
}

/// Zwischen-CA neu ausstellen (braucht die Passphrase). Bereits ausgestellte Zertifikate
/// bleiben gültig, solange die alte Zwischen-CA gilt; das App-Zertifikat wird erneuert.
pub fn renew_intermediate(data_dir: &Path, pass: &str) -> Result<CaMeta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    let root = m
        .root
        .clone()
        .ok_or_else(|| anyhow!("Keine Zertifizierungsstelle vorhanden"))?;
    let root_key = decrypt_root(data_dir, pass)?;
    let (int, key) = make_intermediate(&m.name, &root.pem, &root_key, &m.constraints)?;
    crate::fsutil::atomic_write(&dir(data_dir).join(INT_KEY), key.serialize_pem().as_bytes())?;
    m.intermediate = Some(int);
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
    decrypt_root(data_dir, pass)?;
    let d = dir(data_dir);
    for f in [ROOT_KEY, INT_KEY, APP_CRT, APP_KEY, META] {
        let _ = std::fs::remove_file(d.join(f));
    }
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
    };
    if source == "app" {
        m.issued.retain(|i| i.source != "app");
    }
    m.issued.push(issued.clone());
    if m.issued.len() > MAX_ISSUED {
        // älteste abgelaufene zuerst verwerfen
        m.issued.sort_by_key(|i| i.not_after);
        let over = m.issued.len() - MAX_ISSUED;
        m.issued.drain(0..over);
    }
    let chain = format!("{}{}", issued.pem, int.pem);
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
    let int = m.intermediate.as_ref()?;
    let i = m.issued.iter().find(|i| i.serial == serial)?;
    Some((i.clone(), format!("{}{}", i.pem, int.pem)))
}

pub fn remove_issued(data_dir: &Path, serial: &str) -> Result<bool> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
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
    let current = m.issued.iter().find(|i| i.source == "app").cloned();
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
pub fn spawn_renewal(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
        tick.tick().await;
        loop {
            tick.tick().await;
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
pub fn health(data_dir: &Path) -> Option<(&'static str, String)> {
    let m = load(data_dir);
    if !m.exists() {
        return None;
    }
    let t = now();
    let mut warn = Vec::new();
    for (what, c) in [("Root-CA", &m.root), ("Zwischen-CA", &m.intermediate)] {
        if let Some(c) = c {
            let left = (c.not_after - t) / DAY;
            if left < 0 {
                warn.push(format!("{what} abgelaufen"));
            } else if left < CA_WARN_DAYS {
                warn.push(format!("{what} läuft in {left} Tagen ab"));
            }
        }
    }
    if m.app_cert {
        if let Some(e) = &m.app_error {
            warn.push(format!("App-Zertifikat: {e}"));
        }
    }
    let soon: Vec<String> = m
        .issued
        .iter()
        .filter(|i| i.source != "app" && i.not_after - t < WARN_DAYS * DAY)
        .map(|i| {
            let left = (i.not_after - t) / DAY;
            if left < 0 {
                format!("{} (abgelaufen)", i.common_name)
            } else {
                format!("{} ({left} Tage)", i.common_name)
            }
        })
        .collect();
    if !soon.is_empty() {
        warn.push(format!("Zertifikate laufen ab: {}", soon.join(", ")));
    }
    if warn.is_empty() {
        Some((
            "ok",
            format!(
                "{} ausgestellt, Zwischen-CA gültig bis {}",
                m.issued.len(),
                date(m.intermediate.as_ref().map(|c| c.not_after).unwrap_or(0))
            ),
        ))
    } else {
        Some(("warn", warn.join("; ")))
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

fn status_json(m: &CaMeta, admin: bool) -> serde_json::Value {
    let mut v = json!({
        "exists": m.exists(),
        "admin": admin,
        "name": m.name,
        "root": m.root.as_ref().map(public_cert),
        "intermediate": m.intermediate.as_ref().map(public_cert),
        "app_cert": m.app_cert,
        "defaults": DEFAULT_CONSTRAINTS,
        "max_days": MAX_LEAF_DAYS,
        "default_days": DEFAULT_LEAF_DAYS,
        "tls_env": tls_env(),
    });
    if admin {
        let issued: Vec<serde_json::Value> = m
            .issued
            .iter()
            .map(|i| {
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
                })
            })
            .collect();
        v["constraints"] = json!(m.constraints);
        v["issued"] = json!(issued);
        v["app_error"] = json!(m.app_error);
        v["created_at"] = json!(m.created_at);
        v["created_by"] = json!(m.created_by);
    }
    v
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
    Json(status_json(&m, is_admin(&state, &headers)))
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
    Ok(Json(status_json(&load(&state.data_dir), true)))
}

#[derive(Deserialize)]
pub struct PassBody {
    pub passphrase: String,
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
    Ok(Json(status_json(&load(&state.data_dir), true)))
}

/// `POST /api/ca/intermediate`: Zwischen-CA erneuern (Admin, Passphrase).
pub async fn api_renew(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<PassBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let m = blocking(move || renew_intermediate(&dd, &b.passphrase)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.intermediate.renew",
        m.intermediate
            .as_ref()
            .map(|c| c.fingerprint.as_str())
            .unwrap_or(""),
    );
    if m.app_cert {
        reload_tls(&state).await;
    }
    Ok(Json(status_json(&load(&state.data_dir), true)))
}

#[derive(Deserialize)]
pub struct SettingsBody {
    pub app_cert: bool,
}

/// `PUT /api/ca/settings`: App-Zertifikat ein/aus (Admin).
pub async fn api_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<SettingsBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let on = b.app_cert;
    blocking(move || set_app_cert(&dd, on)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "ca.app_cert",
        if on { "an" } else { "aus" },
    );
    reload_tls(&state).await;
    Ok(Json(status_json(&load(&state.data_dir), true)))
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
    Ok(Json(status_json(&load(&state.data_dir), true)))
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
        assert!(renew_intermediate(&d, "falsch-falsch-falsch").is_err());
        let m = renew_intermediate(&d, "geheim-geheim-123").unwrap();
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
        let (lvl, detail) = health(&d).unwrap();
        assert_eq!(lvl, "warn");
        assert!(detail.contains("kurz"), "{detail}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
