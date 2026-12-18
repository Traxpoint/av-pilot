use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    /// Ersteller (nur er und Admins dürfen den Ordner ändern/löschen); None = nur Admins
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum AuthMethod {
    #[default]
    Password,
    Key,
    /// Kurzlebiges SSH-Benutzerzertifikat der eigenen SSH-CA (seit v1.75, sshca.rs)
    #[serde(rename = "sshca")]
    SshCa,
}

/// Verbindungsprotokoll: SSH (Terminal/SFTP), RDP oder VNC (Remote-Desktop), Telnet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum Protocol {
    #[default]
    Ssh,
    Rdp,
    Vnc,
    Telnet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ForwardType {
    Local,
    Remote,
    Dynamic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForwardRule {
    pub id: String,
    #[serde(rename = "type")]
    pub ftype: ForwardType,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_bind_addr")]
    pub bind_addr: String,
    pub bind_port: u16,
    #[serde(default)]
    pub target_host: String,
    #[serde(default)]
    pub target_port: u16,
    /// SOCKS5-Benutzername (RFC 1929). Pflicht bei dynamischer Weiterleitung
    /// auf einer Nicht-Loopback-Adresse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socks_user: Option<String>,
    /// SOCKS5-Passwort als PBKDF2-Hash. Wird nie an den Browser ausgeliefert
    /// (siehe api::public_conn).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socks_pass_hash: Option<String>,
    /// Nur Eingabe: neues SOCKS5-Passwort im Klartext (wird beim Speichern
    /// gehasht, nie gespeichert oder ausgeliefert).
    #[serde(default, skip_serializing)]
    pub socks_pass: Option<String>,
    /// Nur Ausgabe: ist ein SOCKS5-Passwort gesetzt?
    #[serde(
        default,
        skip_deserializing,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub socks_pass_set: bool,
}

fn default_bind_addr() -> String {
    "127.0.0.1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group_id: Option<String>,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub auth_method: AuthMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default)]
    pub key_id: Option<String>,
    #[serde(default)]
    pub key_passphrase: Option<String>,
    #[serde(default)]
    pub forwards: Vec<ForwardRule>,
    #[serde(default)]
    pub notes: String,
    /// Protokoll der Verbindung (Standard: SSH)
    #[serde(default)]
    pub protocol: Protocol,
    /// Windows-Domäne (nur RDP)
    #[serde(default)]
    pub domain: Option<String>,
    /// Gewünschte Desktop-Auflösung (nur RDP; VNC liefert die Server-Auflösung)
    #[serde(default)]
    pub desktop_width: Option<u16>,
    #[serde(default)]
    pub desktop_height: Option<u16>,
    /// Sichtbar nur für Mitglieder dieser Benutzergruppen (leer = alle)
    #[serde(default)]
    pub allowed_groups: Vec<String>,
    /// Besitzer: nur dieser Benutzer sieht/ändert die Verbindung inkl. Zugangsdaten.
    /// None = ältere geteilte Verbindung (Sichtbarkeit via allowed_groups).
    #[serde(default)]
    pub owner: Option<String>,
    /// Post-Login-Befehle: werden nach dem SSH-/Telnet-Login automatisch
    /// ausgeführt (ein Befehl pro Eintrag, leer = deaktiviert).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_login: Vec<String>,
    /// Team-Verbindung: Zugangsdaten liegen im Team-Tresor; Mitglieder mit
    /// Sichtrecht dürfen sie NUTZEN (Terminal/SFTP/Forwards), aber nicht einsehen.
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub share_credentials: bool,
    /// Bastion/ProxyJump: ID einer anderen SSH-Verbindung, über die der
    /// Verbindungsaufbau läuft (eine Ebene, keine Ketten).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jump_id: Option<String>,
    /// Ausgehende Schnittstelle (SO_BINDTODEVICE, z. B. "eth1") für Multi-LAN-
    /// Setups. Leer = automatische Routing-Tabelle. Robust gegenüber DHCP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind_device: Option<String>,
    /// Aufgelöste Bastion-Verbindung inkl. Zugangsdaten (nur zur Laufzeit,
    /// wird von visible_conn_for_use befüllt, niemals serialisiert).
    #[serde(skip)]
    pub jump: Option<Box<Connection>>,
    /// Anmeldeart SSH-Zertifikat: Benutzer und Principals (nur zur Laufzeit,
    /// von visible_conn_for_use/sshca::attach befüllt, niemals serialisiert).
    #[serde(skip)]
    pub ssh_ca: Option<std::sync::Arc<crate::sshca::ConnCtx>>,
}

fn is_false_bool(b: &bool) -> bool {
    !*b
}

/// Eintrag der Makro-/Skript-Bibliothek (früher „Snippet“; ein Befehl pro Zeile in `commands`).
///
/// - `kind` = "macro": Zeilen werden einzeln (getrimmt, ohne Leerzeilen) ausgeführt.
/// - `kind` = "script": `commands` enthält die Zeilen des Skripts unverändert; Multi-Exec führt
///   es als Ganzes aus (mit Shebang über den genannten Interpreter, siehe `macros::script_command`).
/// - `category` ist der Ordnerpfad ("Ordner/Unterordner"), leer = oberste Ebene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snippet {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    pub commands: Vec<String>,
    /// Besitzer (Ersteller); None = Legacy/geteilt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default = "default_macro_kind")]
    pub kind: String,
    /// Eigene Platzhalter {NAME} mit Vorgabewert, abgefragt vor dem Ausführen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<MacroVar>,
    /// Für andere freigegeben (alle bzw. nur `allowed_groups`); nur lesen/ausführen.
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub shared: bool,
    /// Einschränkung der Freigabe auf Benutzergruppen (nur Admins setzen sie).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_groups: Vec<String>,
    #[serde(default)]
    pub updated_at: i64,
}

pub fn default_macro_kind() -> String {
    "macro".to_string()
}

/// Eigene Variable eines Makros/Skripts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MacroVar {
    pub name: String,
    #[serde(default)]
    pub default: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// Platzhalter in Befehlen ersetzen: {host}, {username}, {port}.
pub fn substitute_placeholders(cmd: &str, conn: &Connection) -> String {
    cmd.replace("{host}", &conn.host)
        .replace("{username}", &conn.username)
        .replace("{port}", &conn.port.to_string())
}

fn default_port() -> u16 {
    22
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyRecord {
    pub id: String,
    pub name: String,
    pub key_type: String,
    pub public_key: String,
    pub fingerprint: String,
    pub has_passphrase: bool,
    pub created_at: i64,
    /// Besitzer (Ersteller); None = Legacy/geteilt (Bestände vor der Besitzerregel).
    /// Nicht-Admins dürfen fremde private Schlüssel weder nutzen noch exportieren/löschen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareFile {
    pub id: String,
    pub device_type: String,
    pub version: String,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_groups: Vec<String>,
    pub uploaded_by: String,
    pub uploaded_at: i64,
    /// Empfohlene Version für diesen Gerätetyp (max. eine pro Typ)
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub is_current: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    #[serde(default)]
    pub keys: Vec<KeyRecord>,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    #[serde(default)]
    pub firmware: Vec<FirmwareFile>,
}

pub fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Prüft eine ID aus externen Quellen (z. B. Import): nur `[A-Za-z0-9-]`,
/// 1–64 Zeichen. IDs werden u. a. als Dateinamen unter `keys/` verwendet –
/// `../` o. Ä. würde sonst Dateien außerhalb des Datenverzeichnisses schreiben.
pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_id_accepts_uuid() {
        assert!(is_safe_id(&new_id()));
        assert!(is_safe_id("abc-123"));
    }

    #[test]
    fn safe_id_rejects_paths_and_junk() {
        for bad in [
            "",
            "../known_hosts",
            "a/b",
            "a\\b",
            ".",
            "..",
            "a b",
            "x.pub",
            &"a".repeat(65),
        ] {
            assert!(!is_safe_id(bad), "{bad:?} sollte abgelehnt werden");
        }
    }
}
