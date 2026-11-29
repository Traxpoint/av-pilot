mod api;
mod auth;
mod desktop;
mod forward;
mod models;
mod rdp;
mod sftp_ops;
mod ssh_client;
mod state;
mod terminal;
mod vnc;
mod ws_desktop;

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use include_dir::{include_dir, Dir};
use tracing_subscriber::EnvFilter;

use crate::state::AppState;

static STATIC_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/static");

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let data_dir = std::env::var("DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));
    let state = AppState::load(data_dir)?;
    tracing::info!("Datenverzeichnis: {}", state.data_dir.display());
    if state.auth.open_access() {
        tracing::warn!("Kein Benutzer konfiguriert – offener Zugriff! (Benutzer in der UI unter Sicherheit anlegen)");
    }

    forward::autostart(&state);

    let app = build_router(state.clone());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("SSH Pilot Web läuft auf http://0.0.0.0:{port}");
    axum::serve(listener, app).await?;
    Ok(())
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/auth/status", get(api::auth_status))
        .route("/api/auth/login", post(api::auth_login))
        .route("/api/auth/logout", post(api::auth_logout))
        .route("/api/auth/password", post(api::auth_change_password))
        .route("/api/auth/totp/begin", post(api::totp_begin))
        .route("/api/auth/totp/enable", post(api::totp_enable))
        .route("/api/auth/totp/disable", post(api::totp_disable))
        .route("/api/users", get(api::list_users).post(api::create_user))
        .route(
            "/api/users/{id}",
            put(api::update_user).delete(api::delete_user),
        )
        .route("/api/users/{id}/password", post(api::admin_set_password))
        .route("/api/users/{id}/totp/disable", post(api::admin_disable_totp))
        .route(
            "/api/user-groups",
            get(api::list_user_groups).post(api::create_user_group),
        )
        .route(
            "/api/user-groups/{id}",
            put(api::update_user_group).delete(api::delete_user_group),
        )
        .route(
            "/api/ldap/config",
            get(api::get_ldap_config).put(api::put_ldap_config),
        )
        .route("/api/ldap/test", post(api::test_ldap_config))
        .route("/api/state", get(api::get_state))
        .route("/api/groups", post(api::create_group))
        .route("/api/groups/{id}", put(api::update_group).delete(api::delete_group))
        .route("/api/connections", post(api::create_connection))
        .route(
            "/api/connections/{id}",
            get(api::get_connection)
                .put(api::update_connection)
                .delete(api::delete_connection),
        )
        .route("/api/connections/{id}/test", post(api::test_connection))
        .route("/api/connections/{id}/install-key", post(api::install_key))
        .route(
            "/api/connections/{cid}/forwards/{fid}/start",
            post(api::start_forward),
        )
        .route(
            "/api/connections/{cid}/forwards/{fid}/stop",
            post(api::stop_forward),
        )
        .route("/api/keys/generate", post(api::generate_key))
        .route("/api/keys/import", post(api::import_key))
        .route("/api/keys/{id}", delete(api::delete_key))
        .route("/api/import/ssh-config", post(api::import_ssh_config))
        .route("/api/export", get(api::export_connections))
        .route("/api/import/archive", post(api::import_archive))
        .route("/api/archives", get(api::list_archives).post(api::create_archive))
        .route(
            "/api/archives/{name}",
            get(api::download_archive).delete(api::delete_archive),
        )
        .route("/api/archives/{name}/restore", post(api::restore_archive))
        .route("/api/sftp/{id}/list", get(sftp_ops::sftp_list))
        .route("/api/sftp/{id}/download", get(sftp_ops::sftp_download))
        .route("/api/sftp/{id}/upload", put(sftp_ops::sftp_upload))
        .route("/api/sftp/{id}/mkdir", post(sftp_ops::sftp_mkdir))
        .route("/api/sftp/{id}/rename", post(sftp_ops::sftp_rename))
        .route("/api/sftp/{id}/delete", delete(sftp_ops::sftp_delete))
        .route("/ws/terminal", get(terminal::ws_terminal))
        .route("/ws/desktop", get(ws_desktop::ws_desktop))
        .route("/", get(index))
        .route("/{*path}", get(serve_static))
        .layer(DefaultBodyLimit::max(512 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(state.clone(), auth_middleware))
        .with_state(state)
}

/// Zugriffsschutz: Session-Token (Login mit Passwort und/oder TOTP).
/// /api/auth/status und /api/auth/login bleiben öffentlich, ebenso statische Dateien.
async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let protected = (path.starts_with("/api") || path.starts_with("/ws"))
        && path != "/api/auth/status"
        && path != "/api/auth/login";
    if protected && !state.auth.open_access() {
        let header_token = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|s| s.trim().to_string());
        let query_token = req.uri().query().and_then(|q| {
            q.split('&')
                .find_map(|p| p.strip_prefix("token=").map(|t| t.to_string()))
        });
        let token = header_token.or(query_token);
        if state.auth.is_authenticated(token.as_deref()).is_none() {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "Authentifizierung erforderlich"})),
            )
                .into_response();
        }
    }
    next.run(req).await
}

async fn index() -> Response {
    serve_embedded("index.html")
}

async fn serve_static(Path(path): Path<String>) -> Response {
    serve_embedded(&path)
}

fn serve_embedded(path: &str) -> Response {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match STATIC_DIR.get_file(path) {
        Some(f) => {
            let mime: &'static str = match path.rsplit('.').next().unwrap_or("") {
                "html" => "text/html; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "js" => "application/javascript; charset=utf-8",
                "mjs" => "application/javascript; charset=utf-8",
                "json" => "application/json",
                "map" => "application/json",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "svg" => "image/svg+xml",
                "ico" => "image/x-icon",
                "woff" => "font/woff",
                "woff2" => "font/woff2",
                "txt" => "text/plain; charset=utf-8",
                _ => "application/octet-stream",
            };
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, "no-cache")
                .body(Body::from(f.contents()))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    }
}
