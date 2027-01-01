//! Telnet-Client (rohes TCP, IAC-Filter, Expect-Login).
//!
//! WARNUNG: Telnet ist unverschlüsselt – auch das Passwort wird im Klartext
//! übertragen. Die UI warnt explizit davor (Dialog + Banner).

use std::io::{Read, Write};
use std::net::ToSocketAddrs;
use std::sync::mpsc as stdmpsc;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc as tokmpsc;

use crate::api::ApiError;
use crate::models::Connection;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct TelnetQuery {
    pub connection_id: String,
}

pub async fn ws_telnet(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(q): Query<TelnetQuery>,
    headers: axum::http::HeaderMap,
) -> Result<Response, ApiError> {
    let conn = crate::api::visible_conn_for_use(&state, &headers, &q.connection_id)?;
    let user = crate::api::audit_session(&state, &headers, "session.telnet", &conn);
    let token = crate::api::bearer_token(&headers);
    Ok(ws.on_upgrade(move |socket| telnet_session(socket, state, conn, user, token)))
}

enum In {
    Data(Vec<u8>),
    #[allow(dead_code)] // Telnet-NAWS noch nicht umgesetzt; Größe wird angenommen
    Resize(u16, u16),
    Close,
}

async fn telnet_session(
    socket: WebSocket,
    state: Arc<AppState>,
    conn: Connection,
    user: String,
    token: Option<String>,
) {
    let started = std::time::Instant::now();
    let label = format!(
        "{} ({}@{}:{})",
        conn.name, conn.username, conn.host, conn.port
    );
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (in_tx, in_rx) = stdmpsc::channel::<In>();
    // Begrenzt: ist der Browser langsam, wartet der Lese-Thread (siehe pace.rs)
    let (out_tx, mut out_rx) = tokmpsc::channel::<Vec<u8>>(crate::pace::TERM_QUEUE);
    // Schwacher Verweis: Endet der Sitzungs-Thread, schließt der Kanal und damit das
    // WebSocket – der Browser zeigt dann „Erneut verbinden“ (vorher blieb es offen).
    let notice_tx = out_tx.downgrade();
    let watch_state = state.clone();

    std::thread::spawn(move || run_telnet(state, conn, in_rx, out_tx));

    let in_tx2 = in_tx.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(msg) = ws_rx.next().await {
            match msg {
                Ok(Message::Binary(b)) => {
                    let _ = in_tx2.send(In::Data(b.to_vec()));
                }
                Ok(Message::Text(t)) => {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                        if v.get("type").and_then(|x| x.as_str()) == Some("resize") {
                            let c = v.get("cols").and_then(|x| x.as_u64()).unwrap_or(80) as u16;
                            let r = v.get("rows").and_then(|x| x.as_u64()).unwrap_or(24) as u16;
                            let _ = in_tx2.send(In::Resize(c, r));
                        }
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
        let _ = in_tx2.send(In::Close);
    });

    let mut send_task = tokio::spawn(async move {
        while let Some(data) = out_rx.recv().await {
            if ws_tx.send(Message::Binary(data.into())).await.is_err() {
                break;
            }
        }
    });

    tokio::select! {
        _ = &mut recv_task => {},
        _ = &mut send_task => {},
        _ = crate::pace::session_ended(watch_state, token) => {
            if let Some(tx) = notice_tx.upgrade() {
                let _ = tx.try_send(
                    b"\r\n\x1b[1;33m[Sitzung beendet: Anmeldung ist nicht mehr g\xc3\xbcltig]\x1b[0m\r\n".to_vec(),
                );
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        },
    }
    // Beide Hälften des WebSockets freigeben, damit die Verbindung wirklich schließt
    recv_task.abort();
    send_task.abort();
    let _ = in_tx.send(In::Close);
    crate::applog::session_end("Telnet", &user, &label, started);
}

fn run_telnet(
    state: Arc<AppState>,
    conn: Connection,
    in_rx: stdmpsc::Receiver<In>,
    out: tokmpsc::Sender<Vec<u8>>,
) {
    if let Err(e) = run_telnet_inner(state, conn, in_rx, &out) {
        let _ = out.blocking_send(
            format!("\r\n\x1b[1;31mVerbindung fehlgeschlagen: {e:#}\x1b[0m\r\n").into_bytes(),
        );
    }
}

fn run_telnet_inner(
    state: Arc<AppState>,
    conn: Connection,
    in_rx: stdmpsc::Receiver<In>,
    out: &tokmpsc::Sender<Vec<u8>>,
) -> Result<()> {
    let addr_str = format!("{}:{}", conn.host, conn.port);
    let mut addrs = addr_str
        .to_socket_addrs()
        .with_context(|| format!("Hostname '{}' kann nicht aufgelöst werden", conn.host))?;
    let addr = addrs.next().context("keine Adresse")?;
    let mut sock = crate::ssh_client::tcp_connect(addr, conn.bind_device.as_deref())
        .context("TCP-Verbindung fehlgeschlagen")?;
    let _ = sock.set_nodelay(true);

    // Warnbanner VOR Inhalt
    let _ = out.blocking_send(
        "\x1b[1;31m⚠ UNVERSCHLÜSSELTE VERBINDUNG (Telnet) – auch das Passwort wird im Klartext übertragen!\x1b[0m\r\n\r\n"
            .as_bytes()
            .to_vec(),
    );

    let mut last_activity = std::time::Instant::now();
    let mut read_timeout = crate::pace::idle_wait(last_activity);
    sock.set_read_timeout(Some(read_timeout))?;
    sock.set_write_timeout(Some(Duration::from_secs(15)))?;

    let mut auth_sent_user = conn.username.is_empty();
    let mut auth_sent_pass = conn.password.is_none();
    let mut postlogin_sent = false;
    let mut buf = [0u8; 8192];
    let mut tail = String::new();
    let mut filter = TelnetFilter::new();
    let started = std::time::Instant::now();
    let mut seen_bytes: usize = 0;

    loop {
        // Im Leerlauf seltener nachsehen (siehe pace::idle_wait)
        let want = crate::pace::idle_wait(last_activity);
        if want != read_timeout {
            read_timeout = want;
            sock.set_read_timeout(Some(read_timeout))?;
        }
        // Eingaben vom Browser
        loop {
            match in_rx.try_recv() {
                Ok(In::Data(d)) => {
                    sock.write_all(&d)?;
                    last_activity = std::time::Instant::now();
                }
                Ok(In::Resize(_, _)) => {}
                Ok(In::Close) | Err(stdmpsc::TryRecvError::Disconnected) => {
                    let _ = sock.shutdown(std::net::Shutdown::Both);
                    return Ok(());
                }
                Err(stdmpsc::TryRecvError::Empty) => break,
            }
        }

        match sock.read(&mut buf) {
            Ok(0) => {
                let _ = out.blocking_send(b"\r\n[Verbindung beendet]\r\n".to_vec());
                return Ok(());
            }
            Ok(n) => {
                last_activity = std::time::Instant::now();
                let (chunk, reply) = filter.feed(&buf[..n]);
                // Antworten auf die Optionsaushandlung gehen an das Gerät
                if !reply.is_empty() {
                    sock.write_all(&reply)?;
                }
                if !chunk.is_empty() {
                    let _ = out.blocking_send(chunk.clone());
                    push_tail(&mut tail, &String::from_utf8_lossy(&chunk));
                    seen_bytes = seen_bytes.saturating_add(chunk.len());
                }
                // Expect-Login (sobald Prompts erkannt werden) – nur am Sitzungsanfang
                let autologin =
                    started.elapsed() < AUTOLOGIN_WINDOW && seen_bytes <= AUTOLOGIN_MAX_BYTES;
                let lower = tail.to_lowercase();
                if autologin
                    && !auth_sent_user
                    && (lower.contains("login:") || lower.contains("username:"))
                {
                    let user = conn.username.as_str();
                    sock.write_all(user.as_bytes())?;
                    sock.write_all(b"\r\n")?;
                    auth_sent_user = true;
                    tail.clear();
                }
                if autologin
                    && !auth_sent_pass
                    && (lower.contains("password:") || lower.contains("passwort:"))
                {
                    let pw = conn.password.as_deref().unwrap_or("");
                    sock.write_all(pw.as_bytes())?;
                    sock.write_all(b"\r\n")?;
                    auth_sent_pass = true;
                    tail.clear();
                }
                // Post-Login-Befehle: nach dem ersten Shell-Prompt ausführen
                if !postlogin_sent && auth_sent_pass {
                    let t = tail.trim_end();
                    let is_prompt = t.ends_with('$') || t.ends_with('#') || t.ends_with('>');
                    if is_prompt && !conn.post_login.is_empty() {
                        postlogin_sent = true;
                        let n = conn.post_login.len();
                        let _ = out.blocking_send(
                            format!("\r\n\x1b[2m[Post-Login: {n} Befehl(e)]\x1b[0m\r\n")
                                .into_bytes(),
                        );
                        for cmd in &conn.post_login {
                            let c = crate::models::substitute_placeholders(cmd, &conn);
                            sock.write_all(c.as_bytes())?;
                            sock.write_all(b"\r\n")?;
                        }
                        crate::audit::log(
                            &state.data_dir,
                            conn.owner.as_deref().unwrap_or("-"),
                            "session.postlogin",
                            &format!("{} ({n} Befehle)", conn.name),
                            None,
                        );
                    }
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => {
                let _ = out.blocking_send(format!("\r\n[Verbindungsfehler: {e}]\r\n").into_bytes());
                return Ok(());
            }
        }
    }
}

const IAC: u8 = 0xFF;
const DONT: u8 = 0xFE;
const DO: u8 = 0xFD;
const WONT: u8 = 0xFC;
const WILL: u8 = 0xFB;
const SB: u8 = 0xFA;
const SE: u8 = 0xF0;
const OPT_ECHO: u8 = 1;
const OPT_SGA: u8 = 3;

/// Automatische Anmeldung nur am Sitzungsanfang: danach löst ein angezeigter Text
/// mit „Password:“ (z. B. aus einer Datei) das gespeicherte Passwort nicht mehr aus.
const AUTOLOGIN_WINDOW: Duration = Duration::from_secs(60);
const AUTOLOGIN_MAX_BYTES: usize = 16 * 1024;
/// So viele Zeichen vom Ende der Ausgabe werden für die Prompt-Erkennung behalten.
const TAIL_CHARS: usize = 64;

/// Die letzten `TAIL_CHARS` Zeichen von `tail + add`.
fn push_tail(tail: &mut String, add: &str) {
    tail.push_str(add);
    let n = tail.chars().count();
    if n > TAIL_CHARS {
        *tail = tail.chars().skip(n - TAIL_CHARS).collect();
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum IacState {
    Data,
    /// IAC gelesen
    Iac,
    /// IAC DO/DONT/WILL/WONT gelesen, Optionsbyte fehlt noch
    Neg(u8),
    /// in einer Subnegotiation (IAC SB … IAC SE)
    Sub,
    /// in einer Subnegotiation, IAC gelesen
    SubIac,
}

/// Telnet-Filter (RFC 854/855) mit Zustand über Lesegrenzen hinweg: trennt Nutzdaten
/// von IAC-Sequenzen und erzeugt die Antworten auf die Optionsaushandlung.
///
/// Angenommen werden nur ECHO und SUPPRESS-GO-AHEAD der Gegenseite (das Gerät gibt
/// die Eingaben zurück, zeichenweise Übertragung) sowie SUPPRESS-GO-AHEAD für uns;
/// alles andere (Fenstergröße, Terminaltyp, Linemode …) wird mit WONT/DONT abgelehnt.
struct TelnetFilter {
    state: IacState,
    /// bereits beantwortete (Befehl, Option) – verhindert Aushandlungsschleifen
    answered: Vec<(u8, u8)>,
}

impl TelnetFilter {
    fn new() -> Self {
        Self {
            state: IacState::Data,
            answered: Vec::new(),
        }
    }

    /// Verarbeitet einen Block vom Gerät. Rückgabe: (Nutzdaten für das Terminal,
    /// Antwort-Bytes an das Gerät).
    fn feed(&mut self, data: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let mut out = Vec::with_capacity(data.len());
        let mut reply = Vec::new();
        for &b in data {
            self.state = match self.state {
                IacState::Data => {
                    if b == IAC {
                        IacState::Iac
                    } else {
                        if b != 0 {
                            out.push(b); // NUL (z. B. aus CR NUL) entfällt
                        }
                        IacState::Data
                    }
                }
                IacState::Iac => match b {
                    IAC => {
                        out.push(IAC); // IAC IAC = Datenbyte 0xFF
                        IacState::Data
                    }
                    DO | DONT | WILL | WONT => IacState::Neg(b),
                    SB => IacState::Sub,
                    _ => IacState::Data, // NOP, GA, … (Zwei-Byte-Befehle)
                },
                IacState::Neg(cmd) => {
                    self.negotiate(cmd, b, &mut reply);
                    IacState::Data
                }
                IacState::Sub => {
                    if b == IAC {
                        IacState::SubIac
                    } else {
                        IacState::Sub
                    }
                }
                IacState::SubIac => {
                    if b == SE {
                        IacState::Data
                    } else {
                        IacState::Sub // IAC IAC oder anderes innerhalb der Subnegotiation
                    }
                }
            };
        }
        (out, reply)
    }

    fn negotiate(&mut self, cmd: u8, opt: u8, reply: &mut Vec<u8>) {
        let answer = match (cmd, opt) {
            (WILL, OPT_ECHO) | (WILL, OPT_SGA) => DO,
            (WILL, _) => DONT,
            (DO, OPT_SGA) => WILL,
            (DO, _) => WONT,
            // DONT/WONT: nichts zu bestätigen (wir haben nie etwas angeboten)
            _ => return,
        };
        if self.answered.contains(&(cmd, opt)) {
            return;
        }
        if self.answered.len() < 256 {
            self.answered.push((cmd, opt));
        }
        reply.extend_from_slice(&[IAC, answer, opt]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiation_is_answered_and_removed_from_output() {
        let mut f = TelnetFilter::new();
        // IAC DO TERMINAL-TYPE(24), IAC WILL ECHO, IAC WILL SGA, IAC DO NAWS(31), dann Text
        let (out, reply) = f.feed(&[
            IAC, DO, 24, IAC, WILL, 1, IAC, WILL, 3, IAC, DO, 31, b'l', b'o', b'g', b'i', b'n',
            b':',
        ]);
        assert_eq!(out, b"login:");
        assert_eq!(
            reply,
            [IAC, WONT, 24, IAC, DO, 1, IAC, DO, 3, IAC, WONT, 31]
        );
        // Wiederholung wird nicht erneut beantwortet (keine Schleife)
        let (out, reply) = f.feed(&[IAC, WILL, 1]);
        assert!(out.is_empty() && reply.is_empty());
    }

    #[test]
    fn sequences_split_across_reads() {
        let mut f = TelnetFilter::new();
        let mut out = Vec::new();
        let mut reply = Vec::new();
        for chunk in [
            &[b'a', IAC][..],
            &[DO][..],
            &[24, b'b', IAC][..],
            &[SB, 24, 1, IAC][..],
            &[SE, b'c'][..],
        ] {
            let (o, r) = f.feed(chunk);
            out.extend(o);
            reply.extend(r);
        }
        assert_eq!(out, b"abc");
        assert_eq!(reply, [IAC, WONT, 24]);
    }

    #[test]
    fn subnegotiation_ends_only_at_iac_se() {
        let mut f = TelnetFilter::new();
        // 0xF0 als Datenbyte in der Subnegotiation beendet sie nicht
        let (out, _) = f.feed(&[IAC, SB, 31, 0, SE, 0, 24, IAC, SE, b'x']);
        assert_eq!(out, b"x");
    }

    #[test]
    fn literal_ff_and_nul() {
        let mut f = TelnetFilter::new();
        let (out, reply) = f.feed(&[b'a', IAC, IAC, b'\r', 0, b'b', IAC, 0xF1, b'c']);
        assert_eq!(out, [b'a', 0xFF, b'\r', b'b', b'c']);
        assert!(reply.is_empty());
    }

    #[test]
    fn tail_keeps_the_end() {
        let mut t = String::new();
        push_tail(&mut t, &"x".repeat(200));
        push_tail(&mut t, "\r\nhost login: ");
        assert_eq!(t.chars().count(), TAIL_CHARS);
        assert!(t.ends_with("login: "));
        // Mehrbyte-Zeichen zerbrechen nicht
        push_tail(&mut t, &"ä".repeat(100));
        assert_eq!(t.chars().count(), TAIL_CHARS);
    }
}
