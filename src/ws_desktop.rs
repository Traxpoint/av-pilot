//! WebSocket-Endpunkt für Remote-Desktop-Sitzungen (RDP/VNC).

use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc as tokmpsc;

use crate::api::ApiError;
use crate::desktop::{self, DesktopIn};
use crate::models::Protocol;
use crate::state::AppState;
use crate::{rdp, vnc};

#[derive(Deserialize)]
pub struct DesktopQuery {
    pub connection_id: String,
    pub width: Option<u16>,
    pub height: Option<u16>,
    /// Sprache der Oberfläche (z. B. "de", "fr") – bestimmt das RDP-Tastaturlayout
    pub lang: Option<String>,
}

pub async fn ws_desktop(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<DesktopQuery>,
) -> Result<Response, ApiError> {
    let conn = crate::api::visible_conn_for_use(&state, &headers, &q.connection_id)?;
    if conn.protocol == Protocol::Ssh {
        return Err(ApiError::bad_request("Keine Remote-Desktop-Verbindung"));
    }
    let user = crate::api::audit_session(&state, &headers, "session.desktop", &conn);
    let token = crate::api::bearer_token(&headers);
    let width = q.width.unwrap_or(1280).clamp(200, 7680);
    let height = q.height.unwrap_or(800).clamp(200, 4320);
    let kbd = desktop::keyboard_layout(q.lang.as_deref());
    Ok(ws.on_upgrade(move |socket| {
        desktop_session(socket, state, conn, (width, height, kbd), user, token)
    }))
}

async fn desktop_session(
    socket: WebSocket,
    state: Arc<AppState>,
    conn: crate::models::Connection,
    (width, height, kbd): (u16, u16, u32),
    user: String,
    token: Option<String>,
) {
    let started = std::time::Instant::now();
    let kind = if conn.protocol == Protocol::Vnc {
        "VNC"
    } else {
        "RDP"
    };
    let label = format!(
        "{} ({}@{}:{})",
        conn.name, conn.username, conn.host, conn.port
    );
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (in_tx, in_rx) = tokmpsc::unbounded_channel::<DesktopIn>();
    let (out_tx, mut out_rx) = desktop::DesktopOut::channel();
    let notice_tx = out_tx.downgrade();

    match conn.protocol {
        Protocol::Vnc => {
            let (st, c) = (state.clone(), conn.clone());
            std::thread::spawn(move || vnc::run(st, c, in_rx, out_tx));
        }
        Protocol::Rdp => {
            let (st, c) = (state.clone(), conn.clone());
            tokio::spawn(async move { rdp::run(st, c, (width, height, kbd), in_rx, out_tx).await });
        }
        Protocol::Ssh | Protocol::Telnet => return,
    }

    // WebSocket -> Protokoll-Backend
    let in_tx_ws = in_tx.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(msg) = ws_rx.next().await {
            match msg {
                Ok(Message::Text(t)) => {
                    if let Some(m) = desktop::parse_client_msg(&t) {
                        let _ = in_tx_ws.send(m);
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
        let _ = in_tx_ws.send(DesktopIn::Close);
    });

    // Protokoll-Backend -> WebSocket (JSON-Text vs. Binär-Kachel)
    let mut send_task = tokio::spawn(async move {
        while let Some(data) = out_rx.recv().await {
            let msg = if data.first() == Some(&b'{') {
                Message::Text(String::from_utf8_lossy(&data).to_string().into())
            } else {
                Message::Binary(data.into())
            };
            if ws_tx.send(msg).await.is_err() {
                break;
            }
        }
    });

    tokio::select! {
        _ = &mut recv_task => {},
        _ = &mut send_task => {},
        _ = crate::pace::session_ended(state.clone(), token) => {
            if let Some(tx) = desktop::DesktopOut::upgrade(&notice_tx) {
                desktop::send_status(
                    &tx,
                    "error",
                    "Sitzung beendet: Anmeldung ist nicht mehr gültig",
                );
            }
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        },
    }
    // Beide Hälften des WebSockets freigeben, damit die Verbindung wirklich schließt
    recv_task.abort();
    send_task.abort();
    let _ = in_tx.send(DesktopIn::Close);
    crate::applog::session_end(kind, &user, &label, started);
}
