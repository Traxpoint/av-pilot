use anyhow::{anyhow, bail, Context, Result};
use ssh2::{CheckResult, KnownHostFileKind, Session};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use crate::models::{AuthMethod, Connection};

/// Baut eine authentifizierte SSH-Session auf (inkl. Host-Key-Prüfung mit TOFU).
pub fn open_session(conn: &Connection, data_dir: &Path) -> Result<Session> {
    let addr_str = if conn.host.contains(':') {
        format!("[{}]:{}", conn.host, conn.port)
    } else {
        format!("{}:{}", conn.host, conn.port)
    };
    let mut addrs = addr_str
        .to_socket_addrs()
        .with_context(|| format!("Hostname '{}' kann nicht aufgelöst werden", conn.host))?;
    let addr = addrs
        .next()
        .ok_or_else(|| anyhow!("keine Adresse für '{}' gefunden", conn.host))?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10))
        .with_context(|| format!("TCP-Verbindung zu {addr_str} fehlgeschlagen"))?;
    let _ = tcp.set_nodelay(true);

    let mut sess = Session::new()?;
    sess.set_tcp_stream(tcp);
    sess.handshake().context("SSH-Handshake fehlgeschlagen")?;

    check_host_key(&sess, &conn.host, conn.port, data_dir)?;

    sess.set_timeout(15000);
    match conn.auth_method {
        AuthMethod::Password => {
            sess.userauth_password(&conn.username, conn.password.as_deref().unwrap_or(""))
                .context("Passwort-Authentifizierung fehlgeschlagen")?;
        }
        AuthMethod::Key => {
            let key_id = conn
                .key_id
                .as_deref()
                .ok_or_else(|| anyhow!("Kein Schlüssel ausgewählt"))?;
            if !key_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                bail!("Ungültige Schlüssel-ID");
            }
            let priv_path = data_dir.join("keys").join(key_id);
            let pub_path = priv_path.with_extension("pub");
            sess.userauth_pubkey_file(
                &conn.username,
                Some(&pub_path),
                &priv_path,
                conn.key_passphrase
                    .as_deref()
                    .filter(|p| !p.is_empty()),
            )
            .context("Schlüssel-Authentifizierung fehlgeschlagen")?;
        }
    }
    if !sess.authenticated() {
        bail!("Authentifizierung fehlgeschlagen");
    }
    Ok(sess)
}

/// Host-Key-Verifizierung mit Trust-On-First-Use gegen data/known_hosts.
fn check_host_key(sess: &Session, host: &str, port: u16, data_dir: &Path) -> Result<()> {
    let (key, kind) = sess
        .host_key()
        .ok_or_else(|| anyhow!("Server hat keinen Host-Key gesendet"))?;
    let fmt: ssh2::KnownHostKeyFormat = kind.into();
    if matches!(fmt, ssh2::KnownHostKeyFormat::Unknown) {
        return Ok(()); // Schlüsseltyp kann nicht abgelegt werden – nichts zu prüfen
    }
    let kh_path = data_dir.join("known_hosts");
    let mut kh = sess.known_hosts()?;
    if kh_path.exists() {
        let _ = kh.read_file(&kh_path, KnownHostFileKind::OpenSSH);
    }
    match kh.check_port(host, port, key) {
        CheckResult::Match => Ok(()),
        CheckResult::NotFound => {
            let display_host = if port == 22 {
                host.to_string()
            } else {
                format!("[{host}]:{port}")
            };
            kh.add(&display_host, key, "sshpilot-web", fmt)?;
            kh.write_file(&kh_path, KnownHostFileKind::OpenSSH)?;
            Ok(())
        }
        CheckResult::Mismatch => bail!(
            "HOST-KEY HAT SICH GEÄNDERT für {host}:{port}! Möglicher Man-in-the-Middle-Angriff. \
             Falls die Änderung erwartet war, den Eintrag in data/known_hosts entfernen."
        ),
        CheckResult::Failure => bail!("Known-Hosts-Prüfung fehlgeschlagen"),
    }
}

/// Entspricht ssh-copy-id: installiert einen öffentlichen Schlüssel auf dem Server.
pub fn install_public_key(conn: &Connection, data_dir: &Path, public_key: &str) -> Result<String> {
    let public_key = public_key.trim();
    if public_key.contains('\'') || public_key.contains('\n') {
        bail!("Ungültiger öffentlicher Schlüssel");
    }
    let sess = open_session(conn, data_dir)?;
    let mut ch = sess.channel_session()?;
    let cmd = format!(
        "mkdir -p ~/.ssh && chmod 700 ~/.ssh && touch ~/.ssh/authorized_keys && \
         chmod 600 ~/.ssh/authorized_keys && \
         (grep -qxF '{public_key}' ~/.ssh/authorized_keys || echo '{public_key}' >> ~/.ssh/authorized_keys) && \
         echo SSHPILOT_OK"
    );
    ch.exec(&cmd)?;
    let mut out = String::new();
    ch.read_to_string(&mut out)?;
    let _ = ch.send_eof();
    ch.wait_close()?;
    if out.contains("SSHPILOT_OK") {
        Ok("Schlüssel wurde auf dem Server installiert (authorized_keys).".to_string())
    } else {
        let _ = ch.close();
        bail!("Server bestätigte die Installation nicht: {out}")
    }
}

/// Führt ein Kommando aus und gibt (stdout, exit_status) zurück. Genutzt für Verbindungstests.
pub fn run_command(conn: &Connection, data_dir: &Path, cmd: &str) -> Result<(String, i32)> {
    let sess = open_session(conn, data_dir)?;
    let mut ch = sess.channel_session()?;
    ch.exec(cmd)?;
    let mut out = String::new();
    ch.read_to_string(&mut out)?;
    ch.wait_close()?;
    let status = ch.exit_status().unwrap_or(-1);
    let _ = sess.disconnect(None, "", None);
    Ok((out, status))
}

/// Schreibt Dateiinhalte (für Schlüsseldateien) mit restriktiven Rechten.
pub fn write_private_file(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    f.write_all(content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
