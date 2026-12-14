//! HTTP→HTTPS-Umleitung auf demselben Port.
//!
//! Vor dem TLS-Handshake wird das erste Byte der Verbindung angesehen (peek,
//! ohne es zu verbrauchen). Ein TLS-ClientHello beginnt immer mit 0x16
//! (Handshake-Record) – dann läuft die Verbindung normal in rustls weiter.
//! Alles andere ist Klartext-HTTP: Der Server liest den Request-Kopf, antwortet
//! mit "301 Moved Permanently" auf https://<host><pfad> und schließt.
//! Ohne diese Weiche zeigt der Browser bei http:// eine rohe TLS-Alert-Antwort
//! (Bytes 15 03 03 00 02 02 32) als wirre Zeichen an.
//! Abschaltbar mit HTTPS_REDIRECT=off.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::time::Duration;

use axum_server::accept::Accept;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Erstes Byte eines TLS-Handshake-Records.
const TLS_HANDSHAKE: u8 = 0x16;
/// Maximale Größe des gelesenen HTTP-Kopfs.
const MAX_HEAD: usize = 8192;

/// Innerer Acceptor für `RustlsAcceptor`: leitet Klartext-HTTP um.
#[derive(Clone, Copy, Debug, Default)]
pub struct RedirectAcceptor;

impl<S: Send + 'static> Accept<TcpStream, S> for RedirectAcceptor {
    type Stream = TcpStream;
    type Service = S;
    type Future = Pin<Box<dyn Future<Output = io::Result<(TcpStream, S)>> + Send>>;

    fn accept(&self, stream: TcpStream, service: S) -> Self::Future {
        Box::pin(async move {
            let mut first = [0u8; 1];
            let n = tokio::time::timeout(Duration::from_secs(10), stream.peek(&mut first))
                .await
                .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "kein erstes Byte"))??;
            if n == 0 || first[0] == TLS_HANDSHAKE || !enabled() {
                // TLS (oder leere Verbindung): unverändert an rustls weiterreichen
                return Ok((stream, service));
            }
            redirect(stream).await;
            Err(io::Error::other("http-auf-https-umgeleitet"))
        })
    }
}

/// Umleitung aktiv? (Default: ja; HTTPS_REDIRECT=off schaltet ab)
fn enabled() -> bool {
    !crate::appcfg::var("HTTPS_REDIRECT")
        .map(|v| v.eq_ignore_ascii_case("off") || v == "0")
        .unwrap_or(false)
}

/// Request-Kopf lesen, 301 senden, Verbindung schließen (Fehler ignorieren).
async fn redirect(mut stream: TcpStream) {
    let local = stream.local_addr().ok();
    let mut head = Vec::with_capacity(1024);
    let mut buf = [0u8; 1024];
    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        while head.len() < MAX_HEAD && !head.windows(4).any(|w| w == b"\r\n\r\n") {
            match stream.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => head.extend_from_slice(&buf[..n]),
            }
        }
    })
    .await;
    let fallback = local
        .map(|a| a.to_string())
        .unwrap_or_else(|| "localhost".to_string());
    let response = build_redirect(&head, &fallback);
    let _ = stream.write_all(&response).await;
    let _ = stream.shutdown().await;
}

/// Antwort für einen Klartext-Request bauen (rein, testbar).
/// Host und Pfad werden streng geprüft (kein Header-Injection, kein
/// Open-Redirect auf fremde Schemata).
pub fn build_redirect(head: &[u8], fallback_host: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let path = request_line
        .split_whitespace()
        .nth(1)
        .filter(|p| valid_path(p))
        .unwrap_or("/");
    let host = lines
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("host")
                .then(|| v.trim().to_string())
        })
        .filter(|h| valid_host(h))
        .unwrap_or_else(|| fallback_host.to_string());
    let location = format!("https://{host}{path}");
    let body = format!("Diese Seite ist nur per HTTPS erreichbar: {location}\n");
    format!(
        "HTTP/1.1 301 Moved Permanently\r\nLocation: {location}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// Host-Header: Hostname/IPv4/[IPv6] mit optionalem Port – nichts anderes.
fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 255
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
}

/// Pfad muss mit genau einem "/" beginnen ("//x" wäre ein Open-Redirect) und
/// darf nur sichtbare ASCII-Zeichen enthalten.
fn valid_path(p: &str) -> bool {
    p.starts_with('/')
        && !p.starts_with("//")
        && p.len() <= 2048
        && p.bytes().all(|b| (0x21..0x7f).contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(resp: &[u8]) -> String {
        let text = String::from_utf8_lossy(resp);
        assert!(text.starts_with("HTTP/1.1 301 Moved Permanently\r\n"));
        text.lines()
            .find_map(|l| l.strip_prefix("Location: ").map(|s| s.to_string()))
            .unwrap()
    }

    #[test]
    fn redirects_to_https_with_host_and_path() {
        let req =
            b"GET /api/state?x=1 HTTP/1.1\r\nHost: localhost:8080\r\nUser-Agent: test\r\n\r\n";
        assert_eq!(
            location(&build_redirect(req, "10.0.0.1:8080")),
            "https://localhost:8080/api/state?x=1"
        );
    }

    #[test]
    fn falls_back_to_local_address_without_host() {
        let req = b"GET / HTTP/1.0\r\n\r\n";
        assert_eq!(
            location(&build_redirect(req, "192.168.50.20:8080")),
            "https://192.168.50.20:8080/"
        );
    }

    #[test]
    fn rejects_injection_and_open_redirect() {
        // Ungültiger Host → Fallback; "//evil" als Pfad → "/"
        let req = b"GET //evil.example/x HTTP/1.1\r\nHost: evil.example\"><script>\r\n\r\n";
        assert_eq!(
            location(&build_redirect(req, "10.0.0.1:8080")),
            "https://10.0.0.1:8080/"
        );
        let req = b"GET /a\x01b HTTP/1.1\r\nHost: [::1]:8080\r\n\r\n";
        assert_eq!(location(&build_redirect(req, "x")), "https://[::1]:8080/");
    }
}
