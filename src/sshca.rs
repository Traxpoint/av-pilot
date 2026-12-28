//! SSH-Zertifizierungsstelle (CA-Stufe 3, seit v1.75.0).
//!
//! Aufbau (siehe docs/referenz/ssh-ca.md):
//!
//! - **Benutzer-CA** (Ed25519, `sshca/user_ca`, 0600) signiert kurzlebige SSH-Benutzerzertifikate.
//!   Geräte vertrauen nur noch diesem einen Schlüssel (`TrustedUserCAKeys`), statt dass auf jedem
//!   Gerät die öffentlichen Schlüssel aller Benutzer liegen.
//!   - **Verbindungen aus AV Pilot** mit der Anmeldeart „SSH-Zertifikat“: Für jeden
//!     Verbindungsaufbau entsteht ein Wegwerf-Schlüssel nur im Speicher und ein Zertifikat, das
//!     wenige Minuten gilt (`conn_minutes`). Der private Schlüssel verlässt den Prozess nie.
//!   - **Eigene Zertifikate** für den SSH-Client des Benutzers (`user_hours`, Standard 8 h) zu
//!     einem öffentlichen Schlüssel, den der Benutzer hochlädt oder aus seinen Schlüsseln wählt.
//!   - **Principals pro Rolle**: Welche Gerätekonten (Principals) ein Benutzer bekommt, legen
//!     Admins je Benutzergruppe fest (`roles`), optional mit Quell-Adressen (`source-address`)
//!     und festem Befehl (`force-command`). Optional zählt der eigene Anmeldename mit.
//!   - Ausstellung nur nach Anmeldung, mit `require_mfa` nur für Konten mit zweitem Faktor
//!     (TOTP) oder Anmeldung über OIDC.
//! - **Host-CA** (Ed25519, `sshca/host_ca`) signiert die Host-Schlüssel der Geräte
//!   (`HostCertificate`). AV Pilot prüft Host-Zertifikate der eigenen Host-CA statt
//!   Trust-On-First-Use; mit `hosts_require_cert` werden unbekannte Geräte ohne Zertifikat
//!   abgelehnt. Für eigene SSH-Clients gibt es die Zeile `@cert-authority` für `known_hosts`.
//! - **Sperren**: Eigene Benutzerzertifikate lassen sich sperren; die Sperrliste
//!   (`/ssh-ca/revoked_keys`, Format: ein öffentlicher Schlüssel je Zeile) kommt per
//!   `RevokedKeys` auf die Geräte.
//! - **Protokoll**: Jede Ausstellung steht im Audit-Log (`sshca.*`) und in der Liste
//!   `issued` (max. [`MAX_ISSUED`] Einträge). Die Schlüssel-ID im Zertifikat
//!   (`avpilot:<Benutzer>:<Art>:<Seriennummer>`) erscheint im Log des Geräts.
//! - **Einrichtung der Geräte**: [`setup_script`] erzeugt ein POSIX-Shell-Skript für OpenSSH-Server
//!   (Linux), das AV Pilot über die bestehende Verbindung ausführen kann (root oder `sudo -n`)
//!   oder das der Admin selbst ausführt.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{anyhow, bail, Context, Result};
use axum::extract::{Path as AxPath, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ssh_key::certificate::{Builder, CertType, Certificate};
use ssh_key::public::KeyData;
use ssh_key::{Algorithm, HashAlg, LineEnding, PrivateKey, PublicKey};

use crate::api::ApiError;
use crate::models::{AuthMethod, Connection, Protocol};
use crate::state::AppState;

const DIR: &str = "sshca";
const META: &str = "sshca.json";
const USER_CA: &str = "user_ca";
const HOST_CA: &str = "host_ca";
/// Größe der Ausstellungsliste (älteste abgelaufene Einträge fallen zuerst heraus).
pub const MAX_ISSUED: usize = 2000;
const MAX_ROLES: usize = 50;
const MAX_PRINCIPALS: usize = 32;
const MAX_SOURCES: usize = 16;
const MAX_FORCE_CMD: usize = 500;
const MAX_EXTRA_NAMES: usize = 10;
/// Zertifikate gelten ab einer Minute vor der Ausstellung (Uhrabweichung der Geräte).
const BACKDATE: u64 = 60;
const HOUR: u64 = 3600;
const DAY: u64 = 86_400;

// ---------------------------------------------------------------------------
// Datenmodell
// ---------------------------------------------------------------------------

/// Principals einer Benutzergruppe (Rolle).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Role {
    /// ID der Benutzergruppe
    pub group: String,
    /// Gerätekonten, als die sich Mitglieder anmelden dürfen
    #[serde(default)]
    pub principals: Vec<String>,
    /// Optional: erlaubte Quell-Adressen (CIDR, Komma-getrennt) – nur eigene Zertifikate
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_address: String,
    /// Optional: fester Befehl (force-command)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub force_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    /// Höchstdauer eigener Benutzerzertifikate (Stunden)
    #[serde(default = "d_user_hours")]
    pub user_hours: u32,
    /// Gültigkeit der Zertifikate für Verbindungen aus AV Pilot (Minuten)
    #[serde(default = "d_conn_minutes")]
    pub conn_minutes: u32,
    /// Gültigkeit von Host-Zertifikaten (Tage)
    #[serde(default = "d_host_days")]
    pub host_days: u32,
    /// Eigener Anmeldename zählt als Principal
    #[serde(default = "d_true")]
    pub include_username: bool,
    /// Nur Konten mit zweitem Faktor (TOTP) oder OIDC-Anmeldung bekommen Zertifikate
    #[serde(default)]
    pub require_mfa: bool,
    /// Unbekannte Geräte nur mit gültigem Host-Zertifikat der eigenen Host-CA annehmen
    #[serde(default)]
    pub hosts_require_cert: bool,
    #[serde(default)]
    pub roles: Vec<Role>,
}

fn d_user_hours() -> u32 {
    8
}
fn d_conn_minutes() -> u32 {
    5
}
fn d_host_days() -> u32 {
    365
}
fn d_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            user_hours: d_user_hours(),
            conn_minutes: d_conn_minutes(),
            host_days: d_host_days(),
            include_username: true,
            require_mfa: false,
            hosts_require_cert: false,
            roles: Vec::new(),
        }
    }
}

/// Ein ausgestelltes Zertifikat (Protokoll).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Issued {
    pub serial: u64,
    /// user (eigenes Zertifikat) | conn (Verbindung aus AV Pilot) | host
    pub kind: String,
    pub key_id: String,
    #[serde(default)]
    pub principals: Vec<String>,
    pub valid_after: u64,
    pub valid_before: u64,
    /// Wer ausgestellt hat (bzw. für wen)
    pub user: String,
    /// SHA-256-Fingerabdruck des zertifizierten Schlüssels
    pub fingerprint: String,
    /// Verbindung/Gerät (conn, host)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
    /// Öffentlicher Schlüssel (nur user, für die Sperrliste)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub public_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub revoked_by: String,
}

/// Signierter Host-Schlüssel eines Geräts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HostEntry {
    pub host: String,
    pub port: u16,
    pub conn_id: String,
    pub conn_name: String,
    pub serial: u64,
    pub fingerprint: String,
    #[serde(default)]
    pub principals: Vec<String>,
    pub valid_before: u64,
    pub signed_at: i64,
    /// Zuletzt per „Automatisch einrichten“ auf dem Gerät installiert
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Meta {
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub created_by: String,
    /// Herkunft der Schlüssel: own | import
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub user_ca_pub: String,
    #[serde(default)]
    pub host_ca_pub: String,
    #[serde(default)]
    pub serial: u64,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub issued: Vec<Issued>,
    #[serde(default)]
    pub hosts: Vec<HostEntry>,
}

impl Meta {
    pub fn exists(&self) -> bool {
        !self.user_ca_pub.is_empty() && !self.host_ca_pub.is_empty()
    }
}

static LOCK: Mutex<()> = Mutex::new(());
static CACHE: OnceLock<Mutex<HashMap<PathBuf, Meta>>> = OnceLock::new();

fn cache() -> &'static Mutex<HashMap<PathBuf, Meta>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

fn now_u() -> u64 {
    now().max(0) as u64
}

pub fn load(data_dir: &Path) -> Meta {
    let d = dir(data_dir);
    if let Some(m) = cache().lk().get(&d) {
        return m.clone();
    }
    let m = match crate::fsutil::load_json(&d.join(META), |t| {
        serde_json::from_str::<Meta>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(m)) => m,
        Ok(crate::fsutil::Loaded::Missing) => Meta::default(),
        Err(e) => {
            tracing::error!("SSH-CA nicht lesbar: {e}");
            Meta::default()
        }
    };
    cache().lk().insert(d, m.clone());
    m
}

fn save(data_dir: &Path, m: &Meta) -> Result<()> {
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    let json = serde_json::to_string_pretty(m)?;
    crate::fsutil::atomic_write(&d.join(META), json.as_bytes())?;
    cache().lk().insert(d, m.clone());
    Ok(())
}

fn ca_key(data_dir: &Path, name: &str) -> Result<PrivateKey> {
    let p = dir(data_dir).join(name);
    let text = std::fs::read_to_string(&p)
        .with_context(|| format!("Schlüssel der SSH-CA fehlt ({name})"))?;
    let k = PrivateKey::from_openssh(text.trim()).map_err(|e| anyhow!("SSH-CA-Schlüssel: {e}"))?;
    if k.is_encrypted() {
        bail!("SSH-CA-Schlüssel ist verschlüsselt");
    }
    Ok(k)
}

fn new_key() -> Result<PrivateKey> {
    PrivateKey::random(&mut crate::rng::crypto_rng(), Algorithm::Ed25519)
        .map_err(|e| anyhow!("Schlüssel erzeugen: {e}"))
}

fn fp(k: &KeyData) -> String {
    k.fingerprint(HashAlg::Sha256).to_string()
}

fn pub_line(k: &PrivateKey, comment: &str) -> Result<String> {
    let mut p = k.public_key().clone();
    p.set_comment(comment);
    p.to_openssh().map_err(|e| anyhow!("{e}"))
}

// ---------------------------------------------------------------------------
// Anlegen, Import, Löschen, Einstellungen
// ---------------------------------------------------------------------------

/// Privaten CA-Schlüssel aus OpenSSH-Text übernehmen (Import einer Firmen-SSH-CA).
fn import_key(text: &str, what: &str) -> Result<PrivateKey> {
    let k = PrivateKey::from_openssh(text.trim())
        .map_err(|_| anyhow!("{what}: kein privater OpenSSH-Schlüssel"))?;
    if k.is_encrypted() {
        bail!("{what}: Schlüssel ist mit Passphrase geschützt – bitte ohne Passphrase exportieren (ssh-keygen -p)");
    }
    match k.algorithm() {
        Algorithm::Ed25519 | Algorithm::Ecdsa { .. } | Algorithm::Rsa { .. } => Ok(k),
        a => bail!("{what}: Schlüsseltyp {a} wird nicht unterstützt"),
    }
}

/// SSH-CA anlegen: zwei neue Ed25519-Schlüssel oder importierte Schlüssel.
pub fn create(
    data_dir: &Path,
    user: &str,
    import_user: Option<&str>,
    import_host: Option<&str>,
) -> Result<Meta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if m.exists() {
        bail!("Es gibt bereits eine SSH-CA");
    }
    let (uk, hk, origin) = match (import_user, import_host) {
        (Some(u), Some(h)) => (
            import_key(u, "Benutzer-CA")?,
            import_key(h, "Host-CA")?,
            "import",
        ),
        (None, None) => (new_key()?, new_key()?, "own"),
        _ => bail!("Für den Import werden beide Schlüssel gebraucht (Benutzer-CA und Host-CA)"),
    };
    if uk.public_key().key_data() == hk.public_key().key_data() {
        bail!("Benutzer-CA und Host-CA müssen verschiedene Schlüssel sein");
    }
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    for (name, k) in [(USER_CA, &uk), (HOST_CA, &hk)] {
        let pem = k
            .to_openssh(LineEnding::LF)
            .map_err(|e| anyhow!("Schlüssel speichern: {e}"))?;
        crate::fsutil::atomic_write(&d.join(name), pem.as_bytes())?;
    }
    m.created_at = now();
    m.created_by = user.to_string();
    m.origin = origin.to_string();
    m.user_ca_pub = pub_line(&uk, "avpilot-user-ca")?;
    m.host_ca_pub = pub_line(&hk, "avpilot-host-ca")?;
    m.issued.clear();
    m.hosts.clear();
    save(data_dir, &m)?;
    Ok(m)
}

/// SSH-CA löschen (Schlüssel, Liste). Einstellungen bleiben für eine neue CA erhalten.
pub fn delete(data_dir: &Path) -> Result<()> {
    let _g = LOCK.lk();
    let m = load(data_dir);
    if !m.exists() {
        bail!("Keine SSH-CA vorhanden");
    }
    let d = dir(data_dir);
    for name in [USER_CA, HOST_CA] {
        let _ = std::fs::remove_file(d.join(name));
    }
    let keep = Meta {
        settings: m.settings.clone(),
        serial: m.serial,
        ..Meta::default()
    };
    save(data_dir, &keep)
}

fn valid_principal(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 64
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._@-".contains(c))
        && !p.starts_with('-')
}

/// Namen, die nicht aus dem Anmeldenamen übernommen werden (Systemkonten).
fn reserved_principal(p: &str) -> bool {
    ["root", "toor"].iter().any(|r| p.eq_ignore_ascii_case(r))
}

fn clean_principals(list: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for p in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if !valid_principal(p) {
            bail!("Ungültiger Principal „{p}“ (erlaubt: Buchstaben, Ziffern, . _ @ -)");
        }
        if !out.iter().any(|o| o == p) {
            out.push(p.to_string());
        }
    }
    if out.len() > MAX_PRINCIPALS {
        bail!("Höchstens {MAX_PRINCIPALS} Principals je Rolle");
    }
    Ok(out)
}

/// Quell-Adressen normalisieren: CIDR-Liste, Komma-getrennt (OpenSSH `source-address`).
pub fn clean_sources(s: &str) -> Result<String> {
    let mut out: Vec<String> = Vec::new();
    for part in s
        .split([',', ' ', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let (ip, bits) = match part.split_once('/') {
            Some((i, b)) => (i, Some(b)),
            None => (part, None),
        };
        let addr: IpAddr = ip
            .parse()
            .map_err(|_| anyhow!("Ungültige Quell-Adresse „{part}“ (IP oder CIDR erwartet)"))?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        if let Some(b) = bits {
            let n: u8 = b
                .parse()
                .ok()
                .filter(|n| *n <= max)
                .ok_or_else(|| anyhow!("Ungültige Präfixlänge in „{part}“"))?;
            out.push(format!("{addr}/{n}"));
        } else {
            out.push(addr.to_string());
        }
    }
    if out.len() > MAX_SOURCES {
        bail!("Höchstens {MAX_SOURCES} Quell-Adressen je Rolle");
    }
    Ok(out.join(","))
}

fn clean_force(s: &str) -> Result<String> {
    let s = s.trim();
    if s.len() > MAX_FORCE_CMD || s.contains(['\n', '\r', '\0']) {
        bail!("Fester Befehl: eine Zeile, höchstens {MAX_FORCE_CMD} Zeichen");
    }
    Ok(s.to_string())
}

/// Einstellungen prüfen und normalisieren. `groups` = vorhandene Gruppen-IDs.
pub fn clean_settings(s: &Settings, groups: &[String]) -> Result<Settings> {
    if !(1..=168).contains(&s.user_hours) {
        bail!("Gültigkeit eigener Zertifikate: 1 bis 168 Stunden");
    }
    if !(1..=60).contains(&s.conn_minutes) {
        bail!("Gültigkeit für Verbindungen: 1 bis 60 Minuten");
    }
    if !(1..=3650).contains(&s.host_days) {
        bail!("Gültigkeit von Host-Zertifikaten: 1 bis 3650 Tage");
    }
    if s.roles.len() > MAX_ROLES {
        bail!("Höchstens {MAX_ROLES} Rollen");
    }
    let mut roles: Vec<Role> = Vec::new();
    for r in &s.roles {
        if !groups.iter().any(|g| g == &r.group) {
            bail!("Unbekannte Benutzergruppe in den Rollen");
        }
        if roles.iter().any(|o| o.group == r.group) {
            bail!("Jede Benutzergruppe nur einmal in den Rollen");
        }
        let principals = clean_principals(&r.principals)?;
        if principals.is_empty() {
            continue;
        }
        roles.push(Role {
            group: r.group.clone(),
            principals,
            source_address: clean_sources(&r.source_address)?,
            force_command: clean_force(&r.force_command)?,
        });
    }
    Ok(Settings { roles, ..s.clone() })
}

pub fn set_settings(data_dir: &Path, s: Settings) -> Result<Meta> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    m.settings = s;
    save(data_dir, &m)?;
    Ok(m)
}

// ---------------------------------------------------------------------------
// Rechte eines Benutzers
// ---------------------------------------------------------------------------

/// Was ein Benutzer bekommt: Principals, Quell-Adressen und fester Befehl.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grant {
    pub principals: Vec<String>,
    /// Vereinigung der Quell-Adressen aller Rollen; leer, wenn eine Rolle keine Einschränkung hat
    pub source_address: String,
    /// Fester Befehl, nur wenn alle zutreffenden Rollen denselben setzen
    pub force_command: String,
}

/// Principals aus Anmeldename und Gruppen (Rollen) zusammenstellen.
pub fn grant_for(s: &Settings, username: &str, groups: &[String]) -> Grant {
    let mut g = Grant::default();
    // Der Anmeldename wird nie automatisch zum Principal eines Systemkontos:
    // root gibt es nur ausdrücklich über eine Rolle.
    if s.include_username && valid_principal(username) && !reserved_principal(username) {
        g.principals.push(username.to_string());
    }
    let roles: Vec<&Role> = s
        .roles
        .iter()
        .filter(|r| groups.iter().any(|x| x == &r.group))
        .collect();
    for r in &roles {
        for p in &r.principals {
            if !g.principals.contains(p) {
                g.principals.push(p.clone());
            }
        }
    }
    // Quell-Adressen: nur einschränken, wenn jede Rolle einschränkt (sonst würde eine Rolle
    // die Rechte einer anderen verkleinern)
    if !roles.is_empty() && roles.iter().all(|r| !r.source_address.is_empty()) {
        let mut all: Vec<&str> = Vec::new();
        for r in &roles {
            for a in r.source_address.split(',') {
                if !all.contains(&a) {
                    all.push(a);
                }
            }
        }
        g.source_address = all.join(",");
    }
    if let Some(first) = roles.first() {
        if !first.force_command.is_empty()
            && roles.iter().all(|r| r.force_command == first.force_command)
        {
            g.force_command = first.force_command.clone();
        }
    }
    g
}

/// Zusammenhang für Verbindungen mit der Anmeldeart „SSH-Zertifikat“ (nur zur Laufzeit).
#[derive(Debug, Clone)]
pub struct ConnCtx {
    pub user: String,
    pub grant: Grant,
    pub mfa_ok: bool,
}

/// Hat der Benutzer einen zweiten Faktor (TOTP) oder meldet er sich über OIDC an?
pub fn mfa_ok(state: &AppState, username: &str) -> bool {
    state.auth.totp_enabled_for(username) || state.auth.is_oidc_user(username)
}

/// Zusammenhang für einen Benutzer bilden (None = kein Benutzer, z. B. offener Zugang).
pub fn ctx_for(state: &AppState, username: &str) -> Option<Arc<ConnCtx>> {
    let au = state.auth.user_access(username)?;
    let m = load(&state.data_dir);
    let name = au.username.clone()?;
    Some(Arc::new(ConnCtx {
        grant: grant_for(&m.settings, &name, &au.groups),
        mfa_ok: mfa_ok(state, &name),
        user: name,
    }))
}

/// Verbindung (und Bastion) mit dem Zusammenhang für SSH-Zertifikate versehen.
pub fn attach(state: &AppState, username: Option<&str>, conn: &mut Connection) {
    let needs = |c: &Connection| c.protocol == Protocol::Ssh && c.auth_method == AuthMethod::SshCa;
    if !needs(conn) && !conn.jump.as_deref().is_some_and(needs) {
        return;
    }
    let ctx = username.and_then(|u| ctx_for(state, u));
    if needs(conn) {
        conn.ssh_ca = ctx.clone();
    }
    if let Some(j) = conn.jump.as_deref_mut() {
        if needs(j) {
            j.ssh_ca = ctx;
        }
    }
}

// ---------------------------------------------------------------------------
// Ausstellen
// ---------------------------------------------------------------------------

fn push_issued(m: &mut Meta, i: Issued) {
    m.issued.push(i);
    if m.issued.len() > MAX_ISSUED {
        let t = now_u();
        // zuerst abgelaufene, nicht gesperrte Einträge entfernen, dann die ältesten
        let mut excess = m.issued.len() - MAX_ISSUED;
        m.issued.retain(|x| {
            if excess > 0 && x.valid_before < t && x.revoked_at.is_none() {
                excess -= 1;
                false
            } else {
                true
            }
        });
        if m.issued.len() > MAX_ISSUED {
            let cut = m.issued.len() - MAX_ISSUED;
            m.issued.drain(..cut);
        }
    }
}

struct UserCertReq<'a> {
    key: &'a KeyData,
    user: &'a str,
    kind: &'a str,
    principals: &'a [String],
    valid_secs: u64,
    source_address: &'a str,
    force_command: &'a str,
    target: &'a str,
    public_key: String,
}

fn sign_user_cert(data_dir: &Path, r: UserCertReq<'_>) -> Result<Certificate> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if !m.exists() {
        bail!("Keine SSH-CA vorhanden");
    }
    if r.principals.is_empty() {
        bail!("Keine Principals für dieses Konto – ein Admin muss sie unter Rollen festlegen");
    }
    let ca = ca_key(data_dir, USER_CA)?;
    m.serial += 1;
    let serial = m.serial;
    let t = now_u();
    let key_id = format!("avpilot:{}:{}:{serial}", r.user, r.kind);
    let mut b = Builder::new_with_random_nonce(
        &mut crate::rng::crypto_rng(),
        r.key.clone(),
        t.saturating_sub(BACKDATE),
        t + r.valid_secs,
    )
    .map_err(|e| anyhow!("{e}"))?;
    b.serial(serial).map_err(|e| anyhow!("{e}"))?;
    b.cert_type(CertType::User).map_err(|e| anyhow!("{e}"))?;
    b.key_id(key_id.clone()).map_err(|e| anyhow!("{e}"))?;
    for p in r.principals {
        b.valid_principal(p.clone()).map_err(|e| anyhow!("{e}"))?;
    }
    if !r.source_address.is_empty() {
        b.critical_option("source-address", r.source_address)
            .map_err(|e| anyhow!("{e}"))?;
    }
    if !r.force_command.is_empty() {
        b.critical_option("force-command", r.force_command)
            .map_err(|e| anyhow!("{e}"))?;
    }
    for ext in [
        "permit-pty",
        "permit-port-forwarding",
        "permit-agent-forwarding",
    ] {
        b.extension(ext, "").map_err(|e| anyhow!("{e}"))?;
    }
    b.comment(key_id.clone()).map_err(|e| anyhow!("{e}"))?;
    let cert = b.sign(&ca).map_err(|e| anyhow!("Signieren: {e}"))?;
    push_issued(
        &mut m,
        Issued {
            serial,
            kind: r.kind.to_string(),
            key_id,
            principals: r.principals.to_vec(),
            valid_after: cert.valid_after(),
            valid_before: cert.valid_before(),
            user: r.user.to_string(),
            fingerprint: fp(r.key),
            target: r.target.to_string(),
            public_key: r.public_key,
            revoked_at: None,
            revoked_by: String::new(),
        },
    );
    save(data_dir, &m)?;
    Ok(cert)
}

/// Wegwerf-Schlüssel + Zertifikat für einen Verbindungsaufbau aus AV Pilot.
/// Liefert (Zertifikat im OpenSSH-Format, privater Schlüssel im OpenSSH-Format).
pub fn ephemeral(
    data_dir: &Path,
    ctx: &ConnCtx,
    login: &str,
    target: &str,
) -> Result<(String, impl std::ops::Deref<Target = String>)> {
    let m = load(data_dir);
    if !m.exists() {
        bail!("Keine SSH-CA vorhanden – unter Schlüsselverwaltung → SSH-CA anlegen");
    }
    if m.settings.require_mfa && !ctx.mfa_ok {
        bail!(
            "SSH-Zertifikate gibt es nur für Konten mit zweitem Faktor (TOTP) oder OIDC-Anmeldung"
        );
    }
    if !ctx.grant.principals.iter().any(|p| p == login) {
        bail!(
            "Das SSH-Zertifikat von {} gilt nicht für das Gerätekonto „{login}“ (erlaubt: {}). \
             Ein Admin legt die Principals unter Schlüsselverwaltung → SSH-CA → Rollen fest.",
            ctx.user,
            if ctx.grant.principals.is_empty() {
                "keine".to_string()
            } else {
                ctx.grant.principals.join(", ")
            }
        );
    }
    let k = new_key()?;
    let principals = vec![login.to_string()];
    let cert = sign_user_cert(
        data_dir,
        UserCertReq {
            key: k.public_key().key_data(),
            user: &ctx.user,
            kind: "conn",
            principals: &principals,
            valid_secs: m.settings.conn_minutes as u64 * 60,
            source_address: "",
            force_command: &ctx.grant.force_command,
            target,
            public_key: String::new(),
        },
    )?;
    let line = cert.to_openssh().map_err(|e| anyhow!("{e}"))?;
    let pem = k
        .to_openssh(LineEnding::LF)
        .map_err(|e| anyhow!("Schlüssel: {e}"))?;
    Ok((line, pem))
}

/// Öffentlichen Schlüssel aus einer authorized_keys-/.pub-Zeile lesen.
pub fn parse_public(text: &str) -> Result<PublicKey> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .ok_or_else(|| anyhow!("Kein öffentlicher Schlüssel angegeben"))?;
    if line.contains("-cert-v01@openssh.com") {
        bail!("Bitte den öffentlichen Schlüssel angeben, nicht ein Zertifikat");
    }
    if line.contains("PRIVATE KEY") {
        bail!("Das ist ein privater Schlüssel – bitte nur den öffentlichen Teil (.pub) angeben");
    }
    let k = PublicKey::from_openssh(line)
        .map_err(|_| anyhow!("Kein gültiger öffentlicher SSH-Schlüssel"))?;
    match k.algorithm() {
        Algorithm::Ed25519 | Algorithm::Ecdsa { .. } => Ok(k),
        Algorithm::Rsa { .. } => {
            let bits = k.key_data().rsa().map(|r| r.key_size()).unwrap_or(0);
            if bits < 2048 {
                bail!("RSA-Schlüssel mit weniger als 2048 Bit werden nicht zertifiziert");
            }
            Ok(k)
        }
        a => bail!("Schlüsseltyp {a} wird nicht unterstützt"),
    }
}

/// Eigenes Benutzerzertifikat für den SSH-Client des Benutzers.
pub fn issue_user(
    data_dir: &Path,
    user: &str,
    grant: &Grant,
    public: &PublicKey,
    hours: u32,
) -> Result<Certificate> {
    let m = load(data_dir);
    let hours = hours.clamp(1, m.settings.user_hours.max(1));
    let mut plain = public.clone();
    plain.set_comment("");
    sign_user_cert(
        data_dir,
        UserCertReq {
            key: public.key_data(),
            user,
            kind: "user",
            principals: &grant.principals,
            valid_secs: hours as u64 * HOUR,
            source_address: &grant.source_address,
            force_command: &grant.force_command,
            target: "",
            public_key: plain.to_openssh().unwrap_or_default(),
        },
    )
}

/// Host-Schlüssel eines Geräts signieren. `names` = Principals (Adresse + weitere Namen).
pub fn sign_host(
    data_dir: &Path,
    conn: &Connection,
    key: &KeyData,
    names: &[String],
    user: &str,
) -> Result<Certificate> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if !m.exists() {
        bail!("Keine SSH-CA vorhanden");
    }
    if names.is_empty() {
        bail!("Keine Gerätenamen für das Host-Zertifikat");
    }
    let ca = ca_key(data_dir, HOST_CA)?;
    m.serial += 1;
    let serial = m.serial;
    let t = now_u();
    let key_id = format!("avpilot:host:{}:{serial}", conn.host);
    let mut b = Builder::new_with_random_nonce(
        &mut crate::rng::crypto_rng(),
        key.clone(),
        t.saturating_sub(BACKDATE),
        t + m.settings.host_days as u64 * DAY,
    )
    .map_err(|e| anyhow!("{e}"))?;
    b.serial(serial).map_err(|e| anyhow!("{e}"))?;
    b.cert_type(CertType::Host).map_err(|e| anyhow!("{e}"))?;
    b.key_id(key_id.clone()).map_err(|e| anyhow!("{e}"))?;
    for n in names {
        b.valid_principal(n.clone()).map_err(|e| anyhow!("{e}"))?;
    }
    b.comment(key_id.clone()).map_err(|e| anyhow!("{e}"))?;
    let cert = b.sign(&ca).map_err(|e| anyhow!("Signieren: {e}"))?;
    let fpr = fp(key);
    push_issued(
        &mut m,
        Issued {
            serial,
            kind: "host".into(),
            key_id,
            principals: names.to_vec(),
            valid_after: cert.valid_after(),
            valid_before: cert.valid_before(),
            user: user.to_string(),
            fingerprint: fpr.clone(),
            target: format!("{}:{}", conn.host, conn.port),
            public_key: String::new(),
            revoked_at: None,
            revoked_by: String::new(),
        },
    );
    m.hosts
        .retain(|h| !(h.host.eq_ignore_ascii_case(&conn.host) && h.port == conn.port));
    m.hosts.push(HostEntry {
        host: conn.host.clone(),
        port: conn.port,
        conn_id: conn.id.clone(),
        conn_name: conn.name.clone(),
        serial,
        fingerprint: fpr,
        principals: names.to_vec(),
        valid_before: cert.valid_before(),
        signed_at: now(),
        installed_at: None,
    });
    save(data_dir, &m)?;
    Ok(cert)
}

fn mark_installed(data_dir: &Path, serial: u64) {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    if let Some(h) = m.hosts.iter_mut().find(|h| h.serial == serial) {
        h.installed_at = Some(now());
        let _ = save(data_dir, &m);
    }
}

/// Eigenes Benutzerzertifikat sperren.
pub fn revoke(data_dir: &Path, serial: u64, by: &str) -> Result<Issued> {
    let _g = LOCK.lk();
    let mut m = load(data_dir);
    let i = m
        .issued
        .iter_mut()
        .find(|i| i.serial == serial)
        .ok_or_else(|| anyhow!("Zertifikat nicht gefunden"))?;
    if i.kind != "user" {
        bail!("Nur eigene Benutzerzertifikate lassen sich sperren (Verbindungszertifikate gelten nur Minuten)");
    }
    if i.revoked_at.is_some() {
        bail!("Zertifikat ist bereits gesperrt");
    }
    i.revoked_at = Some(now());
    i.revoked_by = by.to_string();
    let out = i.clone();
    save(data_dir, &m)?;
    Ok(out)
}

/// Sperrliste für `RevokedKeys`: ein öffentlicher Schlüssel je Zeile (gesperrte, noch gültige
/// Zertifikate). Eine leere Datei ist für sshd gültig.
pub fn revoked_keys(m: &Meta) -> String {
    let t = now_u();
    let mut out = String::from("# AV Pilot SSH-CA – gesperrte Schlüssel (RevokedKeys)\n");
    let mut seen: Vec<&str> = Vec::new();
    for i in m
        .issued
        .iter()
        .filter(|i| i.revoked_at.is_some() && i.valid_before > t && !i.public_key.is_empty())
    {
        if !seen.contains(&i.public_key.as_str()) {
            seen.push(&i.public_key);
            out.push_str(&i.public_key);
            out.push('\n');
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Host-Schlüssel prüfen (ssh_client::check_host_key)
// ---------------------------------------------------------------------------

/// Ergebnis der Prüfung eines vom Server gesendeten Host-Schlüssels.
#[derive(Debug)]
pub enum HostCheck {
    /// Gültiges Host-Zertifikat der eigenen Host-CA für diesen Namen
    Trusted,
    /// Zertifikat einer fremden CA (oder ungültig für diesen Namen): weiter mit TOFU auf dem
    /// enthaltenen Schlüssel (Bytes im SSH-Format, Algorithmus)
    Plain(Vec<u8>, Algorithm, Option<String>),
}

/// Host-Schlüssel (Blob vom Server) auswerten. `None` = kein Zertifikat.
pub fn check_host_blob(data_dir: &Path, blob: &[u8], host: &str) -> Option<HostCheck> {
    let cert = Certificate::from_bytes(blob).ok()?;
    let inner = cert.public_key().clone();
    let raw = PublicKey::from(inner.clone()).to_bytes().ok()?;
    let alg = inner.algorithm();
    let m = load(data_dir);
    let why = if !m.exists() {
        "keine eigene SSH-CA".to_string()
    } else {
        match host_cert_ok(&m, &cert, host) {
            Ok(()) => return Some(HostCheck::Trusted),
            Err(e) => e,
        }
    };
    Some(HostCheck::Plain(raw, alg, Some(why)))
}

fn host_cert_ok(m: &Meta, cert: &Certificate, host: &str) -> std::result::Result<(), String> {
    let ca = PublicKey::from_openssh(&m.host_ca_pub).map_err(|e| e.to_string())?;
    if cert.signature_key() != ca.key_data() {
        return Err("Host-Zertifikat einer fremden CA".into());
    }
    if cert.cert_type() != CertType::Host {
        return Err("kein Host-Zertifikat".into());
    }
    let ca_fp = ca.fingerprint(HashAlg::Sha256);
    cert.validate_at(now_u(), [&ca_fp])
        .map_err(|_| "Host-Zertifikat abgelaufen oder Signatur ungültig".to_string())?;
    let names = cert.valid_principals();
    if !names.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(host)) {
        return Err(format!("Host-Zertifikat gilt nicht für „{host}“"));
    }
    Ok(())
}

/// Strikter Modus: unbekannte Geräte nur mit Host-Zertifikat.
pub fn hosts_require_cert(data_dir: &Path) -> bool {
    let m = load(data_dir);
    m.exists() && m.settings.hosts_require_cert
}

// ---------------------------------------------------------------------------
// Einrichtung der Geräte (OpenSSH-Server)
// ---------------------------------------------------------------------------

/// Was das Einrichtungsskript auf dem Gerät erledigt.
pub struct SetupParts<'a> {
    pub user_ca: Option<&'a str>,
    /// (Host-Zertifikat, öffentlicher Host-Schlüssel ohne Kommentar)
    pub host_cert: Option<(&'a str, &'a str)>,
    pub revoked: Option<&'a str>,
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// POSIX-Shell-Skript für OpenSSH-Server (Linux). Läuft als root oder mit `sudo -n`, prüft die
/// neue Konfiguration mit `sshd -t` (sonst Rückkehr zur Sicherung) und lädt sshd neu.
pub fn setup_script(p: &SetupParts<'_>) -> String {
    let mut s = String::new();
    s.push_str(
        r#"#!/bin/sh
# AV Pilot – SSH-CA auf einem OpenSSH-Server einrichten (root oder sudo ohne Passwort nötig)
set -e
S=""; [ "$(id -u)" = 0 ] || S="sudo -n"
CFG=/etc/ssh/sshd_config
SSHD=$(command -v sshd || echo /usr/sbin/sshd)
[ -f "$CFG" ] || { echo "AVPILOT_ERR: $CFG fehlt (kein OpenSSH-Server?)"; exit 2; }
$S cp -p "$CFG" "$CFG.avpilot-bak"
# Direktive vor dem ersten Match-Block einfügen (danach würde sie nur dort gelten)
add_directive() {
  $S awk -v L="$1" 'BEGIN{d=0} !d && /^[ \t]*[Mm][Aa][Tt][Cc][Hh][ \t]/ {print L; d=1} {print} END{if(!d) print L}' "$CFG" | $S sh -c "cat > '$CFG.avpilot-neu'"
  $S sh -c "cat '$CFG.avpilot-neu' > '$CFG'"; $S rm -f "$CFG.avpilot-neu"
}
effective() { $S "$SSHD" -T 2>/dev/null | awk -v k="$1" 'tolower($1)==k {print $2; exit}'; }
"#,
    );
    if let Some(ca) = p.user_ca {
        s.push_str(&format!(
            r#"# 1) Benutzer-CA vertrauen (TrustedUserCAKeys)
CAKEY={}
F=$(effective trustedusercakeys)
if [ -z "$F" ] || [ "$F" = none ]; then
  F=/etc/ssh/avpilot_user_ca.pub
  printf '%s\n' "$CAKEY" | $S tee "$F" >/dev/null
  grep -qi '^[[:space:]]*TrustedUserCAKeys' "$CFG" || add_directive "TrustedUserCAKeys $F"
else
  $S grep -qF "$CAKEY" "$F" 2>/dev/null || printf '%s\n' "$CAKEY" | $S tee -a "$F" >/dev/null
fi
echo "Benutzer-CA: $F"
"#,
            sh_quote(ca)
        ));
    }
    if let Some((cert, key)) = p.host_cert {
        let b64 = key.split_whitespace().nth(1).unwrap_or("");
        s.push_str(&format!(
            r#"# 2) Host-Zertifikat (HostCertificate) zum passenden Host-Schlüssel
HB64={}
HCERT={}
K=""
for f in /etc/ssh/ssh_host_*_key.pub; do
  [ -f "$f" ] || continue
  [ "$(awk '{{print $2}}' "$f")" = "$HB64" ] && K="${{f%.pub}}" && break
done
[ -n "$K" ] || {{ echo "AVPILOT_ERR: Host-Schlüssel nicht unter /etc/ssh gefunden"; exit 3; }}
printf '%s\n' "$HCERT" | $S tee "$K-cert.pub" >/dev/null
$S chmod 644 "$K-cert.pub"
grep -qF "HostCertificate $K-cert.pub" "$CFG" || add_directive "HostCertificate $K-cert.pub"
echo "Host-Zertifikat: $K-cert.pub"
"#,
            sh_quote(b64),
            sh_quote(cert)
        ));
    }
    if let Some(list) = p.revoked {
        s.push_str(&format!(
            r#"# 3) Sperrliste (RevokedKeys)
R=$(effective revokedkeys)
if [ -z "$R" ] || [ "$R" = none ]; then R=/etc/ssh/avpilot_revoked_keys; fi
printf '%s' {} | $S tee "$R" >/dev/null
grep -qi '^[[:space:]]*RevokedKeys' "$CFG" || add_directive "RevokedKeys $R"
echo "Sperrliste: $R"
"#,
            sh_quote(list)
        ));
    }
    s.push_str(
        r#"# Prüfen, sonst zurück zur Sicherung
if ! $S "$SSHD" -t; then
  $S sh -c "cat '$CFG.avpilot-bak' > '$CFG'"
  echo "AVPILOT_ERR: sshd -t meldet einen Fehler – Konfiguration zurückgesetzt"; exit 4
fi
# sshd neu laden (bestehende Sitzungen bleiben)
if command -v systemctl >/dev/null 2>&1 && $S systemctl reload ssh 2>/dev/null; then :
elif command -v systemctl >/dev/null 2>&1 && $S systemctl reload sshd 2>/dev/null; then :
elif [ -f /var/run/sshd.pid ]; then $S kill -HUP "$(cat /var/run/sshd.pid)"
elif [ -f /run/sshd.pid ]; then $S kill -HUP "$(cat /run/sshd.pid)"
elif command -v service >/dev/null 2>&1; then $S service ssh reload || $S service sshd reload
else echo "Bitte sshd neu starten"; fi
echo AVPILOT_SETUP_OK
"#,
    );
    s
}

// ---------------------------------------------------------------------------
// Health / Status
// ---------------------------------------------------------------------------

/// Host-Zertifikate, die in 30 Tagen ablaufen (für die Selbstüberwachung „certs“).
pub fn expiring_hosts(data_dir: &Path) -> Vec<String> {
    let m = load(data_dir);
    let limit = now_u() + 30 * DAY;
    m.hosts
        .iter()
        .filter(|h| h.valid_before < limit)
        .map(|h| format!("{} ({})", h.conn_name, h.host))
        .collect()
}

fn issued_json(i: &Issued) -> serde_json::Value {
    json!({
        "serial": i.serial,
        "kind": i.kind,
        "key_id": i.key_id,
        "principals": i.principals,
        "valid_after": i.valid_after,
        "valid_before": i.valid_before,
        "user": i.user,
        "fingerprint": i.fingerprint,
        "target": i.target,
        "revoked_at": i.revoked_at,
        "revoked_by": i.revoked_by,
    })
}

fn status_json(
    state: &AppState,
    m: &Meta,
    admin: bool,
    username: Option<&str>,
) -> serde_json::Value {
    let fp_of = |line: &str| {
        PublicKey::from_openssh(line)
            .map(|k| k.fingerprint(HashAlg::Sha256).to_string())
            .unwrap_or_default()
    };
    let mut v = json!({
        "exists": m.exists(),
        "admin": admin,
        "max_hours": m.settings.user_hours,
        "require_mfa": m.settings.require_mfa,
    });
    if m.exists() {
        v["user_ca_pub"] = json!(m.user_ca_pub);
        v["host_ca_pub"] = json!(m.host_ca_pub);
        v["user_ca_fp"] = json!(fp_of(&m.user_ca_pub));
        v["host_ca_fp"] = json!(fp_of(&m.host_ca_pub));
        v["known_hosts"] = json!(format!("@cert-authority * {}", m.host_ca_pub));
        v["created_at"] = json!(m.created_at);
        v["origin"] = json!(m.origin);
    }
    if let Some(u) = username {
        let groups = state
            .auth
            .user_access(u)
            .map(|a| a.groups)
            .unwrap_or_default();
        let g = grant_for(&m.settings, u, &groups);
        v["me"] = json!({
            "user": u,
            "principals": g.principals,
            "source_address": g.source_address,
            "force_command": g.force_command,
            "mfa_ok": mfa_ok(state, u),
        });
        let t = now_u();
        let mine: Vec<serde_json::Value> = m
            .issued
            .iter()
            .rev()
            .filter(|i| i.kind == "user" && i.user.eq_ignore_ascii_case(u) && i.valid_before > t)
            .take(20)
            .map(issued_json)
            .collect();
        v["mine"] = json!(mine);
    }
    if admin {
        v["settings"] = serde_json::to_value(&m.settings).unwrap_or_default();
        let list: Vec<serde_json::Value> =
            m.issued.iter().rev().take(300).map(issued_json).collect();
        v["issued"] = json!(list);
        v["issued_total"] = json!(m.issued.len());
        v["hosts"] = serde_json::to_value(&m.hosts).unwrap_or_default();
    }
    v
}

// ---------------------------------------------------------------------------
// HTTP-API
// ---------------------------------------------------------------------------

fn ie(e: anyhow::Error) -> ApiError {
    ApiError::bad_request(format!("{e:#}"))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| ApiError::internal(anyhow!(e)))?
        .map_err(ie)
}

fn is_admin(state: &AppState, headers: &HeaderMap) -> bool {
    crate::api::require_admin_pub(state, headers).is_ok()
}

/// `GET /api/sshca`: Status (alle Angemeldeten; Liste und Einstellungen nur Admins).
pub async fn api_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    let au = crate::api::auth_user(&state, &headers);
    let m = load(&state.data_dir);
    Json(status_json(
        &state,
        &m,
        is_admin(&state, &headers),
        au.username.as_deref(),
    ))
}

#[derive(Deserialize, Default)]
pub struct CreateBody {
    #[serde(default)]
    pub import_user_key: String,
    #[serde(default)]
    pub import_host_key: String,
}

/// `POST /api/sshca`: SSH-CA anlegen oder importieren (Admin).
pub async fn api_create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<CreateBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let u2 = user.clone();
    let m = blocking(move || {
        let iu = Some(b.import_user_key.as_str()).filter(|s| !s.trim().is_empty());
        let ih = Some(b.import_host_key.as_str()).filter(|s| !s.trim().is_empty());
        create(&dd, &u2, iu, ih)
    })
    .await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "sshca.create",
        &format!(
            "{}; Benutzer-CA {}; Host-CA {}",
            if m.origin == "import" {
                "importiert"
            } else {
                "neu"
            },
            PublicKey::from_openssh(&m.user_ca_pub)
                .map(|k| k.fingerprint(HashAlg::Sha256).to_string())
                .unwrap_or_default(),
            PublicKey::from_openssh(&m.host_ca_pub)
                .map(|k| k.fingerprint(HashAlg::Sha256).to_string())
                .unwrap_or_default(),
        ),
    );
    Ok(Json(status_json(&state, &m, true, Some(&user))))
}

/// `DELETE /api/sshca`: SSH-CA löschen (Admin).
pub async fn api_delete(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    blocking(move || delete(&dd)).await?;
    crate::api::audit_pub(&state, &headers, "sshca.delete", "");
    let m = load(&state.data_dir);
    Ok(Json(status_json(&state, &m, true, Some(&user))))
}

/// `PUT /api/sshca/settings` (Admin).
pub async fn api_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<Settings>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let groups: Vec<String> = state.auth.list_groups().into_iter().map(|g| g.id).collect();
    let s = clean_settings(&b, &groups).map_err(ie)?;
    let dd = state.data_dir.clone();
    let s2 = s.clone();
    let m = blocking(move || set_settings(&dd, s2)).await?;
    let names: HashMap<String, String> = state
        .auth
        .list_groups()
        .into_iter()
        .map(|g| (g.id, g.name))
        .collect();
    let roles: Vec<String> = s
        .roles
        .iter()
        .map(|r| {
            format!(
                "{}={}",
                names
                    .get(&r.group)
                    .cloned()
                    .unwrap_or_else(|| r.group.clone()),
                r.principals.join("+")
            )
        })
        .collect();
    crate::api::audit_pub(
        &state,
        &headers,
        "sshca.settings",
        &format!(
            "eigene {} h, Verbindung {} min, Host {} d, Anmeldename {}, MFA {}, nur Zertifikat {}; Rollen: {}",
            s.user_hours,
            s.conn_minutes,
            s.host_days,
            if s.include_username { "ja" } else { "nein" },
            if s.require_mfa { "ja" } else { "nein" },
            if s.hosts_require_cert { "ja" } else { "nein" },
            if roles.is_empty() { "keine".to_string() } else { roles.join(", ") }
        ),
    );
    Ok(Json(status_json(&state, &m, true, Some(&user))))
}

#[derive(Deserialize)]
pub struct UserCertBody {
    /// Öffentlicher Schlüssel (authorized_keys-Zeile) …
    #[serde(default)]
    pub public_key: String,
    /// … oder ID eines eigenen Schlüssels aus der Schlüsselverwaltung
    #[serde(default)]
    pub key_id: String,
    #[serde(default)]
    pub hours: u32,
}

/// `POST /api/sshca/user-cert`: eigenes Benutzerzertifikat (alle Angemeldeten).
pub async fn api_user_cert(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<UserCertBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = crate::api::auth_user(&state, &headers);
    let Some(user) = au.username.clone() else {
        return Err(ApiError::bad_request(
            "SSH-Zertifikate gibt es nur für angemeldete Benutzerkonten",
        ));
    };
    let m = load(&state.data_dir);
    if !m.exists() {
        return Err(ApiError::bad_request("Keine SSH-CA vorhanden"));
    }
    if m.settings.require_mfa && !mfa_ok(&state, &user) {
        return Err(ApiError::forbidden("mfa_required"));
    }
    let (text, name) = if !b.key_id.is_empty() {
        let (line, name) = crate::api::usable_public_key(&state, &au, &b.key_id)?;
        (line, name)
    } else {
        (b.public_key.clone(), "id".to_string())
    };
    let public = parse_public(&text).map_err(ie)?;
    let grant = grant_for(&m.settings, &user, &au.groups);
    let hours = if b.hours == 0 {
        m.settings.user_hours
    } else {
        b.hours
    };
    let dd = state.data_dir.clone();
    let (u2, g2, p2) = (user.clone(), grant.clone(), public.clone());
    let cert = blocking(move || issue_user(&dd, &u2, &g2, &p2, hours)).await?;
    let line = cert
        .to_openssh()
        .map_err(|e| ApiError::internal(anyhow!(e)))?;
    crate::api::audit_pub(
        &state,
        &headers,
        "sshca.user_cert",
        &format!(
            "Serie {}; Principals {}; bis {}; Schlüssel {}",
            cert.serial(),
            grant.principals.join(","),
            cert.valid_before(),
            fp(public.key_data())
        ),
    );
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    Ok(Json(json!({
        "certificate": format!("{line}\n"),
        "filename": format!("{safe}-cert.pub"),
        "serial": cert.serial(),
        "principals": cert.valid_principals(),
        "valid_before": cert.valid_before(),
        "source_address": grant.source_address,
        "force_command": grant.force_command,
    })))
}

/// `POST /api/sshca/issued/{serial}/revoke` (Admin).
pub async fn api_revoke(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxPath(serial): AxPath<u64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let dd = state.data_dir.clone();
    let u2 = user.clone();
    let i = blocking(move || revoke(&dd, serial, &u2)).await?;
    crate::api::audit_pub(
        &state,
        &headers,
        "sshca.revoke",
        &format!(
            "Serie {}; {} ({})",
            i.serial,
            i.user,
            i.principals.join(",")
        ),
    );
    let m = load(&state.data_dir);
    Ok(Json(status_json(&state, &m, true, Some(&user))))
}

#[derive(Deserialize)]
pub struct SetupBody {
    pub conn_id: String,
    #[serde(default)]
    pub user_ca: bool,
    #[serde(default)]
    pub host_cert: bool,
    #[serde(default)]
    pub revoked: bool,
    /// Weitere Namen für das Host-Zertifikat (die Adresse der Verbindung ist immer dabei)
    #[serde(default)]
    pub names: Vec<String>,
    /// true = auf dem Gerät ausführen, false = nur Skript liefern
    #[serde(default)]
    pub run: bool,
}

fn clean_names(conn: &Connection, extra: &[String]) -> Result<Vec<String>> {
    let mut out = vec![conn.host.clone()];
    for n in extra.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if n.len() > 253
            || !n
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-_:*?".contains(c))
        {
            bail!("Ungültiger Gerätename „{n}“");
        }
        if !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            out.push(n.to_string());
        }
    }
    if out.len() > MAX_EXTRA_NAMES + 1 {
        bail!("Höchstens {MAX_EXTRA_NAMES} weitere Namen");
    }
    Ok(out)
}

/// `POST /api/sshca/setup` (Admin): Host-Schlüssel signieren und/oder Gerät einrichten.
/// Ohne `run` liefert die Antwort nur das Skript zum Selbst-Ausführen.
pub async fn api_setup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(b): Json<SetupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = crate::api::require_admin_pub(&state, &headers)?;
    let m = load(&state.data_dir);
    if !m.exists() {
        return Err(ApiError::bad_request("Keine SSH-CA vorhanden"));
    }
    if !b.user_ca && !b.host_cert && !b.revoked {
        return Err(ApiError::bad_request("Nichts ausgewählt"));
    }
    let conn = crate::api::visible_conn_for_use(&state, &headers, &b.conn_id)?;
    if conn.protocol != Protocol::Ssh {
        return Err(ApiError::bad_request("Nur für SSH-Verbindungen"));
    }
    let names = clean_names(&conn, &b.names).map_err(ie)?;
    let dd = state.data_dir.clone();
    let revoked = revoked_keys(&m);
    let user_ca = m.user_ca_pub.clone();
    let u2 = user.clone();
    let (want_user, want_host, want_rev, run) = (b.user_ca, b.host_cert, b.revoked, b.run);
    let res = blocking(move || {
        let mut host = None;
        if want_host {
            let key = crate::ssh_client::fetch_host_key(&conn, &dd)?;
            let cert = sign_host(&dd, &conn, &key, &names, &u2)?;
            let mut plain = PublicKey::from(key);
            plain.set_comment("");
            host = Some((
                cert.to_openssh().map_err(|e| anyhow!("{e}"))?,
                plain.to_openssh().map_err(|e| anyhow!("{e}"))?,
                cert.serial(),
                cert.valid_before(),
            ));
        }
        let script = setup_script(&SetupParts {
            user_ca: want_user.then_some(user_ca.as_str()),
            host_cert: host.as_ref().map(|(c, k, _, _)| (c.as_str(), k.as_str())),
            revoked: want_rev.then_some(revoked.as_str()),
        });
        let mut output = None;
        let mut ok = None;
        if run {
            let cmd = format!("sh <<'__AVPILOT_SETUP_END__'\n{script}\n__AVPILOT_SETUP_END__");
            let (out, status) = crate::ssh_client::run_command(&conn, &dd, &cmd)?;
            let good = status == 0 && out.contains("AVPILOT_SETUP_OK");
            if good {
                if let Some((_, _, serial, _)) = &host {
                    mark_installed(&dd, *serial);
                }
            }
            ok = Some(good);
            output = Some(out);
        }
        Ok((script, host, output, ok, conn))
    })
    .await?;
    let (script, host, output, ok, conn) = res;
    let parts: Vec<&str> = [
        (b.user_ca, "Benutzer-CA"),
        (b.host_cert, "Host-Zertifikat"),
        (b.revoked, "Sperrliste"),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .map(|(_, n)| *n)
    .collect();
    if host.is_some() {
        crate::api::audit_pub(
            &state,
            &headers,
            "sshca.host_sign",
            &format!(
                "{} ({}:{}); Serie {}",
                conn.name,
                conn.host,
                conn.port,
                host.as_ref().map(|h| h.2).unwrap_or(0)
            ),
        );
    }
    if let Some(good) = ok {
        crate::api::audit_pub(
            &state,
            &headers,
            "sshca.setup",
            &format!(
                "{} ({}:{}): {} – {}",
                conn.name,
                conn.host,
                conn.port,
                parts.join(", "),
                if good { "ok" } else { "Fehler" }
            ),
        );
    }
    Ok(Json(json!({
        "script": script,
        "host_certificate": host.as_ref().map(|h| h.0.clone()),
        "valid_before": host.as_ref().map(|h| h.3),
        "output": output,
        "ok": ok,
    })))
}

fn text(body: String, name: &str) -> Response {
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                "text/plain; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{name}\""),
            ),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ],
        body,
    )
        .into_response()
}

/// Öffentlich: `/ssh-ca/user_ca.pub`, `/ssh-ca/host_ca.pub`, `/ssh-ca/known_hosts`,
/// `/ssh-ca/revoked_keys` (nur öffentliche Schlüssel).
pub async fn public_file(
    State(state): State<Arc<AppState>>,
    AxPath(name): AxPath<String>,
) -> Response {
    let m = load(&state.data_dir);
    if !m.exists() {
        return (StatusCode::NOT_FOUND, "Keine SSH-CA").into_response();
    }
    match name.as_str() {
        "user_ca.pub" => text(format!("{}\n", m.user_ca_pub), &name),
        "host_ca.pub" => text(format!("{}\n", m.host_ca_pub), &name),
        "known_hosts" => text(format!("@cert-authority * {}\n", m.host_ca_pub), &name),
        "revoked_keys" => text(revoked_keys(&m), &name),
        _ => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("avp-sshca-{name}-{}-{}", std::process::id(), now()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn conn(host: &str) -> Connection {
        serde_json::from_value(json!({
            "id": "c1", "name": "Gerät", "host": host, "port": 22, "username": "admin"
        }))
        .unwrap()
    }

    #[test]
    fn grant_combines_roles() {
        let s = Settings {
            roles: vec![
                Role {
                    group: "g1".into(),
                    principals: vec!["admin".into(), "av".into()],
                    source_address: "10.0.0.0/8".into(),
                    force_command: String::new(),
                },
                Role {
                    group: "g2".into(),
                    principals: vec!["av".into(), "ops".into()],
                    source_address: "192.168.1.0/24".into(),
                    force_command: String::new(),
                },
                Role {
                    group: "g3".into(),
                    principals: vec!["view".into()],
                    source_address: String::new(),
                    force_command: "show status".into(),
                },
            ],
            ..Settings::default()
        };
        let g = grant_for(&s, "anna", &["g1".into(), "g2".into()]);
        assert_eq!(g.principals, vec!["anna", "admin", "av", "ops"]);
        assert_eq!(g.source_address, "10.0.0.0/8,192.168.1.0/24");
        assert!(g.force_command.is_empty());
        // eine Rolle ohne Einschränkung hebt die Quell-Adressen auf
        let g = grant_for(&s, "anna", &["g1".into(), "g3".into()]);
        assert!(g.source_address.is_empty());
        assert!(g.force_command.is_empty());
        let g = grant_for(&s, "bob", &["g3".into()]);
        assert_eq!(g.force_command, "show status");
        let s2 = Settings {
            include_username: false,
            ..Settings::default()
        };
        assert!(grant_for(&s2, "anna", &[]).principals.is_empty());
        // Anmeldename eines Systemkontos wird nicht automatisch zum Principal
        assert!(grant_for(&s, "root", &[]).principals.is_empty());
        assert!(grant_for(&s, "Root", &[]).principals.is_empty());
    }

    #[test]
    fn settings_validation() {
        let groups = vec!["g1".to_string()];
        let mut s = Settings::default();
        s.roles.push(Role {
            group: "g1".into(),
            principals: vec![" admin ".into(), "admin".into(), "".into()],
            source_address: "10.0.0.1, 10.1.0.0/16".into(),
            force_command: String::new(),
        });
        let c = clean_settings(&s, &groups).unwrap();
        assert_eq!(c.roles[0].principals, vec!["admin"]);
        assert_eq!(c.roles[0].source_address, "10.0.0.1,10.1.0.0/16");
        s.roles[0].principals = vec!["a b".into()];
        assert!(clean_settings(&s, &groups).is_err());
        s.roles[0].principals = vec!["ok".into()];
        s.roles[0].source_address = "10.0.0.0/33".into();
        assert!(clean_settings(&s, &groups).is_err());
        s.roles[0].source_address = String::new();
        s.roles[0].group = "fremd".into();
        assert!(clean_settings(&s, &groups).is_err());
        let bad = Settings {
            conn_minutes: 0,
            ..Settings::default()
        };
        assert!(clean_settings(&bad, &groups).is_err());
    }

    #[test]
    fn user_and_conn_certs_validate_against_ca() {
        let d = tmpdir("user");
        let m = create(&d, "admin", None, None).unwrap();
        assert!(m.exists());
        assert!(create(&d, "admin", None, None).is_err());
        let ca = PublicKey::from_openssh(&m.user_ca_pub).unwrap();
        let ca_fp = ca.fingerprint(HashAlg::Sha256);
        // Verbindungszertifikat
        let ctx = ConnCtx {
            user: "anna".into(),
            grant: Grant {
                principals: vec!["anna".into(), "admin".into()],
                ..Grant::default()
            },
            mfa_ok: false,
        };
        let (line, pem) = ephemeral(&d, &ctx, "admin", "Gerät").unwrap();
        let cert = Certificate::from_openssh(&line).unwrap();
        cert.validate([&ca_fp]).unwrap();
        assert_eq!(cert.cert_type(), CertType::User);
        assert_eq!(cert.valid_principals(), ["admin"]);
        assert!(cert.valid_before() - now_u() <= 5 * 60);
        let k = PrivateKey::from_openssh(pem.as_str()).unwrap();
        assert_eq!(k.public_key().key_data(), cert.public_key());
        // nicht erlaubtes Gerätekonto
        assert!(ephemeral(&d, &ctx, "root", "Gerät").is_err());
        // MFA verlangt
        let mut s = load(&d).settings;
        s.require_mfa = true;
        set_settings(&d, s).unwrap();
        assert!(ephemeral(&d, &ctx, "admin", "Gerät").is_err());
        // eigenes Zertifikat mit Quell-Adresse, Höchstdauer gekappt
        let user_key = new_key().unwrap();
        let g = Grant {
            principals: vec!["anna".into()],
            source_address: "10.0.0.0/8".into(),
            force_command: String::new(),
        };
        let c = issue_user(&d, "anna", &g, user_key.public_key(), 100).unwrap();
        c.validate([&ca_fp]).unwrap();
        assert!(c.valid_before() - now_u() <= 8 * HOUR);
        assert_eq!(
            c.critical_options()
                .get("source-address")
                .map(String::as_str),
            Some("10.0.0.0/8")
        );
        // sperren → Sperrliste
        let m = load(&d);
        assert_eq!(m.issued.len(), 2);
        assert!(revoke(&d, m.issued[0].serial, "admin").is_err()); // conn
        revoke(&d, c.serial(), "admin").unwrap();
        let list = revoked_keys(&load(&d));
        assert!(list.contains(
            &user_key
                .public_key()
                .to_openssh()
                .unwrap()
                .split_whitespace()
                .nth(1)
                .unwrap()
                .to_string()
        ));
        delete(&d).unwrap();
        assert!(!load(&d).exists());
        assert!(load(&d).settings.require_mfa);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn host_cert_is_trusted_only_for_own_ca_and_name() {
        let d = tmpdir("host");
        create(&d, "admin", None, None).unwrap();
        let hk = new_key().unwrap();
        let c = conn("10.0.0.5");
        let names = clean_names(&c, &["nvx-1.local".into()]).unwrap();
        let cert = sign_host(&d, &c, hk.public_key().key_data(), &names, "admin").unwrap();
        let blob = cert.to_bytes().unwrap();
        assert!(matches!(
            check_host_blob(&d, &blob, "10.0.0.5"),
            Some(HostCheck::Trusted)
        ));
        assert!(matches!(
            check_host_blob(&d, &blob, "nvx-1.local"),
            Some(HostCheck::Trusted)
        ));
        match check_host_blob(&d, &blob, "10.0.0.6") {
            Some(HostCheck::Plain(raw, alg, Some(_))) => {
                assert_eq!(alg, Algorithm::Ed25519);
                assert_eq!(raw, hk.public_key().to_bytes().unwrap());
            }
            o => panic!("erwartet Plain, bekommen {o:?}"),
        }
        // kein Zertifikat → None
        assert!(check_host_blob(&d, &hk.public_key().to_bytes().unwrap(), "10.0.0.5").is_none());
        // fremde CA
        let d2 = tmpdir("host2");
        create(&d2, "admin", None, None).unwrap();
        assert!(matches!(
            check_host_blob(&d2, &blob, "10.0.0.5"),
            Some(HostCheck::Plain(..))
        ));
        assert_eq!(load(&d).hosts.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    #[test]
    fn import_and_public_key_parsing() {
        let d = tmpdir("imp");
        let u = new_key().unwrap().to_openssh(LineEnding::LF).unwrap();
        let h = new_key().unwrap().to_openssh(LineEnding::LF).unwrap();
        assert!(create(&d, "admin", Some(&u), None).is_err());
        assert!(create(&d, "admin", Some(&u), Some(&u)).is_err());
        let m = create(&d, "admin", Some(&u), Some(&h)).unwrap();
        assert_eq!(m.origin, "import");
        let k = new_key().unwrap();
        let line = k.public_key().to_openssh().unwrap();
        assert!(parse_public(&format!("# Kommentar\n{line}\n")).is_ok());
        assert!(parse_public(&u).is_err());
        assert!(parse_public("ssh-ed25519 AAAA kaputt").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn setup_script_contains_requested_parts() {
        let s = setup_script(&SetupParts {
            user_ca: Some("ssh-ed25519 AAAAC3 avpilot-user-ca"),
            host_cert: None,
            revoked: Some("# leer\n"),
        });
        assert!(s.contains("TrustedUserCAKeys"));
        assert!(s.contains("RevokedKeys"));
        assert!(!s.contains("HostCertificate $K"));
        assert!(s.contains("\"$SSHD\" -t"));
        assert!(s.ends_with("echo AVPILOT_SETUP_OK\n"));
        assert_eq!(sh_quote("a'b"), "'a'\\''b'");
    }
}
