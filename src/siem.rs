//! SIEM-Export (Wazuh & generische Syslog-Empfänger).
//!
//! Modi via SIEM_MODE:
//! - off (Default): kein Export
//! - syslog_udp: RFC 3164 Syslog über UDP (Wazuh logcollector, Port 514)
//! - syslog_tcp: Syslog über TCP mit Lazy-Reconnect
//! - webhook: HTTP POST (JSON) an einen Endpunkt (z. B. Wazuh-Webhook)
//!
//! Ziel: SIEM_TARGET (Default 127.0.0.1:514 für Syslog, URL für Webhook).
//! Exportiert werden die Audit-Ereignisse (JSON-Payload), Severity-Mapping:
//! login.fail → warning, alles andere → info. Fehler blockieren nie die Aktion.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::net::SocketAddr;
use std::sync::Mutex;

use crate::audit::AuditEvent;

static CONFIG: Mutex<Option<(String, String)>> = Mutex::new(None);
static TCP: Mutex<Option<std::net::TcpStream>> = Mutex::new(None);

fn config() -> (String, String) {
    let mut cfg = CONFIG.lk();
    cfg.get_or_insert_with(|| {
        (
            crate::appcfg::var("SIEM_MODE").unwrap_or_else(|_| "off".to_string()),
            crate::appcfg::var("SIEM_TARGET").unwrap_or_else(|_| "127.0.0.1:514".to_string()),
        )
    })
    .clone()
}

/// Syslog-Zeile (RFC 3164) mit JSON-Payload für Wazuh-Decoder.
pub fn syslog_line(ev: &AuditEvent) -> String {
    let severity = if ev.action == "login.fail" {
        "warning"
    } else {
        "info"
    };
    let pri = if ev.action == "login.fail" {
        4 * 8 + 4
    } else {
        4 * 8 + 6
    }; // auth.warning/info
    let ts = time::OffsetDateTime::from_unix_timestamp(ev.ts)
        .map(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default()
        })
        .unwrap_or_else(|_| ev.ts.to_string());
    format!(
        "<{pri}>1 {ts} av-pilot av-pilot: {{\"severity\":\"{severity}\",\"user\":{},\"action\":{},\"detail\":{},\"ip\":{}}}",
        json_str(&ev.user),
        json_str(&ev.action),
        json_str(&ev.detail),
        json_str(ev.ip.as_deref().unwrap_or("")),
    )
}

/// JSON-String inkl. Escaping von Zeilenumbrüchen und Steuerzeichen: sonst
/// könnte z. B. ein Benutzername mit "\n" gefälschte Syslog-Zeilen erzeugen.
fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

/// Ereignis exportieren (best effort, blockiert die Aktion nicht).
pub fn emit(data_dir: &std::path::Path, ev: &AuditEvent) {
    let (mode, target) = config();
    if mode.eq_ignore_ascii_case("off") {
        return;
    }
    let line = syslog_line(ev);
    match mode.as_str() {
        "syslog_udp" => {
            if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
                let _ = sock.send_to(line.as_bytes(), &target);
            }
        }
        "syslog_tcp" => {
            use std::io::Write;
            let addr: Option<SocketAddr> = target.parse().ok();
            if let Some(addr) = addr {
                let mut guard = TCP.lk();
                if guard.is_none() {
                    if let Ok(stream) = std::net::TcpStream::connect_timeout(
                        &addr,
                        std::time::Duration::from_millis(800),
                    ) {
                        let _ = stream.set_nonblocking(true);
                        let _ =
                            stream.set_write_timeout(Some(std::time::Duration::from_millis(800)));
                        *guard = Some(stream);
                    }
                }
                if let Some(stream) = guard.as_mut() {
                    if writeln!(stream, "{line}").is_err() {
                        *guard = None; // Reconnect beim nächsten Ereignis
                    }
                }
            }
        }
        "webhook" => {
            let payload = serde_json::json!({
                "severity": if ev.action == "login.fail" { "warning" } else { "info" },
                "user": ev.user,
                "action": ev.action,
                "detail": ev.detail,
                "ip": ev.ip,
                "ts": ev.ts,
                "app": "av-pilot",
            });
            let body = serde_json::to_string(&payload).unwrap_or_default();
            post_webhook(target, body);
        }
        _ => {}
    }
    let _ = data_dir;
}

/// Webhook im Hintergrund senden (POST JSON, 1,5 s Zeitlimit, Ergebnis egal).
/// Läuft auf der Tokio-Laufzeit der App; ohne Laufzeit (z. B. in Unit-Tests)
/// in einem eigenen Thread mit kleiner Laufzeit.
fn post_webhook(target: String, body: String) {
    static CLIENT: std::sync::OnceLock<Option<reqwest::Client>> = std::sync::OnceLock::new();
    let Some(client) = CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(1500))
                .build()
                .ok()
        })
        .clone()
    else {
        return;
    };
    let send = async move {
        let _ = client
            .post(&target)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await;
    };
    match tokio::runtime::Handle::try_current() {
        Ok(rt) => {
            rt.spawn(send);
        }
        Err(_) => {
            std::thread::spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(send);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syslog_format() {
        let ev = AuditEvent {
            ts: 1796170000,
            user: "admin".to_string(),
            action: "login.fail".to_string(),
            detail: "invalid_credentials".to_string(),
            ip: Some("192.0.2.7".to_string()),
        };
        let line = syslog_line(&ev);
        assert!(line.starts_with("<36>1 "));
        assert!(line.contains("av-pilot"));
        assert!(line.contains("\"severity\":\"warning\""));
        assert!(line.contains("\"action\":\"login.fail\""));
        assert!(line.contains("\"ip\":\"192.0.2.7\""));

        let ok = AuditEvent {
            action: "conn.create".to_string(),
            ..ev
        };
        assert!(syslog_line(&ok).starts_with("<38>1 "));
    }

    #[test]
    fn syslog_escapes_newlines() {
        let ev = AuditEvent {
            ts: 1796170000,
            user: "x\n<38>1 2026-01-01T00:00:00Z av-pilot av-pilot: {\"user\":\"admin\"}"
                .to_string(),
            action: "login.fail".to_string(),
            detail: "a\r\nb\u{0}".to_string(),
            ip: None,
        };
        let line = syslog_line(&ev);
        assert!(!line.contains('\n') && !line.contains('\r') && !line.contains('\u{0}'));
        // Payload bleibt gültiges JSON
        let json = &line[line.find('{').unwrap()..];
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        assert!(v["user"].as_str().unwrap().starts_with("x\n<38>"));
    }
}
