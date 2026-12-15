//! Betrieb als App im NETGEAR Align AppHub (Align Controller) und hinter
//! Reverse-Proxys allgemein.
//!
//! - **Basis-Pfad:** Der Controller liefert die Oberfläche unter `/apps/<shortname>`
//!   aus. `BASE_PATH` legt den Pfad fest; ohne Angabe gilt unter AppHub (Umgebungs-
//!   variable `APP_NAME` vom Controller) `/apps/<APP_NAME>`, sonst keiner. Ein
//!   Proxy kann ihn auch per `X-Forwarded-Prefix` mitteilen. Anfragen werden mit und
//!   ohne Präfix angenommen (je nachdem, ob der Proxy ihn abschneidet).
//! - **AppHub-Erkennung:** `APP_ID` (vom Controller gesetzt). Dann gilt standardmäßig
//!   `TLS_MODE=off`: Der Controller-Proxy spricht HTTP mit dem Container und
//!   übernimmt HTTPS selbst (siehe `appcfg::platform_default`).
//! - **Rückmeldung an den Controller:** `/align-host/align-app.json` (`ALIGN_HOST_DIR`)
//!   mit `APP_NAME`, `APP_ID`, `CREATED_AT` und weiteren Angaben, die der Controller
//!   in seiner Oberfläche anzeigt.
//! - **Netzwerkmodus:** Erkennt, ob der Container ohne Host-Netz läuft (Bridge/CNI).
//!   Dann sind Multicast-Erkennung und Dienste je Netzwerkkarte nicht möglich; die
//!   Oberfläche zeigt einen Hinweis, die passive Erkennung wird übersprungen.

use axum::{
    extract::Request,
    http::{HeaderValue, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::path::{Path, PathBuf};

/// Läuft AV Pilot als App im Align AppHub? (Controller setzt `APP_ID`.)
pub fn apphub() -> bool {
    std::env::var("APP_ID")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

/// Prüft/normalisiert einen Pfad-Präfix: `/a/b` (ohne Schrägstrich am Ende),
/// `""` für keinen. Ungültige Angaben ergeben `None`.
pub fn normalize_prefix(raw: &str) -> Option<String> {
    let p = raw.trim().trim_end_matches('/');
    if p.is_empty() {
        return Some(String::new());
    }
    if !p.starts_with('/')
        || p.len() > 128
        || p.contains("//")
        || p.split('/').any(|s| s == "." || s == "..")
        || !p
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/-._~".contains(c))
    {
        return None;
    }
    Some(p.to_string())
}

/// Konfigurierter Basis-Pfad (`BASE_PATH`, unter AppHub `/apps/<APP_NAME>`).
pub fn base_path() -> String {
    if let Ok(v) = crate::appcfg::var("BASE_PATH") {
        if let Some(p) = normalize_prefix(&v) {
            if !p.is_empty() || !v.trim().is_empty() {
                return p;
            }
        }
    }
    if let Ok(name) = std::env::var("APP_NAME") {
        if let Some(p) = normalize_prefix(&format!("/apps/{}", name.trim())) {
            if !name.trim().is_empty() {
                return p;
            }
        }
    }
    String::new()
}

/// Basis-Pfad aus Sicht des Browsers für diese Anfrage: `X-Forwarded-Prefix`
/// des Proxys, sonst der konfigurierte.
pub fn request_base(headers: &axum::http::HeaderMap) -> String {
    headers
        .get("x-forwarded-prefix")
        .and_then(|v| v.to_str().ok())
        .and_then(normalize_prefix)
        .filter(|p| !p.is_empty())
        .unwrap_or_else(base_path)
}

/// Middleware vor dem Routing: entfernt den Präfix aus dem Pfad (Proxy ohne
/// Abschneiden) und leitet den nackten Präfix auf `<präfix>/` um, damit relative
/// URLs der Oberfläche stimmen.
pub async fn strip_prefix_mw(mut req: Request, next: Next) -> Response {
    let mut prefixes = Vec::with_capacity(2);
    if let Some(p) = req
        .headers()
        .get("x-forwarded-prefix")
        .and_then(|v| v.to_str().ok())
        .and_then(normalize_prefix)
    {
        prefixes.push(p);
    }
    prefixes.push(base_path());
    for p in prefixes.iter().filter(|p| !p.is_empty()) {
        let path = req.uri().path();
        if path == p {
            let q = req
                .uri()
                .query()
                .map(|q| format!("?{q}"))
                .unwrap_or_default();
            let loc = format!("{p}/{q}");
            let mut r = StatusCode::PERMANENT_REDIRECT.into_response();
            if let Ok(v) = HeaderValue::from_str(&loc) {
                r.headers_mut().insert(axum::http::header::LOCATION, v);
            }
            return r;
        }
        if let Some(rest) = path.strip_prefix(p.as_str()) {
            if rest.starts_with('/') {
                let pq = match req.uri().query() {
                    Some(q) => format!("{rest}?{q}"),
                    None => rest.to_string(),
                };
                let mut parts = req.uri().clone().into_parts();
                if let Ok(v) = pq.parse() {
                    parts.path_and_query = Some(v);
                    if let Ok(u) = Uri::from_parts(parts) {
                        *req.uri_mut() = u;
                    }
                }
                break;
            }
        }
    }
    next.run(req).await
}

/// HTML der Oberfläche: Basis-Pfad in `<meta name="avp-base">` eintragen.
pub fn inject_base(html: &str, base: &str) -> String {
    html.replacen(
        r#"<meta name="avp-base" content="">"#,
        &format!(r#"<meta name="avp-base" content="{base}">"#),
        1,
    )
}

// ---------------------------------------------------------------------------
// Netzwerkmodus
// ---------------------------------------------------------------------------

/// `host` = Container sieht die Schnittstellen des Controllers (oder kein Container),
/// `bridge` = eigenes Netz des Containers (Docker-Bridge, AppHub-Standard).
pub fn network_mode() -> &'static str {
    match crate::appcfg::var("NETWORK_MODE")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "host" => return "host",
        "bridge" => return "bridge",
        _ => {}
    }
    static AUTO: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    AUTO.get_or_init(|| {
        let names: Vec<String> = crate::netif::list()
            .into_iter()
            .filter(|i| i.kind != crate::netif::IfKind::Loopback)
            .map(|i| i.name)
            .collect();
        detect_bridge(Path::new("/sys/class/net"), &names, in_container())
    })
}

pub fn bridge_mode() -> bool {
    network_mode() == "bridge"
}

fn in_container() -> bool {
    apphub()
        || Path::new("/.dockerenv").exists()
        || Path::new("/run/.containerenv").exists()
        || std::fs::read_to_string("/proc/1/cgroup")
            .map(|s| s.contains("kubepods") || s.contains("docker") || s.contains("containerd"))
            .unwrap_or(false)
}

/// Bridge, wenn im Container und jede Schnittstelle mit Adresse das Container-Ende
/// eines veth-Paars ist (`iflink` ≠ `ifindex`); echte Netzwerkkarten des Hosts haben
/// gleiche Werte.
fn detect_bridge(sysfs: &Path, names: &[String], container: bool) -> &'static str {
    if !container || names.is_empty() {
        return "host";
    }
    let read = |n: &str, f: &str| -> Option<String> {
        std::fs::read_to_string(sysfs.join(n).join(f))
            .ok()
            .map(|s| s.trim().to_string())
    };
    let all_veth = names
        .iter()
        .all(|n| match (read(n, "ifindex"), read(n, "iflink")) {
            (Some(i), Some(l)) => i != l,
            _ => false,
        });
    if all_veth {
        "bridge"
    } else {
        "host"
    }
}

// ---------------------------------------------------------------------------
// align-app.json
// ---------------------------------------------------------------------------

fn align_dir() -> PathBuf {
    std::env::var("ALIGN_HOST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/align-host"))
}

/// Inhalt von `align-app.json` (vom Controller in seiner Oberfläche angezeigt).
pub fn align_info(created_at: &str) -> serde_json::Value {
    let tls = crate::appcfg::var("TLS_MODE").unwrap_or_else(|_| "https".into());
    let base = base_path();
    serde_json::json!({
        "APP_NAME": std::env::var("APP_NAME").unwrap_or_else(|_| "av-pilot".into()),
        "APP_ID": std::env::var("APP_ID").unwrap_or_default(),
        "CREATED_AT": created_at,
        "APP_VERSION": env!("CARGO_PKG_VERSION"),
        "BUILD_TIME": env!("AVPILOT_BUILD_TIME"),
        "WEB_PATH": format!("{base}/"),
        "WEB_TLS": tls.to_ascii_lowercase(),
        "NETWORK_MODE": network_mode(),
        "FIRST_LOGIN": "admin / password (Passwortwechsel wird erzwungen)",
    })
}

fn now_iso_millis() -> String {
    let fmt = time::macros::format_description!(
        "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
    );
    time::OffsetDateTime::now_utc()
        .format(&fmt)
        .unwrap_or_default()
}

/// Schreibt `align-app.json`, wenn das Verzeichnis existiert (sonst nichts).
pub fn write_align_info() {
    let dir = align_dir();
    if !dir.is_dir() {
        return;
    }
    match write_align_info_to(&dir, &now_iso_millis()) {
        Ok(()) => tracing::info!(
            "Align-Controller-Info geschrieben: {}",
            dir.join("align-app.json").display()
        ),
        Err(e) => tracing::warn!("{}/align-app.json nicht schreibbar: {e}", dir.display()),
    }
}

fn write_align_info_to(dir: &Path, created_at: &str) -> std::io::Result<()> {
    let body = serde_json::to_vec_pretty(&align_info(created_at))?;
    let tmp = dir.join(".align-app.json.tmp");
    std::fs::write(&tmp, &body)?;
    std::fs::rename(&tmp, dir.join("align-app.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_normalized_and_validated() {
        assert_eq!(
            normalize_prefix("/apps/av-pilot/").as_deref(),
            Some("/apps/av-pilot")
        );
        assert_eq!(normalize_prefix("").as_deref(), Some(""));
        assert_eq!(normalize_prefix("/").as_deref(), Some(""));
        assert_eq!(normalize_prefix("apps"), None);
        assert_eq!(normalize_prefix("/a/../b"), None);
        assert_eq!(normalize_prefix("/a\"><script>"), None);
        assert_eq!(normalize_prefix("//evil.example"), None);
    }

    #[test]
    fn base_injected_into_meta() {
        let html = r#"<head><meta name="avp-base" content=""></head>"#;
        assert_eq!(
            inject_base(html, "/apps/av-pilot"),
            r#"<head><meta name="avp-base" content="/apps/av-pilot"></head>"#
        );
    }

    #[test]
    fn bridge_detected_from_veth_links() {
        let d = std::env::temp_dir().join(format!("avp-net-{}", uuid::Uuid::new_v4()));
        let mk = |n: &str, idx: &str, link: &str| {
            std::fs::create_dir_all(d.join(n)).unwrap();
            std::fs::write(d.join(n).join("ifindex"), idx).unwrap();
            std::fs::write(d.join(n).join("iflink"), link).unwrap();
        };
        mk("eth0", "12\n", "13\n");
        mk("eth1", "2\n", "2\n");
        assert_eq!(detect_bridge(&d, &["eth0".into()], true), "bridge");
        assert_eq!(detect_bridge(&d, &["eth0".into()], false), "host");
        assert_eq!(
            detect_bridge(&d, &["eth0".into(), "eth1".into()], true),
            "host"
        );
        assert_eq!(detect_bridge(&d, &[], true), "host");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn align_info_has_required_keys() {
        let d = std::env::temp_dir().join(format!("avp-align-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        write_align_info_to(&d, "2026-12-15T10:00:00.000Z").unwrap();
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(d.join("align-app.json")).unwrap()).unwrap();
        for k in [
            "APP_NAME",
            "APP_ID",
            "CREATED_AT",
            "APP_VERSION",
            "WEB_PATH",
        ] {
            assert!(v.get(k).is_some(), "{k} fehlt");
        }
        assert_eq!(v["CREATED_AT"], "2026-12-15T10:00:00.000Z");
        assert!(!d.join(".align-app.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn timestamp_format() {
        let t = now_iso_millis();
        assert_eq!(t.len(), 24, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T' && t.as_bytes()[19] == b'.');
    }
}
