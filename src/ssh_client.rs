use anyhow::{anyhow, bail, Context, Result};
use ssh2::{CheckResult, KnownHostFileKind, Session};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use crate::models::{AuthMethod, Connection};

/// Zeitlimit für blockierende libssh2-Aufrufe (Handshake, Anmeldung, Lesen).
const SSH_TIMEOUT_MS: u32 = 15000;

/// TCP-Verbindung mit optionaler Schnittstellenbindung (SO_BINDTODEVICE)
/// für Multi-LAN-Setups. Ohne bind_device = bisheriges Verhalten.
pub fn tcp_connect(
    addr: std::net::SocketAddr,
    bind_device: Option<&str>,
) -> std::io::Result<TcpStream> {
    if bind_device.is_none() {
        return TcpStream::connect_timeout(&addr, Duration::from_secs(10));
    }
    let domain = match addr {
        std::net::SocketAddr::V4(_) => socket2::Domain::IPV4,
        std::net::SocketAddr::V6(_) => socket2::Domain::IPV6,
    };
    let socket = socket2::Socket::new(domain, socket2::Type::STREAM, None)?;
    if let Some(dev) = bind_device {
        crate::netif::bind_socket(&socket, dev, addr.is_ipv6(), true)?;
    }
    socket.connect_timeout(&socket2::SockAddr::from(addr), Duration::from_secs(10))?;
    Ok(socket.into())
}

/// Baut eine authentifizierte SSH-Session auf (inkl. Host-Key-Prüfung mit TOFU).
/// Bei gesetzter Bastion (conn.jump) läuft der Aufbau über eine zweite
/// SSH-Session; ein lokaler TCP-Bridge-Thread verbindet den direct-tcpip-
/// Kanal mit einem lokalen Socket (set_tcp_stream benötigt AsRawFd).
pub fn open_session(conn: &Connection, data_dir: &Path) -> Result<Session> {
    let mut sess = Session::new()?;

    if let Some(jump) = &conn.jump {
        // Bastion: eigene SSH-Session zum Jump-Host (keine Ketten, jump.jump = None)
        let jsess = open_session(jump, data_dir)
            .with_context(|| format!("Bastion-Verbindung zu {} fehlgeschlagen", jump.host))?;
        let dch = jsess
            .channel_direct_tcpip(&conn.host, conn.port, None)
            .with_context(|| {
                format!(
                    "Direktkanal über Bastion {} zu {}:{} fehlgeschlagen",
                    jump.host, conn.host, conn.port
                )
            })?;
        let tcp = local_bridge(jsess, dch)?;
        sess.set_tcp_stream(tcp);
    } else {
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
        let tcp = tcp_connect(addr, conn.bind_device.as_deref())
            .with_context(|| format!("TCP-Verbindung zu {addr_str} fehlgeschlagen"))?;
        let _ = tcp.set_nodelay(true);
        sess.set_tcp_stream(tcp);
    }
    // Zeitlimit schon für den Handshake: eine Gegenstelle, die TCP annimmt und
    // dann schweigt, würde den Thread sonst dauerhaft blockieren.
    sess.set_timeout(SSH_TIMEOUT_MS);
    sess.handshake().context("SSH-Handshake fehlgeschlagen")?;

    check_host_key(&sess, &conn.host, conn.port, data_dir)?;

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
                conn.key_passphrase.as_deref().filter(|p| !p.is_empty()),
            )
            .context("Schlüssel-Authentifizierung fehlgeschlagen")?;
        }
        AuthMethod::SshCa => {
            let ctx = conn.ssh_ca.as_deref().ok_or_else(|| {
                anyhow!("SSH-Zertifikat: kein angemeldeter Benutzer für diese Verbindung")
            })?;
            let (cert, key) = crate::sshca::ephemeral(data_dir, ctx, &conn.username, &conn.name)?;
            sess.userauth_pubkey_memory(&conn.username, Some(&cert), &key, None)
                .context("Anmeldung mit SSH-Zertifikat fehlgeschlagen (vertraut das Gerät der SSH-CA? TrustedUserCAKeys)")?;
        }
    }
    if !sess.authenticated() {
        bail!("Authentifizierung fehlgeschlagen");
    }
    Ok(sess)
}

/// Lokale TCP-Bridge: verbindet einen direct-tcpip-Kanal (Bastion) mit einem
/// lokalen Socket. Ein Pump-Thread überträgt in beide Richtungen; die Bastion-
/// Session lebt dabei im Thread weiter.
fn local_bridge(jsess: Session, mut dch: ssh2::Channel) -> Result<TcpStream> {
    use std::net::TcpListener;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        let (mut tcp, _) = match listener.accept() {
            Ok(v) => v,
            Err(_) => return,
        };
        let _ = tcp.set_nonblocking(true);
        jsess.set_blocking(false);
        let mut b1 = [0u8; 16384];
        let mut b2 = [0u8; 16384];
        loop {
            let mut progress = false;
            match tcp.read(&mut b1) {
                Ok(0) => return,
                Ok(n) => {
                    if write_all_retry(&mut dch, &b1[..n]).is_err() {
                        return;
                    }
                    progress = true;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
            match dch.read(&mut b2) {
                Ok(0) => return,
                Ok(n) => {
                    if write_all_retry(&mut tcp, &b2[..n]).is_err() {
                        return;
                    }
                    progress = true;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
            if !progress {
                std::thread::sleep(Duration::from_millis(3));
            }
        }
    });
    Ok(TcpStream::connect(("127.0.0.1", port))?)
}

/// Schreibt alles auf ein nicht blockierendes Ziel: `WouldBlock` heißt nur
/// „gerade nicht aufnahmefähig“ und wird kurz abgewartet statt als Fehler
/// gewertet (`write_all` bräche ab und verlöre den Rest). Gibt nach
/// `BRIDGE_STALL` ohne Fortschritt auf.
fn write_all_retry<W: Write>(w: &mut W, mut buf: &[u8]) -> std::io::Result<()> {
    const BRIDGE_STALL: Duration = Duration::from_secs(60);
    let mut last_progress = std::time::Instant::now();
    while !buf.is_empty() {
        match w.write(buf) {
            Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
            Ok(n) => {
                buf = &buf[n..];
                last_progress = std::time::Instant::now();
            }
            Err(ref e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                if last_progress.elapsed() > BRIDGE_STALL {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Host-Key-Verifizierung: gültige Host-Zertifikate der eigenen SSH-CA werden ohne
/// Rückfrage angenommen; sonst Trust-On-First-Use gegen data/known_hosts (bei Zertifikaten
/// fremder CAs auf dem enthaltenen Schlüssel). Im strikten Modus der SSH-CA
/// (`hosts_require_cert`) werden unbekannte Geräte ohne Zertifikat abgelehnt.
fn check_host_key(sess: &Session, host: &str, port: u16, data_dir: &Path) -> Result<()> {
    let (key, kind) = sess
        .host_key()
        .ok_or_else(|| anyhow!("Server hat keinen Host-Key gesendet"))?;
    let (blob, fmt, cert_note) = match crate::sshca::check_host_blob(data_dir, key, host) {
        Some(crate::sshca::HostCheck::Trusted) => return Ok(()),
        Some(crate::sshca::HostCheck::Plain(raw, alg, why)) => (raw, known_format(&alg), why),
        None => {
            let fmt: ssh2::KnownHostKeyFormat = kind.into();
            (key.to_vec(), fmt, None)
        }
    };
    if matches!(fmt, ssh2::KnownHostKeyFormat::Unknown) {
        // Ohne ablegbaren Typ wäre jeder Schlüssel „passend“ (kein Schutz vor
        // Man-in-the-Middle) – solche Server lehnen wir ab (Audit N6).
        bail!("Host-Key-Typ des Servers wird nicht unterstützt – Verbindung abgelehnt (keine Prüfung möglich)");
    }
    let kh_path = data_dir.join("known_hosts");
    // Lesen, Prüfen, Ergänzen und Schreiben unter derselben Sperre wie das
    // Entfernen in hostkeys.rs: parallele Sitzungen (Multi-Exec, Tunnel)
    // überschreiben sich sonst gegenseitig.
    let _guard = crate::hostkeys::lock();
    let mut kh = sess.known_hosts()?;
    if kh_path.exists() {
        // Eine unlesbare Datei darf nicht als „leer“ gelten: sonst würden alle
        // Hosts neu gelernt – auch solche mit geändertem Schlüssel.
        kh.read_file(&kh_path, KnownHostFileKind::OpenSSH)
            .map_err(|e| {
                anyhow!(
                    "data/known_hosts ist nicht lesbar ({e}) – Verbindung abgelehnt. \
                     Datei prüfen oder entfernen, dann werden die Host-Keys neu gelernt."
                )
            })?;
    }
    match kh.check_port(host, port, &blob) {
        CheckResult::Match => Ok(()),
        CheckResult::NotFound => {
            if crate::sshca::hosts_require_cert(data_dir) {
                bail!(
                    "Unbekannter Host-Key von {host}:{port} ohne gültiges Host-Zertifikat der SSH-CA{} – \
                     abgelehnt (SSH-CA: nur Geräte mit Host-Zertifikat). Host-Schlüssel unter \
                     Schlüsselverwaltung → SSH-CA signieren oder die Einstellung ausschalten.",
                    cert_note.map(|n| format!(" ({n})")).unwrap_or_default()
                );
            }
            let display_host = if port == 22 {
                host.to_string()
            } else {
                format!("[{host}]:{port}")
            };
            kh.add(&display_host, &blob, "av-pilot", fmt)?;
            // Erst vollständig in eine Nachbardatei, dann umbenennen: ein
            // Absturz mitten im Schreiben hinterlässt keine halbe Datei.
            let tmp = data_dir.join("known_hosts.tmp");
            let _ = std::fs::remove_file(&tmp);
            kh.write_file(&tmp, KnownHostFileKind::OpenSSH)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            std::fs::rename(&tmp, &kh_path)?;
            Ok(())
        }
        CheckResult::Mismatch => bail!(
            "HOST-KEY HAT SICH GEÄNDERT für {host}:{port}! Möglicher Man-in-the-Middle-Angriff. \
             Falls die Änderung erwartet war, den Eintrag in data/known_hosts entfernen."
        ),
        CheckResult::Failure => bail!("Known-Hosts-Prüfung fehlgeschlagen"),
    }
}

/// known_hosts-Typ zu einem Schlüsselalgorithmus (für Schlüssel aus Host-Zertifikaten).
fn known_format(alg: &ssh_key::Algorithm) -> ssh2::KnownHostKeyFormat {
    use ssh2::KnownHostKeyFormat as F;
    use ssh_key::{Algorithm as A, EcdsaCurve as C};
    match alg {
        A::Ed25519 => F::Ed25519,
        A::Rsa { .. } => F::SshRsa,
        A::Ecdsa { curve: C::NistP256 } => F::Ecdsa256,
        A::Ecdsa { curve: C::NistP384 } => F::Ecdsa384,
        A::Ecdsa { curve: C::NistP521 } => F::Ecdsa521,
        _ => F::Unknown,
    }
}

/// Host-Schlüssel eines Geräts holen (nach der normalen Prüfung und Anmeldung). Sendet das
/// Gerät schon ein Host-Zertifikat, wird der enthaltene Schlüssel geliefert.
pub fn fetch_host_key(conn: &Connection, data_dir: &Path) -> Result<ssh_key::public::KeyData> {
    let sess = open_session(conn, data_dir)?;
    let (blob, _) = sess
        .host_key()
        .ok_or_else(|| anyhow!("Server hat keinen Host-Key gesendet"))?;
    if let Ok(c) = ssh_key::Certificate::from_bytes(blob) {
        return Ok(c.public_key().clone());
    }
    let k = ssh_key::PublicKey::from_bytes(blob)
        .map_err(|e| anyhow!("Host-Schlüssel nicht lesbar: {e}"))?;
    Ok(k.key_data().clone())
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
         echo AVPILOT_OK"
    );
    ch.exec(&cmd)?;
    let mut out = String::new();
    ch.read_to_string(&mut out)?;
    let _ = ch.send_eof();
    ch.wait_close()?;
    if out.contains("AVPILOT_OK") {
        Ok("Schlüssel wurde auf dem Server installiert (authorized_keys).".to_string())
    } else {
        let _ = ch.close();
        bail!("Server bestätigte die Installation nicht: {out}")
    }
}

/// Ergebnis eines Befehls über einen `exec`-Kanal.
#[derive(Debug, Default)]
pub struct ExecResult {
    pub stdout: String,
    pub stderr: String,
    /// Exit-Status des Befehls (bei mehreren Zeilen: der letzten); -1, wenn keiner vorliegt.
    pub status: i32,
    /// Ausgabe war größer als `EXEC_MAX_OUTPUT` und wurde gekürzt.
    pub truncated: bool,
    /// Laufzeitgrenze erreicht; der Befehl läuft am Gerät möglicherweise weiter.
    pub timed_out: bool,
}

/// Höchstmenge je Ausgabekanal (stdout/stderr), die behalten wird.
pub const EXEC_MAX_OUTPUT: usize = 1024 * 1024;

/// Führt ein Kommando aus und gibt (stdout, exit_status) zurück. Genutzt für Verbindungstests.
pub fn run_command(conn: &Connection, data_dir: &Path, cmd: &str) -> Result<(String, i32)> {
    let r = run_command_full(conn, data_dir, cmd, Duration::from_secs(15))?;
    if r.timed_out {
        bail!("Zeitlimit überschritten – keine vollständige Antwort innerhalb von 15 s");
    }
    Ok((r.stdout, r.status))
}

/// Führt ein Kommando aus und liefert stdout, stderr und den Exit-Status.
/// `max_runtime` begrenzt die Gesamtlaufzeit (nicht die Pause zwischen zwei
/// Ausgaben); beide Kanäle werden abwechselnd gelesen, damit ein voller
/// stderr-Puffer den Befehl nicht anhält.
pub fn run_command_full(
    conn: &Connection,
    data_dir: &Path,
    cmd: &str,
    max_runtime: Duration,
) -> Result<ExecResult> {
    let sess = open_session(conn, data_dir)?;
    let mut ch = sess.channel_session()?;
    ch.exec(cmd)?;
    let mut res = ExecResult::default();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let deadline = std::time::Instant::now() + max_runtime;
    let mut buf = [0u8; 16384];
    sess.set_blocking(false);
    loop {
        let mut progress = false;
        for stderr in [false, true] {
            let r = if stderr {
                ch.stderr().read(&mut buf)
            } else {
                ch.read(&mut buf)
            };
            match r {
                Ok(0) => {}
                Ok(n) => {
                    progress = true;
                    let dst = if stderr { &mut err } else { &mut out };
                    let room = EXEC_MAX_OUTPUT.saturating_sub(dst.len());
                    if n > room {
                        res.truncated = true;
                    }
                    dst.extend_from_slice(&buf[..n.min(room)]);
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => {
                    sess.set_blocking(true);
                    return Err(anyhow!(e).context("Lesen der Befehlsausgabe fehlgeschlagen"));
                }
            }
        }
        if progress {
            continue;
        }
        if ch.eof() {
            break;
        }
        if std::time::Instant::now() >= deadline {
            res.timed_out = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    sess.set_blocking(true);
    res.stdout = String::from_utf8_lossy(&out).into_owned();
    res.stderr = String::from_utf8_lossy(&err).into_owned();
    if res.timed_out {
        res.status = -1;
        // Nicht auf die Gegenseite warten: sie bestätigt das Schließen erst,
        // wenn der Befehl dort endet.
        sess.set_timeout(500);
        let _ = ch.close();
    } else {
        let _ = ch.wait_close();
        res.status = ch.exit_status().unwrap_or(-1);
    }
    drop(ch);
    let _ = sess.disconnect(None, "", None);
    Ok(res)
}

/// Interaktive Konsole (Shell mit PTY): Zeilen senden und auf Eingabeaufforderungen
/// warten – für Geräte-Konsolen, die keine `exec`-Kanäle können (z. B. Crestron).
pub struct Console {
    sess: Session,
    ch: ssh2::Channel,
    pub transcript: String,
}

impl Console {
    pub fn open(conn: &Connection, data_dir: &Path) -> Result<Self> {
        let sess = open_session(conn, data_dir)?;
        let mut ch = sess.channel_session()?;
        ch.request_pty("vt100", None, Some((200, 50, 0, 0)))?;
        ch.shell()?;
        sess.set_timeout(300);
        Ok(Self {
            sess,
            ch,
            transcript: String::new(),
        })
    }

    /// Liest, bis einer der Texte (ohne Groß/Klein) im neuen Teil steht oder die Zeit
    /// abläuft. Gibt den neu gelesenen Text zurück; Err bei Zeitüberschreitung.
    pub fn expect(&mut self, any_of: &[&str], timeout: std::time::Duration) -> Result<String> {
        let start = std::time::Instant::now();
        let mut got = String::new();
        let mut buf = [0u8; 4096];
        loop {
            let low = got.to_ascii_lowercase();
            if any_of.iter().any(|p| low.contains(&p.to_ascii_lowercase())) {
                return Ok(got);
            }
            if start.elapsed() > timeout {
                anyhow::bail!(
                    "keine erwartete Antwort ({}) – erhalten: {}",
                    any_of.join(" / "),
                    got.trim()
                );
            }
            match self.ch.read(&mut buf) {
                Ok(0) => {
                    if self.ch.eof() {
                        anyhow::bail!("Verbindung vom Gerät beendet: {}", got.trim());
                    }
                }
                Ok(n) => {
                    let t = String::from_utf8_lossy(&buf[..n]).to_string();
                    self.transcript.push_str(&t);
                    got.push_str(&t);
                }
                Err(_) => {} // Zeitüberschreitung des Lesevorgangs: weiter warten
            }
        }
    }

    /// Sendet eine Zeile (mit CR); `secret` wird im Protokoll als *** vermerkt.
    pub fn send(&mut self, line: &str, secret: bool) -> Result<()> {
        self.ch.write_all(format!("{line}\r").as_bytes())?;
        self.ch.flush()?;
        if secret {
            self.transcript.push_str("[***]");
        }
        Ok(())
    }

    pub fn close(mut self) {
        let _ = self.ch.close();
        let _ = self.sess.disconnect(None, "", None);
    }
}

/// Schreibt Dateiinhalte (für Schlüsseldateien) mit restriktiven Rechten.
/// Atomar und mit 0600 ab dem Anlegen (kein Zeitfenster mit lesbarer Datei).
pub fn write_private_file(path: &Path, content: &[u8]) -> std::io::Result<()> {
    crate::fsutil::atomic_write(path, content)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ziel, das nur häppchenweise annimmt und zwischendurch „nicht bereit“ meldet.
    struct Choppy {
        got: Vec<u8>,
        calls: usize,
    }

    impl Write for Choppy {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.calls += 1;
            if self.calls.is_multiple_of(3) {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            let n = buf.len().min(7);
            self.got.extend_from_slice(&buf[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn bridge_write_survives_would_block_and_partial_writes() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        let mut w = Choppy {
            got: Vec::new(),
            calls: 0,
        };
        write_all_retry(&mut w, &data).expect("WouldBlock ist kein Fehler");
        assert_eq!(w.got, data);
    }

    #[test]
    fn bridge_write_reports_real_errors() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert!(write_all_retry(&mut Broken, b"x").is_err());
    }
}
