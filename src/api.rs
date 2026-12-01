use std::sync::Arc;

use anyhow::{anyhow, Result};
use axum::extract::{Path as AxPath, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

use crate::forward;
use crate::models::*;
use crate::ssh_client;
use crate::state::AppState;

pub struct ApiError {
    pub status: StatusCode,
    pub msg: String,
}

impl ApiError {
    pub fn internal(e: anyhow::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            msg: format!("{e:#}"),
        }
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            msg: msg.into(),
        }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            msg: msg.into(),
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError::internal(e)
    }
}

impl ApiError {
    pub fn unauthorized(code: &'static str) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            msg: code.to_string(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.msg }))).into_response()
    }
}

// ---------------------------------------------------------------------------
// Authentifizierung (Login, Benutzer, Gruppen, TOTP, Sessions)
// ---------------------------------------------------------------------------

fn bearer_token(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Eingeloggten Benutzernamen ermitteln (None = nicht eingeloggt).
fn session_user(state: &AppState, headers: &axum::http::HeaderMap) -> Option<String> {
    let token = bearer_token(headers)?;
    state.auth.session_username(&token)
}

/// Admin-Rechte verlangen.
fn require_admin(state: &AppState, headers: &axum::http::HeaderMap) -> Result<String, ApiError> {
    if state.auth.open_access() {
        return Ok(String::new());
    }
    let user = session_user(state, headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    let admin = bearer_token(headers)
        .and_then(|t| state.auth.is_authenticated(Some(&t)))
        .map(|a| a.is_admin)
        .unwrap_or(false);
    if !admin {
        return Err(ApiError::unauthorized("not_authorized"));
    }
    Ok(user)
}

/// Aktueller Benutzer (offener Zugriff → Admin).
pub fn auth_user(state: &AppState, headers: &axum::http::HeaderMap) -> crate::auth::AuthUser {
    bearer_token(headers)
        .and_then(|t| state.auth.is_authenticated(Some(&t)))
        .unwrap_or(crate::auth::AuthUser {
            username: None,
            is_admin: state.auth.open_access(),
            groups: Vec::new(),
            must_change_password: false,
        })
}

/// Sichtbarkeitsregel: Admin sieht alles; sonst Verbindungen ohne Einschränkung
/// oder mit Überschneidung der Benutzergruppen.
pub fn can_see(au: &crate::auth::AuthUser, conn: &Connection) -> bool {
    au.is_admin
        || conn.allowed_groups.is_empty()
        || conn.allowed_groups.iter().any(|g| au.groups.contains(g))
}

/// Zugangsdaten auflösen: Legacy-Verbindungen (ohne Besitzer) liefern ihre Werte
/// direkt; besitzergebundene Verbindungen nur dem Besitzer mit entsperrter Vault.
pub fn conn_secrets(
    state: &AppState,
    token: Option<&str>,
    conn: &Connection,
) -> (Option<String>, Option<String>) {
    let Some(owner) = &conn.owner else {
        return (conn.password.clone(), conn.key_passphrase.clone());
    };
    let Some(token) = token else {
        return (None, None);
    };
    let Some(username) = state.auth.session_username(token) else {
        return (None, None);
    };
    if !username.eq_ignore_ascii_case(owner) {
        return (None, None);
    }
    let Some(key) = state.auth.vault_key_for(token) else {
        return (None, None);
    };
    match crate::vault::get(state.auth.data_dir(), owner, &key, &conn.id) {
        Some(e) => (e.password, e.key_passphrase),
        None => (None, None),
    }
}

/// Verbindung für die Auslieferung an die UI aufbereiten: Zugangsdaten nur für
/// den Besitzer mit entsperrter Vault einfüllen, sonst entfernen.
/// (Query-Tokens werden bereits in der Auth-Middleware als Header injiziert.)
pub fn fill_secrets(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    conn: &Connection,
) -> Connection {
    let mut out = conn.clone();
    let token = bearer_token(headers);
    let (pw, kp) = conn_secrets(state, token.as_deref(), conn);
    out.password = pw;
    out.key_passphrase = kp;
    out
}

/// Verbindung laden und Sichtbarkeit prüfen (404 statt 403, keine Existenz-Leaks).
pub fn visible_conn(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    id: &str,
) -> Result<Connection, ApiError> {
    let conn = {
        let store = state.store.read().unwrap();
        store
            .connections
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| ApiError::not_found("Verbindung nicht gefunden"))?
    };
    let au = auth_user(state, headers);
    if !can_see(&au, &conn) {
        return Err(ApiError::not_found("Verbindung nicht gefunden"));
    }
    Ok(fill_secrets(state, headers, &conn))
}

/// Bearbeiten/Löschen: nur Besitzer oder Admin (Besitzerregel für Zugangsdaten).
fn require_owner_or_admin(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    conn: &Connection,
) -> Result<(), ApiError> {
    let Some(owner) = &conn.owner else {
        return Ok(()); // geteilte Legacy-Verbindung: bestehende Regeln
    };
    let au = auth_user(state, headers);
    if au.is_admin {
        return Ok(());
    }
    match &au.username {
        Some(u) if u.eq_ignore_ascii_case(owner) => Ok(()),
        _ => Err(ApiError::unauthorized("not_owner")),
    }
}

/// Darf der Benutzer diesen SSH-Schlüssel verwenden, installieren oder löschen?
/// Admins immer; sonst nur der Besitzer. Altbestand ohne Besitzer: nur Admins.
pub fn can_use_key(au: &crate::auth::AuthUser, key: &KeyRecord) -> bool {
    if au.is_admin {
        return true;
    }
    match (&key.owner, &au.username) {
        (Some(o), Some(u)) => o.eq_ignore_ascii_case(u),
        _ => false,
    }
}

/// Schlüssel laden und Zugriff prüfen (404 statt 403, keine Existenz-Leaks).
fn usable_key(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    key_id: &str,
) -> Result<KeyRecord, ApiError> {
    let au = auth_user(state, headers);
    let store = state.store.read().unwrap();
    store
        .keys
        .iter()
        .find(|k| k.id == key_id)
        .filter(|k| can_use_key(&au, k))
        .cloned()
        .ok_or_else(|| ApiError::not_found("Schlüssel nicht gefunden"))
}

/// Schlüssel, mit dem sich eine Verbindung tatsächlich anmeldet (nur bei Key-Auth).
fn effective_key(c: &Connection) -> Option<&str> {
    if c.auth_method == AuthMethod::Key {
        c.key_id.as_deref()
    } else {
        None
    }
}

/// Öffentlich: Status für Anmelde-Maske und UI.
pub async fn auth_status(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    let open = state.auth.open_access();
    let au = bearer_token(&headers).and_then(|t| state.auth.is_authenticated(Some(&t)));
    let user = au.as_ref().and_then(|a| a.username.clone()).or_else(|| session_user(&state, &headers));
    let is_admin = au.as_ref().map(|a| a.is_admin).unwrap_or(open);
    let groups = au.as_ref().map(|a| a.groups.clone()).unwrap_or_default();
    let must_change_password = au.as_ref().map(|a| a.must_change_password).unwrap_or(false);
    let totp = user
        .as_deref()
        .map(|u| state.auth.totp_enabled_for(u))
        .unwrap_or(false);
    let vault_locked = bearer_token(&headers)
        .map(|t| state.auth.vault_locked(&t))
        .unwrap_or(false);
    Json(json!({
        "open_access": open,
        "authenticated": open || user.is_some(),
        "username": user,
        "is_admin": is_admin,
        "groups": groups,
        "totp_enabled": totp,
        "vault_locked": vault_locked,
        "must_change_password": must_change_password,
        "ldap_enabled": state.auth.get_ldap_config().map(|l| l.enabled).unwrap_or(false),
    }))
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub username: Option<String>,
    pub password: Option<String>,
    pub totp_code: Option<String>,
}

pub async fn auth_login(
    State(state): State<Arc<AppState>>,
    Json(body): Json<LoginBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let username = body.username.clone().unwrap_or_default();
    if username.trim().is_empty() && !state.auth.open_access() {
        return Err(ApiError::bad_request("username_required"));
    }
    let (token, exp, is_admin) = state
        .auth
        .login(&username, body.password.as_deref(), body.totp_code.as_deref())
        .await
        .map_err(ApiError::unauthorized)?;
    let uname = state.auth.session_username(&token).unwrap_or(username);
    let must_change_password = state
        .auth
        .is_authenticated(Some(&token))
        .map(|a| a.must_change_password)
        .unwrap_or(false);
    // Autostart-Weiterleitungen des Benutzers starten (Vault jetzt entsperrt)
    forward::autostart_for_user(&state, &uname, &token);
    Ok(Json(json!({
        "ok": true,
        "token": token,
        "expires_at": exp,
        "username": uname,
        "is_admin": is_admin,
        "must_change_password": must_change_password,
    })))
}

pub async fn auth_logout(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    if let Some(token) = bearer_token(&headers) {
        if let Some(username) = state.auth.session_username(&token) {
            forward::stop_all_for_user(&state, &username);
        }
        state.auth.logout(&token);
    }
    Json(json!({"ok": true}))
}

#[derive(Deserialize)]
pub struct UnlockBody {
    pub password: Option<String>,
}

/// Vault entsperren (Zugangsdaten des Benutzers wieder verfügbar machen).
pub async fn auth_unlock(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<UnlockBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let token = bearer_token(&headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    state
        .auth
        .unlock_vault(&token, body.password.as_deref().unwrap_or(""))
        .map_err(ApiError::unauthorized)?;
    if let Some(username) = state.auth.session_username(&token) {
        forward::autostart_for_user(&state, &username, &token);
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct ChangePasswordBody {
    pub current_password: Option<String>,
    pub new_password: String,
}

pub async fn auth_change_password(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<ChangePasswordBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = session_user(&state, &headers)
        .ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    state
        .auth
        .change_own_password(&user, body.current_password.as_deref(), &body.new_password)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn totp_begin(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = session_user(&state, &headers)
        .ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    let (secret, url) = state.auth.totp_begin(&user);
    Ok(Json(json!({"ok": true, "secret": secret, "url": url})))
}

#[derive(Deserialize)]
pub struct TotpCodeBody {
    pub code: String,
}

pub async fn totp_enable(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<TotpCodeBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = session_user(&state, &headers)
        .ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    state
        .auth
        .totp_enable_own(&user, &body.code)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn totp_disable(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<TotpCodeBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = session_user(&state, &headers)
        .ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    state
        .auth
        .totp_disable_own(&user, &body.code)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Benutzerverwaltung (nur Admins)
// ---------------------------------------------------------------------------

fn user_json(state: &AppState, u: &crate::auth::User) -> serde_json::Value {
    let groups = state.auth.list_groups();
    json!({
        "id": u.id,
        "username": u.username,
        "groups": u.groups,
        "group_names": u.groups.iter().filter_map(|gid| groups.iter().find(|g| &g.id == gid).map(|g| g.name.clone())).collect::<Vec<_>>(),
        "enabled": u.enabled,
        "totp_enabled": u.totp_secret.is_some(),
        "has_password": u.password_hash.is_some(),
        "ldap": u.ldap,
        "must_change_password": u.must_change_password,
        "created_at": u.created_at,
    })
}

// ---------------------------------------------------------------------------
// LDAP-Konfiguration (Admin)
// ---------------------------------------------------------------------------

pub async fn get_ldap_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let mut cfg = state.auth.get_ldap_config().unwrap_or_default();
    cfg.service_password = String::new(); // nie an die UI ausliefern
    Ok(Json(json!({
        "config": cfg,
        "has_service_password": state.auth.get_ldap_config().map(|c| !c.service_password.is_empty()).unwrap_or(false),
    })))
}

pub async fn put_ldap_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(mut body): Json<crate::auth::LdapConfig>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    // Leeres Dienstpasswort = altes behalten
    if body.service_password.is_empty() {
        if let Some(old) = state.auth.get_ldap_config() {
            body.service_password = old.service_password;
        }
    }
    state.auth.set_ldap_config(body);
    Ok(Json(json!({"ok": true})))
}

/// Testet Bind (mit Dienstkonto falls konfiguriert, sonst nur Verbindung+Template).
pub async fn test_ldap_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let mut cfg = state.auth.get_ldap_config().unwrap_or_default();
    if let Some(c) = body.get("config") {
        if let Ok(c) = serde_json::from_value::<crate::auth::LdapConfig>(c.clone()) {
            cfg = c;
            if cfg.service_password.is_empty() {
                cfg.service_password = state.auth.get_ldap_config().map(|o| o.service_password).unwrap_or_default();
            }
        }
    }
    let test_user = body
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("verbindungstest")
        .to_string();
    let test_pw = body
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let result = tokio::task::spawn(async move {
        if !test_pw.is_empty() {
            ldap_bind_test_with_user(&cfg, &test_user, &test_pw).await
        } else {
            ldap_bind_test_service(&cfg).await
        }
    })
    .await;
    match result {
        Ok(Ok(msg)) => Ok(Json(json!({"ok": true, "message": msg}))),
        Ok(Err(e)) => Ok(Json(json!({"ok": false, "message": format!("{e:#}")}))),
        Err(e) => Ok(Json(json!({"ok": false, "message": format!("{e}")}))),
    }
}

async fn ldap_bind_test_service(cfg: &crate::auth::LdapConfig) -> anyhow::Result<String> {
    use ldap3::LdapConnAsync;
    use std::time::Duration;
    let scheme = if cfg.ldaps { "ldaps" } else { "ldap" };
    let url = format!("{scheme}://{}:{}", cfg.server.trim(), cfg.port);
    let (conn, mut ldap) = tokio::time::timeout(Duration::from_secs(10), LdapConnAsync::new(&url))
        .await
        .map_err(|_| anyhow::anyhow!("Timeout"))??;
    tokio::spawn(async move { let _ = conn.drive().await; });
    if !cfg.service_dn.trim().is_empty() {
        ldap.simple_bind(cfg.service_dn.trim(), &cfg.service_password)
            .await?
            .success()?;
    }
    let _ = ldap.unbind().await;
    Ok(format!("Verbindung zu {url} erfolgreich"))
}

async fn ldap_bind_test_with_user(
    cfg: &crate::auth::LdapConfig,
    username: &str,
    password: &str,
) -> anyhow::Result<String> {
    // Nutzt intern dieselbe Routine wie der Login
    let groups = crate::auth::ldap_bind_and_groups(cfg, username, password).await?;
    Ok(format!(
        "Bind als {username} erfolgreich; {} LDAP-Gruppen gefunden",
        groups.len()
    ))
}

pub async fn list_users(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let users: Vec<_> = state.auth.list_users().iter().map(|u| user_json(&state, u)).collect();
    Ok(Json(json!(users)))
}

#[derive(Deserialize)]
pub struct CreateUserBody {
    pub username: String,
    pub password: String,
    pub groups: Option<Vec<String>>,
}

pub async fn create_user(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<CreateUserBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let u = state
        .auth
        .create_user(&body.username, &body.password, body.groups.unwrap_or_default())
        .map_err(ApiError::bad_request)?;
    Ok(Json(user_json(&state, &u)))
}

#[derive(Deserialize)]
pub struct UpdateUserBody {
    pub username: Option<String>,
    pub groups: Option<Vec<String>>,
    pub enabled: Option<bool>,
}

pub async fn update_user(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<UpdateUserBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = require_admin(&state, &headers)?;
    let u = state
        .auth
        .update_user(
            &id,
            body.username.as_deref(),
            body.groups.clone(),
            body.enabled,
            &actor,
        )
        .map_err(ApiError::bad_request)?;
    Ok(Json(user_json(&state, &u)))
}

pub async fn delete_user(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = require_admin(&state, &headers)?;
    state.auth.delete_user(&id, &actor).map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct SetPasswordBody {
    pub new_password: String,
}

pub async fn admin_set_password(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<SetPasswordBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    state
        .auth
        .admin_set_password(&id, &body.new_password)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

/// Entfernt das lokale Passwort eines Benutzers (Login NUR mit Einmalcode).
pub async fn admin_delete_password(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    state
        .auth
        .admin_delete_password(&id)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn admin_disable_totp(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    state.auth.admin_disable_totp(&id).map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Benutzergruppen (nur Admins)
// ---------------------------------------------------------------------------

fn group_json(state: &AppState, g: &crate::auth::UserGroup) -> serde_json::Value {
    let members = state
        .auth
        .list_users()
        .iter()
        .filter(|u| u.groups.contains(&g.id))
        .count();
    json!({
        "id": g.id,
        "name": g.name,
        "admin": g.admin,
        "members": members,
    })
}

pub async fn list_user_groups(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let groups: Vec<_> = state.auth.list_groups().iter().map(|g| group_json(&state, g)).collect();
    Ok(Json(json!(groups)))
}

#[derive(Deserialize)]
pub struct CreateUserGroupBody {
    pub name: String,
    pub admin: Option<bool>,
}

pub async fn create_user_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<CreateUserGroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let g = state
        .auth
        .create_group(&body.name, body.admin.unwrap_or(false))
        .map_err(ApiError::bad_request)?;
    Ok(Json(group_json(&state, &g)))
}

#[derive(Deserialize)]
pub struct UpdateUserGroupBody {
    pub name: Option<String>,
    pub admin: Option<bool>,
}

pub async fn update_user_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<UpdateUserGroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let g = state
        .auth
        .update_group(&id, body.name.as_deref(), body.admin)
        .map_err(ApiError::bad_request)?;
    Ok(Json(group_json(&state, &g)))
}

pub async fn delete_user_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    state.auth.delete_group(&id).map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Gesamtzustand
// ---------------------------------------------------------------------------

pub async fn get_state(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    let store = state.store.read().unwrap();
    let au = auth_user(&state, &headers);
    // Verbindungsliste pro Benutzer filtern (Rechteverwaltung) + Zugangsdaten-Regeln
    let connections: Vec<_> = store
        .connections
        .iter()
        .filter(|c| can_see(&au, c))
        .map(|c| fill_secrets(&state, &headers, c))
        .collect();
    // Ordner nur anzeigen, wenn sie sichtbare Verbindungen enthalten (oder leer=ungrouped)
    let groups: Vec<_> = store
        .groups
        .iter()
        .filter(|g| au.is_admin || connections.iter().any(|c| c.group_id.as_deref() == Some(&g.id)))
        .cloned()
        .collect();
    Json(json!({
        "groups": groups,
        "connections": connections,
        "keys": store.keys.iter().filter(|k| can_use_key(&au, k)).collect::<Vec<_>>(),
        "forwards": forward::statuses(&state),
        "auth_required": !state.auth.open_access(),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

// ---------------------------------------------------------------------------
// Gruppen
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct GroupBody {
    pub name: String,
    pub color: Option<String>,
}

pub async fn create_group(
    State(state): State<Arc<AppState>>,
    Json(body): Json<GroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("Gruppenname darf nicht leer sein"));
    }
    let g = Group {
        id: new_id(),
        name,
        color: body.color,
    };
    state.store.write().unwrap().groups.push(g.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(g)))
}

pub async fn update_group(
    State(state): State<Arc<AppState>>,
    AxPath(id): AxPath<String>,
    Json(body): Json<GroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mut store = state.store.write().unwrap();
    let g = store
        .groups
        .iter_mut()
        .find(|g| g.id == id)
        .ok_or_else(|| ApiError::not_found("Gruppe nicht gefunden"))?;
    if !body.name.trim().is_empty() {
        g.name = body.name.trim().to_string();
    }
    g.color = body.color.clone();
    let out = g.clone();
    drop(store);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(out)))
}

pub async fn delete_group(
    State(state): State<Arc<AppState>>,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mut store = state.store.write().unwrap();
    let before = store.groups.len();
    store.groups.retain(|g| g.id != id);
    if store.groups.len() == before {
        return Err(ApiError::not_found("Gruppe nicht gefunden"));
    }
    for c in store.connections.iter_mut() {
        if c.group_id.as_deref() == Some(&id) {
            c.group_id = None;
        }
    }
    drop(store);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Verbindungen
// ---------------------------------------------------------------------------

fn validate_connection(c: &Connection) -> Result<(), ApiError> {
    if c.name.trim().is_empty() {
        return Err(ApiError::bad_request("Name darf nicht leer sein"));
    }
    if c.host.trim().is_empty() {
        return Err(ApiError::bad_request("Host darf nicht leer sein"));
    }
    if c.port == 0 {
        return Err(ApiError::bad_request("Ungültiger Port"));
    }
    if !matches!(c.protocol, Protocol::Vnc | Protocol::Telnet) && c.username.trim().is_empty() {
        return Err(ApiError::bad_request("Benutzername darf nicht leer sein"));
    }
    if c.protocol == Protocol::Ssh && c.auth_method == AuthMethod::Key && c.key_id.is_none() {
        return Err(ApiError::bad_request("Kein Schlüssel ausgewählt"));
    }
    Ok(())
}

fn require_ssh(conn: &Connection) -> Result<(), ApiError> {
    if conn.protocol != Protocol::Ssh {
        return Err(ApiError::bad_request("Nur für SSH-Verbindungen verfügbar"));
    }
    Ok(())
}

/// Zugangsdaten in die Vault des Benutzers legen (falls Besitzer + entsperrt).
fn store_secrets(
    state: &AppState,
    token: Option<&str>,
    conn: &mut Connection,
) -> Result<(), ApiError> {
    let Some(owner) = conn.owner.clone() else {
        return Ok(()); // Legacy: Klartext im Store (historisch)
    };
    let has_secrets = conn.password.is_some() || conn.key_passphrase.is_some();
    if !has_secrets {
        return Ok(());
    }
    let key = token
        .and_then(|t| state.auth.vault_key_for(t))
        .ok_or_else(|| ApiError::unauthorized("vault_locked"))?;
    crate::vault::set(
        state.auth.data_dir(),
        &owner,
        &key,
        &conn.id,
        &crate::vault::VaultEntry {
            password: conn.password.take(),
            key_passphrase: conn.key_passphrase.take(),
        },
    )
    .map_err(|e| ApiError::internal(e.into()))?;
    Ok(())
}

pub async fn create_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(mut body): Json<Connection>,
) -> Result<Json<serde_json::Value>, ApiError> {
    validate_connection(&body)?;
    // Nur eigene Schlüssel verwenden (sonst Anmeldung mit fremden Schlüsseln)
    if let Some(kid) = effective_key(&body) {
        usable_key(&state, &headers, kid)?;
    }
    let au = auth_user(&state, &headers);
    if !au.is_admin {
        // Nicht-Admins dürfen keine Sichtbarkeitsbeschränkung setzen
        body.allowed_groups = Vec::new();
    }
    // Besitzer setzen: Zugangsdaten gehören nur dem Ersteller
    body.owner = au.username.clone();
    body.id = new_id();
    for r in body.forwards.iter_mut() {
        if r.id.is_empty() {
            r.id = new_id();
        }
    }
    let token = bearer_token(&headers);
    store_secrets(&state, token.as_deref(), &mut body)?;
    state.store.write().unwrap().connections.push(body.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(body)))
}

pub async fn get_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let c = visible_conn(&state, &headers, &id)?;
    Ok(Json(json!(c)))
}

pub async fn update_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(mut body): Json<Connection>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let old = visible_conn(&state, &headers, &id)?;
    require_owner_or_admin(&state, &headers, &old)?;
    let au = auth_user(&state, &headers);
    body.id = id.clone();
    validate_connection(&body)?;
    // Neu gewählter Schlüssel muss dem Benutzer gehören (unveränderter bleibt erlaubt)
    if let Some(kid) = effective_key(&body) {
        if effective_key(&old) != Some(kid) {
            usable_key(&state, &headers, kid)?;
        }
    }
    body.owner = old.owner.clone();
    if !au.is_admin {
        body.allowed_groups = old.allowed_groups.clone();
    }
    // Zugangsdaten: leere Felder = unverändert lassen; nur der Besitzer darf ändern
    let actor_is_owner = match (&body.owner, &au.username) {
        (Some(o), Some(u)) => o.eq_ignore_ascii_case(u),
        _ => false,
    };
    if actor_is_owner && (body.password.is_some() || body.key_passphrase.is_some()) {
        let token = bearer_token(&headers);
        store_secrets(&state, token.as_deref(), &mut body)?;
    } else {
        body.password = None;
        body.key_passphrase = None;
    }
    let mut store = state.store.write().unwrap();
    let pos = store
        .connections
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| ApiError::not_found("Verbindung nicht gefunden"))?;
    for r in body.forwards.iter_mut() {
        if r.id.is_empty() {
            r.id = new_id();
        }
    }
    store.connections[pos] = body.clone();
    drop(store);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(body)))
}

pub async fn delete_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn(&state, &headers, &id)?;
    require_owner_or_admin(&state, &headers, &conn)?;
    forward::stop_all_for_connection(&state, &id);
    if let Some(owner) = &conn.owner {
        let _ = crate::vault::delete(state.auth.data_dir(), owner, &id);
    }
    let mut store = state.store.write().unwrap();
    let before = store.connections.len();
    store.connections.retain(|c| c.id != id);
    if store.connections.len() == before {
        return Err(ApiError::not_found("Verbindung nicht gefunden"));
    }
    drop(store);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true})))
}

pub async fn test_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn(&state, &headers, &id)?;
    if conn.protocol != Protocol::Ssh {
        return test_desktop_connection(&conn).await;
    }
    let data_dir = state.data_dir.clone();
    let result = tokio::task::spawn_blocking(move || {
        ssh_client::run_command(&conn, &data_dir, "echo SSHPILOT_OK && uname -srmo 2>/dev/null || true")
    })
    .await
    .map_err(|e| ApiError::internal(anyhow!(e)))?;
    match result {
        Ok((out, _)) if out.contains("SSHPILOT_OK") => Ok(Json(
            json!({"ok": true, "message": out.replace("SSHPILOT_OK", "").trim()}),
        )),
        Ok((out, status)) => Ok(Json(
            json!({"ok": false, "message": format!("Unerwartete Antwort (Status {status}): {out}")}),
        )),
        Err(e) => Ok(Json(json!({"ok": false, "message": format!("{e:#}")}))),
    }
}

// ---------------------------------------------------------------------------
// Schlüsselverwaltung
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct GenerateKeyBody {
    pub name: String,
    pub key_type: Option<String>,
    pub passphrase: Option<String>,
}

pub async fn generate_key(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<GenerateKeyBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let owner = auth_user(&state, &headers).username;
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("Schlüsselname darf nicht leer sein"));
    }
    let kt = body.key_type.clone().unwrap_or_else(|| "ed25519".to_string());
    let data_dir = state.data_dir.clone();
    let rec = tokio::task::spawn_blocking(move || -> Result<KeyRecord> {
        let mut rng = ssh_key::rand_core::OsRng;
        let algo = match kt.as_str() {
            "rsa" => ssh_key::Algorithm::Rsa {
                hash: Some(ssh_key::HashAlg::Sha512),
            },
            "ed25519" => ssh_key::Algorithm::Ed25519,
            other => anyhow::bail!("Unbekannter Schlüsseltyp: {other}"),
        };
        let key = ssh_key::PrivateKey::random(&mut rng, algo)
            .map_err(|e| anyhow!("Schlüsselgenerierung fehlgeschlagen: {e}"))?;
        let has_pp = body.passphrase.as_deref().map(|p| !p.is_empty()).unwrap_or(false);
        let key = if let Some(pp) = body.passphrase.filter(|p| !p.is_empty()) {
            key.encrypt(&mut rng, pp.as_bytes())
                .map_err(|e| anyhow!("Schlüsselverschlüsselung fehlgeschlagen: {e}"))?
        } else {
            key
        };
        let openssh = key
            .to_openssh(ssh_key::LineEnding::LF)
            .map_err(|e| anyhow!("Serialisierung fehlgeschlagen: {e}"))?;
        let public = key
            .public_key()
            .to_openssh()
            .map_err(|e| anyhow!("Public-Key-Export fehlgeschlagen: {e}"))?;
        let fp = key.fingerprint(ssh_key::HashAlg::Sha256).to_string();
        let id = new_id();
        let keys_dir = data_dir.join("keys");
        ssh_client::write_private_file(keys_dir.join(&id).as_path(), openssh.as_bytes())?;
        std::fs::write(keys_dir.join(format!("{id}.pub")), &public)?;
        Ok(KeyRecord {
            id,
            name,
            key_type: kt,
            public_key: public,
            fingerprint: fp,
            has_passphrase: has_pp,
            created_at: now_epoch(),
            owner,
        })
    })
    .await
    .map_err(|e| ApiError::internal(anyhow!(e)))?
    .map_err(ApiError::internal)?;
    state.store.write().unwrap().keys.push(rec.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(rec)))
}

#[derive(Deserialize)]
pub struct ImportKeyBody {
    pub name: String,
    pub private_key: String,
}

pub async fn import_key(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<ImportKeyBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let owner = auth_user(&state, &headers).username;
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("Schlüsselname darf nicht leer sein"));
    }
    let content = body.private_key.trim().to_string() + "\n";
    let key = ssh_key::PrivateKey::from_openssh(&content)
        .map_err(|e| ApiError::bad_request(format!("Schlüssel kann nicht gelesen werden: {e}")))?;
    let public = key
        .public_key()
        .to_openssh()
        .map_err(|e| ApiError::bad_request(format!("Public-Key-Export fehlgeschlagen: {e}")))?;
    let fp = key.fingerprint(ssh_key::HashAlg::Sha256).to_string();
    let encrypted = key.is_encrypted();
    let algo = key.algorithm().to_string();
    let id = new_id();
    let keys_dir = state.data_dir.join("keys");
    ssh_client::write_private_file(keys_dir.join(&id).as_path(), content.as_bytes())
        .map_err(|e| ApiError::internal(e.into()))?;
    std::fs::write(keys_dir.join(format!("{id}.pub")), &public)
        .map_err(|e| ApiError::internal(e.into()))?;
    let rec = KeyRecord {
        id,
        name,
        key_type: algo,
        public_key: public,
        fingerprint: fp,
        has_passphrase: encrypted,
        created_at: now_epoch(),
        owner,
    };
    state.store.write().unwrap().keys.push(rec.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(rec)))
}

pub async fn delete_key(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    usable_key(&state, &headers, &id)?;
    {
        let store = state.store.read().unwrap();
        let users: Vec<String> = store
            .connections
            .iter()
            .filter(|c| c.key_id.as_deref() == Some(&id))
            .map(|c| c.name.clone())
            .collect();
        if !users.is_empty() {
            return Err(ApiError::bad_request(format!(
                "Schlüssel wird noch verwendet von: {}",
                users.join(", ")
            )));
        }
    }
    let mut store = state.store.write().unwrap();
    let before = store.keys.len();
    store.keys.retain(|k| k.id != id);
    if store.keys.len() == before {
        return Err(ApiError::not_found("Schlüssel nicht gefunden"));
    }
    drop(store);
    let keys_dir = state.data_dir.join("keys");
    let _ = std::fs::remove_file(keys_dir.join(&id));
    let _ = std::fs::remove_file(keys_dir.join(format!("{id}.pub")));
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct InstallKeyBody {
    pub key_id: String,
}

/// ssh-copy-id-Äquivalent: installiert den öffentlichen Schlüssel auf dem Server.
pub async fn install_key(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(conn_id): AxPath<String>,
    Json(body): Json<InstallKeyBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn(&state, &headers, &conn_id)?;
    require_ssh(&conn)?;
    let pubkey = usable_key(&state, &headers, &body.key_id)?.public_key;
    let data_dir = state.data_dir.clone();
    let msg = tokio::task::spawn_blocking(move || ssh_client::install_public_key(&conn, &data_dir, &pubkey))
        .await
        .map_err(|e| ApiError::internal(anyhow!(e)))?
        .map_err(ApiError::internal)?;
    Ok(Json(json!({"ok": true, "message": msg})))
}

// ---------------------------------------------------------------------------
// OpenSSH-Konfigurationsimport (~/.ssh/config)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct ImportSshConfigBody {
    pub content: String,
    pub group_name: Option<String>,
}

pub async fn import_ssh_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<ImportSshConfigBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au_username = session_user(&state, &headers);
    struct Tmp {
        name: String,
        host: Option<String>,
        user: Option<String>,
        port: Option<u16>,
    }
    let mut hosts: Vec<Tmp> = Vec::new();
    let mut cur: Option<Tmp> = None;
    let mut skip_current = false;

    for raw in body.content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (kw, val) = match line.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((k, v)) => (k.to_ascii_lowercase(), v.trim().to_string()),
            None => continue,
        };
        match kw.as_str() {
            "host" => {
                if let Some(t) = cur.take() {
                    if !skip_current {
                        hosts.push(t);
                    }
                }
                skip_current = val.contains('*') || val.contains('?') || val.contains('!');
                let name = val.split_whitespace().next().unwrap_or("").to_string();
                cur = if skip_current || name.is_empty() {
                    None
                } else {
                    Some(Tmp {
                        name,
                        host: None,
                        user: None,
                        port: None,
                    })
                };
            }
            "hostname" => {
                if let Some(t) = cur.as_mut() {
                    t.host = Some(val);
                }
            }
            "user" => {
                if let Some(t) = cur.as_mut() {
                    t.user = Some(val);
                }
            }
            "port" => {
                if let Some(t) = cur.as_mut() {
                    t.port = val.parse().ok();
                }
            }
            _ => {}
        }
    }
    if let Some(t) = cur.take() {
        if !skip_current {
            hosts.push(t);
        }
    }

    let mut store = state.store.write().unwrap();
    let group_id = body
        .group_name
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|name| {
            if let Some(g) = store.groups.iter().find(|g| g.name == name) {
                g.id.clone()
            } else {
                let g = Group {
                    id: new_id(),
                    name: name.to_string(),
                    color: None,
                };
                store.groups.push(g.clone());
                g.id
            }
        });

    let mut imported = 0usize;
    let mut skipped = 0usize;
    for t in hosts {
        if store.connections.iter().any(|c| c.name == t.name) {
            skipped += 1;
            continue;
        }
        store.connections.push(Connection {
            id: new_id(),
            name: t.name.clone(),
            group_id: group_id.clone(),
            host: t.host.unwrap_or_else(|| t.name.clone()),
            port: t.port.unwrap_or(22),
            username: t.user.unwrap_or_default(),
            auth_method: AuthMethod::Password,
            password: None,
            key_id: None,
            key_passphrase: None,
            forwards: Vec::new(),
            notes: String::new(),
            protocol: Protocol::Ssh,
            domain: None,
            desktop_width: None,
            desktop_height: None,
            allowed_groups: Vec::new(),
            owner: au_username.clone(),
        });
        imported += 1;
    }
    drop(store);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({
        "ok": true,
        "imported": imported,
        "skipped_duplicates": skipped,
        "group_id": group_id,
    })))
}

/// Verbindungstest für RDP/VNC (TCP-Erreichbarkeit + Protokoll-Banner).
async fn test_desktop_connection(
    conn: &Connection,
) -> Result<Json<serde_json::Value>, ApiError> {
    use std::io::Read;
    use std::net::ToSocketAddrs;
    use std::time::Duration;

    let addr_str = format!("{}:{}", conn.host, conn.port);
    let protocol = conn.protocol;
    let result = tokio::task::spawn_blocking(move || -> Result<(bool, String)> {
        let addr = addr_str
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| anyhow!("keine Adresse"))?;
        let mut tcp = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(8))?;
        tcp.set_read_timeout(Some(Duration::from_secs(5)))?;
        if protocol == Protocol::Vnc {
            let mut banner = [0u8; 12];
            tcp.read_exact(&mut banner)?;
            let text = String::from_utf8_lossy(&banner).trim().to_string();
            if text.starts_with("RFB ") {
                Ok((true, format!("VNC-Server gefunden ({text})")))
            } else {
                Ok((false, format!("Unerwartete Antwort: {text}")))
            }
        } else if protocol == Protocol::Telnet {
            // Banner lesen (sofern der Server eines sendet)
            let mut banner = [0u8; 256];
            let n = match tcp.read(&mut banner) {
                Ok(n) => n,
                Err(_) => 0,
            };
            let text = String::from_utf8_lossy(&banner[..n]).trim().to_string();
            if text.is_empty() {
                Ok((true, "Telnet-Port erreichbar".to_string()))
            } else {
                Ok((true, format!("Telnet-Banner: {text}")))
            }
        } else {
            Ok((true, "TCP-Port erreichbar (RDP)".to_string()))
        }
    })
    .await
    .map_err(|e| ApiError::internal(anyhow!(e)))?;
    match result {
        Ok((ok, msg)) => Ok(Json(json!({"ok": ok, "message": msg}))),
        Err(e) => Ok(Json(json!({"ok": false, "message": format!("{e:#}")}))),
    }
}

// ---------------------------------------------------------------------------
// Export / Import / Archiv
// ---------------------------------------------------------------------------

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ExportKey {
    #[serde(flatten)]
    pub record: KeyRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_key: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ExportFile {
    pub format: String,
    pub version: u32,
    pub exported_at: i64,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    #[serde(default)]
    pub keys: Vec<ExportKey>,
}

fn build_export(
    state: &AppState,
    include_secrets: bool,
    requester: Option<&str>,
) -> ExportFile {
    let store = state.store.read().unwrap();
    let keys = store
        .keys
        .iter()
        .map(|k| {
            let private_key = if include_secrets {
                std::fs::read_to_string(state.keys_dir().join(&k.id)).ok()
            } else {
                None
            };
            ExportKey {
                record: k.clone(),
                private_key,
            }
        })
        .collect();
    let mut connections = store.connections.clone();
    // Zugangsdaten nur für eigene Verbindungen (Besitzer), Rest wird entfernt
    for c in connections.iter_mut() {
        let is_own = match (&c.owner, requester) {
            (None, _) => include_secrets, // Legacy-Verbindung
            (Some(o), Some(r)) => o.eq_ignore_ascii_case(r),
            _ => false,
        };
        if !include_secrets || !is_own {
            c.password = None;
            c.key_passphrase = None;
        }
    }
    ExportFile {
        format: "sshpilot-export".to_string(),
        version: 1,
        exported_at: now_epoch(),
        groups: store.groups.clone(),
        connections,
        keys,
    }
}

fn export_response(ef: &ExportFile, filename: &str) -> Result<Response, ApiError> {
    let json = serde_json::to_string_pretty(ef).map_err(|e| ApiError::internal(e.into()))?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                &format!("attachment; filename=\"{filename}\""),
            ),
        ],
        json,
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct ExportQuery {
    pub secrets: Option<String>,
}

/// Exportiert alle Verbindungen/Gruppen/Schlüssel als JSON-Datei (Download).
pub async fn export_connections(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(q): axum::extract::Query<ExportQuery>,
) -> Result<Response, ApiError> {
    // Export enthält alle Verbindungen und (mit secrets) alle privaten Schlüssel
    require_admin(&state, &headers)?;
    let secrets = q
        .secrets
        .as_deref()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let requester = session_user(&state, &headers);
    let ef = build_export(&state, secrets, requester.as_deref());
    export_response(&ef, &format!("sshpilot-export-{}.json", now_epoch()))
}

fn do_import(state: &AppState, ef: ExportFile, mode: &str) -> Result<(usize, usize)> {
    if ef.format != "sshpilot-export" {
        anyhow::bail!("Kein SSH-Pilot-Export (Format: {})", ef.format);
    }
    // IDs werden u. a. als Dateinamen verwendet (keys/<id>) → vor jeder Änderung prüfen
    for k in &ef.keys {
        if !is_safe_id(&k.record.id) {
            anyhow::bail!("Ungültige Schlüssel-ID im Import: {:?}", k.record.id);
        }
    }
    for c in &ef.connections {
        if !is_safe_id(&c.id) {
            anyhow::bail!("Ungültige Verbindungs-ID im Import: {:?}", c.id);
        }
        if let Some(kid) = &c.key_id {
            if !is_safe_id(kid) {
                anyhow::bail!("Ungültige Schlüssel-ID in Verbindung {:?}", c.name);
            }
        }
    }
    for g in &ef.groups {
        if !is_safe_id(&g.id) {
            anyhow::bail!("Ungültige Ordner-ID im Import: {:?}", g.id);
        }
    }
    let replace = mode == "replace";
    let mut store = state.store.write().unwrap();
    if replace {
        for k in store.keys.drain(..) {
            if !is_safe_id(&k.id) {
                continue;
            }
            let _ = std::fs::remove_file(state.keys_dir().join(&k.id));
            let _ = std::fs::remove_file(state.keys_dir().join(format!("{}.pub", k.id)));
        }
        store.groups.clear();
        store.connections.clear();
    }
    let mut imported = 0usize;
    let mut skipped = 0usize;

    for g in ef.groups {
        if store.groups.iter().any(|x| x.id == g.id || x.name == g.name) {
            skipped += 1;
        } else {
            store.groups.push(g);
            imported += 1;
        }
    }
    for k in ef.keys {
        if store
            .keys
            .iter()
            .any(|x| x.id == k.record.id || x.fingerprint == k.record.fingerprint)
        {
            skipped += 1;
        } else {
            if let Some(pk) = &k.private_key {
                ssh_client::write_private_file(state.keys_dir().join(&k.record.id).as_path(), pk.as_bytes())?;
                std::fs::write(
                    state.keys_dir().join(format!("{}.pub", k.record.id)),
                    &k.record.public_key,
                )?;
            }
            store.keys.push(k.record);
            imported += 1;
        }
    }
    for c in ef.connections {
        if store.connections.iter().any(|x| x.id == c.id || x.name == c.name) {
            skipped += 1;
        } else {
            store.connections.push(c);
            imported += 1;
        }
    }
    drop(store);
    state.save()?;
    Ok((imported, skipped))
}

#[derive(Deserialize)]
pub struct ImportArchiveBody {
    pub content: String,
    pub mode: Option<String>, // "merge" (Standard) | "replace"
}

/// Importiert einen zuvor exportierten JSON-Stand.
pub async fn import_archive(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<ImportArchiveBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let ef: ExportFile = serde_json::from_str(&body.content)
        .map_err(|e| ApiError::bad_request(format!("Ungültige Export-Datei: {e}")))?;
    let mode = body.mode.as_deref().unwrap_or("merge");
    let (imported, skipped) = do_import(&state, ef, mode).map_err(ApiError::internal)?;
    Ok(Json(json!({"ok": true, "imported": imported, "skipped": skipped, "mode": mode})))
}

// ---------------------------------------------------------------------------
// Archive (serverseitige Zeitpunkt-Sicherungen)
// ---------------------------------------------------------------------------

fn archives_dir(state: &AppState) -> std::path::PathBuf {
    state.data_dir.join("archives")
}

fn sanitize_archive_name(name: &str) -> Result<String, ApiError> {
    let ok = !name.is_empty()
        && name.len() <= 100
        && name.ends_with(".json")
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\');
    if ok {
        Ok(name.to_string())
    } else {
        Err(ApiError::bad_request("Ungültiger Archivname"))
    }
}

#[derive(Deserialize)]
pub struct CreateArchiveBody {
    pub name: Option<String>,
}

/// Legt ein Archiv (vollständiger Stand inkl. Zugangsdaten) in data/archives ab.
pub async fn create_archive(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<CreateArchiveBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let name = body
        .name
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| {
            let base: String = s
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' })
                .collect();
            if base.ends_with(".json") { base } else { format!("{base}.json") }
        })
        .unwrap_or_else(|| format!("archiv-{}.json", now_epoch()));
    let name = sanitize_archive_name(&name)?;
    let dir = archives_dir(&state);
    std::fs::create_dir_all(&dir).map_err(|e| ApiError::internal(e.into()))?;
    // Archive: Legacy-Zugangsdaten enthalten; Vault-Inhalte bleiben verschlüsselt am Server
    let ef = build_export(&state, true, None);
    let json = serde_json::to_string_pretty(&ef).map_err(|e| ApiError::internal(e.into()))?;
    std::fs::write(dir.join(&name), json).map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true, "name": name})))
}

pub async fn list_archives(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let dir = archives_dir(&state);
    let mut out = Vec::new();
    if dir.exists() {
        for entry in std::fs::read_dir(&dir).map_err(|e| ApiError::internal(e.into()))? {
            let entry = entry.map_err(|e| ApiError::internal(e.into()))?;
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".json") {
                continue;
            }
            let meta = entry.metadata().map_err(|e| ApiError::internal(e.into()))?;
            let created = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            out.push(json!({"name": name, "size": meta.len(), "created_at": created}));
        }
    }
    out.sort_by(|a, b| b["created_at"].as_u64().cmp(&a["created_at"].as_u64()));
    Ok(Json(json!(out)))
}

pub async fn download_archive(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
) -> Result<Response, ApiError> {
    require_admin(&state, &headers)?;
    let name = sanitize_archive_name(&name)?;
    let path = archives_dir(&state).join(&name);
    let content = std::fs::read_to_string(&path)
        .map_err(|_| ApiError::not_found("Archiv nicht gefunden"))?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                &format!("attachment; filename=\"{name}\""),
            ),
        ],
        content,
    )
        .into_response())
}

pub async fn delete_archive(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let name = sanitize_archive_name(&name)?;
    let path = archives_dir(&state).join(&name);
    std::fs::remove_file(&path).map_err(|_| ApiError::not_found("Archiv nicht gefunden"))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct RestoreArchiveBody {
    pub mode: Option<String>,
}

/// Stellt ein serverseitiges Archiv wieder her (merge/replace).
pub async fn restore_archive(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(name): AxPath<String>,
    Json(body): Json<RestoreArchiveBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let name = sanitize_archive_name(&name)?;
    let path = archives_dir(&state).join(&name);
    let content = std::fs::read_to_string(&path)
        .map_err(|_| ApiError::not_found("Archiv nicht gefunden"))?;
    let ef: ExportFile = serde_json::from_str(&content)
        .map_err(|e| ApiError::bad_request(format!("Archiv beschädigt: {e}")))?;
    let mode = body.mode.as_deref().unwrap_or("merge");
    let (imported, skipped) = do_import(&state, ef, mode).map_err(ApiError::internal)?;
    Ok(Json(json!({"ok": true, "imported": imported, "skipped": skipped, "mode": mode})))
}

// ---------------------------------------------------------------------------
// Port-Weiterleitungen
// ---------------------------------------------------------------------------

pub async fn start_forward(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath((cid, fid)): AxPath<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn(&state, &headers, &cid)?;
    forward::start_forward(&state, &conn, &fid).map_err(ApiError::internal)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn stop_forward(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath((cid, fid)): AxPath<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    visible_conn(&state, &headers, &cid)?;
    forward::stop_forward(&state, &cid, &fid).map_err(ApiError::internal)?;
    Ok(Json(json!({"ok": true})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::Query;
    use axum::http::HeaderMap;

    fn temp_state() -> Arc<AppState> {
        let dir = std::env::temp_dir().join(format!("sshpilot-api-test-{}", uuid::Uuid::new_v4()));
        AppState::load(dir).unwrap()
    }

    fn headers_for(token: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, format!("Bearer {token}").parse().unwrap());
        h
    }

    /// Liefert (Admin-Header, Header eines normalen Benutzers "bob").
    async fn admin_and_user(state: &AppState) -> (HeaderMap, HeaderMap) {
        let (admin_tok, _, is_admin) = state
            .auth
            .login("admin", Some(crate::auth::DEFAULT_ADMIN_PASSWORD), None)
            .await
            .unwrap();
        assert!(is_admin);
        state.auth.create_user("bob", "bob-geheim-1", Vec::new()).unwrap();
        let (bob_tok, _, bob_admin) = state.auth.login("bob", Some("bob-geheim-1"), None).await.unwrap();
        assert!(!bob_admin);
        (headers_for(&admin_tok), headers_for(&bob_tok))
    }

    fn key_record(id: &str, owner: Option<&str>) -> KeyRecord {
        KeyRecord {
            id: id.to_string(),
            name: format!("key-{id}"),
            key_type: "ed25519".to_string(),
            public_key: "ssh-ed25519 AAAA test".to_string(),
            fingerprint: format!("SHA256:{id}"),
            has_passphrase: false,
            created_at: 0,
            owner: owner.map(|s| s.to_string()),
        }
    }

    fn key_connection(key_id: &str) -> Connection {
        serde_json::from_value(json!({
            "id": "", "name": "prod", "host": "prod.example", "port": 22,
            "username": "root", "auth_method": "key", "key_id": key_id,
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn export_requires_admin() {
        let state = temp_state();
        let (admin, bob) = admin_and_user(&state).await;
        let q = || Query(ExportQuery { secrets: Some("1".to_string()) });
        let err = export_connections(State(state.clone()), bob, q()).await.err().unwrap();
        assert_eq!(err.status, StatusCode::UNAUTHORIZED);
        assert!(export_connections(State(state.clone()), admin, q()).await.is_ok());
    }

    #[tokio::test]
    async fn archives_and_import_require_admin() {
        let state = temp_state();
        let (admin, bob) = admin_and_user(&state).await;
        let e = create_archive(State(state.clone()), bob.clone(), Json(CreateArchiveBody { name: Some("x".into()) }))
            .await
            .err()
            .unwrap();
        assert_eq!(e.status, StatusCode::UNAUTHORIZED);
        assert!(create_archive(State(state.clone()), admin.clone(), Json(CreateArchiveBody { name: Some("x".into()) }))
            .await
            .is_ok());
        for res in [
            list_archives(State(state.clone()), bob.clone()).await.err(),
            download_archive(State(state.clone()), bob.clone(), AxPath("x.json".into())).await.err(),
            delete_archive(State(state.clone()), bob.clone(), AxPath("x.json".into())).await.err(),
            restore_archive(
                State(state.clone()),
                bob.clone(),
                AxPath("x.json".into()),
                Json(RestoreArchiveBody { mode: Some("replace".into()) }),
            )
            .await
            .err(),
            import_archive(
                State(state.clone()),
                bob.clone(),
                Json(ImportArchiveBody { content: "{}".into(), mode: Some("replace".into()) }),
            )
            .await
            .err(),
        ] {
            assert_eq!(res.expect("Nicht-Admin darf das nicht").status, StatusCode::UNAUTHORIZED);
        }
        // Archiv des Admins existiert weiterhin
        assert!(download_archive(State(state.clone()), admin, AxPath("x.json".into())).await.is_ok());
    }

    #[tokio::test]
    async fn import_rejects_path_traversal_ids() {
        let state = temp_state();
        let (admin, _) = admin_and_user(&state).await;
        let auth_before = std::fs::read_to_string(state.data_dir.join("auth.json")).unwrap();
        for bad in ["../auth.json", "/tmp/evil", "a/b", ""] {
            let mut rec = serde_json::to_value(key_record("x", None)).unwrap();
            rec["id"] = json!(bad);
            rec["private_key"] = json!("PWNED");
            let content = json!({
                "format": "sshpilot-export", "version": 1, "exported_at": 0,
                "keys": [rec],
            })
            .to_string();
            let res = import_archive(
                State(state.clone()),
                admin.clone(),
                Json(ImportArchiveBody { content, mode: Some("merge".into()) }),
            )
            .await;
            assert!(res.is_err(), "ID {bad:?} muss abgelehnt werden");
        }
        assert_eq!(std::fs::read_to_string(state.data_dir.join("auth.json")).unwrap(), auth_before);
        assert!(state.store.read().unwrap().keys.is_empty());
        // Verbindungs-IDs werden ebenso geprüft
        let content = json!({
            "format": "sshpilot-export", "version": 1, "exported_at": 0,
            "connections": [{"id": "../x", "name": "c", "host": "h"}],
        })
        .to_string();
        assert!(import_archive(State(state.clone()), admin, Json(ImportArchiveBody { content, mode: None }))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn foreign_keys_cannot_be_used_or_deleted() {
        let state = temp_state();
        let (admin, bob) = admin_and_user(&state).await;
        {
            let mut store = state.store.write().unwrap();
            store.keys.push(key_record("admin-key", Some("admin")));
            store.keys.push(key_record("legacy-key", None));
            store.keys.push(key_record("bob-key", Some("bob")));
        }
        // Bob kann fremde und besitzerlose Schlüssel nicht für Verbindungen nutzen
        for kid in ["admin-key", "legacy-key", "unknown"] {
            let e = create_connection(State(state.clone()), bob.clone(), Json(key_connection(kid)))
                .await
                .err()
                .unwrap();
            assert_eq!(e.status, StatusCode::NOT_FOUND, "{kid}");
        }
        // ... und auch nicht löschen
        let e = delete_key(State(state.clone()), bob.clone(), AxPath("admin-key".into())).await.err().unwrap();
        assert_eq!(e.status, StatusCode::NOT_FOUND);
        // In /api/state sieht Bob nur den eigenen Schlüssel
        let st = get_state(State(state.clone()), bob.clone()).await.0;
        let ids: Vec<_> = st["keys"].as_array().unwrap().iter().map(|k| k["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids, vec!["bob-key".to_string()]);
        // Eigener Schlüssel funktioniert
        let created = create_connection(State(state.clone()), bob.clone(), Json(key_connection("bob-key")))
            .await
            .ok()
            .unwrap()
            .0;
        let cid = created["id"].as_str().unwrap().to_string();
        // Umstellen auf fremden Schlüssel per Update wird abgelehnt
        let e = update_connection(State(state.clone()), bob.clone(), AxPath(cid.clone()), Json(key_connection("admin-key")))
            .await
            .err()
            .unwrap();
        assert_eq!(e.status, StatusCode::NOT_FOUND);
        // Unveränderter eigener Schlüssel beim Update ist ok
        assert!(update_connection(State(state.clone()), bob.clone(), AxPath(cid), Json(key_connection("bob-key")))
            .await
            .is_ok());
        // Admin darf alle Schlüssel verwenden
        assert!(create_connection(State(state.clone()), admin.clone(), Json(key_connection("legacy-key")))
            .await
            .is_ok());
        assert!(delete_key(State(state.clone()), admin, AxPath("admin-key".into())).await.is_ok());
    }

    #[test]
    fn key_owner_migration() {
        let mut store = Store::default();
        store.keys.push(key_record("k1", None)); // nur von Bob genutzt → Bob
        store.keys.push(key_record("k2", None)); // Bob + Alice → bleibt leer
        store.keys.push(key_record("k3", None)); // Legacy-Verbindung → bleibt leer
        store.keys.push(key_record("k4", None)); // ungenutzt → bleibt leer
        let conn = |kid: &str, owner: Option<&str>| {
            let mut c = key_connection(kid);
            c.owner = owner.map(|o| o.to_string());
            c
        };
        store.connections = vec![
            conn("k1", Some("Bob")),
            conn("k1", Some("bob")),
            conn("k2", Some("bob")),
            conn("k2", Some("alice")),
            conn("k3", None),
        ];
        assert_eq!(crate::state::assign_key_owners(&mut store), 1);
        assert_eq!(store.keys[0].owner.as_deref(), Some("Bob"));
        assert!(store.keys[1..].iter().all(|k| k.owner.is_none()));
    }

    #[test]
    fn safe_ids() {
        assert!(is_safe_id(&new_id()));
        for bad in ["", "..", "../x", "/etc/passwd", "a/b", "a\\b", "a.b"] {
            assert!(!is_safe_id(bad), "{bad}");
        }
    }
}
