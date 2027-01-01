//! Benutzer- und Gruppenverwaltung, Login (Passwort/TOTP) und Sessions.
//!
//! - Ohne Benutzer: offener Zugriff (Erstbetrieb)
//! - Benutzer mit Passwort und/oder TOTP-Secret; beide gesetzt = klassische 2FA,
//!   nur TOTP gesetzt = Einmalcode als Passwort-Alternative
//! - Benutzergruppen mit Admin-Flag: nur Admins verwalten Benutzer/Gruppen
//! - Persistenz: data/auth.json (0600); Migration aus dem alten Einzel-Passwort-Format

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use hmac::{digest::KeyInit, Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;

use crate::models::{new_id, now_epoch};

/// Höchstdauer einer Sitzung (Standard, Einstellung SESSION_MAX_DAYS).
const SESSION_MAX_DAYS_DEFAULT: i64 = 7;
/// Leerlauf bis zum Abmelden (Standard, Einstellung SESSION_IDLE_HOURS; 0 = aus).
const SESSION_IDLE_HOURS_DEFAULT: i64 = 8;
/// „Zuletzt genutzt“ wird höchstens so oft aktualisiert (Sekunden).
const SESSION_TOUCH_SECS: i64 = 60;
/// Präfix der gespeicherten Sitzungsschlüssel: in auth.json steht nur der
/// SHA-256 des Tokens, nie das Token selbst (Audit N4).
const SESSION_KEY_PREFIX: &str = "sha256:";
const TOTP_STEP_SECS: u64 = 30;
/// Passwort-Hashes (OWASP-Empfehlung für PBKDF2-HMAC-SHA256). Ältere Hashes mit weniger
/// Runden werden bei der nächsten erfolgreichen Anmeldung neu berechnet. Der
/// Tresor-Schlüssel hat eigene Runden (vault::KDF_ITER, Umschlüsselung beim Login).
const PASSWORD_ITERATIONS: u32 = 600_000;
const TOTP_PENDING_TTL_SECS: i64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_secret: Option<String>,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: i64,
    /// Authentifizierung via LDAP/Active Directory (kein lokales Passwort)
    #[serde(default)]
    pub ldap: bool,
    /// Stabiles Vault-Geheimnis für externe Benutzer ohne lokales Passwort
    /// (OIDC/SSO): wird bei der Provisionierung zufällig erzeugt und erlaubt
    /// eine über Logins hinweg stabile Schlüsselableitung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault_secret: Option<String>,
    /// Passwort muss beim nächsten Login geändert werden (z. B. Standardpasswort).
    /// Bis dahin sind nur die Endpunkte aus `allowed_while_password_change_required`
    /// erreichbar.
    #[serde(default, skip_serializing_if = "is_false")]
    pub must_change_password: bool,
    /// OIDC-Identität "<issuer>|<sub>": bindet ein Konto fest an genau ein
    /// IdP-Konto (Benutzernamen-Claims sind änderbar und kein Identitätsmerkmal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oidc_subject: Option<String>,
    /// Persönliche Oberflächen-Einstellungen (Sprache, Farbschema). Liegen am
    /// Konto, damit sie in jedem Browser gelten.
    #[serde(default, skip_serializing_if = "UiPrefs::is_empty")]
    pub ui: UiPrefs,
}

/// Persönliche Oberflächen-Einstellungen eines Benutzers. `None` = keine feste
/// Vorgabe (Sprache des Browsers bzw. Farbschema des Betriebssystems).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiPrefs {
    /// "de", "en" oder "fr"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// "light", "dark" oder "auto"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Widgets der Statusanzeige (Reihenfolge, Breite); None = Standardanzeige
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_widgets: Option<Vec<crate::statuswidgets::WidgetPref>>,
    /// Barrierefreiheits-Modus (hohe Kontraste, Terminal für Screenreader …);
    /// None = aus
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a11y: Option<bool>,
}

impl UiPrefs {
    pub fn is_empty(&self) -> bool {
        self.lang.is_none()
            && self.theme.is_none()
            && self.status_widgets.is_none()
            && self.a11y.is_none()
    }
}

/// Erlaubte Sprachen der Oberfläche (leer/None = Browsersprache). Enthält auch
/// Sprachen, die static/i18n.js erst später bekommt; die Oberfläche bietet nur an,
/// was i18n.js kennt.
pub const UI_LANGS: &[&str] = &[
    "de", "en", "fr", "it", "pl", "es", "cs", "da", "sv", "fi", "nl",
];
/// Erlaubte Farbschemata ("auto" = Vorgabe des Betriebssystems).
pub const UI_THEMES: &[&str] = &["auto", "light", "dark"];

/// OIDC-Konto aus Versionen vor 1.27.9 (noch ohne Subject-Bindung): extern,
/// ohne lokales Passwort und mit stabilem Vault-Geheimnis. Nur solche Konten
/// dürfen beim ersten OIDC-Login einmalig an ein Subject gebunden werden.
fn is_unbound_legacy_oidc(u: &User) -> bool {
    u.oidc_subject.is_none() && u.ldap && u.password_hash.is_none() && u.vault_secret.is_some()
}

/// Standardpasswort des automatisch angelegten Admin-Benutzers.
pub const DEFAULT_ADMIN_PASSWORD: &str = "password";

fn is_false(b: &bool) -> bool {
    !*b
}

/// Endpunkte, die erreichbar bleiben, solange ein Passwortwechsel aussteht:
/// Status abfragen, Passwort ändern, abmelden.
pub fn allowed_while_password_change_required(path: &str) -> bool {
    matches!(
        path,
        "/api/auth/status"
            | "/api/auth/login"
            | "/api/auth/logout"
            | "/api/auth/password"
            | "/api/auth/prefs"
    )
}

/// LDAP-/Active-Directory-Anbindung (auch Entra ID via Secure LDAP).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LdapConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub server: String,
    #[serde(default = "default_ldap_port")]
    pub port: u16,
    /// LDAPS (636) statt Klartext/389
    #[serde(default)]
    pub ldaps: bool,
    /// z. B. "DOMAIN\\{username}" oder "cn={username},ou=users,dc=firma,dc=de"
    #[serde(default)]
    pub bind_dn_template: String,
    #[serde(default)]
    pub base_dn: String,
    /// z. B. "(sAMAccountName={username})" oder "(uid={username})"
    #[serde(default = "default_user_filter")]
    pub user_filter: String,
    /// Optional: Dienstkonto für die Gruppensuche (sonst Bind des Benutzers)
    #[serde(default)]
    pub service_dn: String,
    #[serde(default)]
    pub service_password: String,
    /// Gruppen, die jeder LDAP-Benutzer erhält (lokale Gruppen-IDs)
    #[serde(default)]
    pub default_groups: Vec<String>,
    /// ALTE Zuordnungen (bis v1.72): LDAP-Gruppen-DN als Teilstring → lokale Gruppen-ID.
    /// Bleiben wirksam, können aber nicht mehr neu angelegt werden (siehe
    /// `sanitize_mappings`); die Oberfläche markiert sie als unsicher.
    #[serde(default)]
    pub group_mapping: Vec<(String, String)>,
    /// Zuordnungen mit genauem Vergleich: vollständiger DN oder Gruppenname (erster
    /// Namensteil des DN), Groß-/Kleinschreibung egal → lokale Gruppen-ID
    #[serde(default)]
    pub group_mapping_exact: Vec<(String, String)>,
    /// Unbekannte LDAP-Benutzer automatisch anlegen
    #[serde(default = "default_true")]
    pub auto_provision: bool,
    /// StartTLS auf dem Klartext-Port (389) statt LDAPS
    #[serde(default)]
    pub starttls: bool,
    /// Eigene Zertifizierungsstelle(n) des LDAP-Servers (PEM); leer = Systemspeicher
    #[serde(default)]
    pub ca_pem: String,
}

/// Liste von Zuordnungen (Suchtext der externen Gruppe, lokale Gruppen-ID)
pub(crate) type GroupMappings = Vec<(String, String)>;

/// Zuordnungslisten vor dem Speichern bereinigen. Einträge ohne Suchtext oder ohne
/// Gruppe entfallen (ein leerer Suchtext passte früher auf JEDE Gruppe). Teilstring-
/// Einträge bleiben nur erhalten, wenn es sie schon gab; alles Neue wird genau verglichen.
pub(crate) fn sanitize_mappings(
    stored_legacy: &[(String, String)],
    legacy_in: Vec<(String, String)>,
    exact_in: Vec<(String, String)>,
) -> (GroupMappings, GroupMappings) {
    let clean = |list: Vec<(String, String)>| {
        list.into_iter()
            .map(|(n, g)| (n.trim().to_string(), g.trim().to_string()))
            .filter(|(n, g)| !n.is_empty() && !g.is_empty())
            .collect::<Vec<_>>()
    };
    let mut legacy: Vec<(String, String)> = Vec::new();
    let mut exact: Vec<(String, String)> = Vec::new();
    for e in clean(exact_in) {
        if !exact.contains(&e) {
            exact.push(e);
        }
    }
    for e in clean(legacy_in) {
        let known = stored_legacy
            .iter()
            .any(|(n, g)| n.trim() == e.0 && g.trim() == e.1);
        let list = if known { &mut legacy } else { &mut exact };
        if !list.contains(&e) {
            list.push(e);
        }
    }
    (legacy, exact)
}

/// DN in Vergleichsform: Kleinbuchstaben, ohne Leerzeichen um "," und "=".
fn dn_norm(dn: &str) -> String {
    dn_parts(dn)
        .iter()
        .map(|rdn| match rdn.split_once('=') {
            Some((k, v)) => format!("{}={}", k.trim(), v.trim()),
            None => rdn.trim().to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
        .to_lowercase()
}

/// DN an nicht maskierten Kommas teilen.
fn dn_parts(dn: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut esc = false;
    for c in dn.chars() {
        if esc {
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == ',' {
            parts.push(String::new());
            continue;
        }
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts
}

/// Genauer Vergleich einer LDAP-Zuordnung: vollständiger DN oder Gruppenname
/// (Wert des ersten Namensteils, z. B. "AV-Admins" bei "CN=AV-Admins,OU=…").
pub(crate) fn ldap_group_matches(entry: &str, member_of_dn: &str) -> bool {
    let entry = entry.trim();
    if entry.is_empty() {
        return false;
    }
    if dn_norm(entry) == dn_norm(member_of_dn) {
        return true;
    }
    dn_parts(member_of_dn)
        .first()
        .and_then(|rdn| rdn.split_once('='))
        .is_some_and(|(_, v)| v.trim().to_lowercase() == entry.to_lowercase())
}

/// Genauer Vergleich einer OIDC-Zuordnung: ganzer Gruppenwert, Groß-/Kleinschreibung egal.
pub(crate) fn oidc_group_matches(entry: &str, claim_group: &str) -> bool {
    let entry = entry.trim();
    !entry.is_empty() && entry.to_lowercase() == claim_group.trim().to_lowercase()
}

/// Lokale Gruppen eines extern angemeldeten Benutzers bestimmen.
fn resolve_external_groups(
    local_groups: &[UserGroup],
    default_groups: &[String],
    legacy: &[(String, String)],
    exact: &[(String, String)],
    memberships: &[String],
    exact_match: fn(&str, &str) -> bool,
    source: &str,
) -> Vec<String> {
    let exists = |gid: &String| local_groups.iter().any(|g| &g.id == gid);
    let mut groups: Vec<String> = Vec::new();
    for gid in default_groups {
        if exists(gid) && !groups.contains(gid) {
            groups.push(gid.clone());
        }
    }
    for (entry, gid) in exact {
        if exists(gid) && !groups.contains(gid) && memberships.iter().any(|m| exact_match(entry, m))
        {
            groups.push(gid.clone());
        }
    }
    for (entry, gid) in legacy {
        let needle = entry.trim().to_lowercase();
        // leerer Suchtext passte früher auf alles: nie mehr auswerten
        if needle.is_empty() || !exists(gid) || groups.contains(gid) {
            continue;
        }
        if let Some(hit) = memberships
            .iter()
            .find(|m| m.to_lowercase().contains(&needle))
        {
            if !exact_match(entry, hit) {
                tracing::warn!(
                    "{source}: alte Teilstring-Zuordnung \"{entry}\" trifft auf \"{hit}\" \
                     (nur als Teil des Namens). Bitte in den Einstellungen auf genauen Vergleich umstellen."
                );
            }
            groups.push(gid.clone());
        }
    }
    groups
}

fn default_ldap_port() -> u16 {
    389
}
fn default_user_filter() -> String {
    "(sAMAccountName={username})".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub admin: bool,
    /// Mitglieder dürfen Alarme quittieren (ohne Admin-Rechte, seit v1.62)
    #[serde(default)]
    pub ack_alerts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub username: String,
    /// Ablauf (Anmeldung + SESSION_MAX_DAYS)
    pub exp: i64,
    /// Letzte Nutzung (für das Leerlauf-Timeout; 0 = unbekannt/Altformat)
    #[serde(default)]
    pub last_seen: i64,
}

/// Sitzungsdauer aus den Einstellungen: (Höchstdauer, Leerlauf; 0 = kein Leerlauf-Timeout).
fn session_limits() -> (i64, i64) {
    let num = |k: &str, d: i64| {
        crate::appcfg::var(k)
            .ok()
            .and_then(|v| v.trim().parse::<i64>().ok())
            .filter(|v| *v >= 0)
            .unwrap_or(d)
    };
    let max_days = num("SESSION_MAX_DAYS", SESSION_MAX_DAYS_DEFAULT).clamp(1, 90);
    let idle_h = num("SESSION_IDLE_HOURS", SESSION_IDLE_HOURS_DEFAULT).min(720);
    (max_days * 86_400, idle_h * 3_600)
}

/// Vergleichs-Hash für unbekannte/gesperrte Benutzer: dieselbe PBKDF2-Arbeit wie
/// eine echte Prüfung, damit die Antwortzeit keine Benutzernamen verrät (N5).
fn dummy_password_check(password: Option<&str>) {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let h = DUMMY.get_or_init(|| hash_password("av-pilot-dummy"));
    let _ = verify_password(password.unwrap_or(""), h);
}

/// Schlüssel einer Sitzung in auth.json und im RAM: SHA-256 des Tokens.
pub fn session_key(token: &str) -> String {
    use sha2::Digest;
    format!(
        "{SESSION_KEY_PREFIX}{}",
        hex_encode(&Sha256::digest(token.as_bytes()))
    )
}

/// Ist die Sitzung (noch) gültig? Ablauf und Leerlauf.
fn session_valid(s: &Session, now: i64, idle: i64) -> bool {
    s.exp > now && (idle == 0 || s.last_seen == 0 || now - s.last_seen <= idle)
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct AuthFile {
    #[serde(default)]
    users: Vec<User>,
    #[serde(default)]
    groups: Vec<UserGroup>,
    #[serde(default)]
    sessions: HashMap<String, Session>,
    #[serde(default)]
    ldap: Option<LdapConfig>,
    #[serde(default)]
    oidc: Option<OidcConfig>,
}

/// OpenID-Connect-Konfiguration (SSO via Keycloak, Authentik, Entra ID …).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OidcConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub client_id: String,
    /// Optional: leer = Public Client (nur PKCE, kein Secret nötig)
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default = "default_oidc_scopes")]
    pub scopes: String,
    #[serde(default = "default_oidc_group_claim")]
    pub group_claim: String,
    #[serde(default)]
    pub auto_provision: bool,
    #[serde(default)]
    pub default_groups: Vec<String>,
    /// ALTE Zuordnungen (bis v1.72): Teilstring eines Gruppenwerts → lokale Gruppen-ID.
    /// Bleiben wirksam, können aber nicht mehr neu angelegt werden.
    #[serde(default)]
    pub group_mapping: Vec<(String, String)>,
    /// Zuordnungen mit genauem Vergleich (ganzer Gruppenwert) → lokale Gruppen-ID
    #[serde(default)]
    pub group_mapping_exact: Vec<(String, String)>,
}

fn default_oidc_scopes() -> String {
    "openid profile email".to_string()
}

fn default_oidc_group_claim() -> String {
    "groups".to_string()
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub username: Option<String>,
    pub is_admin: bool,
    pub groups: Vec<String>,
    /// Passwortwechsel ausstehend → nur eingeschränkter Zugriff
    pub must_change_password: bool,
}

pub struct Auth {
    path: PathBuf,
    file: RwLock<AuthFile>,
    /// Ausstehende TOTP-Setups: username -> (secret, gültig_bis)
    pending_totp: Mutex<HashMap<String, (String, i64)>>,
    /// Login-Bremse: username -> (Fehlversuche, gesperrt_bis)
    login_fails: Mutex<HashMap<String, (u32, i64)>>,
    /// Login-Bremse pro Client-IP: ip -> (Fehlversuche, gesperrt_bis)
    login_fails_ip: Mutex<HashMap<String, (u32, i64)>>,
    /// Einmal-Tickets für WebSocket-URLs: ticket -> (Session-Token, gültig_bis)
    ws_tickets: Mutex<HashMap<String, (String, i64)>>,
    /// Vault-Schlüssel NUR im RAM: Session-Token -> abgeleiteter Schlüssel
    vault_keys: Mutex<HashMap<String, [u8; 32]>>,
}

const LOGIN_MAX_FAILS: u32 = 10;
const LOGIN_LOCK_SECS: i64 = 60;
/// Obergrenze der gemerkten Fehlversuchs-Einträge (Benutzer + Adresse).
const LOGIN_FAILS_MAX_ENTRIES: usize = 10_000;
/// IP-Bremse: mehr Fehlversuche als pro Benutzername (NAT/Proxy-tauglich).
const LOGIN_IP_MAX_FAILS: u32 = 20;
/// Einmal-WS-Tickets: 60 s gültig, nach dem Konsumieren ungültig.
const WS_TICKET_SECS: i64 = 60;

impl Auth {
    pub fn load(data_dir: &Path) -> std::io::Result<Self> {
        let path = data_dir.join("auth.json");
        // Kaputte auth.json: beiseitelegen, Sicherung versuchen, sonst NICHT starten.
        // Mit leerer Benutzerliste würde sonst admin/password angelegt und die Datei
        // mit allen Benutzern, Gruppen und TOTP-Geheimnissen überschrieben.
        let mut file = match crate::fsutil::load_json(&path, Self::parse_and_migrate) {
            Ok(crate::fsutil::Loaded::Ok(f)) => f,
            Ok(crate::fsutil::Loaded::Missing) => AuthFile::default(),
            Err(e) => {
                return Err(std::io::Error::new(
                    e.kind(),
                    format!(
                        "Benutzerdatenbank nicht ladbar: {e}. Start abgebrochen, damit kein Standardkonto admin/password entsteht. \
                         Eine gültige auth.json (z. B. aus einem Archiv) zurücklegen."
                    ),
                ))
            }
        };
        // Legacy: AVPILOT_TOKEN (früher SSHPILOT_TOKEN) als Passwort des Admin-Benutzers
        if file.users.is_empty() {
            if let Some(tok) = initial_token_env() {
                let tok = tok.trim();
                if !tok.is_empty() {
                    let gid = new_id();
                    file.groups.push(UserGroup {
                        id: gid.clone(),
                        name: "Administratoren".to_string(),
                        admin: true,
                        ack_alerts: false,
                    });
                    file.users.push(User {
                        id: new_id(),
                        username: "admin".to_string(),
                        password_hash: Some(hash_password(tok)),
                        totp_secret: None,
                        groups: vec![gid],
                        enabled: true,
                        created_at: now_epoch(),
                        ldap: false,
                        vault_secret: None,
                        must_change_password: false,
                        oidc_subject: None,
                        ui: UiPrefs::default(),
                    });
                }
            }
        }
        // Standardnutzer admin/password erzwingen: OHNE Login ist die App gesperrt.
        if file.users.is_empty() {
            let gid = new_id();
            file.groups.push(UserGroup {
                id: gid.clone(),
                name: "Administratoren".to_string(),
                admin: true,
                ack_alerts: false,
            });
            file.users.push(User {
                id: new_id(),
                username: "admin".to_string(),
                password_hash: Some(hash_password(DEFAULT_ADMIN_PASSWORD)),
                totp_secret: None,
                groups: vec![gid],
                enabled: true,
                created_at: now_epoch(),
                ldap: false,
                vault_secret: None,
                must_change_password: true,
                oidc_subject: None,
                ui: UiPrefs::default(),
            });
            tracing::warn!(
                "Standardnutzer 'admin' mit Standardpasswort 'password' angelegt – \
                 Passwortwechsel beim ersten Login erzwungen"
            );
        }
        // Bestehende Installationen: wer noch das Standardpasswort nutzt, muss es ändern.
        Self::flag_default_passwords(&mut file);
        let now = now_epoch();
        file.sessions.retain(|_, s| s.exp > now);
        // Sitzungen aus Versionen bis 1.71 (Token im Klartext) auf SHA-256 umstellen;
        // Höchstdauer gilt ab jetzt auch für sie. Leerlauf zählt ab dem Start neu.
        let (max_secs, _) = session_limits();
        file.sessions = std::mem::take(&mut file.sessions)
            .into_iter()
            .map(|(k, mut s)| {
                s.exp = s.exp.min(now + max_secs);
                s.last_seen = now;
                if k.starts_with(SESSION_KEY_PREFIX) {
                    (k, s)
                } else {
                    (session_key(&k), s)
                }
            })
            .collect();
        // Tresordateien aus dem alten Namensschema (Audit N2)
        let names: Vec<String> = file.users.iter().map(|u| u.username.clone()).collect();
        crate::vault::migrate_file_names(path.parent().unwrap_or(Path::new(".")), &names);
        let auth = Self {
            path,
            file: RwLock::new(file),
            pending_totp: Mutex::new(HashMap::new()),
            login_fails: Mutex::new(HashMap::new()),
            login_fails_ip: Mutex::new(HashMap::new()),
            ws_tickets: Mutex::new(HashMap::new()),
            vault_keys: Mutex::new(HashMap::new()),
        };
        auth.persist();
        Ok(auth)
    }

    pub fn data_dir(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    // -----------------------------------------------------------------------
    // Vault-Schlüsselverwaltung (nur RAM)
    // -----------------------------------------------------------------------

    /// Leitet den Vault-Schlüssel eines Benutzers ab (Passwort; TOTP-only: Secret),
    /// mit den Runden, die im Tresor vermerkt sind.
    fn derive_vault_key(&self, username: &str, password: Option<&str>) -> Option<[u8; 32]> {
        let iter = {
            let file = self.file.rd();
            let user = file
                .users
                .iter()
                .find(|u| u.username.eq_ignore_ascii_case(username))?;
            crate::vault::kdf_iter(self.data_dir(), &user.username)
        };
        self.derive_vault_key_iter(username, password, iter)
    }

    /// Wie [`Self::derive_vault_key`]; ist der Tresor noch mit weniger Runden
    /// verschlüsselt (bis v1.71: 100 000), wird er gleich auf
    /// [`crate::vault::KDF_ITER`] umgeschlüsselt. Nur nach erfolgreicher Anmeldung
    /// bzw. Entsperrung aufrufen.
    fn vault_key_upgraded(&self, username: &str, password: Option<&str>) -> Option<[u8; 32]> {
        let (canon, iter) = {
            let file = self.file.rd();
            let user = file
                .users
                .iter()
                .find(|u| u.username.eq_ignore_ascii_case(username))?;
            (
                user.username.clone(),
                crate::vault::kdf_iter(self.data_dir(), &user.username),
            )
        };
        let key = self.derive_vault_key_iter(&canon, password, iter)?;
        if iter >= crate::vault::KDF_ITER {
            return Some(key);
        }
        let new_key = self.derive_vault_key_iter(&canon, password, crate::vault::KDF_ITER)?;
        match crate::vault::rekey(
            self.data_dir(),
            &canon,
            &key,
            &new_key,
            crate::vault::KDF_ITER,
            false,
        ) {
            Ok(n) => {
                tracing::info!(
                    "Tresor von {canon} auf {} PBKDF2-Runden umgeschlüsselt ({n} Einträge)",
                    crate::vault::KDF_ITER
                );
                // Andere offene Sitzungen dieses Benutzers nutzen ab jetzt den neuen Schlüssel
                let mut keys = self.vault_keys.lk();
                for v in keys.values_mut() {
                    if *v == key {
                        *v = new_key;
                    }
                }
                Some(new_key)
            }
            Err(e) => {
                tracing::warn!("Tresor von {canon} nicht umgeschlüsselt: {e}");
                Some(key)
            }
        }
    }

    fn derive_vault_key_iter(
        &self,
        username: &str,
        password: Option<&str>,
        iter: u32,
    ) -> Option<[u8; 32]> {
        // Nur kopieren, dann die Sperre freigeben: PBKDF2 (600 000 Runden) dauert auf
        // schwacher Hardware Sekunden und hielte sonst jede Anmeldeprüfung auf, sobald ein
        // Schreiber (z. B. Sitzungs-Update) wartet.
        let (name, secret) = {
            let file = self.file.rd();
            let user = file
                .users
                .iter()
                .find(|u| u.username.eq_ignore_ascii_case(username))?;
            // TOTP-only-Benutzer: Ableitung aus dem TOTP-Secret; externe
            // Benutzer (OIDC): aus dem stabilen vault_secret
            let secret = user.totp_secret.clone().or(user.vault_secret.clone());
            (user.username.clone(), secret)
        };
        let salt = crate::vault::salt(self.data_dir(), &name);
        match password {
            Some(pw) => Some(pbkdf2_sha256(pw.as_bytes(), &salt, iter)),
            None => secret.map(|s| pbkdf2_sha256(s.as_bytes(), &salt, iter)),
        }
    }

    pub fn vault_key_for(&self, token: &str) -> Option<[u8; 32]> {
        self.vault_keys.lk().get(&session_key(token)).copied()
    }

    /// Vault nach Login entsperren (Passwort neu eingeben).
    pub fn unlock_vault(&self, token: &str, password: &str) -> Result<(), &'static str> {
        let username = self.session_username(token).ok_or("not_authorized")?;
        // Hash kopieren und außerhalb der Sperre prüfen (PBKDF2 dauert)
        let hash = {
            let file = self.file.rd();
            file.users
                .iter()
                .find(|u| u.username.eq_ignore_ascii_case(&username))
                .and_then(|u| u.password_hash.clone())
        };
        let user_has_pw = hash
            .as_ref()
            .map(|h| verify_password(password, h))
            .unwrap_or(false);
        // Bei TOTP-only-Benutzern reicht die Session selbst (Schlüssel aus Secret)
        let key = if user_has_pw {
            self.vault_key_upgraded(&username, Some(password))
        } else {
            self.vault_key_upgraded(&username, None)
        };
        let key = key.ok_or("invalid_credentials")?;
        self.vault_keys.lk().insert(session_key(token), key);
        Ok(())
    }

    pub fn vault_locked(&self, token: &str) -> bool {
        if self.open_access() {
            return false;
        }
        let Some(username) = self.session_username(token) else {
            return false;
        };
        // Gesperrt, wenn der Benutzer eine nicht-leere Vault hat und kein Schlüssel im RAM liegt
        !crate::vault::is_empty(self.data_dir(), &username)
            && !self.vault_keys.lk().contains_key(&session_key(token))
    }

    /// Liest das aktuelle Format; migriert das alte Einzel-Passwort-Format.
    /// Fehler bei unlesbarem JSON oder ungültigem aktuellen Format: dann darf auf
    /// keinen Fall mit leerer Benutzerliste (→ admin/password) weitergemacht werden.
    fn parse_and_migrate(content: &str) -> Result<AuthFile, String> {
        let raw: serde_json::Value = serde_json::from_str(content).map_err(|e| e.to_string())?;
        if !raw.is_object() {
            return Err("kein JSON-Objekt".into());
        }
        if raw.get("users").is_some() {
            return serde_json::from_value(raw).map_err(|e| e.to_string());
        }
        let mut f = AuthFile::default();
        let old_pw = raw
            .get("password_hash")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let old_totp = raw
            .get("totp_secret")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        if old_pw.is_some() || old_totp.is_some() {
            let gid = new_id();
            f.groups.push(UserGroup {
                id: gid.clone(),
                name: "Administratoren".to_string(),
                admin: true,
                ack_alerts: false,
            });
            f.users.push(User {
                id: new_id(),
                username: "admin".to_string(),
                password_hash: old_pw,
                totp_secret: old_totp,
                groups: vec![gid],
                enabled: true,
                created_at: now_epoch(),
                ldap: false,
                vault_secret: None,
                must_change_password: false,
                oidc_subject: None,
                ui: UiPrefs::default(),
            });
        }
        if let Some(obj) = raw.get("sessions").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(exp) = v.as_i64() {
                    f.sessions.insert(
                        k.clone(),
                        Session {
                            username: "admin".to_string(),
                            exp,
                            last_seen: 0,
                        },
                    );
                } else if let Some(o) = v.as_object() {
                    let username = o
                        .get("username")
                        .and_then(|u| u.as_str())
                        .unwrap_or("admin")
                        .to_string();
                    let exp = o.get("exp").and_then(|e| e.as_i64()).unwrap_or(0);
                    f.sessions.insert(
                        k.clone(),
                        Session {
                            username,
                            exp,
                            last_seen: 0,
                        },
                    );
                }
            }
        }
        Ok(f)
    }

    fn persist(&self) {
        // Schnappschuss und Schreiben unter einer Sperre, damit nie eine ältere
        // Fassung eine neuere überschreibt
        static PERSIST: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _g = PERSIST.lk();
        let json = serde_json::to_string_pretty(&*self.file.rd());
        if let Ok(json) = json {
            if let Err(e) = crate::fsutil::atomic_write(&self.path, json.as_bytes()) {
                tracing::error!("auth.json speichern fehlgeschlagen: {e}");
            }
        }
        // align-app.json: Anmeldehinweis nachführen (nur auf dem Align, nur bei Änderung)
        if crate::apphub::align_dir_present() {
            crate::apphub::write_align_info(self.default_login_user());
        }
    }

    /// Aktives lokales Konto, das noch das Standardpasswort hat (Name), sonst None.
    /// Prüft den Hash nur bei Konten mit ausstehendem Passwortwechsel – wer noch das
    /// Standardpasswort hat, ist beim Laden so markiert worden.
    pub fn default_login_user(&self) -> Option<String> {
        let file = self.file.rd();
        file.users
            .iter()
            .filter(|u| u.enabled && !u.ldap && u.must_change_password)
            .find(|u| {
                u.password_hash
                    .as_deref()
                    .map(|h| verify_password(DEFAULT_ADMIN_PASSWORD, h))
                    .unwrap_or(false)
            })
            .map(|u| u.username.clone())
    }

    // -----------------------------------------------------------------------
    // Abfragen
    // -----------------------------------------------------------------------

    /// Offener Zugriff, solange kein Benutzer existiert.
    pub fn open_access(&self) -> bool {
        self.file.rd().users.is_empty()
    }

    pub fn is_authenticated(&self, token: Option<&str>) -> Option<AuthUser> {
        if self.open_access() {
            return Some(AuthUser {
                username: None,
                is_admin: true,
                groups: Vec::new(),
                must_change_password: false,
            });
        }
        let token = token?;
        let key = session_key(token);
        self.touch_session(&key)?;
        let file = self.file.rd();
        let session = file.sessions.get(&key)?;
        let is_admin = Self::user_is_admin(&file, &session.username);
        let user = file.users.iter().find(|u| u.username == session.username);
        let groups = user.map(|u| u.groups.clone()).unwrap_or_default();
        let must_change_password = user.map(|u| u.must_change_password).unwrap_or(false);
        Some(AuthUser {
            username: Some(session.username.clone()),
            is_admin,
            groups,
            must_change_password,
        })
    }

    /// Markiert lokale Benutzer, die (noch) das Standardpasswort verwenden,
    /// damit sie es beim nächsten Login ändern müssen.
    fn flag_default_passwords(file: &mut AuthFile) {
        for u in file.users.iter_mut() {
            if u.ldap || u.must_change_password {
                continue;
            }
            if let Some(hash) = &u.password_hash {
                if verify_password(DEFAULT_ADMIN_PASSWORD, hash) {
                    u.must_change_password = true;
                }
            }
        }
    }

    /// Darf der Benutzer Alarme quittieren? Admins immer, sonst Mitglieder einer
    /// Gruppe mit `ack_alerts`. Gesperrte/unbekannte Benutzer nie.
    pub fn user_can_ack(&self, username: &str) -> bool {
        let file = self.file.rd();
        let Some(user) = file
            .users
            .iter()
            .find(|u| u.username == username && u.enabled)
        else {
            return false;
        };
        user.groups.iter().any(|gid| {
            file.groups
                .iter()
                .any(|g| &g.id == gid && (g.admin || g.ack_alerts))
        })
    }

    fn user_is_admin(file: &AuthFile, username: &str) -> bool {
        let Some(user) = file.users.iter().find(|u| u.username == username) else {
            return false;
        };
        user.groups
            .iter()
            .any(|gid| file.groups.iter().any(|g| &g.id == gid && g.admin))
    }

    /// Prüft Ablauf und Leerlauf einer Sitzung und vermerkt die Nutzung
    /// (höchstens einmal pro Minute). Abgelaufene Sitzungen werden entfernt.
    fn touch_session(&self, key: &str) -> Option<()> {
        let now = now_epoch();
        let (_, idle) = session_limits();
        let (valid, stale) = {
            let file = self.file.rd();
            let s = file.sessions.get(key)?;
            (
                session_valid(s, now, idle),
                now - s.last_seen >= SESSION_TOUCH_SECS,
            )
        };
        if !valid {
            self.file.wr().sessions.remove(key);
            self.vault_keys.lk().remove(key);
            return None;
        }
        if stale {
            if let Some(s) = self.file.wr().sessions.get_mut(key) {
                s.last_seen = now;
            }
        }
        Some(())
    }

    /// Gilt die Anmeldung noch? Wie `is_authenticated`, aber ohne die Sitzung
    /// als „benutzt“ zu markieren – für laufende WebSocket-Sitzungen, die enden
    /// sollen, wenn die Anmeldung endet, sie aber nicht selbst am Leben halten.
    pub fn session_alive(&self, token: Option<&str>) -> bool {
        if self.open_access() {
            return true;
        }
        let Some(token) = token else { return false };
        let (_, idle) = session_limits();
        let file = self.file.rd();
        file.sessions
            .get(&session_key(token))
            .is_some_and(|s| session_valid(s, now_epoch(), idle))
    }

    /// Spätestes Ende der Sitzung (Unix-Sekunden, SESSION_MAX_DAYS) – für die
    /// Vorwarnung in der Oberfläche. `None` ohne gültige Sitzung.
    pub fn session_expires_at(&self, token: &str) -> Option<i64> {
        let (_, idle) = session_limits();
        let file = self.file.rd();
        file.sessions
            .get(&session_key(token))
            .filter(|s| session_valid(s, now_epoch(), idle))
            .map(|s| s.exp)
    }

    /// Alle anderen Sitzungen eines Benutzers beenden (nach Passwortwechsel).
    /// `keep_token` = die Sitzung, in der gewechselt wurde.
    pub fn end_other_sessions(&self, username: &str, keep_token: Option<&str>) -> usize {
        let keep = keep_token.map(session_key);
        let removed: Vec<String> = {
            let mut file = self.file.wr();
            let ids: Vec<String> = file
                .sessions
                .iter()
                .filter(|(k, s)| {
                    s.username.eq_ignore_ascii_case(username) && Some(k.as_str()) != keep.as_deref()
                })
                .map(|(k, _)| k.clone())
                .collect();
            for k in &ids {
                file.sessions.remove(k);
            }
            ids
        };
        if !removed.is_empty() {
            let mut keys = self.vault_keys.lk();
            for k in &removed {
                keys.remove(k);
            }
            drop(keys);
            self.persist();
        }
        removed.len()
    }

    pub fn session_username(&self, token: &str) -> Option<String> {
        let key = session_key(token);
        self.touch_session(&key)?;
        let file = self.file.rd();
        let s = file.sessions.get(&key)?;
        Some(s.username.clone())
    }

    /// Meldet sich der Benutzer über OIDC an (zweiter Faktor beim Identitätsanbieter)?
    pub fn is_oidc_user(&self, username: &str) -> bool {
        self.file
            .rd()
            .users
            .iter()
            .find(|u| u.username == username)
            .is_some_and(|u| u.oidc_subject.is_some())
    }

    pub fn totp_enabled_for(&self, username: &str) -> bool {
        self.file
            .read()
            .unwrap()
            .users
            .iter()
            .find(|u| u.username == username)
            .map(|u| u.totp_secret.is_some())
            .unwrap_or(false)
    }

    // -----------------------------------------------------------------------
    // Login / Logout
    // -----------------------------------------------------------------------

    /// Anmeldung ohne bekannte Absenderadresse (Tests, interne Aufrufe).
    #[cfg(test)]
    pub async fn login(
        &self,
        username: &str,
        password: Option<&str>,
        totp_code: Option<&str>,
    ) -> Result<(String, i64, bool), &'static str> {
        self.login_from(username, password, totp_code, "").await
    }

    /// Schlüssel der Benutzer-Bremse: Benutzername und Absenderadresse.
    /// Fehlversuche von einer Adresse sperren das Konto nur für diese Adresse;
    /// Anmeldungen desselben Benutzers von anderen Adressen bleiben möglich.
    fn fail_key(username: &str, ip: &str) -> String {
        format!("{}\n{}", username.trim().to_lowercase(), ip)
    }

    fn user_locked(&self, key: &str) -> bool {
        self.login_fails
            .lk()
            .get(key)
            .map(|(_, until)| *until > now_epoch())
            .unwrap_or(false)
    }

    /// Fehlversuch für die Benutzer-Bremse zählen.
    fn user_fail_note(&self, key: String) {
        let now = now_epoch();
        let mut fails = self.login_fails.lk();
        if fails.len() >= LOGIN_FAILS_MAX_ENTRIES {
            // Speicher begrenzen: nur laufende Sperren behalten
            fails.retain(|_, (_, until)| *until > now);
        }
        let e = fails.entry(key).or_insert((0, 0));
        e.0 += 1;
        if e.0 >= LOGIN_MAX_FAILS {
            e.1 = now + LOGIN_LOCK_SECS;
            e.0 = 0;
        }
    }

    pub async fn login_from(
        &self,
        username: &str,
        password: Option<&str>,
        totp_code: Option<&str>,
        ip: &str,
    ) -> Result<(String, i64, bool), &'static str> {
        let username = username.trim();
        let key = Self::fail_key(username, ip);
        // Login-Bremse prüfen
        if self.user_locked(&key) {
            return Err("too_many_attempts");
        }
        let result = self.login_inner(username, password, totp_code).await;
        // Fehlversuche zählen / zurücksetzen
        match result {
            Ok(_) => {
                self.login_fails.lk().remove(&key);
            }
            Err("too_many_attempts") => {}
            Err(_) => self.user_fail_note(key),
        }
        result
    }

    /// IP-basierte Login-Bremse prüfen (zusätzlich zur Benutzernamen-Bremse,
    /// verhindert Umgehung durch wechselnde Benutzernamen).
    pub fn ip_rate_check(&self, ip: &str) -> Result<(), &'static str> {
        let fails = self.login_fails_ip.lk();
        if let Some((_, locked_until)) = fails.get(ip) {
            if *locked_until > now_epoch() {
                return Err("too_many_attempts");
            }
        }
        Ok(())
    }

    /// Login-Ergebnis für die IP-Bremse registrieren.
    pub fn ip_rate_note(&self, ip: &str, success: bool) {
        let mut fails = self.login_fails_ip.lk();
        if success {
            fails.remove(ip);
            return;
        }
        let e = fails.entry(ip.to_string()).or_insert((0, 0));
        e.0 += 1;
        if e.0 >= LOGIN_IP_MAX_FAILS {
            e.1 = now_epoch() + LOGIN_LOCK_SECS;
            e.0 = 0;
        }
    }

    /// Kurzlebiges Einmal-Ticket für eine WebSocket-URL ausstellen.
    /// Das eigentliche Session-Token bleibt dabei aus URLs und Logs heraus.
    pub fn issue_ws_ticket(&self, session_token: &str) -> String {
        self.issue_ticket("ws", session_token)
    }

    /// Ticket konsumieren: einmalig gültig, danach verbraucht; liefert bei
    /// Erfolg das zugehörige Session-Token.
    pub fn consume_ws_ticket(&self, ticket: &str) -> Option<String> {
        self.consume_ticket("ws", ticket)
    }

    /// Einmal-Code für den Abschluss der OIDC-Anmeldung (Tausch gegen das
    /// Sitzungs-Token). Eigene Art: Ein WebSocket-/Download-Ticket lässt sich
    /// nicht gegen ein Sitzungs-Token tauschen und umgekehrt.
    pub fn issue_login_ticket(&self, session_token: &str) -> String {
        self.issue_ticket("login", session_token)
    }

    pub fn consume_login_ticket(&self, ticket: &str) -> Option<String> {
        self.consume_ticket("login", ticket)
    }

    fn issue_ticket(&self, kind: &str, session_token: &str) -> String {
        let ticket = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let now = now_epoch();
        let mut m = self.ws_tickets.lk();
        m.retain(|_, (_, exp)| *exp > now);
        m.insert(
            format!("{kind}:{ticket}"),
            (session_token.to_string(), now + WS_TICKET_SECS),
        );
        ticket
    }

    fn consume_ticket(&self, kind: &str, ticket: &str) -> Option<String> {
        let mut m = self.ws_tickets.lk();
        let (token, exp) = m.remove(&format!("{kind}:{ticket}"))?;
        if exp <= now_epoch() {
            return None;
        }
        Some(token)
    }

    async fn login_inner(
        &self,
        username: &str,
        password: Option<&str>,
        totp_code: Option<&str>,
    ) -> Result<(String, i64, bool), &'static str> {
        enum FirstStep {
            Local,
            Invalid,
            LdapNotEnabled,
            Ldap(Box<LdapConfig>, String),
        }
        // Erster Schritt: nur lesen; der Guard endet hier GARANTIERT vor jedem await.
        let first_step = {
            let file = self.file.rd();
            if file.users.is_empty() {
                FirstStep::Local
            } else {
                // Gesperrte Benutzer werden hier abgewiesen und fallen NICHT in
                // den LDAP-Zweig (dort würden sie sonst wieder aktiviert).
                let user = file
                    .users
                    .iter()
                    .find(|u| u.username.eq_ignore_ascii_case(username));
                match user {
                    Some(u) if !u.enabled => {
                        dummy_password_check(password);
                        FirstStep::Invalid
                    }
                    Some(u) if !u.ldap => {
                        // Lokale Authentifizierung
                        match &u.password_hash {
                            Some(hash) => {
                                let ok = password
                                    .map(|pw| verify_password(pw, hash))
                                    .unwrap_or(false);
                                if ok {
                                    FirstStep::Local
                                } else {
                                    FirstStep::Invalid
                                }
                            }
                            None => FirstStep::Local,
                        }
                    }
                    Some(_) | None => {
                        // LDAP-Benutzer oder unbekannt → LDAP versuchen
                        if file.ldap.as_ref().map(|l| l.enabled).unwrap_or(false) {
                            match password {
                                // Leeres Passwort niemals an LDAP weitergeben: ein
                                // Simple Bind ohne Passwort ist laut RFC 4513 ein
                                // "unauthenticated bind" und wird von vielen
                                // Servern (u. a. AD) als Erfolg gemeldet.
                                Some(pw) if !pw.is_empty() => FirstStep::Ldap(
                                    Box::new(file.ldap.clone().unwrap_or_default()),
                                    pw.to_string(),
                                ),
                                _ => FirstStep::Invalid,
                            }
                        } else if user.is_none() {
                            // gleiche Rechenzeit wie bei bekannten Benutzern (N5)
                            dummy_password_check(password);
                            FirstStep::Invalid
                        } else {
                            FirstStep::LdapNotEnabled
                        }
                    }
                }
            }
        };
        let mut ldap_member_of: Option<Vec<String>> = None;
        match first_step {
            FirstStep::Local => {}
            FirstStep::Invalid => return Err("invalid_credentials"),
            FirstStep::LdapNotEnabled => return Err("ldap_not_enabled"),
            FirstStep::Ldap(cfg, pw) => {
                // ldap3-Futures sind !Send → in spawn_blocking mit
                // eigener current_thread-Runtime ausführen
                let cfg2 = (*cfg).clone();
                let u = username.to_string();
                ldap_member_of = Some(
                    match tokio::task::spawn_blocking(move || {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build();
                        match rt {
                            Ok(rt) => rt.block_on(ldap_bind_and_groups(&cfg2, &u, &pw)),
                            Err(e) => {
                                Err(LdapFail::new("ldap_unavailable", format!("Runtime: {e}")))
                            }
                        }
                    })
                    .await
                    {
                        Ok(Ok(groups)) => groups,
                        Ok(Err(fail)) => {
                            // Ursache ins Protokoll; die Antwort unterscheidet nur
                            // "falsche Zugangsdaten" von "Server/Einrichtung"
                            if fail.code == "invalid_credentials" {
                                tracing::info!("LDAP-Anmeldung {username:?} abgelehnt: {fail}");
                            } else {
                                tracing::warn!(
                                    "LDAP-Anmeldung {username:?} nicht möglich ({}): {fail}",
                                    fail.code
                                );
                            }
                            return Err(fail.code);
                        }
                        Err(e) => {
                            tracing::warn!("LDAP-Anmeldung {username:?}: interner Fehler: {e}");
                            return Err("ldap_unavailable");
                        }
                    },
                );
            }
        }
        // LDAP: Benutzer anlegen/Gruppen synchronisieren
        if let Some(member_of) = &ldap_member_of {
            self.provision_ldap_user(username, member_of)?;
        }
        // TOTP (immer lokal)
        {
            let file = self.file.rd();
            if !file.users.is_empty() {
                let user = file
                    .users
                    .iter()
                    .find(|u| u.username.eq_ignore_ascii_case(username) && u.enabled)
                    .ok_or("invalid_credentials")?;
                if let Some(secret) = &user.totp_secret {
                    let ok = totp_code
                        .map(|c| verify_totp_once(&user.username, secret, c))
                        .unwrap_or(false);
                    if !ok {
                        // Gleiche Meldung wie bei falschem Passwort: sonst verriete
                        // die Antwort, dass das Passwort stimmt (N5)
                        return Err("invalid_credentials");
                    }
                }
            }
        }
        // alten Passwort-Hash (weniger Runden) nach erfolgreicher Anmeldung erneuern
        if let Some(pw) = password.filter(|p| !p.is_empty()) {
            let mut upgraded = false;
            {
                let mut file = self.file.wr();
                if let Some(u) = file
                    .users
                    .iter_mut()
                    .find(|u| u.username.eq_ignore_ascii_case(username) && !u.ldap)
                {
                    if u.password_hash
                        .as_deref()
                        .is_some_and(|h| hash_needs_upgrade(h) && verify_password(pw, h))
                    {
                        u.password_hash = Some(hash_password(pw));
                        upgraded = true;
                    }
                }
            }
            if upgraded {
                self.persist();
            }
        }
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let now = now_epoch();
        let exp = now + session_limits().0;
        let mut file = self.file.wr();
        let uname = file
            .users
            .iter()
            .find(|u| u.username.eq_ignore_ascii_case(username))
            .map(|u| u.username.clone())
            .unwrap_or_else(|| username.to_string());
        let is_admin = Self::user_is_admin(&file, &uname);
        file.sessions.insert(
            session_key(&token),
            Session {
                username: uname.clone(),
                exp,
                last_seen: now,
            },
        );
        drop(file);
        // Vault-Schlüssel für diese Session ableiten und im RAM halten
        if let Some(key) = self.vault_key_upgraded(&uname, password) {
            self.vault_keys.lk().insert(session_key(&token), key);
        }
        self.persist();
        Ok((token, exp, is_admin))
    }

    /// LDAP-Benutzer anlegen (Auto-Provisionierung) bzw. Gruppen synchronisieren.
    fn provision_ldap_user(
        &self,
        username: &str,
        member_of: &[String],
    ) -> Result<(), &'static str> {
        let mut file = self.file.wr();
        let cfg = file.ldap.clone().unwrap_or_default();
        if !cfg.auto_provision
            && !file
                .users
                .iter()
                .any(|u| u.username.eq_ignore_ascii_case(username))
        {
            return Err("invalid_credentials");
        }
        // Gruppen-Mapping auflösen
        let groups = resolve_external_groups(
            &file.groups,
            &cfg.default_groups,
            &cfg.group_mapping,
            &cfg.group_mapping_exact,
            member_of,
            ldap_group_matches,
            "LDAP",
        );
        if let Some(u) = file
            .users
            .iter_mut()
            .find(|u| u.username.eq_ignore_ascii_case(username))
        {
            // Nur echte LDAP-Konten synchronisieren: lokale Konten werden nie per
            // LDAP übernommen, gesperrte bleiben gesperrt.
            if !u.ldap || !u.enabled || u.oidc_subject.is_some() {
                return Err("invalid_credentials");
            }
            u.groups = groups;
        } else {
            file.users.push(User {
                id: new_id(),
                username: username.to_string(),
                password_hash: None,
                totp_secret: None,
                groups,
                enabled: true,
                created_at: now_epoch(),
                ldap: true,
                vault_secret: None,
                must_change_password: false,
                oidc_subject: None,
                ui: UiPrefs::default(),
            });
        }
        drop(file);
        self.persist();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // LDAP-Konfiguration (Admin)
    // -----------------------------------------------------------------------

    pub fn get_ldap_config(&self) -> Option<LdapConfig> {
        self.file.rd().ldap.clone()
    }

    pub fn set_ldap_config(&self, mut cfg: LdapConfig) {
        let mut file = self.file.wr();
        let stored = file
            .ldap
            .as_ref()
            .map(|c| c.group_mapping.clone())
            .unwrap_or_default();
        (cfg.group_mapping, cfg.group_mapping_exact) = sanitize_mappings(
            &stored,
            std::mem::take(&mut cfg.group_mapping),
            std::mem::take(&mut cfg.group_mapping_exact),
        );
        file.ldap = Some(cfg);
        drop(file);
        self.persist();
    }

    /// Passwort-Anmeldung am SFTP-Server (erstellt KEINE Session).
    ///
    /// Gleiche Login-Bremse wie im Web (pro Benutzer und pro IP). Abgelehnt
    /// werden: gesperrte und externe Konten, Konten mit ausstehendem
    /// Passwortwechsel (z. B. admin/password) und Konten mit TOTP – SFTP kann
    /// keinen zweiten Faktor abfragen, diese Benutzer nutzen einen Schlüssel.
    /// Ok = kanonischer Benutzername.
    pub fn verify_sftp_password(
        &self,
        username: &str,
        password: &str,
        ip: &str,
    ) -> Result<String, &'static str> {
        let username = username.trim();
        let ukey = Self::fail_key(username, ip);
        if self.user_locked(&ukey) {
            return Err("too_many_attempts");
        }
        self.ip_rate_check(ip)?;
        let result = {
            let file = self.file.rd();
            match file
                .users
                .iter()
                .find(|u| u.username.eq_ignore_ascii_case(username))
            {
                Some(u) if u.enabled && !u.ldap => match &u.password_hash {
                    Some(h) if verify_password(password, h) => {
                        if u.must_change_password {
                            Err("password_change_required")
                        } else if u.totp_secret.is_some() {
                            Err("totp_required")
                        } else {
                            Ok(u.username.clone())
                        }
                    }
                    _ => Err("invalid_credentials"),
                },
                _ => Err("invalid_credentials"),
            }
        };
        // Nur falsche Passwörter zählen als Fehlversuch
        let failed = matches!(result, Err("invalid_credentials"));
        if failed {
            self.user_fail_note(ukey);
        } else if result.is_ok() {
            self.login_fails.lk().remove(&ukey);
        }
        if failed || result.is_ok() {
            self.ip_rate_note(ip, result.is_ok());
        }
        result
    }

    /// Gruppen und Admin-Status eines aktivierten Benutzers (für Rechteprüfungen
    /// ohne Session, z. B. im SFTP-Server). None = unbekannt oder gesperrt.
    pub fn user_access(&self, username: &str) -> Option<AuthUser> {
        let file = self.file.rd();
        let u = file
            .users
            .iter()
            .find(|u| u.username.eq_ignore_ascii_case(username) && u.enabled)?;
        Some(AuthUser {
            username: Some(u.username.clone()),
            is_admin: Self::user_is_admin(&file, &u.username),
            groups: u.groups.clone(),
            must_change_password: u.must_change_password,
        })
    }

    /// Ist der Benutzer Mitglied einer Admin-Gruppe? (z. B. für Weiterleitungs-Regeln
    /// beim Autostart, wenn keine Session vorliegt)
    pub fn is_admin_user(&self, username: &str) -> bool {
        let file = self.file.rd();
        file.users
            .iter()
            .find(|u| u.username.eq_ignore_ascii_case(username))
            .map(|u| Self::user_is_admin(&file, &u.username))
            .unwrap_or(false)
    }

    /// Einrichtungsassistent: (aktive Admins, davon mit TOTP, aktive Benutzer gesamt).
    pub fn admin_counts(&self) -> (usize, usize, usize) {
        let file = self.file.rd();
        let active: Vec<&User> = file.users.iter().filter(|u| u.enabled).collect();
        let admins: Vec<&&User> = active
            .iter()
            .filter(|u| Self::user_is_admin(&file, &u.username))
            .collect();
        let totp = admins.iter().filter(|u| u.totp_secret.is_some()).count();
        (admins.len(), totp, active.len())
    }

    /// Erster aktivierter Admin (z. B. als Besitzer migrierter Altdaten).
    pub fn first_admin_username(&self) -> Option<String> {
        let file = self.file.rd();
        file.users
            .iter()
            .find(|u| u.enabled && Self::user_is_admin(&file, &u.username))
            .map(|u| u.username.clone())
    }

    // -----------------------------------------------------------------------
    // OIDC / SSO
    // -----------------------------------------------------------------------

    pub fn get_oidc_config(&self) -> Option<OidcConfig> {
        self.file.rd().oidc.clone()
    }

    pub fn set_oidc_config(&self, mut cfg: OidcConfig) {
        let mut file = self.file.wr();
        let stored = file
            .oidc
            .as_ref()
            .map(|c| c.group_mapping.clone())
            .unwrap_or_default();
        (cfg.group_mapping, cfg.group_mapping_exact) = sanitize_mappings(
            &stored,
            std::mem::take(&mut cfg.group_mapping),
            std::mem::take(&mut cfg.group_mapping_exact),
        );
        file.oidc = Some(cfg);
        drop(file);
        self.persist();
    }

    /// Ist OIDC/SSO aktiv (für den Login-Button)?
    pub fn oidc_enabled(&self) -> bool {
        self.get_oidc_config()
            .map(|c| c.enabled && !c.issuer.trim().is_empty() && !c.client_id.trim().is_empty())
            .unwrap_or(false)
    }

    /// Session für extern authentifizierte Benutzer (OIDC-Callback).
    /// Vault-Schlüssel kommt aus dem stabilen vault_secret (kein Passwort nötig).
    pub fn login_external(&self, username: &str) -> Result<(String, i64, bool), &'static str> {
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let now = now_epoch();
        let exp = now + session_limits().0;
        let mut file = self.file.wr();
        let user = file
            .users
            .iter()
            .find(|u| u.username.eq_ignore_ascii_case(username) && u.enabled)
            .ok_or("invalid_credentials")?;
        let uname = user.username.clone();
        let is_admin = Self::user_is_admin(&file, &uname);
        file.sessions.insert(
            session_key(&token),
            Session {
                username: uname.clone(),
                exp,
                last_seen: now,
            },
        );
        drop(file);
        if let Some(key) = self.vault_key_upgraded(&uname, None) {
            self.vault_keys.lk().insert(session_key(&token), key);
        }
        self.persist();
        Ok((token, exp, is_admin))
    }

    /// OIDC-Benutzer provisionieren und Gruppen synchronisieren. Liefert den
    /// lokalen Benutzernamen, für den die Session ausgestellt wird.
    ///
    /// Zuordnung ausschließlich über `subject` ("<issuer>|<sub>"):
    /// - Konto mit diesem Subject vorhanden → dieses Konto (gesperrt = Abbruch)
    /// - sonst gleichnamiges Konto: nur ein bisher ungebundenes OIDC-Konto aus
    ///   älteren Versionen wird einmalig gebunden; lokale, LDAP- und fremd
    ///   gebundene Konten werden NIE übernommen
    /// - sonst Neuanlage (nur mit Auto-Provision)
    pub fn provision_oidc_user(
        &self,
        username: &str,
        subject: &str,
        claim_groups: &[String],
    ) -> Result<String, &'static str> {
        let Some(cfg) = self.get_oidc_config() else {
            return Err("oidc_disabled");
        };
        let username = username.trim();
        if username.is_empty()
            || username.chars().count() > 128
            || username.chars().any(|c| c.is_control())
        {
            return Err("invalid_credentials");
        }
        // Die Schreibsperre gilt vom Lesen bis zum Zurückschreiben: sonst überschriebe
        // diese Anmeldung alles, was gleichzeitig geändert wurde (neue Sitzungen,
        // Benutzer, Einstellungen). Geändert wird eine Kopie, damit ein Abbruch
        // (letzter Admin, gesperrt) nichts halb Geändertes hinterlässt.
        let mut guard = self.file.wr();
        let mut work = guard.clone();
        let groups = resolve_external_groups(
            &work.groups,
            &cfg.default_groups,
            &cfg.group_mapping,
            &cfg.group_mapping_exact,
            claim_groups,
            oidc_group_matches,
            "OIDC",
        );
        let idx = match work
            .users
            .iter()
            .position(|u| u.oidc_subject.as_deref() == Some(subject))
        {
            Some(i) => Some(i),
            None => match work
                .users
                .iter()
                .position(|u| u.username.eq_ignore_ascii_case(username))
            {
                Some(i) if is_unbound_legacy_oidc(&work.users[i]) => {
                    work.users[i].oidc_subject = Some(subject.to_string());
                    Some(i)
                }
                Some(_) => return Err("oidc_username_taken"),
                None => None,
            },
        };
        let uname = match idx {
            Some(i) => {
                if !work.users[i].enabled {
                    return Err("invalid_credentials");
                }
                work.users[i].groups = groups;
                if work.users[i].vault_secret.is_none() {
                    work.users[i].vault_secret = Some(uuid::Uuid::new_v4().simple().to_string());
                }
                work.users[i].username.clone()
            }
            None => {
                if !cfg.auto_provision {
                    return Err("invalid_credentials");
                }
                work.users.push(User {
                    id: new_id(),
                    username: username.to_string(),
                    password_hash: None,
                    totp_secret: None,
                    groups,
                    enabled: true,
                    created_at: now_epoch(),
                    ldap: true,
                    vault_secret: Some(uuid::Uuid::new_v4().simple().to_string()),
                    must_change_password: false,
                    oidc_subject: Some(subject.to_string()),
                    ui: UiPrefs::default(),
                });
                username.to_string()
            }
        };
        // Gruppen-Sync darf nicht den letzten Admin entfernen
        if !Self::has_admin(&work) {
            return Err("last_admin");
        }
        *guard = work;
        drop(guard);
        self.persist();
        Ok(uname)
    }

    pub fn logout(&self, token: &str) {
        let key = session_key(token);
        self.file.wr().sessions.remove(&key);
        self.vault_keys.lk().remove(&key);
        self.persist();
    }

    // -----------------------------------------------------------------------
    // Eigenes Konto
    // -----------------------------------------------------------------------

    pub fn change_own_password(
        &self,
        username: &str,
        current: Option<&str>,
        new: &str,
    ) -> Result<(), &'static str> {
        if new.len() < 8 {
            return Err("password_too_short");
        }
        if new == DEFAULT_ADMIN_PASSWORD {
            return Err("password_default");
        }
        // Alten Vault-Schlüssel VOR dem Schreib-Lock ableiten: derive_vault_key
        // nimmt selbst einen Lese-Lock (std-RwLock ist nicht reentrant → Deadlock).
        let old_key = self.derive_vault_key(username, current);
        {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.username == username)
                .ok_or("user_not_found")?;
            if let Some(hash) = &user.password_hash {
                let ok = current.map(|pw| verify_password(pw, hash)).unwrap_or(false);
                if !ok {
                    return Err("invalid_credentials");
                }
                // Neues Passwort muss sich vom bisherigen unterscheiden
                if current == Some(new) {
                    return Err("password_unchanged");
                }
            }
            user.password_hash = Some(hash_password(new));
            user.must_change_password = false;
        }
        // Tresor mit neuem Schlüssel neu verschlüsseln
        if let (Some(old_key), Some(new_key)) = (
            old_key,
            self.derive_vault_key_iter(username, Some(new), crate::vault::KDF_ITER),
        ) {
            let _ = crate::vault::reencrypt(self.data_dir(), username, &old_key, &new_key);
            // RAM-Schlüssel aller Sessions dieses Benutzers austauschen
            let sessions: Vec<String> = {
                let file = self.file.rd();
                file.sessions
                    .iter()
                    .filter(|(_, s)| s.username.eq_ignore_ascii_case(username))
                    .map(|(t, _)| t.clone())
                    .collect()
            };
            let mut keys = self.vault_keys.lk();
            for t in sessions {
                if keys.contains_key(&t) {
                    keys.insert(t, new_key);
                }
            }
        }
        self.persist();
        Ok(())
    }

    /// Persönliche Oberflächen-Einstellungen eines Benutzers (leer, wenn unbekannt).
    pub fn ui_prefs(&self, username: &str) -> UiPrefs {
        self.file
            .rd()
            .users
            .iter()
            .find(|u| u.username == username)
            .map(|u| u.ui.clone())
            .unwrap_or_default()
    }

    /// Eigene Oberflächen-Einstellungen setzen. Nur übergebene Felder werden
    /// geändert; ein leerer Text setzt das Feld auf "keine feste Vorgabe" zurück.
    pub fn set_ui_prefs(
        &self,
        username: &str,
        lang: Option<&str>,
        theme: Option<&str>,
        a11y: Option<bool>,
    ) -> Result<UiPrefs, &'static str> {
        let norm = |v: &str,
                    allowed: &[&str],
                    err: &'static str|
         -> Result<Option<String>, &'static str> {
            let v = v.trim();
            if v.is_empty() {
                Ok(None)
            } else if allowed.contains(&v) {
                Ok(Some(v.to_string()))
            } else {
                Err(err)
            }
        };
        let lang = lang
            .map(|v| norm(v, UI_LANGS, "invalid_lang"))
            .transpose()?;
        let theme = theme
            .map(|v| norm(v, UI_THEMES, "invalid_theme"))
            .transpose()?;
        let prefs = {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.username == username)
                .ok_or("user_not_found")?;
            if let Some(l) = lang {
                user.ui.lang = l;
            }
            if let Some(t) = theme {
                user.ui.theme = t;
            }
            if let Some(a) = a11y {
                user.ui.a11y = a.then_some(true);
            }
            user.ui.clone()
        };
        self.persist();
        Ok(prefs)
    }

    /// Eigenes Widget-Layout der Statusanzeige setzen (leere Liste = Standard).
    pub fn set_status_widgets(
        &self,
        username: &str,
        list: &[crate::statuswidgets::WidgetPref],
    ) -> Result<UiPrefs, &'static str> {
        let norm = crate::statuswidgets::normalize(list)?;
        let prefs = {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.username == username)
                .ok_or("user_not_found")?;
            user.ui.status_widgets = norm;
            user.ui.clone()
        };
        self.persist();
        Ok(prefs)
    }

    pub fn totp_begin(&self, username: &str) -> (String, String) {
        let u1 = uuid::Uuid::new_v4();
        let u2 = uuid::Uuid::new_v4();
        let mut bytes = [0u8; 20];
        bytes[..16].copy_from_slice(u1.as_bytes());
        bytes[16..20].copy_from_slice(&u2.as_bytes()[..4]);
        let secret = base32_encode(&bytes);
        let url = format!(
            "otpauth://totp/AV%20Pilot:{username}?secret={secret}&issuer=AV%20Pilot&algorithm=SHA1&digits=6&period={TOTP_STEP_SECS}"
        );
        self.pending_totp.lock().unwrap().insert(
            username.to_string(),
            (secret.clone(), now_epoch() + TOTP_PENDING_TTL_SECS),
        );
        (secret, url)
    }

    pub fn totp_enable_own(&self, username: &str, code: &str) -> Result<(), &'static str> {
        let pending = self.pending_totp.lk().get(username).cloned();
        let (secret, until) = pending.ok_or("no_pending_totp")?;
        if now_epoch() > until {
            return Err("totp_pending_expired");
        }
        if !verify_totp(&secret, code) {
            return Err("invalid_totp");
        }
        {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.username == username)
                .ok_or("user_not_found")?;
            user.totp_secret = Some(secret);
        }
        self.pending_totp.lk().remove(username);
        self.persist();
        Ok(())
    }

    pub fn totp_disable_own(&self, username: &str, code: &str) -> Result<(), &'static str> {
        {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.username == username)
                .ok_or("user_not_found")?;
            let secret = user.totp_secret.clone().ok_or("totp_not_enabled")?;
            if !verify_totp_once(username, &secret, code) {
                return Err("invalid_totp");
            }
            // Sicherheitsregel: ohne TOTP UND ohne Passwort wäre der Benutzer ausgesperrt
            if user.password_hash.is_none() {
                return Err("no_auth_factor_left");
            }
            user.totp_secret = None;
        }
        self.persist();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Benutzerverwaltung (Admin)
    // -----------------------------------------------------------------------

    pub fn list_users(&self) -> Vec<User> {
        self.file.rd().users.clone()
    }

    pub fn list_groups(&self) -> Vec<UserGroup> {
        self.file.rd().groups.clone()
    }

    pub fn create_user(
        &self,
        username: &str,
        password: &str,
        groups: Vec<String>,
    ) -> Result<User, &'static str> {
        let username = username.trim();
        if username.len() < 2
            || !username
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        {
            return Err("username_invalid");
        }
        if password.len() < 8 {
            return Err("password_too_short");
        }
        let user = {
            let mut file = self.file.wr();
            if file
                .users
                .iter()
                .any(|u| u.username.eq_ignore_ascii_case(username))
            {
                return Err("username_taken");
            }
            let groups: Vec<String> = groups
                .into_iter()
                .filter(|gid| file.groups.iter().any(|g| &g.id == gid))
                .collect();
            let user = User {
                id: new_id(),
                username: username.to_string(),
                password_hash: Some(hash_password(password)),
                totp_secret: None,
                groups,
                enabled: true,
                created_at: now_epoch(),
                ldap: false,
                vault_secret: None,
                must_change_password: false,
                oidc_subject: None,
                ui: UiPrefs::default(),
            };
            file.users.push(user.clone());
            user
        };
        self.persist();
        Ok(user)
    }

    pub fn update_user(
        &self,
        id: &str,
        username: Option<&str>,
        groups: Option<Vec<String>>,
        enabled: Option<bool>,
        actor: &str,
    ) -> Result<User, &'static str> {
        // Auf Klon anwenden, validieren, dann committen (kein halber Zustand bei Fehlern)
        let mut work = self.file.rd().clone();
        let idx = work
            .users
            .iter()
            .position(|u| u.id == id)
            .ok_or("user_not_found")?;
        let is_self = work.users[idx].username.eq_ignore_ascii_case(actor);
        if is_self && enabled == Some(false) {
            return Err("self_lockout");
        }
        let actor_was_admin = Self::user_is_admin(&work, &work.users[idx].username.clone());
        if let Some(uname) = username {
            let uname = uname.trim();
            if uname.len() < 2
                || !uname
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            {
                return Err("username_invalid");
            }
            if work
                .users
                .iter()
                .any(|u| u.id != id && u.username.eq_ignore_ascii_case(uname))
            {
                return Err("username_taken");
            }
            let old = work.users[idx].username.clone();
            work.users[idx].username = uname.to_string();
            for s in work.sessions.values_mut() {
                if s.username == old {
                    s.username = uname.to_string();
                }
            }
        }
        if let Some(g) = groups {
            work.users[idx].groups = g
                .into_iter()
                .filter(|gid| work.groups.iter().any(|gr| &gr.id == gid))
                .collect();
        }
        if let Some(en) = enabled {
            work.users[idx].enabled = en;
            if !en {
                let uname = work.users[idx].username.clone();
                work.sessions.retain(|_, s| s.username != uname);
            }
        }
        if !Self::has_admin(&work) {
            return Err("last_admin");
        }
        // Sicherheitsregel: Admin darf sich nicht selbst die Admin-Rechte entziehen
        if is_self
            && actor_was_admin
            && !Self::user_is_admin(&work, &work.users[idx].username.clone())
        {
            return Err("self_lockout");
        }
        let user = work.users[idx].clone();
        *self.file.wr() = work;
        self.persist();
        Ok(user)
    }

    pub fn delete_user(&self, id: &str, actor: &str) -> Result<(), &'static str> {
        let mut work = self.file.rd().clone();
        let idx = work
            .users
            .iter()
            .position(|u| u.id == id)
            .ok_or("user_not_found")?;
        if work.users[idx].username.eq_ignore_ascii_case(actor) {
            return Err("self_lockout");
        }
        let uname = work.users[idx].username.clone();
        work.users.remove(idx);
        work.sessions.retain(|_, s| s.username != uname);
        if !work.users.is_empty() && !Self::has_admin(&work) {
            return Err("last_admin");
        }
        // Tresor des Benutzers vernichten (erst, wenn das Löschen feststeht)
        crate::vault::delete_vault(self.data_dir(), &uname);
        *self.file.wr() = work;
        self.persist();
        Ok(())
    }

    pub fn admin_set_password(&self, id: &str, new: &str) -> Result<(), &'static str> {
        if new.len() < 8 {
            return Err("password_too_short");
        }
        {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.id == id)
                .ok_or("user_not_found")?;
            user.password_hash = Some(hash_password(new));
            let uname = user.username.clone();
            // Sicherheitsregel: Admin-Reset macht den Tresor unlesbar → vernichten
            crate::vault::delete_vault(self.data_dir(), &uname);
            file.sessions.retain(|_, s| s.username != uname);
        }
        self.persist();
        Ok(())
    }

    /// Entfernt das lokale Passwort (NUR wenn TOTP aktiv ist, sonst Lockout).
    /// Danach ist der Login NUR mit dem Einmalcode möglich (2FA-Alternative).
    pub fn admin_delete_password(&self, id: &str) -> Result<(), &'static str> {
        {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.id == id)
                .ok_or("user_not_found")?;
            if user.totp_secret.is_none() {
                return Err("no_auth_factor_left");
            }
            user.password_hash = None;
            let uname = user.username.clone();
            file.sessions.retain(|_, s| s.username != uname);
        }
        self.persist();
        Ok(())
    }

    pub fn admin_disable_totp(&self, id: &str) -> Result<(), &'static str> {
        {
            let mut file = self.file.wr();
            let user = file
                .users
                .iter_mut()
                .find(|u| u.id == id)
                .ok_or("user_not_found")?;
            // Sicherheitsregel: Benutzer braucht mindestens einen Auth-Faktor
            if user.password_hash.is_none() && !user.ldap {
                return Err("no_auth_factor_left");
            }
            user.totp_secret = None;
        }
        self.persist();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Gruppenverwaltung (Admin)
    // -----------------------------------------------------------------------

    pub fn create_group(
        &self,
        name: &str,
        admin: bool,
        ack_alerts: bool,
    ) -> Result<UserGroup, &'static str> {
        let name = name.trim();
        if name.is_empty() {
            return Err("group_name_required");
        }
        let group = {
            let mut file = self.file.wr();
            if file
                .groups
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(name))
            {
                return Err("group_name_taken");
            }
            let group = UserGroup {
                id: new_id(),
                name: name.to_string(),
                admin,
                ack_alerts,
            };
            file.groups.push(group.clone());
            group
        };
        self.persist();
        Ok(group)
    }

    /// Demo-Szenarien: Gruppe mit fester ID anlegen (vorhanden = unverändert lassen).
    pub fn demo_group(&self, id: &str, name: &str) -> Result<(), &'static str> {
        let name = name.trim();
        {
            let mut file = self.file.wr();
            if file.groups.iter().any(|g| g.id == id) {
                return Ok(());
            }
            if name.is_empty()
                || file
                    .groups
                    .iter()
                    .any(|g| g.name.eq_ignore_ascii_case(name))
            {
                return Err("group_name_taken");
            }
            file.groups.push(UserGroup {
                id: id.to_string(),
                name: name.to_string(),
                admin: false,
                ack_alerts: true,
            });
        }
        self.persist();
        Ok(())
    }

    pub fn update_group(
        &self,
        id: &str,
        name: Option<&str>,
        admin: Option<bool>,
        ack_alerts: Option<bool>,
    ) -> Result<UserGroup, &'static str> {
        let mut work = self.file.rd().clone();
        let idx = work
            .groups
            .iter()
            .position(|g| g.id == id)
            .ok_or("group_not_found")?;
        if let Some(n) = name {
            let n = n.trim();
            if n.is_empty() {
                return Err("group_name_required");
            }
            if work
                .groups
                .iter()
                .any(|g| g.id != id && g.name.eq_ignore_ascii_case(n))
            {
                return Err("group_name_taken");
            }
            work.groups[idx].name = n.to_string();
        }
        if let Some(a) = admin {
            work.groups[idx].admin = a;
        }
        if let Some(a) = ack_alerts {
            work.groups[idx].ack_alerts = a;
        }
        if !work.users.is_empty() && !Self::has_admin(&work) {
            return Err("last_admin");
        }
        let group = work.groups[idx].clone();
        *self.file.wr() = work;
        self.persist();
        Ok(group)
    }

    pub fn delete_group(&self, id: &str) -> Result<(), &'static str> {
        let mut work = self.file.rd().clone();
        let before = work.groups.len();
        work.groups.retain(|g| g.id != id);
        if work.groups.len() == before {
            return Err("group_not_found");
        }
        for u in work.users.iter_mut() {
            u.groups.retain(|gid| gid != id);
        }
        if !work.users.is_empty() && !Self::has_admin(&work) {
            return Err("last_admin");
        }
        *self.file.wr() = work;
        self.persist();
        Ok(())
    }

    /// Mindestens ein aktivierter Benutzer in einer Admin-Gruppe muss bleiben.
    fn has_admin(file: &AuthFile) -> bool {
        file.users.iter().any(|u| {
            u.enabled
                && u.groups
                    .iter()
                    .any(|gid| file.groups.iter().any(|g| &g.id == gid && g.admin))
        })
    }
}

// ---------------------------------------------------------------------------
// LDAP-Bind (Active Directory / Entra ID Secure LDAP / OpenLDAP)
// ---------------------------------------------------------------------------

/// Warum eine LDAP-Anmeldung scheiterte. `code` geht an die Oberfläche
/// (invalid_credentials | ldap_unavailable | ldap_config), `detail` nur ins Protokoll
/// bzw. an den Admin in der Testfunktion.
#[derive(Debug)]
pub(crate) struct LdapFail {
    pub code: &'static str,
    pub detail: String,
}

impl LdapFail {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
    /// Fehler der LDAP-Bibliothek einordnen. `user_bind`: Ergebniscode 49 bedeutet hier
    /// "Benutzername/Passwort falsch"; beim Dienstkonto ist derselbe Code ein
    /// Einrichtungsfehler.
    pub(crate) fn from_ldap(e: ldap3::LdapError, what: &str, user_bind: bool) -> Self {
        match &e {
            ldap3::LdapError::LdapResult { result } => {
                let code = if result.rc == 49 && user_bind {
                    "invalid_credentials"
                } else {
                    "ldap_config"
                };
                Self::new(code, format!("{what}: {e}"))
            }
            _ => Self::new("ldap_unavailable", format!("{what}: {e}")),
        }
    }
}

impl std::fmt::Display for LdapFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for LdapFail {}

/// Einzelne Zertifikate aus einem PEM-Text.
fn pem_certificates(pem: &str) -> Vec<String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let mut out = Vec::new();
    let mut rest = pem;
    while let Some(a) = rest.find(BEGIN) {
        let Some(len) = rest[a..].find(END) else {
            break;
        };
        let end = a + len + END.len();
        out.push(format!("{}\n", &rest[a..end]));
        rest = &rest[end..];
    }
    out
}

/// Verbindung zum LDAP-Server aufbauen: LDAPS, StartTLS oder Klartext; mit eigener
/// Zertifizierungsstelle, falls hinterlegt. Zertifikate werden immer geprüft.
pub(crate) async fn ldap_connect(cfg: &LdapConfig) -> Result<ldap3::Ldap, LdapFail> {
    use ldap3::{LdapConnAsync, LdapConnSettings};
    use std::time::Duration;

    if cfg.server.trim().is_empty() {
        return Err(LdapFail::new(
            "ldap_config",
            "LDAP-Server nicht konfiguriert",
        ));
    }
    let scheme = if cfg.ldaps { "ldaps" } else { "ldap" };
    let url = format!("{scheme}://{}:{}", cfg.server.trim(), cfg.port);
    let mut settings = LdapConnSettings::new()
        .set_conn_timeout(Duration::from_secs(10))
        .set_starttls(cfg.starttls && !cfg.ldaps);
    if !cfg.ca_pem.trim().is_empty() {
        let certs = pem_certificates(&cfg.ca_pem);
        if certs.is_empty() {
            return Err(LdapFail::new(
                "ldap_config",
                "Zertifizierungsstelle: kein PEM-Zertifikat gefunden",
            ));
        }
        let mut builder = native_tls::TlsConnector::builder();
        for pem in &certs {
            let cert = native_tls::Certificate::from_pem(pem.as_bytes()).map_err(|e| {
                LdapFail::new(
                    "ldap_config",
                    format!("Zertifizierungsstelle ungültig: {e}"),
                )
            })?;
            builder.add_root_certificate(cert);
        }
        let connector = builder
            .build()
            .map_err(|e| LdapFail::new("ldap_config", format!("TLS-Einrichtung: {e}")))?;
        settings = settings.set_connector(connector);
    }
    let (conn, ldap) = tokio::time::timeout(
        Duration::from_secs(15),
        LdapConnAsync::with_settings(settings, &url),
    )
    .await
    .map_err(|_| LdapFail::new("ldap_unavailable", format!("Zeitüberschreitung bei {url}")))?
    .map_err(|e| LdapFail::from_ldap(e, &format!("Verbindung zu {url}"), false))?;
    tokio::spawn(async move {
        let _ = conn.drive().await;
    });
    Ok(ldap)
}

/// Bindet als Benutzer und liest dessen Gruppenmitgliedschaften (memberOf).
pub(crate) async fn ldap_bind_and_groups(
    cfg: &LdapConfig,
    username: &str,
    password: &str,
) -> Result<Vec<String>, LdapFail> {
    use ldap3::Scope;
    use std::time::Duration;

    if password.is_empty() {
        // Schutz gegen "unauthenticated bind" (RFC 4513, 5.1.2)
        return Err(LdapFail::new(
            "invalid_credentials",
            "Leeres Passwort ist für LDAP nicht zulässig",
        ));
    }
    let mut ldap = ldap_connect(cfg).await?;
    // Jede Anfrage endet nach 15 s (ein hängender Server blockiert sonst die Anmeldung)
    ldap.with_timeout(Duration::from_secs(15));

    // Benutzer-Bind (Domain\\user, user@domain oder DN-Template)
    let bind_dn = if cfg.bind_dn_template.trim().is_empty() {
        username.to_string()
    } else {
        cfg.bind_dn_template
            .replace("{username}", &ldap_dn_escape(username))
    };
    ldap.simple_bind(&bind_dn, password)
        .await
        .and_then(|r| r.success())
        .map_err(|e| LdapFail::from_ldap(e, "Benutzer-Bind", true))?;

    // Gruppensuche: mit Dienstkonto (falls konfiguriert) oder im Kontext des Benutzers
    if !cfg.service_dn.trim().is_empty() {
        ldap.with_timeout(Duration::from_secs(15));
        ldap.simple_bind(cfg.service_dn.trim(), &cfg.service_password)
            .await
            .and_then(|r| r.success())
            .map_err(|e| LdapFail::from_ldap(e, "Dienstkonto-Bind", false))?;
    }
    let filter = if cfg.user_filter.trim().is_empty() {
        format!("(sAMAccountName={})", ldap_filter_escape(username))
    } else {
        cfg.user_filter
            .replace("{username}", &ldap_filter_escape(username))
    };
    let base = if cfg.base_dn.trim().is_empty() {
        bind_dn.clone()
    } else {
        cfg.base_dn.trim().to_string()
    };
    ldap.with_timeout(Duration::from_secs(15));
    let (entries, _res) = ldap
        .search(&base, Scope::Subtree, &filter, vec!["memberOf"])
        .await
        .and_then(|r| r.success())
        .map_err(|e| LdapFail::from_ldap(e, "Gruppensuche", false))?;
    let member_of = entries
        .first()
        .map(|e| ldap3::SearchEntry::construct(e.clone()))
        .map(|se| {
            se.attrs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("memberOf"))
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let _ = ldap.unbind().await;
    Ok(member_of)
}

/// Sonderzeichen in DN-Bestandteilen escapen (RFC 4514).
fn ldap_dn_escape(s: &str) -> String {
    s.replace('\\', "\\5c")
        .replace(',', "\\2c")
        .replace('+', "\\2b")
        .replace('"', "\\22")
        .replace('<', "\\3c")
        .replace('>', "\\3e")
        .replace(';', "\\3b")
        .replace('=', "\\3d")
}

/// Sonderzeichen in Suchfiltern escapen (RFC 4515).
fn ldap_filter_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'*' => out.push_str("\\2a"),
            b'(' => out.push_str("\\28"),
            b')' => out.push_str("\\29"),
            b'\\' => out.push_str("\\5c"),
            0 => out.push_str("\\00"),
            _ => out.push(b as char),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Passwort-Hashing (PBKDF2-HMAC-SHA256)
// ---------------------------------------------------------------------------

pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    // Schlüssel einmal vorbereiten und je Runde klonen (spart die Schlüsselaufbereitung)
    let keyed = <Hmac<Sha256> as KeyInit>::new_from_slice(password).expect("HMAC");
    let mut mac = keyed.clone();
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u = mac.finalize().into_bytes();
    let mut t = u;
    for _ in 1..iterations {
        let mut mac = keyed.clone();
        mac.update(&u);
        u = mac.finalize().into_bytes();
        for (a, b) in t.iter_mut().zip(u.iter()) {
            *a ^= b;
        }
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&t);
    out
}

pub(crate) fn hash_password(pw: &str) -> String {
    // Salz aus kryptografischem Zufall (OsRng statt UUID)
    let mut salt = [0u8; 16];
    crate::rng::OsRng.fill_bytes(&mut salt);
    let hash = pbkdf2_sha256(pw.as_bytes(), &salt, PASSWORD_ITERATIONS);
    format!(
        "pbkdf2${PASSWORD_ITERATIONS}${}${}",
        hex_encode(&salt),
        hex_encode(&hash)
    )
}

/// Hash mit weniger Runden als aktuell vorgesehen (wird beim Login erneuert)?
fn hash_needs_upgrade(stored: &str) -> bool {
    stored
        .split('$')
        .nth(1)
        .and_then(|p| p.parse::<u32>().ok())
        .is_some_and(|i| i < PASSWORD_ITERATIONS)
}

pub(crate) fn verify_password(pw: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    if parts.next() != Some("pbkdf2") {
        return false;
    }
    let iters: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let salt = parts.next().and_then(hex_decode);
    let expect = parts.next().and_then(hex_decode);
    match (iters, salt, expect) {
        (i, Some(s), Some(e)) if i > 0 && e.len() == 32 => {
            pbkdf2_sha256(pw.as_bytes(), &s, i)[..] == e[..]
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// TOTP (RFC 6238, HMAC-SHA1, 6 Stellen, ±1 Zeitschritt Toleranz)
// ---------------------------------------------------------------------------

fn verify_totp(secret_b32: &str, code: &str) -> bool {
    totp_step(secret_b32, code).is_some()
}

/// Zeitschritt, zu dem der Code passt (None = falsch).
fn totp_step(secret_b32: &str, code: &str) -> Option<u64> {
    let secret = base32_decode(secret_b32)?;
    let code = code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let now = (now_epoch().max(0) as u64) / TOTP_STEP_SECS;
    [now.wrapping_sub(1), now, now.wrapping_add(1)]
        .into_iter()
        .find(|&step| totp_code(&secret, step) == code)
}

/// Wie `verify_totp`, aber jeder Code gilt je Benutzer nur einmal: ein mitgelesener
/// Code kann innerhalb seines Gültigkeitsfensters (bis 90 s) nicht erneut verwendet
/// werden (RFC 6238, Abschnitt 5.2). Gemerkt wird der zuletzt verbrauchte Zeitschritt.
fn verify_totp_once(username: &str, secret_b32: &str, code: &str) -> bool {
    static USED: std::sync::Mutex<Option<HashMap<String, u64>>> = std::sync::Mutex::new(None);
    let Some(step) = totp_step(secret_b32, code) else {
        return false;
    };
    let mut g = USED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let m = g.get_or_insert_with(HashMap::new);
    let key = username.to_ascii_lowercase();
    if m.get(&key).is_some_and(|&last| step <= last) {
        return false;
    }
    m.insert(key, step);
    true
}

fn totp_code(secret: &[u8], step: u64) -> String {
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("HMAC");
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let offset = (h[19] & 0x0f) as usize;
    let bin = ((h[offset] as u32 & 0x7f) << 24)
        | ((h[offset + 1] as u32) << 16)
        | ((h[offset + 2] as u32) << 8)
        | (h[offset + 3] as u32);
    format!("{:06}", bin % 1_000_000)
}

// ---------------------------------------------------------------------------
// Hex / Base32-Helfer
// ---------------------------------------------------------------------------

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

const B32_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for b in data {
        acc = (acc << 8) | (*b as u32);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(B32_ALPHABET[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(B32_ALPHABET[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in s.trim_end_matches('=').chars() {
        let v = B32_ALPHABET
            .iter()
            .position(|&x| x == c.to_ascii_uppercase() as u8)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// Startpasswort aus AVPILOT_TOKEN, ersatzweise aus dem alten Namen SSHPILOT_TOKEN.
pub fn initial_token_env() -> Option<String> {
    ["AVPILOT_TOKEN", "SSHPILOT_TOKEN"]
        .iter()
        .find_map(|k| crate::appcfg::var(k).ok().filter(|v| !v.trim().is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ldap_rejects_empty_password_before_bind() {
        // Server zeigt absichtlich auf eine nicht erreichbare Adresse: die
        // Prüfung muss VOR jedem Netzwerkzugriff greifen.
        let cfg = LdapConfig {
            enabled: true,
            server: "ldap://192.0.2.1:389".into(),
            ..Default::default()
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let err = rt
            .block_on(ldap_bind_and_groups(&cfg, "alice", ""))
            .unwrap_err();
        assert!(err.to_string().contains("Leeres Passwort"), "{err}");
    }

    #[test]
    fn mapping_lists_are_cleaned_and_new_substring_rules_refused() {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let stored = vec![pair("admin", "g1")];
        let (legacy, exact) = sanitize_mappings(
            &stored,
            vec![pair(" admin ", "g1"), pair("neu", "g2"), pair("", "g1")],
            vec![
                pair("AV-Admins", "g1"),
                pair("AV-Admins", "g1"),
                pair("x", " "),
            ],
        );
        // nur der schon vorhandene Eintrag bleibt Teilstring-Regel
        assert_eq!(legacy, vec![pair("admin", "g1")]);
        // neuer Eintrag aus der alten Liste wird genau verglichen; Doppelte und Leere entfallen
        assert_eq!(exact, vec![pair("AV-Admins", "g1"), pair("neu", "g2")]);
    }

    #[test]
    fn ldap_group_match_is_exact() {
        let dn = "CN=AV-Admins, OU=Gruppen,DC=firma,DC=de";
        assert!(ldap_group_matches(
            "cn=av-admins,ou=gruppen,dc=firma,dc=de",
            dn
        ));
        assert!(ldap_group_matches(
            " CN = AV-Admins ,OU=Gruppen , DC=firma,DC=de",
            dn
        ));
        assert!(ldap_group_matches("av-admins", dn));
        assert!(!ldap_group_matches("admins", dn));
        assert!(!ldap_group_matches("cn=av-admins", dn));
        assert!(!ldap_group_matches("gruppen", dn));
        assert!(!ldap_group_matches("", dn));
        // maskiertes Komma gehört zum Namen
        assert!(ldap_group_matches(
            "Licht\\, Halle 2",
            "CN=Licht\\, Halle 2,OU=x"
        ));
        assert!(oidc_group_matches("AV-Admins", "av-admins"));
        assert!(!oidc_group_matches("admins", "av-admins"));
        assert!(!oidc_group_matches("", ""));
    }

    #[test]
    fn external_groups_exact_and_old_substring_rules() {
        let g = |id: &str| UserGroup {
            id: id.into(),
            name: id.into(),
            admin: false,
            ack_alerts: false,
        };
        let local = vec![g("g-admin"), g("g-licht"), g("g-std")];
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let member = vec!["keine-av-admins".to_string(), "licht".to_string()];
        // genauer Vergleich: "av-admins" trifft "keine-av-admins" nicht
        let exact = resolve_external_groups(
            &local,
            &["g-std".into(), "gibt-es-nicht".into()],
            &[],
            &[pair("av-admins", "g-admin"), pair("LICHT", "g-licht")],
            &member,
            oidc_group_matches,
            "Test",
        );
        assert_eq!(exact, ["g-std", "g-licht"]);
        // alte Teilstring-Regel wirkt weiter; leerer Suchtext trifft nichts mehr
        let legacy = resolve_external_groups(
            &local,
            &[],
            &[pair("av-admins", "g-admin"), pair("", "g-licht")],
            &[],
            &member,
            oidc_group_matches,
            "Test",
        );
        assert_eq!(legacy, ["g-admin"]);
    }

    #[test]
    fn pem_text_is_split_into_certificates() {
        let pem = "Kommentar\n-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n\n-----BEGIN CERTIFICATE-----\nBBB\n-----END CERTIFICATE-----\n-----BEGIN CERTIFICATE-----\nabgeschnitten";
        let certs = pem_certificates(pem);
        assert_eq!(certs.len(), 2);
        assert!(certs[0].contains("AAA") && certs[1].contains("BBB"));
        assert!(pem_certificates("kein PEM").is_empty());
    }

    #[test]
    fn totp_rfc6238_vector() {
        // RFC 6238 Testvektor (SHA1, Secret "12345678901234567890", T=59s → 8 Stellen: 94287082)
        let secret = b"12345678901234567890";
        let step = 59 / TOTP_STEP_SECS;
        let code = totp_code(secret, step);
        assert_eq!(code, "287082");
    }

    #[test]
    fn totp_code_only_once_per_user() {
        let raw = b"replay-test-secret-0123";
        let secret = base32_encode(raw);
        let code = totp_code(raw, (now_epoch() as u64) / TOTP_STEP_SECS);
        assert!(verify_totp_once("replay-a", &secret, &code));
        assert!(
            !verify_totp_once("replay-a", &secret, &code),
            "Code zweimal angenommen"
        );
        assert!(
            !verify_totp_once("REPLAY-A", &secret, &code),
            "Groß-/Kleinschreibung umgeht den Schutz"
        );
        // anderer Benutzer mit demselben Geheimnis: eigener Zähler
        assert!(verify_totp_once("replay-b", &secret, &code));
    }

    #[test]
    fn base32_roundtrip() {
        let data = b"Hello, world!";
        assert_eq!(base32_decode(&base32_encode(data)).unwrap(), data);
    }

    #[test]
    fn password_roundtrip() {
        let h = hash_password("geheim123");
        assert!(verify_password("geheim123", &h));
        assert!(!verify_password("falsch", &h));
        assert!(h.starts_with("pbkdf2$600000$"), "{h}");
        assert!(!hash_needs_upgrade(&h));
        // alter Hash (100 000 Runden) gilt weiter, wird aber als erneuerungsbedürftig erkannt
        let salt = [7u8; 16];
        let old = format!(
            "pbkdf2$100000${}${}",
            hex_encode(&salt),
            hex_encode(&pbkdf2_sha256(b"geheim123", &salt, 100_000))
        );
        assert!(verify_password("geheim123", &old));
        assert!(hash_needs_upgrade(&old));
    }

    #[test]
    fn migration_old_format() {
        let old = r#"{"mode":"password","password_hash":"pbkdf2$100000$abcd$1234","totp_secret":null,"sessions":{"tok1":12345}}"#;
        let f = Auth::parse_and_migrate(old).unwrap();
        assert_eq!(f.users.len(), 1);
        assert_eq!(f.users[0].username, "admin");
        assert_eq!(f.groups.len(), 1);
        assert!(f.groups[0].admin);
        assert_eq!(f.sessions["tok1"].username, "admin");
        assert_eq!(f.sessions["tok1"].exp, 12345);
    }

    #[test]
    fn migration_empty_keeps_open() {
        let f = Auth::parse_and_migrate("{}").unwrap();
        assert!(f.users.is_empty());
    }

    // --- Erzwungener Passwortwechsel -----------------------------------------

    /// Eigenes, leeres Datenverzeichnis pro Test (wird beim Drop entfernt).
    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let p = std::env::temp_dir()
                .join(format!("avpilot-test-{}", uuid::Uuid::new_v4().simple()));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(f)
    }

    fn local_user(name: &str, pw: &str) -> User {
        User {
            id: new_id(),
            username: name.to_string(),
            password_hash: Some(hash_password(pw)),
            totp_secret: None,
            groups: Vec::new(),
            enabled: true,
            created_at: 0,
            ldap: false,
            vault_secret: None,
            must_change_password: false,
            oidc_subject: None,
            ui: UiPrefs::default(),
        }
    }

    #[test]
    fn corrupt_auth_json_never_creates_default_admin() {
        let dir = TempDir::new();
        let path = dir.0.join("auth.json");
        // ohne Sicherung: Start verweigert, Datei bleibt erhalten (plus Kopie)
        std::fs::write(&path, r#"{"users":[{"id":"1","username":"bob""#).unwrap();
        assert!(Auth::load(&dir.0).is_err());
        // auch der nächste Start legt kein Standardkonto an
        assert!(Auth::load(&dir.0).is_err());
        assert!(path.exists());
        assert!(std::fs::read_dir(&dir.0).unwrap().flatten().any(|e| e
            .file_name()
            .to_string_lossy()
            .starts_with("auth.json.defekt-")));
        // mit Sicherung: letzte gute Fassung wird verwendet
        let dir2 = TempDir::new();
        {
            let auth = Auth::load(&dir2.0).unwrap();
            auth.file
                .wr()
                .users
                .push(local_user("carol", "Geheim-Passwort-1"));
            auth.persist();
        }
        Auth::load(&dir2.0).unwrap(); // legt auth.json.bak an
        std::fs::write(dir2.0.join("auth.json"), "kaputt").unwrap();
        let auth = Auth::load(&dir2.0).unwrap();
        assert!(auth.file.rd().users.iter().any(|u| u.username == "carol"));
    }

    #[test]
    fn default_admin_must_change_password() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let users = auth.list_users();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].username, "admin");
        assert!(users[0].must_change_password);
        // Flag überlebt Neustart (persistiert in auth.json)
        let auth = Auth::load(&dir.0).unwrap();
        assert!(auth.list_users()[0].must_change_password);
    }

    #[test]
    fn ui_prefs_per_user_persist_and_validate() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        // Ohne Vorgabe: leer, wird nicht in auth.json geschrieben
        assert!(auth.ui_prefs("admin").is_empty());
        let p = auth
            .set_ui_prefs("admin", Some("fr"), Some("dark"), None)
            .unwrap();
        assert_eq!(p.lang.as_deref(), Some("fr"));
        assert_eq!(p.theme.as_deref(), Some("dark"));
        // Nur übergebene Felder ändern sich
        let p = auth
            .set_ui_prefs("admin", None, Some("light"), None)
            .unwrap();
        assert_eq!(p.lang.as_deref(), Some("fr"));
        assert_eq!(p.theme.as_deref(), Some("light"));
        // Ungültige Werte werden abgelehnt, nichts ändert sich
        assert_eq!(
            auth.set_ui_prefs("admin", Some("xx"), None, None),
            Err("invalid_lang")
        );
        assert_eq!(
            auth.set_ui_prefs("admin", None, Some("time"), None),
            Err("invalid_theme")
        );
        assert_eq!(
            auth.set_ui_prefs("nobody", Some("de"), None, None),
            Err("user_not_found")
        );
        // Überlebt Neustart
        let auth = Auth::load(&dir.0).unwrap();
        assert_eq!(auth.ui_prefs("admin").lang.as_deref(), Some("fr"));
        // Leerer Text = zurück auf Browser-/OS-Vorgabe
        // Barrierefreiheit: an wird gespeichert, aus entfernt das Feld
        let p = auth.set_ui_prefs("admin", None, None, Some(true)).unwrap();
        assert_eq!(p.a11y, Some(true));
        let auth = Auth::load(&dir.0).unwrap();
        assert_eq!(auth.ui_prefs("admin").a11y, Some(true));
        let p = auth.set_ui_prefs("admin", None, None, Some(false)).unwrap();
        assert_eq!(p.a11y, None);
        let p = auth
            .set_ui_prefs("admin", Some(""), Some(""), None)
            .unwrap();
        assert!(p.is_empty());
    }

    #[test]
    fn session_restricted_until_password_changed() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let (token, _, is_admin) =
            block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).unwrap();
        assert!(is_admin);
        let au = auth.is_authenticated(Some(&token)).unwrap();
        assert!(au.must_change_password);
        assert_eq!(auth.default_login_user().as_deref(), Some("admin"));

        auth.change_own_password("admin", Some(DEFAULT_ADMIN_PASSWORD), "neues-geheimnis")
            .unwrap();
        let au = auth.is_authenticated(Some(&token)).unwrap();
        assert!(!au.must_change_password);
        assert_eq!(auth.default_login_user(), None);
        assert!(!auth.list_users()[0].must_change_password);

        // Neues Passwort gilt, Standardpasswort nicht mehr; nach Neustart kein Flag
        let auth = Auth::load(&dir.0).unwrap();
        assert!(!auth.list_users()[0].must_change_password);
        assert!(block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).is_err());
        assert!(block_on(auth.login("admin", Some("neues-geheimnis"), None)).is_ok());
    }

    #[test]
    fn sessions_stored_hashed_and_legacy_tokens_migrated() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let (token, _, _) =
            block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).unwrap();
        let raw = std::fs::read_to_string(dir.0.join("auth.json")).unwrap();
        assert!(!raw.contains(&token), "Token im Klartext in auth.json");
        assert!(raw.contains(&session_key(&token)));
        // Sitzung im Altformat (Token als Schlüssel) wird beim Laden gehasht
        {
            let mut f = auth.file.wr();
            let s = f.sessions.remove(&session_key(&token)).unwrap();
            f.sessions.insert(token.clone(), s);
        }
        auth.persist();
        let auth = Auth::load(&dir.0).unwrap();
        assert!(auth.is_authenticated(Some(&token)).is_some());
        let raw = std::fs::read_to_string(dir.0.join("auth.json")).unwrap();
        assert!(!raw.contains(&format!("\"{token}\"")));
    }

    #[test]
    fn session_ends_after_idle_time_and_max_age() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let (token, exp, _) =
            block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).unwrap();
        let now = now_epoch();
        assert!(exp <= now + 7 * 86_400 && exp > now + 6 * 86_400);
        // 7 Stunden ohne Nutzung: noch gültig, Nutzung wird vermerkt
        auth.file
            .wr()
            .sessions
            .get_mut(&session_key(&token))
            .unwrap()
            .last_seen = now - 7 * 3600;
        assert!(auth.is_authenticated(Some(&token)).is_some());
        let seen = auth.file.rd().sessions[&session_key(&token)].last_seen;
        assert!(seen >= now, "Nutzung nicht vermerkt");
        // 9 Stunden ohne Nutzung: abgemeldet und entfernt
        auth.file
            .wr()
            .sessions
            .get_mut(&session_key(&token))
            .unwrap()
            .last_seen = now - 9 * 3600;
        assert!(auth.is_authenticated(Some(&token)).is_none());
        assert!(auth.session_username(&token).is_none());
        assert!(auth.file.rd().sessions.is_empty());
        // Höchstdauer abgelaufen, obwohl eben genutzt
        let (t2, _, _) = block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).unwrap();
        auth.file
            .wr()
            .sessions
            .get_mut(&session_key(&t2))
            .unwrap()
            .exp = now - 1;
        assert!(auth.is_authenticated(Some(&t2)).is_none());
    }

    #[test]
    fn password_change_can_end_other_sessions() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let (t1, _, _) = block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).unwrap();
        let (t2, _, _) = block_on(auth.login("admin", Some(DEFAULT_ADMIN_PASSWORD), None)).unwrap();
        auth.change_own_password("admin", Some(DEFAULT_ADMIN_PASSWORD), "neues-geheimnis")
            .unwrap();
        assert_eq!(auth.end_other_sessions("admin", Some(&t1)), 1);
        assert!(auth.is_authenticated(Some(&t1)).is_some());
        assert!(auth.is_authenticated(Some(&t2)).is_none());
    }

    #[test]
    fn wrong_totp_gives_same_error_as_wrong_password() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let mut u = local_user("tina", "geheim-12345");
        u.totp_secret = Some(base32_encode(b"tina-totp-secret-0123"));
        auth.file.wr().users.push(u);
        assert_eq!(
            block_on(auth.login("tina", Some("geheim-12345"), Some("000000"))).map(|_| ()),
            Err("invalid_credentials")
        );
        assert_eq!(
            block_on(auth.login("tina", Some("falsch-falsch"), Some("000000"))).map(|_| ()),
            Err("invalid_credentials")
        );
    }

    #[test]
    fn legacy_vault_rekeyed_to_new_rounds_on_login() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        auth.file
            .wr()
            .users
            .push(local_user("vera", "geheim-12345"));
        // Tresor wie bis v1.71: Schlüssel mit 100 000 Runden, Datei ohne "iter"
        let salt = crate::vault::salt(&dir.0, "vera");
        let old = pbkdf2_sha256(b"geheim-12345", &salt, crate::vault::LEGACY_KDF_ITER);
        let entry = crate::vault::VaultEntry {
            password: Some("geraete-pw".into()),
            key_passphrase: None,
        };
        crate::vault::set(&dir.0, "vera", &old, "c1", &entry).unwrap();
        let path = crate::vault::vault_path(&dir.0, "vera");
        let mut v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        v.as_object_mut().unwrap().remove("iter");
        std::fs::write(&path, v.to_string()).unwrap();
        assert_eq!(
            crate::vault::kdf_iter(&dir.0, "vera"),
            crate::vault::LEGACY_KDF_ITER
        );

        let (token, _, _) = block_on(auth.login("vera", Some("geheim-12345"), None)).unwrap();
        assert_eq!(
            crate::vault::kdf_iter(&dir.0, "vera"),
            crate::vault::KDF_ITER
        );
        let key = auth.vault_key_for(&token).unwrap();
        assert_ne!(key, old);
        let got = crate::vault::get(&dir.0, "vera", &key, "c1").unwrap();
        assert_eq!(got.password.as_deref(), Some("geraete-pw"));
        assert!(crate::vault::get(&dir.0, "vera", &old, "c1").is_none());
        // Nächste Anmeldung: gleicher Schlüssel, keine erneute Umschlüsselung
        let (t2, _, _) = block_on(auth.login("vera", Some("geheim-12345"), None)).unwrap();
        assert_eq!(auth.vault_key_for(&t2), Some(key));
    }

    #[test]
    fn change_password_rejects_default_and_unchanged() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        assert_eq!(
            auth.change_own_password(
                "admin",
                Some(DEFAULT_ADMIN_PASSWORD),
                DEFAULT_ADMIN_PASSWORD
            ),
            Err("password_default")
        );
        auth.change_own_password("admin", Some(DEFAULT_ADMIN_PASSWORD), "geheim-123")
            .unwrap();
        assert_eq!(
            auth.change_own_password("admin", Some("geheim-123"), "geheim-123"),
            Err("password_unchanged")
        );
        // Falsches aktuelles Passwort setzt das Flag nicht zurück
        let dir2 = TempDir::new();
        let auth2 = Auth::load(&dir2.0).unwrap();
        assert_eq!(
            auth2.change_own_password("admin", Some("falsch-falsch"), "geheim-123"),
            Err("invalid_credentials")
        );
        assert!(auth2.list_users()[0].must_change_password);
    }

    #[test]
    fn existing_default_passwords_are_flagged() {
        let mut ldap = local_user("ldapuser", DEFAULT_ADMIN_PASSWORD);
        ldap.ldap = true;
        let mut file = AuthFile {
            users: vec![
                local_user("admin", DEFAULT_ADMIN_PASSWORD),
                local_user("alice", "etwas-anderes"),
                ldap,
            ],
            ..Default::default()
        };
        Auth::flag_default_passwords(&mut file);
        assert!(file.users[0].must_change_password);
        assert!(!file.users[1].must_change_password);
        assert!(!file.users[2].must_change_password);
    }

    #[test]
    fn must_change_password_serde() {
        // Altes auth.json ohne Feld → false
        let f = Auth::parse_and_migrate(
            r#"{"users":[{"id":"1","username":"bob","groups":[],"enabled":true}]}"#,
        )
        .unwrap();
        assert!(!f.users[0].must_change_password);
        // false wird nicht geschrieben, true schon
        let mut u = local_user("bob", "geheim-123");
        assert!(!serde_json::to_string(&u)
            .unwrap()
            .contains("must_change_password"));
        u.must_change_password = true;
        assert!(serde_json::to_string(&u)
            .unwrap()
            .contains("\"must_change_password\":true"));
    }

    #[test]
    fn allowed_paths_while_password_change_required() {
        for p in [
            "/api/auth/status",
            "/api/auth/login",
            "/api/auth/logout",
            "/api/auth/password",
            "/api/auth/prefs",
        ] {
            assert!(allowed_while_password_change_required(p), "{p}");
        }
        for p in [
            "/api/state",
            "/api/users",
            "/api/auth/unlock",
            "/api/auth/totp/begin",
            "/ws/terminal",
        ] {
            assert!(!allowed_while_password_change_required(p), "{p}");
        }
    }

    #[test]
    fn ws_ticket_single_use() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let ticket = auth.issue_ws_ticket("session-token-123");
        assert!(ticket.len() >= 32);
        // Erster Konsum liefert das Session-Token, zweiter schlägt fehl (Einmal-Ticket)
        assert_eq!(
            auth.consume_ws_ticket(&ticket).as_deref(),
            Some("session-token-123")
        );
        assert!(auth.consume_ws_ticket(&ticket).is_none());
        // Unbekannte Tickets werden abgelehnt
        assert!(auth.consume_ws_ticket("unbekannt").is_none());
        // Ticket-Arten sind getrennt: kein Tausch über die jeweils andere Art
        let ws = auth.issue_ws_ticket("tok-a");
        assert!(auth.consume_login_ticket(&ws).is_none());
        assert!(auth.consume_login_ticket(&format!("ws:{ws}")).is_none());
        assert_eq!(auth.consume_ws_ticket(&ws).as_deref(), Some("tok-a"));
        let lg = auth.issue_login_ticket("tok-b");
        assert!(auth.consume_ws_ticket(&lg).is_none());
        assert_eq!(auth.consume_login_ticket(&lg).as_deref(), Some("tok-b"));
    }

    #[test]
    fn ws_ticket_expires() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        let ticket = auth.issue_ws_ticket("tok");
        // Ablauf direkt in der Map simulieren (kein Sleep nötig)
        auth.ws_tickets
            .lk()
            .get_mut(&format!("ws:{ticket}"))
            .unwrap()
            .1 = now_epoch() - 1;
        assert!(auth.consume_ws_ticket(&ticket).is_none());
    }

    #[test]
    fn user_lock_applies_per_source_address() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        for _ in 0..LOGIN_MAX_FAILS {
            let r = block_on(auth.login_from("Admin", Some("falsch"), None, "203.0.113.9"));
            assert!(r.is_err());
        }
        // Von dieser Adresse ist das Konto gesperrt, auch mit richtigem Passwort
        assert_eq!(
            block_on(auth.login_from("admin", Some(DEFAULT_ADMIN_PASSWORD), None, "203.0.113.9"))
                .map(|_| ()),
            Err("too_many_attempts")
        );
        // Von einer anderen Adresse meldet sich derselbe Benutzer weiter an
        assert!(block_on(auth.login_from(
            "admin",
            Some(DEFAULT_ADMIN_PASSWORD),
            None,
            "203.0.113.10"
        ))
        .is_ok());
        // Speicher bleibt begrenzt: abgelaufene Einträge fallen beim Aufräumen weg
        {
            let mut f = auth.login_fails.lk();
            for i in 0..LOGIN_FAILS_MAX_ENTRIES {
                f.insert(format!("x\n{i}"), (1, 0));
            }
        }
        let _ = block_on(auth.login_from("admin", Some("falsch"), None, "203.0.113.11"));
        assert!(auth.login_fails.lk().len() <= 2);
    }

    #[test]
    fn ip_rate_limit_locks_after_max_fails() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        for _ in 0..LOGIN_IP_MAX_FAILS {
            auth.ip_rate_note("203.0.113.9", false);
        }
        assert_eq!(auth.ip_rate_check("203.0.113.9"), Err("too_many_attempts"));
        // Andere IPs sind nicht betroffen; Erfolg setzt zurück
        assert!(auth.ip_rate_check("203.0.113.10").is_ok());
        auth.ip_rate_note("203.0.113.10", false);
        auth.ip_rate_note("203.0.113.10", true);
        assert!(auth.ip_rate_check("203.0.113.10").is_ok());
        // Sperre läuft ab
        auth.login_fails_ip.lk().get_mut("203.0.113.9").unwrap().1 = now_epoch() - 1;
        assert!(auth.ip_rate_check("203.0.113.9").is_ok());
    }

    fn auth_with_oidc(dir: &TempDir) -> Auth {
        let auth = Auth::load(&dir.0).unwrap();
        auth.change_own_password("admin", Some(DEFAULT_ADMIN_PASSWORD), "neues-geheimnis")
            .unwrap();
        auth.set_oidc_config(OidcConfig {
            enabled: true,
            issuer: "https://idp.example".into(),
            client_id: "avpilot".into(),
            auto_provision: true,
            ..Default::default()
        });
        auth
    }

    #[test]
    fn oidc_never_takes_over_local_accounts() {
        let dir = TempDir::new();
        let auth = auth_with_oidc(&dir);
        let before = auth.list_users()[0].groups.clone();
        assert_eq!(
            auth.provision_oidc_user("Admin", "https://idp.example|evil", &[]),
            Err("oidc_username_taken")
        );
        let admin = &auth.list_users()[0];
        assert_eq!(admin.groups, before);
        assert!(admin.oidc_subject.is_none());
    }

    #[test]
    fn oidc_maps_by_subject_not_by_name() {
        let dir = TempDir::new();
        let auth = auth_with_oidc(&dir);
        assert_eq!(
            auth.provision_oidc_user("anna", "https://idp.example|1", &[])
                .unwrap(),
            "anna"
        );
        // Umbenennung beim IdP: gleiches Konto
        assert_eq!(
            auth.provision_oidc_user("anna.neu", "https://idp.example|1", &[])
                .unwrap(),
            "anna"
        );
        // Anderes IdP-Konto mit gleichem Namen: abgelehnt
        assert_eq!(
            auth.provision_oidc_user("anna", "https://idp.example|2", &[]),
            Err("oidc_username_taken")
        );
        assert_eq!(auth.list_users().len(), 2);
    }

    #[test]
    fn oidc_disabled_account_stays_disabled() {
        let dir = TempDir::new();
        let auth = auth_with_oidc(&dir);
        auth.provision_oidc_user("anna", "https://idp.example|1", &[])
            .unwrap();
        let id = auth
            .list_users()
            .iter()
            .find(|u| u.username == "anna")
            .unwrap()
            .id
            .clone();
        auth.update_user(&id, None, None, Some(false), "admin")
            .unwrap();
        assert!(auth
            .provision_oidc_user("anna", "https://idp.example|1", &[])
            .is_err());
        assert!(
            !auth
                .list_users()
                .iter()
                .find(|u| u.username == "anna")
                .unwrap()
                .enabled
        );
    }

    #[test]
    fn oidc_binds_legacy_account_once() {
        let dir = TempDir::new();
        let auth = auth_with_oidc(&dir);
        {
            let mut f = auth.file.wr();
            let mut u = local_user("bert", "x");
            u.password_hash = None;
            u.ldap = true;
            u.vault_secret = Some("v".into());
            f.users.push(u);
        }
        assert_eq!(
            auth.provision_oidc_user("bert", "https://idp.example|b", &[])
                .unwrap(),
            "bert"
        );
        // Danach fest gebunden: ein anderes Subject mit dem Namen kommt nicht mehr rein
        assert!(auth
            .provision_oidc_user("bert", "https://idp.example|x", &[])
            .is_err());
    }

    #[test]
    fn ldap_provision_never_takes_over_or_reenables() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        auth.set_ldap_config(LdapConfig {
            enabled: true,
            auto_provision: true,
            ..Default::default()
        });
        {
            let mut f = auth.file.wr();
            f.users.push(local_user("carl", "geheimnis1"));
            let mut d = local_user("dora", "x");
            d.password_hash = None;
            d.ldap = true;
            d.enabled = false;
            f.users.push(d);
        }
        assert!(auth.provision_ldap_user("carl", &[]).is_err());
        assert!(
            !auth
                .list_users()
                .iter()
                .find(|u| u.username == "carl")
                .unwrap()
                .ldap
        );
        assert!(auth.provision_ldap_user("dora", &[]).is_err());
        assert!(
            !auth
                .list_users()
                .iter()
                .find(|u| u.username == "dora")
                .unwrap()
                .enabled
        );
        // Gesperrter Benutzer: Login scheitert, ohne LDAP zu fragen
        assert_eq!(
            block_on(auth.login("dora", Some("pw"), None)),
            Err("invalid_credentials")
        );
        // Neuer LDAP-Benutzer wird weiterhin angelegt
        assert!(auth.provision_ldap_user("emil", &[]).is_ok());
    }

    #[test]
    fn sftp_password_rules() {
        let dir = TempDir::new();
        let auth = Auth::load(&dir.0).unwrap();
        // Standardpasswort: abgelehnt, bis es geändert ist
        assert_eq!(
            auth.verify_sftp_password("admin", DEFAULT_ADMIN_PASSWORD, "192.0.2.1"),
            Err("password_change_required")
        );
        auth.change_own_password("admin", Some(DEFAULT_ADMIN_PASSWORD), "neues-geheimnis")
            .unwrap();
        assert_eq!(
            auth.verify_sftp_password("ADMIN", "neues-geheimnis", "192.0.2.1")
                .unwrap(),
            "admin"
        );
        // Mit TOTP: Passwort allein reicht nicht
        auth.file.wr().users[0].totp_secret = Some(base32_encode(b"12345678901234567890"));
        assert_eq!(
            auth.verify_sftp_password("admin", "neues-geheimnis", "192.0.2.1"),
            Err("totp_required")
        );
        auth.file.wr().users[0].totp_secret = None;
        // Login-Bremse greift
        for _ in 0..LOGIN_MAX_FAILS {
            let _ = auth.verify_sftp_password("admin", "falsch", "192.0.2.2");
        }
        assert_eq!(
            auth.verify_sftp_password("admin", "neues-geheimnis", "192.0.2.2"),
            Err("too_many_attempts")
        );
        // … aber nur für die Adresse, von der die Fehlversuche kamen
        assert_eq!(
            auth.verify_sftp_password("admin", "neues-geheimnis", "192.0.2.3"),
            Ok("admin".to_string())
        );
    }
}
