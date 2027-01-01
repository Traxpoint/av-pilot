use std::io::{Read, Write};
use std::sync::mpsc as stdmpsc;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc as tokmpsc;

use crate::models::Connection;
use crate::ssh_client::open_session;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct TerminalQuery {
    pub connection_id: String,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

enum TermIn {
    Data(Vec<u8>),
    Resize(u16, u16),
    Close,
}

pub async fn ws_terminal(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<TerminalQuery>,
) -> Result<Response, crate::api::ApiError> {
    let conn = crate::api::visible_conn_for_use(&state, &headers, &q.connection_id)?;
    let user = crate::api::audit_session(&state, &headers, "session.ssh", &conn);
    let token = crate::api::bearer_token(&headers);
    let cols = q.cols.unwrap_or(120).max(2);
    let rows = q.rows.unwrap_or(30).max(2);
    Ok(ws.on_upgrade(move |socket| terminal_session(socket, state, conn, cols, rows, user, token)))
}

async fn terminal_session(
    socket: WebSocket,
    state: Arc<AppState>,
    conn: Connection,
    cols: u16,
    rows: u16,
    user: String,
    token: Option<String>,
) {
    let started = std::time::Instant::now();
    let label = format!(
        "{} ({}@{}:{})",
        conn.name, conn.username, conn.host, conn.port
    );
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (in_tx, in_rx) = stdmpsc::channel::<TermIn>();
    // Begrenzt: liest der Browser langsamer als das Gerät liefert, wartet der
    // SSH-Thread, statt dass die Warteschlange den Speicher füllt.
    let (out_tx, mut out_rx) = tokmpsc::channel::<Vec<u8>>(crate::pace::TERM_QUEUE);
    // Schwacher Verweis: Endet der Sitzungs-Thread, schließt der Kanal und damit das
    // WebSocket – der Browser zeigt dann „Erneut verbinden“ (vorher blieb es offen).
    let notice_tx = out_tx.downgrade();
    let watch_state = state.clone();

    // SSH-Thread (blockierendes libssh2)
    std::thread::spawn(move || run_ssh_terminal(state, conn, cols, rows, in_rx, out_tx));

    // WebSocket -> SSH
    let in_tx_ws = in_tx.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(msg) = ws_rx.next().await {
            match msg {
                Ok(Message::Binary(b)) => {
                    let _ = in_tx_ws.send(TermIn::Data(b.to_vec()));
                }
                Ok(Message::Text(t)) => {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                        if v.get("type").and_then(|x| x.as_str()) == Some("resize") {
                            let c = v.get("cols").and_then(|x| x.as_u64()).unwrap_or(80) as u16;
                            let r = v.get("rows").and_then(|x| x.as_u64()).unwrap_or(24) as u16;
                            let _ = in_tx_ws.send(TermIn::Resize(c.max(2), r.max(2)));
                        }
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
        let _ = in_tx_ws.send(TermIn::Close);
    });

    // SSH -> WebSocket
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
            // Abgemeldet, abgelaufen oder Passwort geändert: Sitzung beenden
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
    let _ = in_tx.send(TermIn::Close); // SSH-Thread beenden
    crate::applog::session_end("SSH", &user, &label, started);
}

fn run_ssh_terminal(
    state: Arc<AppState>,
    conn: Connection,
    cols: u16,
    rows: u16,
    in_rx: stdmpsc::Receiver<TermIn>,
    out: tokmpsc::Sender<Vec<u8>>,
) {
    let send_text = |out: &tokmpsc::Sender<Vec<u8>>, s: &str| {
        let _ = out.blocking_send(s.as_bytes().to_vec());
    };

    let (sess, mut chan) = match open_session(&conn, &state.data_dir) {
        Ok(sess) => {
            let ch_result = (|| -> anyhow::Result<ssh2::Channel> {
                let mut ch = sess.channel_session()?;
                ch.request_pty(
                    "xterm-256color",
                    None,
                    Some((cols as u32, rows as u32, 0, 0)),
                )?;
                ch.shell()?;
                Ok(ch)
            })();
            match ch_result {
                Ok(ch) => (sess, ch),
                Err(e) => {
                    crate::applog::app(
                        crate::applog::Level::Warn,
                        "session",
                        "session.fail",
                        &format!(
                            "SSH {}@{}:{}: Kanal konnte nicht geöffnet werden: {e}",
                            conn.username, conn.host, conn.port
                        ),
                        conn.owner.as_deref(),
                    );
                    send_text(
                        &out,
                        &format!(
                            "\r\n\x1b[1;31mKanal konnte nicht geöffnet werden: {e}\x1b[0m\r\n"
                        ),
                    );
                    return;
                }
            }
        }
        Err(e) => {
            crate::applog::app(
                crate::applog::Level::Warn,
                "session",
                "session.fail",
                &format!(
                    "SSH {}@{}:{}: Verbindung fehlgeschlagen: {e:#}",
                    conn.username, conn.host, conn.port
                ),
                conn.owner.as_deref(),
            );
            send_text(
                &out,
                &format!("\r\n\x1b[1;31mVerbindung fehlgeschlagen: {e:#}\x1b[0m\r\n"),
            );
            return;
        }
    };
    send_text(
        &out,
        &format!(
            "\x1b[1;32m● Verbunden mit {}@{}:{}\x1b[0m\r\n",
            conn.username, conn.host, conn.port
        ),
    );

    sess.set_blocking(false);
    let mut pending_in: Vec<u8> = Vec::new();
    // Post-Login-Befehle: beim Shell-Start automatisch ausführen (PTY puffert
    // die Eingabe, bis die Shell bereit ist – wie sehr schnelles Tippen).
    if !conn.post_login.is_empty() {
        let n = conn.post_login.len();
        send_text(
            &out,
            &format!("\x1b[2m[Post-Login: {n} Befehl(e) werden ausgeführt]\x1b[0m\r\n"),
        );
        for cmd in &conn.post_login {
            let c = crate::models::substitute_placeholders(cmd, &conn);
            pending_in.extend_from_slice(c.as_bytes());
            pending_in.push(b'\r');
        }
        crate::audit::log(
            &state.data_dir,
            conn.owner.as_deref().unwrap_or("-"),
            "session.postlogin",
            &format!("{} ({n} Befehle)", conn.name),
            None,
        );
    }
    let mut pending_resize: Option<(u16, u16)> = None;
    let mut last_activity = std::time::Instant::now();
    // Eingabe, die während der Leerlauf-Wartezeit eintraf
    let mut carry: Option<TermIn> = None;

    loop {
        let mut progress = false;
        // Eingaben vom Browser
        loop {
            let msg = match carry.take() {
                Some(m) => Ok(m),
                None => in_rx.try_recv(),
            };
            match msg {
                Ok(TermIn::Data(mut d)) => {
                    pending_in.append(&mut d);
                    progress = true;
                }
                Ok(TermIn::Resize(c, r)) => pending_resize = Some((c, r)),
                Ok(TermIn::Close) | Err(stdmpsc::TryRecvError::Disconnected) => {
                    let _ = chan.send_eof();
                    let _ = chan.close();
                    return;
                }
                Err(stdmpsc::TryRecvError::Empty) => break,
            }
        }

        // Größenänderung: kann libssh2 gerade nicht senden (EAGAIN), bleibt sie
        // vorgemerkt und wird im nächsten Durchlauf wiederholt.
        if let Some((c, r)) = pending_resize {
            match chan.request_pty_size(c as u32, r as u32, None, None) {
                Err(e) if e.code() == ssh2::ErrorCode::Session(-37) => {}
                _ => pending_resize = None,
            }
        }

        if !pending_in.is_empty() {
            match chan.write(&pending_in) {
                Ok(n) => {
                    pending_in.drain(..n);
                    progress = true;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
        }

        // Ausgaben vom Server
        let mut buf = [0u8; 16384];
        match chan.read(&mut buf) {
            Ok(0) => {
                if chan.eof() {
                    send_text(&out, "\r\n\x1b[2m[Verbindung beendet]\x1b[0m\r\n");
                    return;
                }
            }
            Ok(n) => {
                progress = true;
                if out.blocking_send(buf[..n].to_vec()).is_err() {
                    return;
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => {
                send_text(&out, "\r\n\x1b[1;31m[Verbindungsfehler]\x1b[0m\r\n");
                return;
            }
        }

        if chan.eof() {
            let status = chan.exit_status().unwrap_or(-1);
            send_text(
                &out,
                &format!("\r\n\x1b[2m[Sitzung beendet, Exit-Status {status}]\x1b[0m\r\n"),
            );
            return;
        }

        if progress {
            last_activity = std::time::Instant::now();
            continue;
        }
        // Nichts zu tun: auf Eingaben warten (weckt sofort), sonst kurz ruhen
        match in_rx.recv_timeout(crate::pace::idle_wait(last_activity)) {
            Ok(m) => carry = Some(m),
            Err(stdmpsc::RecvTimeoutError::Timeout) => {}
            Err(stdmpsc::RecvTimeoutError::Disconnected) => carry = Some(TermIn::Close),
        }
    }
}
