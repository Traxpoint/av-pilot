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
    Ok(ws.on_upgrade(move |socket| telnet_session(socket, state, conn, user)))
}

enum In {
    Data(Vec<u8>),
    #[allow(dead_code)] // Telnet-NAWS noch nicht umgesetzt; Größe wird angenommen
    Resize(u16, u16),
    Close,
}

async fn telnet_session(socket: WebSocket, state: Arc<AppState>, conn: Connection, user: String) {
    let started = std::time::Instant::now();
    let label = format!(
        "{} ({}@{}:{})",
        conn.name, conn.username, conn.host, conn.port
    );
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (in_tx, in_rx) = stdmpsc::channel::<In>();
    let (out_tx, mut out_rx) = tokmpsc::unbounded_channel::<Vec<u8>>();

    std::thread::spawn(move || run_telnet(state, conn, in_rx, out_tx));

    let in_tx2 = in_tx.clone();
    let recv_task = tokio::spawn(async move {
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

    let send_task = tokio::spawn(async move {
        while let Some(data) = out_rx.recv().await {
            if ws_tx.send(Message::Binary(data.into())).await.is_err() {
                break;
            }
        }
    });

    tokio::select! {
        _ = recv_task => {},
        _ = send_task => {},
    }
    let _ = in_tx.send(In::Close);
    crate::applog::session_end("Telnet", &user, &label, started);
}

fn run_telnet(
    state: Arc<AppState>,
    conn: Connection,
    in_rx: stdmpsc::Receiver<In>,
    out: tokmpsc::UnboundedSender<Vec<u8>>,
) {
    if let Err(e) = run_telnet_inner(state, conn, in_rx, &out) {
        let _ = out.send(
            format!("\r\n\x1b[1;31mVerbindung fehlgeschlagen: {e:#}\x1b[0m\r\n").into_bytes(),
        );
    }
}

fn run_telnet_inner(
    state: Arc<AppState>,
    conn: Connection,
    in_rx: stdmpsc::Receiver<In>,
    out: &tokmpsc::UnboundedSender<Vec<u8>>,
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
    let _ = out.send(
        "\x1b[1;31m⚠ UNVERSCHLÜSSELTE VERBINDUNG (Telnet) – auch das Passwort wird im Klartext übertragen!\x1b[0m\r\n\r\n"
            .as_bytes()
            .to_vec(),
    );

    sock.set_read_timeout(Some(Duration::from_millis(5)))?;

    let mut auth_sent_user = conn.username.is_empty();
    let mut auth_sent_pass = conn.password.is_none();
    let mut postlogin_sent = false;
    let mut buf = [0u8; 8192];
    let mut tail = String::new();

    loop {
        // Eingaben vom Browser
        loop {
            match in_rx.try_recv() {
                Ok(In::Data(d)) => {
                    sock.write_all(&d)?;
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
                let _ = out.send(b"\r\n[Verbindung beendet]\r\n".to_vec());
                return Ok(());
            }
            Ok(n) => {
                let chunk = filter_iac(&buf[..n]);
                if !chunk.is_empty() {
                    let _ = out.send(chunk.clone());
                    tail = (tail + &String::from_utf8_lossy(&chunk))
                        .chars()
                        .take(64)
                        .collect();
                }
                // Expect-Login (sobald Prompts erkannt werden)
                let lower = tail.to_lowercase();
                if !auth_sent_user && (lower.contains("login:") || lower.contains("username:")) {
                    let user = conn.username.as_str();
                    sock.write_all(user.as_bytes())?;
                    sock.write_all(b"\r\n")?;
                    auth_sent_user = true;
                }
                if !auth_sent_pass && (lower.contains("password:") || lower.contains("passwort:")) {
                    let pw = conn.password.as_deref().unwrap_or("");
                    sock.write_all(pw.as_bytes())?;
                    sock.write_all(b"\r\n")?;
                    auth_sent_pass = true;
                }
                // Post-Login-Befehle: nach dem ersten Shell-Prompt ausführen
                if !postlogin_sent && auth_sent_pass {
                    let t = tail.trim_end();
                    let is_prompt = t.ends_with('$') || t.ends_with('#') || t.ends_with('>');
                    if is_prompt && !conn.post_login.is_empty() {
                        postlogin_sent = true;
                        let n = conn.post_login.len();
                        let _ = out.send(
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
                let _ = out.send(format!("\r\n[Verbindungsfehler: {e}]\r\n").into_bytes());
                return Ok(());
            }
        }
    }
}

/// IAC-Sequenzen (0xFF) herausfiltern und mit DONT beantworten, damit keine
/// Aushandlungsschleifen entstehen. NUL-Bytes entfernen.
fn filter_iac(data: &[u8]) -> Vec<u8> {
    const IAC: u8 = 0xFF;
    const DO: u8 = 0xFD;
    const DONT: u8 = 0xFE;
    const WILL: u8 = 0xFB;
    const WONT: u8 = 0xFC;
    const SB: u8 = 0xFA;
    const SE: u8 = 0xF0;
    const GA: u8 = 0xF9;
    const NOP: u8 = 0xF1;

    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if b != IAC {
            if b != 0 {
                out.push(b);
            }
            i += 1;
            continue;
        }
        // IAC IAC = Literal
        if i + 1 < data.len() && data[i + 1] == IAC {
            out.push(IAC);
            i += 2;
            continue;
        }
        if i + 1 >= data.len() {
            break; // unvollständige Sequenz – verwerfen
        }
        let cmd = data[i + 1];
        match cmd {
            DO | WILL => {
                out.extend_from_slice(&[IAC, DONT]);
                i += 2;
            }
            DONT | WONT | GA | NOP => {
                i += 2;
            }
            SB => {
                // Subnegotiation: bis SE überspringen
                i += 2;
                while i + 1 < data.len() && data[i] != SE {
                    i += 1;
                }
                if i + 1 < data.len() {
                    i += 2;
                } else {
                    i = data.len();
                }
            }
            _ => {
                i += 2;
            }
        }
    }
    out
}
