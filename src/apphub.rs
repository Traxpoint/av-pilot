//! Betrieb hinter Reverse-Proxys (u. a. als App auf dem Align Controller).
//!
//! - **Basis-Pfad:** `BASE_PATH`, sonst aus `APP_NAME` abgeleitet, oder per
//!   `X-Forwarded-Prefix`. Anfragen werden mit und ohne Präfix angenommen.
//! - **App-Betrieb:** `APP_ID` gesetzt ⇒ Standard `TLS_MODE=off`
//!   (siehe `appcfg::platform_default`).
//! - **Info-Datei:** `align-app.json` im Verzeichnis `ALIGN_HOST_DIR`.
//! - **Adress-Datei:** lokale Adresse der Oberfläche in `AVPILOT_URL_FILE`
//!   (Linux-Pakete: `/run/av-pilot/url`), gelesen vom Menüeintrag `av-pilot-open`.
//! - **Netzwerkmodus:** Erkennt, ob der Container ohne Host-Netz läuft (Bridge/CNI).
//!   Dann sind Multicast-Erkennung und Dienste je Netzwerkkarte nicht möglich; die
//!   Oberfläche zeigt einen Hinweis, die passive Erkennung wird übersprungen.

use crate::sync::LockExt;
use axum::{
    extract::Request,
    http::{HeaderValue, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::path::{Path, PathBuf};

/// Läuft AV Pilot als App (`APP_ID` gesetzt)?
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

/// Konfigurierter Basis-Pfad (`BASE_PATH`, sonst aus `APP_NAME`).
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
/// `bridge` = eigenes Netz des Containers (Docker-Bridge).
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

/// Gibt es das Verzeichnis für `align-app.json` (nur auf dem Align Controller)?
pub fn align_dir_present() -> bool {
    align_dir().is_dir()
}

/// Text für `FIRST_LOGIN`: das Standardkonto nur, solange es noch das
/// Standardpasswort hat; danach ein Hinweis aufs eigene Konto.
fn first_login_text(default_user: Option<&str>) -> String {
    match default_user {
        Some(u) => format!(
            "{u} / {} (Passwortwechsel wird erzwungen)",
            crate::auth::DEFAULT_ADMIN_PASSWORD
        ),
        None => "Standardpasswort bereits geändert – mit eigenem Konto anmelden".to_string(),
    }
}

/// Inhalt von `align-app.json`. `default_user` = lokales Konto, das noch das
/// Standardpasswort hat (siehe `Auth::default_login_user`).
pub fn align_info(created_at: &str, default_user: Option<&str>) -> serde_json::Value {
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
        "FIRST_LOGIN": first_login_text(default_user),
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

/// Zuletzt geschriebener Stand von `FIRST_LOGIN` (None = noch nie geschrieben).
static LAST_LOGIN: std::sync::Mutex<Option<Option<String>>> = std::sync::Mutex::new(None);

/// Schreibt `align-app.json`, wenn das Verzeichnis existiert (sonst nichts) und sich
/// der Anmeldehinweis geändert hat bzw. beim ersten Aufruf (Start).
pub fn write_align_info(default_user: Option<String>) {
    let dir = align_dir();
    if !dir.is_dir() {
        return;
    }
    {
        let mut last = LAST_LOGIN.lk();
        if last.as_ref() == Some(&default_user) {
            return;
        }
        *last = Some(default_user.clone());
    }
    match write_align_info_to(&dir, &now_iso_millis(), default_user.as_deref()) {
        Ok(()) => tracing::info!(
            "Align-Controller-Info geschrieben: {}",
            dir.join("align-app.json").display()
        ),
        Err(e) => tracing::warn!("{}/align-app.json nicht schreibbar: {e}", dir.display()),
    }
}

fn write_align_info_to(
    dir: &Path,
    created_at: &str,
    default_user: Option<&str>,
) -> std::io::Result<()> {
    let body = serde_json::to_vec_pretty(&align_info(created_at, default_user))?;
    let tmp = dir.join(".align-app.json.tmp");
    std::fs::write(&tmp, &body)?;
    std::fs::rename(&tmp, dir.join("align-app.json"))
}

// ---------------------------------------------------------------------------
// Adress-Datei für den Menüeintrag (Linux-Pakete)
// ---------------------------------------------------------------------------

/// Adresse, unter der die Oberfläche auf diesem Rechner erreichbar ist: `localhost`,
/// wenn auf allen Adressen oder Loopback gelauscht wird, sonst die erste Adresse.
/// `both` = HTTPS auf `tls_port`.
pub fn local_url(mode: &str, port: u16, tls_port: u16, addrs: &[std::net::IpAddr]) -> String {
    let (scheme, port) = match mode {
        "off" => ("http", port),
        "both" => ("https", tls_port),
        _ => ("https", port),
    };
    let host = match addrs
        .iter()
        .find(|ip| !(ip.is_unspecified() || ip.is_loopback()))
    {
        Some(ip)
            if !addrs
                .iter()
                .any(|ip| ip.is_unspecified() || ip.is_loopback()) =>
        {
            match ip {
                std::net::IpAddr::V6(v6) => format!("[{v6}]"),
                std::net::IpAddr::V4(v4) => v4.to_string(),
            }
        }
        _ => "localhost".to_string(),
    };
    format!("{scheme}://{host}:{port}{}/", base_path())
}

/// Schreibt die lokale Adresse nach `AVPILOT_URL_FILE` (nur wenn gesetzt), lesbar für
/// alle Benutzer – der Menüeintrag „AV Pilot“ öffnet sie im Browser.
pub fn write_url_file(url: &str) {
    let Ok(path) = std::env::var("AVPILOT_URL_FILE") else {
        return;
    };
    let path = PathBuf::from(path.trim());
    if path.as_os_str().is_empty() {
        return;
    }
    if let Err(e) = write_url_file_to(&path, url) {
        tracing::warn!("AVPILOT_URL_FILE {}: nicht schreibbar: {e}", path.display());
    }
}

fn write_url_file_to(path: &Path, url: &str) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = dir.join(".url.tmp");
    std::fs::write(&tmp, format!("{url}\n"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644))?;
    }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_url_for_menu_entry() {
        let any = [std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)];
        assert_eq!(
            local_url("https", 8080, 8443, &any),
            "https://localhost:8080/"
        );
        assert_eq!(local_url("off", 9000, 8443, &any), "http://localhost:9000/");
        assert_eq!(
            local_url("both", 8080, 8443, &any),
            "https://localhost:8443/"
        );
        let lan: Vec<std::net::IpAddr> = vec!["192.168.1.5".parse().unwrap()];
        assert_eq!(
            local_url("https", 8080, 8443, &lan),
            "https://192.168.1.5:8080/"
        );
        let v6: Vec<std::net::IpAddr> = vec!["fd00::5".parse().unwrap()];
        assert_eq!(local_url("off", 80, 8443, &v6), "http://[fd00::5]:80/");
        let mixed: Vec<std::net::IpAddr> =
            vec!["192.168.1.5".parse().unwrap(), "127.0.0.1".parse().unwrap()];
        assert_eq!(
            local_url("https", 8080, 8443, &mixed),
            "https://localhost:8080/"
        );
    }

    #[test]
    fn url_file_written_world_readable() {
        let d = std::env::temp_dir().join(format!("avp-url-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("url");
        write_url_file_to(&f, "https://localhost:8080/").unwrap();
        assert_eq!(
            std::fs::read_to_string(&f).unwrap(),
            "https://localhost:8080/\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&f).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o644);
        }
        std::fs::remove_dir_all(&d).ok();
    }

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
        write_align_info_to(&d, "2026-12-15T10:00:00.000Z", Some("admin")).unwrap();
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
    fn align_info_first_login_follows_password_state() {
        let v = align_info("2026-12-23T10:00:00.000Z", Some("admin"));
        assert_eq!(
            v["FIRST_LOGIN"],
            "admin / password (Passwortwechsel wird erzwungen)"
        );
        let v = align_info("2026-12-23T10:00:00.000Z", None);
        let t = v["FIRST_LOGIN"].as_str().unwrap();
        assert!(!t.contains("password"), "{t}");
        assert!(t.contains("geändert"), "{t}");
    }

    #[test]
    fn timestamp_format() {
        let t = now_iso_millis();
        assert_eq!(t.len(), 24, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T' && t.as_bytes()[19] == b'.');
    }
}
