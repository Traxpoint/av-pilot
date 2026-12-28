//! `av-pilot healthcheck`: Lebendprüfung für den Docker-HEALTHCHECK.
//!
//! Ersetzt das frühere Shell-Skript mit `curl` im Container-Image: Das Image braucht
//! damit weder curl noch eine Shell (curl zog Kerberos, OpenLDAP, SASL, nghttp2 u. a.
//! mit vielen bekannten CVEs ins Image). Die Prüfung folgt denselben Einstellungen wie
//! der Server selbst (Admin-Menü-Werte vor Umgebungsvariablen, siehe `appcfg`):
//! `TLS_MODE` off/both → HTTP auf `PORT`, sonst HTTPS auf `PORT` (selbstsigniertes
//! Zertifikat wird akzeptiert, geprüft wird nur die eigene Instanz über Loopback).
//! Exit-Code 0 = gesund, 1 = nicht erreichbar oder keine 2xx-Antwort.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::time::Duration;

/// Adresse, unter der die eigene Weboberfläche lokal erreichbar ist.
pub(crate) fn health_url(mode: &str, port: u16, addrs: &[IpAddr]) -> String {
    let scheme = match mode.trim().to_ascii_lowercase().as_str() {
        "off" | "both" => "http",
        _ => "https",
    };
    // Lauscht der Server auf allen Adressen (oder Loopback), über 127.0.0.1 prüfen,
    // sonst über die erste konfigurierte Adresse (WEB_LISTEN_ADDRS ohne Loopback)
    let host = if addrs.iter().any(|a| a.is_unspecified() || a.is_loopback()) {
        match addrs.iter().find(|a| a.is_unspecified() || a.is_loopback()) {
            Some(IpAddr::V6(_)) if !addrs.iter().any(|a| a.is_ipv4()) => {
                IpAddr::V6(Ipv6Addr::LOCALHOST)
            }
            _ => IpAddr::V4(Ipv4Addr::LOCALHOST),
        }
    } else {
        addrs
            .first()
            .copied()
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
    };
    let host = match host {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    format!("{scheme}://{host}:{port}/health")
}

/// Führt die Prüfung aus und liefert den Exit-Code.
pub async fn run() -> i32 {
    let data_dir = std::env::var("DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));
    crate::appcfg::init(&data_dir);
    // tatsächlicher Port aus ports.json (bei Portkonflikt automatisch gewählt)
    let port = crate::ports::saved_port(&data_dir, crate::ports::Svc::Web)
        .unwrap_or_else(|| crate::ports::configured(crate::ports::Svc::Web));
    let mode = crate::appcfg::var("TLS_MODE").unwrap_or_else(|_| "https".to_string());
    let addrs = crate::listen_addrs("WEB_LISTEN_ADDRS");
    let url = health_url(&mode, port, &addrs);

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .connect_timeout(Duration::from_secs(3))
        // nur die eigene Instanz: selbstsigniertes Zertifikat erwartet
        .danger_accept_invalid_certs(true)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent(concat!("AV-Pilot-Healthcheck/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("healthcheck: {e}");
            return 1;
        }
    };
    match client.get(&url).send().await {
        Ok(r) if r.status().is_success() => 0,
        Ok(r) => {
            eprintln!("healthcheck: {url} antwortet {}", r.status());
            1
        }
        Err(e) => {
            eprintln!("healthcheck: {url} nicht erreichbar: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_follows_tls_mode_and_listen_addrs() {
        let any = [IpAddr::V4(Ipv4Addr::UNSPECIFIED)];
        assert_eq!(
            health_url("off", 8080, &any),
            "http://127.0.0.1:8080/health"
        );
        assert_eq!(
            health_url("BOTH", 8080, &any),
            "http://127.0.0.1:8080/health"
        );
        assert_eq!(
            health_url("https", 9443, &any),
            "https://127.0.0.1:9443/health"
        );
        assert_eq!(health_url("", 8080, &any), "https://127.0.0.1:8080/health");
        let lan: [IpAddr; 2] = ["192.168.1.5".parse().unwrap(), "10.0.0.2".parse().unwrap()];
        assert_eq!(
            health_url("off", 8080, &lan),
            "http://192.168.1.5:8080/health"
        );
        let v6 = [IpAddr::V6(Ipv6Addr::UNSPECIFIED)];
        assert_eq!(health_url("off", 8080, &v6), "http://[::1]:8080/health");
    }
}
