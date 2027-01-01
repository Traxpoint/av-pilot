#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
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
use sha2::Digest;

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
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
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

pub(crate) fn bearer_token(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Eingeloggten Benutzernamen ermitteln (None = nicht eingeloggt).
/// Für andere Module (appcfg.rs): angemeldeter Benutzer.
pub(crate) fn session_user_pub(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Option<String> {
    session_user(state, headers)
}

fn session_user(state: &AppState, headers: &axum::http::HeaderMap) -> Option<String> {
    let token = bearer_token(headers)?;
    state.auth.session_username(&token)
}

/// Audit-Ereignis des aktuell eingeloggten Benutzers protokollieren.
fn audit(state: &AppState, headers: &axum::http::HeaderMap, action: &str, detail: &str) {
    let user = session_user(state, headers).unwrap_or_else(|| "-".to_string());
    crate::audit::log(&state.data_dir, &user, action, detail, None);
}

/// Audit-Ereignis beim Öffnen einer Terminal-/Desktop-Sitzung.
/// Liefert den Benutzernamen (für das Sitzungsende im App-Log).
pub fn audit_session(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    action: &str,
    conn: &Connection,
) -> String {
    audit(
        state,
        headers,
        action,
        &format!(
            "{} ({}@{}:{})",
            conn.name, conn.username, conn.host, conn.port
        ),
    );
    session_user(state, headers).unwrap_or_else(|| "-".to_string())
}

/// Für andere Module (devices.rs): Admin-Rechte verlangen.
pub(crate) fn require_admin_pub(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<String, ApiError> {
    require_admin(state, headers)
}

/// Für andere Module (devices.rs): Audit-Ereignis protokollieren.
pub(crate) fn audit_pub(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    action: &str,
    detail: &str,
) {
    audit(state, headers, action, detail)
}

/// Admin-Rechte verlangen.
fn require_admin(state: &AppState, headers: &axum::http::HeaderMap) -> Result<String, ApiError> {
    if state.auth.open_access() {
        return Ok(String::new());
    }
    let user =
        session_user(state, headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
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

/// Schlüssel-Nutzungsregel: Admin alle; sonst eigene + Legacy (ohne Besitzer).
fn key_usable(au: &crate::auth::AuthUser, k: &KeyRecord) -> bool {
    au.is_admin || k.owner.is_none() || key_is_own(au, k)
}

/// Gehört der Schlüssel dem aktuellen Benutzer?
fn key_is_own(au: &crate::auth::AuthUser, k: &KeyRecord) -> bool {
    matches!((&k.owner, &au.username), (Some(o), Some(u)) if o.eq_ignore_ascii_case(u))
}

/// Bastion-Referenz prüfen: existiert, SSH, sichtbar, nicht die Verbindung
/// selbst, und keine Ketten (die Bastion darf selbst keine Bastion haben).
fn validate_jump(
    state: &AppState,
    au: &crate::auth::AuthUser,
    body: &Connection,
) -> Result<(), ApiError> {
    let Some(jid) = &body.jump_id else {
        return Ok(());
    };
    if body.protocol != Protocol::Ssh {
        return Err(ApiError::bad_request(
            "Bastion/ProxyJump ist nur bei SSH-Verbindungen möglich",
        ));
    }
    if !body.id.is_empty() && jid == &body.id {
        return Err(ApiError::bad_request(
            "Die Verbindung kann nicht ihre eigene Bastion sein",
        ));
    }
    let store = state.store.rd();
    let jc = store
        .connections
        .iter()
        .find(|c| &c.id == jid && can_see(au, c))
        .ok_or_else(|| ApiError::not_found("Bastion-Verbindung nicht gefunden"))?;
    if jc.protocol != Protocol::Ssh {
        return Err(ApiError::bad_request(
            "Die Bastion muss eine SSH-Verbindung sein",
        ));
    }
    if jc.jump_id.is_some() {
        return Err(ApiError::bad_request(
            "Nur eine Bastion-Ebene (keine Ketten) erlaubt",
        ));
    }
    Ok(())
}

/// Verlangt, dass der Schlüssel (falls gesetzt) für den Benutzer nutzbar ist –
/// sonst könnte er fremde private Schlüssel per key_id-Referenz verwenden.
fn require_key_usable(
    state: &AppState,
    au: &crate::auth::AuthUser,
    key_id: Option<&str>,
) -> Result<(), ApiError> {
    let Some(kid) = key_id else { return Ok(()) };
    let store = state.store.rd();
    match store.keys.iter().find(|k| k.id == kid) {
        Some(k) if key_usable(au, k) => Ok(()),
        _ => Err(ApiError::not_found("Schlüssel nicht gefunden")),
    }
}

/// Zugangsdaten auflösen: Legacy-Verbindungen (ohne Besitzer) liefern ihre Werte
/// direkt; besitzergebundene Verbindungen nur dem Besitzer mit entsperrter Vault.
/// Team-Verbindungen (share_credentials): nur der Besitzer erhält die Werte aus
/// dem Team-Tresor – Mitglieder sehen sie hier bewusst NICHT (nur Nutzung).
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
    // Team-Verbindung: Besitzer liest aus dem Team-Tresor
    if conn.share_credentials {
        return match crate::vault::team_get(state.auth.data_dir(), &conn.id) {
            Some(e) => (e.password, e.key_passphrase),
            None => (None, None),
        };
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
        let store = state.store.rd();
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

/// Wie visible_conn, aber für die tatsächliche NUTZUNG (Terminal, SFTP,
/// Forwards, Tests): bei Team-Verbindungen werden die Zugangsdaten aus dem
/// Team-Tresor ergänzt – ausschließlich serverseitig, niemals API-Ausgabe.
/// Zusätzlich wird eine gesetzte Bastion (jump_id) inkl. ihrer Zugangsdaten
/// aufgelöst (eine Ebene, Sichtbarkeit erforderlich).
pub fn visible_conn_for_use(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    id: &str,
) -> Result<Connection, ApiError> {
    let mut conn = visible_conn(state, headers, id)?;
    let au = auth_user(state, headers);
    require_key_for_use(state, &au, &conn)?;
    if conn.share_credentials && conn.password.is_none() && conn.key_passphrase.is_none() {
        if let Some(e) = crate::vault::team_get(state.auth.data_dir(), &conn.id) {
            conn.password = e.password;
            conn.key_passphrase = e.key_passphrase;
        }
    }
    // Bastion auflösen (Sichtbarkeit + eigene/Team-Zugangsdaten)
    if let Some(jid) = conn.jump_id.clone() {
        let jump = {
            let store = state.store.rd();
            store.connections.iter().find(|c| c.id == jid).cloned()
        };
        let Some(jc) = jump else {
            return Err(ApiError::not_found("Bastion-Verbindung nicht gefunden"));
        };
        if !can_see(&au, &jc) {
            return Err(ApiError::not_found("Bastion-Verbindung nicht gefunden"));
        }
        require_key_for_use(state, &au, &jc)?;
        let mut jc = fill_secrets(state, headers, &jc);
        if jc.share_credentials && jc.password.is_none() && jc.key_passphrase.is_none() {
            if let Some(e) = crate::vault::team_get(state.auth.data_dir(), &jc.id) {
                jc.password = e.password;
                jc.key_passphrase = e.key_passphrase;
            }
        }
        conn.jump = Some(Box::new(jc));
    }
    crate::sshca::attach(state, au.username.as_deref(), &mut conn);
    Ok(conn)
}

/// Öffentlicher Schlüssel eines Schlüssels aus der Schlüsselverwaltung, den der Benutzer
/// nutzen darf (eigener/Legacy, Admin alle) – für eigene SSH-Zertifikate.
pub fn usable_public_key(
    state: &AppState,
    au: &crate::auth::AuthUser,
    id: &str,
) -> Result<(String, String), ApiError> {
    let store = state.store.rd();
    match store.keys.iter().find(|k| k.id == id) {
        Some(k) if key_usable(au, k) => Ok((k.public_key.clone(), k.name.clone())),
        _ => Err(ApiError::not_found("Schlüssel nicht gefunden")),
    }
}

/// Besitz aller Einträge (Verbindungen, Schlüssel, Makros, Ordner) von einem
/// Benutzernamen auf einen anderen übertragen. Besitz hängt am Namen; ohne die
/// Übergabe bliebe er nach Löschen oder Umbenennen am alten Namen hängen.
/// Liefert die Anzahl geänderter Einträge (ungespeichert).
fn move_ownership(store: &mut crate::models::Store, from: &str, to: &str) -> usize {
    let mut n = 0;
    let mut mv = |o: &mut Option<String>| {
        if o.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(from)) {
            *o = Some(to.to_string());
            n += 1;
        }
    };
    store.connections.iter_mut().for_each(|c| mv(&mut c.owner));
    store.keys.iter_mut().for_each(|k| mv(&mut k.owner));
    store.snippets.iter_mut().for_each(|x| mv(&mut x.owner));
    store.groups.iter_mut().for_each(|g| mv(&mut g.owner));
    n
}

/// Einträge, deren Besitzer es als Benutzer nicht (mehr) gibt, an den ersten
/// Admin übergeben. Sonst gehörten sie einem später angelegten Konto gleichen
/// Namens. Läuft beim Start (Altbestand) und nach dem Löschen eines Benutzers.
pub fn release_orphaned_ownership(state: &AppState) -> usize {
    // früher beiseitegelegte Tresore nach Ablauf der Frist endgültig löschen
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let purged = crate::vault::purge_set_aside(state.auth.data_dir(), now);
    if purged > 0 {
        tracing::info!("{purged} beiseitegelegte Tresore nach Ablauf der Frist gelöscht");
    }
    let Some(admin) = state.auth.first_admin_username() else {
        return 0;
    };
    let users: Vec<String> = state
        .auth
        .list_users()
        .iter()
        .map(|u| u.username.clone())
        .collect();
    let known = |o: &str| users.iter().any(|u| u.eq_ignore_ascii_case(o));
    let mut gone: Vec<String> = Vec::new();
    {
        let store = state.store.rd();
        let owners = store
            .connections
            .iter()
            .map(|c| &c.owner)
            .chain(store.keys.iter().map(|k| &k.owner))
            .chain(store.snippets.iter().map(|x| &x.owner))
            .chain(store.groups.iter().map(|g| &g.owner));
        for o in owners.flatten() {
            if !known(o) && !gone.iter().any(|g| g.eq_ignore_ascii_case(o)) {
                gone.push(o.clone());
            }
        }
    }
    if gone.is_empty() {
        return 0;
    }
    let mut n = 0;
    {
        let mut store = state.store.wr();
        for g in &gone {
            n += move_ownership(&mut store, g, &admin);
        }
    }
    for g in &gone {
        // Persönlicher Tresor eines nicht mehr vorhandenen Kontos: beiseitelegen, nicht
        // löschen. Dieser Lauf startet auch, wenn die Benutzerliste nur fehlt oder aus
        // einem älteren Stand stammt; gelöschte Tresore wären dann unwiederbringlich.
        if let Some(to) = crate::vault::set_aside_vault(state.auth.data_dir(), g) {
            tracing::warn!(
                "Tresor von {g} (kein Konto mehr) beiseitegelegt: {}",
                to.display()
            );
        }
    }
    if let Err(e) = state.save() {
        tracing::error!("Besitz-Übergabe nicht gespeichert: {e}");
    } else {
        tracing::info!("{n} Eintrag/Einträge ohne vorhandenen Besitzer an {admin} übergeben");
        crate::audit::log(
            &state.data_dir,
            "-",
            "owner.release",
            &format!("{n} Einträge ohne vorhandenen Besitzer an {admin} übergeben"),
            None,
        );
    }
    n
}

/// Migration von Legacy-Verbindungen (ohne Besitzer, Zugangsdaten im Klartext
/// in store.json): Besitzer = erster Admin, Zugangsdaten in den Team-Tresor,
/// Team-Verbindung. Wer die Verbindung bisher nutzen konnte, kann es weiter –
/// aber niemand außer dem Besitzer bekommt das Passwort noch zu sehen, und nur
/// Besitzer/Admins dürfen sie ändern. Liefert die Anzahl migrierter Einträge.
pub fn migrate_legacy_connections(state: &AppState) -> usize {
    let Some(admin) = state.auth.first_admin_username() else {
        return 0;
    };
    let data_dir = state.auth.data_dir().to_path_buf();
    let mut migrated = 0;
    {
        let mut store = state.store.wr();
        for c in store.connections.iter_mut().filter(|c| c.owner.is_none()) {
            let has_secrets = c.password.is_some() || c.key_passphrase.is_some();
            if has_secrets {
                let entry = crate::vault::VaultEntry {
                    password: c.password.clone(),
                    key_passphrase: c.key_passphrase.clone(),
                };
                if let Err(e) = crate::vault::team_set(&data_dir, &c.id, &entry) {
                    tracing::warn!(
                        "Legacy-Verbindung {}: Team-Tresor nicht schreibbar: {e}",
                        c.name
                    );
                    continue; // Klartext bleibt, lieber als Zugangsdaten zu verlieren
                }
                c.password = None;
                c.key_passphrase = None;
            }
            c.share_credentials = true;
            c.owner = Some(admin.clone());
            migrated += 1;
        }
    }
    if migrated > 0 {
        if let Err(e) = state.save() {
            tracing::error!("Migration der Legacy-Verbindungen nicht gespeichert: {e}");
        } else {
            tracing::info!("{migrated} Legacy-Verbindung(en) an {admin} übergeben (Team-Tresor)");
            crate::audit::log(
                &state.data_dir,
                "-",
                "conn.migrate",
                &format!("{migrated} Legacy-Verbindungen → {admin}"),
                None,
            );
        }
    }
    release_orphaned_ownership(state);
    migrated
}

/// Schlüssel bei der NUTZUNG prüfen: Wer eine sichtbare Verbindung öffnet,
/// darf deren privaten Schlüssel nur verwenden, wenn er ihn auch selbst nutzen
/// dürfte (eigener/Legacy-Schlüssel, Admin) – oder wenn der Besitzer die
/// Verbindung als Team-Verbindung (share_credentials) freigegeben hat.
fn require_key_for_use(
    state: &AppState,
    au: &crate::auth::AuthUser,
    conn: &Connection,
) -> Result<(), ApiError> {
    if conn.protocol != Protocol::Ssh
        || conn.auth_method != AuthMethod::Key
        || conn.share_credentials
    {
        return Ok(());
    }
    let Some(kid) = conn.key_id.as_deref() else {
        return Ok(());
    };
    let store = state.store.rd();
    match store.keys.iter().find(|k| k.id == kid) {
        Some(k) if key_usable(au, k) => Ok(()),
        Some(_) => Err(ApiError::forbidden(
            "Der Schlüssel dieser Verbindung gehört einem anderen Benutzer \
             (Besitzer kann sie als Team-Verbindung freigeben)",
        )),
        None => Err(ApiError::not_found("Schlüssel nicht gefunden")),
    }
}

/// Bearbeiten/Löschen: nur Besitzer oder Admin (Besitzerregel für Zugangsdaten).
fn require_owner_or_admin(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    conn: &Connection,
) -> Result<(), ApiError> {
    let au = auth_user(state, headers);
    if au.is_admin {
        return Ok(());
    }
    // Legacy-Verbindung ohne Besitzer (sollte nach der Migration nicht mehr
    // vorkommen): nur Admins
    let Some(owner) = &conn.owner else {
        return Err(ApiError::unauthorized("not_owner"));
    };
    match &au.username {
        Some(u) if u.eq_ignore_ascii_case(owner) => Ok(()),
        _ => Err(ApiError::unauthorized("not_owner")),
    }
}

/// Öffentlich: Status für Anmelde-Maske und UI.
pub async fn auth_status(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    let open = state.auth.open_access();
    let au = bearer_token(&headers).and_then(|t| state.auth.is_authenticated(Some(&t)));
    let user = au
        .as_ref()
        .and_then(|a| a.username.clone())
        .or_else(|| session_user(&state, &headers));
    let is_admin = au.as_ref().map(|a| a.is_admin).unwrap_or(open);
    let groups = au.as_ref().map(|a| a.groups.clone()).unwrap_or_default();
    let can_ack = is_admin
        || au
            .as_ref()
            .and_then(|a| a.username.as_deref())
            .map(|u| state.auth.user_can_ack(u))
            .unwrap_or(false);
    let must_change_password = au.as_ref().map(|a| a.must_change_password).unwrap_or(false);
    let totp = user
        .as_deref()
        .map(|u| state.auth.totp_enabled_for(u))
        .unwrap_or(false);
    let vault_locked = bearer_token(&headers)
        .map(|t| state.auth.vault_locked(&t))
        .unwrap_or(false);
    let ui = user
        .as_deref()
        .map(|u| state.auth.ui_prefs(u))
        .unwrap_or_default();
    let session_expires_at = bearer_token(&headers).and_then(|t| state.auth.session_expires_at(&t));
    Json(json!({
        "session_expires_at": session_expires_at,
        "open_access": open,
        "authenticated": open || user.is_some(),
        "username": user,
        "is_admin": is_admin,
        "can_ack": can_ack,
        "groups": groups,
        "totp_enabled": totp,
        "vault_locked": vault_locked,
        "must_change_password": must_change_password,
        "ldap_enabled": state.auth.get_ldap_config().map(|l| l.enabled).unwrap_or(false),
        "oidc_enabled": state.auth.oidc_enabled(),
        "ui_lang": ui.lang,
        "ui_theme": ui.theme,
        "ui_a11y": ui.a11y.unwrap_or(false),
        "status_widgets": ui.status_widgets,
    }))
}

#[derive(Deserialize)]
pub struct UiPrefsBody {
    /// "de" | "en" | "fr"; "" = Browsersprache; fehlt = unverändert
    pub lang: Option<String>,
    /// "auto" | "light" | "dark"; "" = keine Vorgabe; fehlt = unverändert
    pub theme: Option<String>,
    /// Barrierefreiheits-Modus an/aus; fehlt = unverändert
    #[serde(default)]
    pub a11y: Option<bool>,
    /// Widgets der Statusanzeige; [] = Standard; fehlt = unverändert
    #[serde(default)]
    pub status_widgets: Option<Vec<crate::statuswidgets::WidgetPref>>,
}

/// Eigene Oberflächen-Einstellungen (Sprache, Farbschema) am Konto speichern.
/// Jeder angemeldete Benutzer darf nur seine eigenen ändern.
pub async fn auth_set_prefs(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<UiPrefsBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user =
        session_user(&state, &headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    let mut prefs = state
        .auth
        .set_ui_prefs(
            &user,
            body.lang.as_deref(),
            body.theme.as_deref(),
            body.a11y,
        )
        .map_err(ApiError::bad_request)?;
    if let Some(list) = &body.status_widgets {
        prefs = state
            .auth
            .set_status_widgets(&user, list)
            .map_err(ApiError::bad_request)?;
    }
    Ok(Json(json!({
        "ok": true, "ui_lang": prefs.lang, "ui_theme": prefs.theme,
        "ui_a11y": prefs.a11y.unwrap_or(false),
        "status_widgets": prefs.status_widgets,
    })))
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub username: Option<String>,
    pub password: Option<String>,
    pub totp_code: Option<String>,
}

/// Vertrauenswürdige Reverse-Proxys (env TRUSTED_PROXIES, CIDR-Liste, Standard
/// leer). Nur von diesen Adressen werden X-Forwarded-For/X-Real-IP ausgewertet –
/// sonst könnte jeder Client im LAN seine Adresse frei wählen (WEB_ALLOW und
/// IP-Login-Bremse wären umgehbar).
fn trusted_proxies() -> Vec<(std::net::IpAddr, u8)> {
    crate::forward::parse_cidr_list(&crate::appcfg::var("TRUSTED_PROXIES").unwrap_or_default())
}

/// Client-IP bestimmen: Peer-Adresse; Proxy-Header nur, wenn der Peer in
/// TRUSTED_PROXIES steht.
pub fn client_ip(headers: &axum::http::HeaderMap, peer: &std::net::SocketAddr) -> String {
    client_ip_with(headers, peer.ip(), &trusted_proxies())
}

/// Kern von `client_ip`: X-Forwarded-For wird von rechts nach links gelesen
/// (rechts hängt der nächste Proxy an, links kann der Client beliebiges
/// eintragen); Ergebnis ist die erste Adresse, die kein vertrauenswürdiger
/// Proxy ist.
fn client_ip_with(
    headers: &axum::http::HeaderMap,
    peer: std::net::IpAddr,
    trusted: &[(std::net::IpAddr, u8)],
) -> String {
    use std::net::IpAddr;
    let peer = peer.to_canonical();
    if trusted.is_empty() || !crate::forward::source_allowed(peer, trusted) {
        return peer.to_string();
    }
    // Mehrere X-Forwarded-For-Header gelten als eine kommagetrennte Liste
    let xff: Vec<String> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(',').map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    if !xff.is_empty() {
        let mut last_trusted: Option<IpAddr> = None;
        for entry in xff.iter().rev() {
            let Ok(ip) = entry.parse::<IpAddr>() else {
                break; // ungültiger Eintrag: Kette nicht weiter verfolgen
            };
            let ip = ip.to_canonical();
            if crate::forward::source_allowed(ip, trusted) {
                last_trusted = Some(ip);
                continue;
            }
            return ip.to_string();
        }
        return last_trusted.unwrap_or(peer).to_string();
    }
    if let Some(ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<IpAddr>().ok())
    {
        return ip.to_canonical().to_string();
    }
    peer.to_string()
}

/// Obergrenze für Benutzernamen beim Login (landet in Audit-Log und SIEM).
const MAX_USERNAME_LEN: usize = 128;

pub async fn auth_login(
    State(state): State<Arc<AppState>>,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>,
    headers: axum::http::HeaderMap,
    Json(body): Json<LoginBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let username = body.username.clone().unwrap_or_default();
    if username.trim().is_empty() && !state.auth.open_access() {
        return Err(ApiError::bad_request("username_required"));
    }
    if username.chars().count() > MAX_USERNAME_LEN || username.chars().any(|c| c.is_control()) {
        return Err(ApiError::bad_request("username_too_long"));
    }
    let ip = client_ip(&headers, &peer);
    state
        .auth
        .ip_rate_check(&ip)
        .map_err(ApiError::unauthorized)?;
    let result = state
        .auth
        .login_from(
            &username,
            body.password.as_deref(),
            body.totp_code.as_deref(),
            &ip,
        )
        .await;
    state.auth.ip_rate_note(&ip, result.is_ok());
    match &result {
        Ok(_) => crate::audit::log(
            &state.data_dir,
            &username,
            "login.ok",
            "erfolgreich",
            Some(&ip),
        ),
        Err(e) => crate::audit::log(&state.data_dir, &username, "login.fail", e, Some(&ip)),
    }
    let (token, exp, is_admin) = result.map_err(ApiError::unauthorized)?;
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

/// Stellt ein kurzlebiges Einmal-Ticket (60 s) für WebSocket-Verbindungen aus.
/// Die UI nutzt `?ticket=` statt `?token=` – Session-Tokens bleiben so aus
/// URLs, Proxy-/Access-Logs und der Browser-History heraus.
pub async fn ws_ticket(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let token = bearer_token(&headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    if !state.auth.open_access() && state.auth.session_username(&token).is_none() {
        return Err(ApiError::unauthorized("not_authorized"));
    }
    let ticket = state.auth.issue_ws_ticket(&token);
    Ok(Json(json!({"ticket": ticket, "expires_in": 60})))
}

// ---------------------------------------------------------------------------
// OIDC / SSO (Authorization Code Flow mit PKCE)
// ---------------------------------------------------------------------------

/// Basis-URL für IdP-Redirects bestimmen (Proxy-Header beachten).
fn external_base(headers: &axum::http::HeaderMap) -> String {
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get("host"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            let tls = crate::appcfg::var("TLS_MODE").unwrap_or_else(|_| "https".to_string());
            if tls.eq_ignore_ascii_case("off") {
                "http".to_string()
            } else {
                "https".to_string()
            }
        });
    format!("{proto}://{host}")
}

/// Login-Start: Redirect zum Identity Provider (öffentlich).
pub async fn oidc_login_start(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<axum::response::Response, ApiError> {
    if !state.auth.oidc_enabled() {
        return Err(ApiError::bad_request("oidc_disabled"));
    }
    let redirect = format!(
        "{}{}/api/auth/oidc/callback",
        external_base(&headers),
        crate::apphub::request_base(&headers)
    );
    let start = crate::oidc::begin(&state.auth, &state.oidc, &redirect)
        .await
        .map_err(ApiError::internal)?;
    // Bindet die Anmeldung an diesen Browser (10 Minuten, für Skripte unsichtbar).
    // SameSite=Lax: Das Cookie kommt bei der Rückkehr vom IdP (Seitenwechsel) mit.
    let secure = if external_base(&headers).starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    let cookie = format!(
        "{}={}; Path=/; Max-Age=600; HttpOnly; SameSite=Lax{secure}",
        start.cookie_name, start.cookie_value
    );
    Ok((
        [
            (axum::http::header::SET_COOKIE, cookie),
            (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
        ],
        axum::response::Redirect::temporary(&start.url),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct OidcCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
}

/// IdP-Callback: Code einlösen, validieren, provisionieren, Session ausstellen.
/// Leitet auf die App um; das Session-Token holt app.js mit einem Einmal-Code ab.
pub async fn oidc_callback(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(q): axum::extract::Query<OidcCallbackQuery>,
) -> Result<axum::response::Response, ApiError> {
    let code = q.code.ok_or_else(|| ApiError::bad_request("code fehlt"))?;
    let state_id = q
        .state
        .ok_or_else(|| ApiError::bad_request("state fehlt"))?;
    let cookie_name = crate::oidc::binder_cookie_name(&state_id);
    let binder = cookie_value(&headers, &cookie_name);
    let ident = crate::oidc::finish(
        &state.auth,
        &state.oidc,
        &code,
        &state_id,
        binder.as_deref(),
    )
    .await
    .map_err(|e| {
        tracing::warn!("OIDC-Callback fehlgeschlagen: {e:#}");
        ApiError::unauthorized("oidc_failed")
    })?;
    let username =
        match state
            .auth
            .provision_oidc_user(&ident.username, &ident.subject, &ident.groups)
        {
            Ok(u) => u,
            Err(e) => {
                crate::audit::log(&state.data_dir, &ident.username, "login.oidc.fail", e, None);
                return Err(ApiError::unauthorized(e));
            }
        };
    let (token, _exp, _is_admin) = state
        .auth
        .login_external(&username)
        .map_err(ApiError::unauthorized)?;
    crate::audit::log(
        &state.data_dir,
        &username,
        "login.oidc",
        "SSO erfolgreich",
        None,
    );
    // Kein Inline-Skript (die CSP erlaubt nur script-src 'self'): Der Browser wird auf
    // die App umgeleitet und bekommt im URL-Fragment einen Einmal-Code (60 s), den
    // app.js per POST /api/auth/oidc/exchange gegen das Sitzungs-Token tauscht. Das
    // Fragment wird nicht an Server/Proxys gesendet und landet in keinem Log.
    let ticket = state.auth.issue_login_ticket(&token);
    let home = format!("{}/#oidc={ticket}", crate::apphub::request_base(&headers));
    Ok((
        [
            (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
            // Bindungs-Cookie ist verbraucht
            (
                axum::http::header::SET_COOKIE,
                format!("{cookie_name}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax"),
            ),
        ],
        axum::response::Redirect::to(&home),
    )
        .into_response())
}

/// Wert eines Cookies aus der Anfrage.
fn cookie_value(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

#[derive(Deserialize)]
pub struct OidcExchangeBody {
    pub ticket: String,
}

/// Einmal-Code aus dem OIDC-Callback gegen das Sitzungs-Token tauschen (öffentlich;
/// der Code ist zufällig, 60 s gültig und wird beim ersten Versuch verbraucht).
pub async fn oidc_exchange(
    State(state): State<Arc<AppState>>,
    Json(b): Json<OidcExchangeBody>,
) -> Result<axum::response::Response, ApiError> {
    let token = state
        .auth
        .consume_login_ticket(b.ticket.trim())
        .ok_or_else(|| ApiError::unauthorized("oidc_failed"))?;
    Ok((
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(json!({ "token": token })),
    )
        .into_response())
}

/// OIDC-Konfiguration lesen (Admin; Secret maskiert).
pub async fn get_oidc_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let cfg = state.auth.get_oidc_config().unwrap_or_default();
    let mut v = serde_json::to_value(&cfg).map_err(|e| ApiError::internal(e.into()))?;
    if let Some(obj) = v.as_object_mut() {
        obj.insert(
            "has_secret".to_string(),
            json!(cfg
                .client_secret
                .as_deref()
                .map(|s| !s.is_empty())
                .unwrap_or(false)),
        );
        obj.insert("client_secret".to_string(), json!(null));
    }
    Ok(Json(v))
}

/// OIDC-Konfiguration speichern (Admin; leeres Secret = unverändert behalten).
pub async fn set_oidc_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(mut body): Json<crate::auth::OidcConfig>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let old = state.auth.get_oidc_config().unwrap_or_default();
    if body
        .client_secret
        .as_deref()
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        body.client_secret = old.client_secret.clone();
    }
    state.auth.set_oidc_config(body.clone());
    // Adressen und Schlüssel des bisherigen Ausstellers nicht weiterverwenden
    state.oidc.reset();
    audit(
        &state,
        &headers,
        "oidc.config",
        if body.enabled {
            "aktiviert"
        } else {
            "deaktiviert"
        },
    );
    Ok(Json(json!({"ok": true})))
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
    audit(&state, &headers, "logout", "");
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
    let user =
        session_user(&state, &headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    state
        .auth
        .change_own_password(&user, body.current_password.as_deref(), &body.new_password)
        .map_err(ApiError::bad_request)?;
    // Andere Sitzungen (z. B. ein vergessener Browser) nach dem Wechsel beenden (N4)
    let ended = state
        .auth
        .end_other_sessions(&user, bearer_token(&headers).as_deref());
    audit(
        &state,
        &headers,
        "password.change",
        &format!("{user} ({ended} andere Sitzungen beendet)"),
    );
    Ok(Json(json!({"ok": true})))
}

pub async fn totp_begin(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user =
        session_user(&state, &headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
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
    let user =
        session_user(&state, &headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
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
    let user =
        session_user(&state, &headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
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

/// Zeigen zwei LDAP-Konfigurationen auf denselben Server (gleiche Verschlüsselung)?
fn same_ldap_server(a: &crate::auth::LdapConfig, b: &crate::auth::LdapConfig) -> bool {
    a.server.trim().eq_ignore_ascii_case(b.server.trim())
        && a.port == b.port
        && a.ldaps == b.ldaps
        && a.starttls == b.starttls
        && a.ca_pem.trim() == b.ca_pem.trim()
        && a.service_dn
            .trim()
            .eq_ignore_ascii_case(b.service_dn.trim())
}

/// Testet Bind (mit Dienstkonto falls konfiguriert, sonst nur Verbindung+Template).
pub async fn test_ldap_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let stored = state.auth.get_ldap_config().unwrap_or_default();
    let mut cfg = stored.clone();
    if let Some(c) = body.get("config") {
        if let Ok(c) = serde_json::from_value::<crate::auth::LdapConfig>(c.clone()) {
            cfg = c;
            if cfg.service_password.is_empty() && !cfg.service_dn.trim().is_empty() {
                // Das gespeicherte Dienstpasswort geht nur an den gespeicherten Server
                // (gleiche Adresse, Verschlüsselung und gleiches Konto). Sonst ließe es
                // sich mit einer Testanfrage an einen beliebigen Server ausleiten.
                if same_ldap_server(&cfg, &stored) {
                    cfg.service_password = stored.service_password.clone();
                } else {
                    return Ok(Json(json!({
                        "ok": false,
                        "error": "ldap_password_required",
                        "message": "Server oder Dienstkonto geändert: Dienstkonto-Passwort bitte erneut eingeben",
                    })));
                }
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
        Ok(Err(e)) => Ok(Json(
            json!({"ok": false, "error": e.code, "message": e.detail}),
        )),
        Err(e) => Ok(Json(json!({"ok": false, "message": format!("{e}")}))),
    }
}

async fn ldap_bind_test_service(
    cfg: &crate::auth::LdapConfig,
) -> Result<String, crate::auth::LdapFail> {
    let mut ldap = crate::auth::ldap_connect(cfg).await?;
    if !cfg.service_dn.trim().is_empty() {
        ldap.with_timeout(std::time::Duration::from_secs(15));
        ldap.simple_bind(cfg.service_dn.trim(), &cfg.service_password)
            .await
            .and_then(|r| r.success())
            .map_err(|e| crate::auth::LdapFail::from_ldap(e, "Dienstkonto-Bind", false))?;
    }
    let _ = ldap.unbind().await;
    let how = if cfg.ldaps {
        "LDAPS"
    } else if cfg.starttls {
        "StartTLS"
    } else {
        "unverschlüsselt"
    };
    Ok(format!(
        "Verbindung zu {}:{} erfolgreich ({how})",
        cfg.server.trim(),
        cfg.port
    ))
}

async fn ldap_bind_test_with_user(
    cfg: &crate::auth::LdapConfig,
    username: &str,
    password: &str,
) -> Result<String, crate::auth::LdapFail> {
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
    let users: Vec<_> = state
        .auth
        .list_users()
        .iter()
        .map(|u| user_json(&state, u))
        .collect();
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
        .create_user(
            &body.username,
            &body.password,
            body.groups.unwrap_or_default(),
        )
        .map_err(ApiError::bad_request)?;
    audit(&state, &headers, "user.create", &u.username);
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
    let old_name = state
        .auth
        .list_users()
        .iter()
        .find(|u| u.id == id)
        .map(|u| u.username.clone());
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
    // Umbenannt: Besitz und persönlicher Tresor ziehen mit zum neuen Namen
    if let Some(old) = old_name.filter(|o| *o != u.username) {
        crate::vault::rename_vault(state.auth.data_dir(), &old, &u.username);
        let n = move_ownership(&mut state.store.wr(), &old, &u.username);
        if n > 0 {
            state.save().map_err(|e| ApiError::internal(e.into()))?;
        }
    }
    audit(&state, &headers, "user.update", &u.username);
    Ok(Json(user_json(&state, &u)))
}

pub async fn delete_user(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = require_admin(&state, &headers)?;
    let username = state
        .auth
        .list_users()
        .iter()
        .find(|u| u.id == id)
        .map(|u| u.username.clone());
    state
        .auth
        .delete_user(&id, &actor)
        .map_err(ApiError::bad_request)?;
    // Besitz des gelöschten Kontos geht an den löschenden Admin; ein später
    // angelegtes Konto gleichen Namens übernimmt nichts.
    if let Some(name) = &username {
        let n = move_ownership(&mut state.store.wr(), name, &actor);
        if n > 0 {
            if let Err(e) = state.save() {
                tracing::error!("Besitz-Übergabe nach user.delete nicht gespeichert: {e}");
            }
            audit(
                &state,
                &headers,
                "owner.release",
                &format!("{n} Einträge des gelöschten Benutzers übernommen"),
            );
        }
    }
    // DSGVO Art. 17: Audit-Einträge des gelöschten Benutzers pseudonymisieren
    if let Some(name) = username {
        crate::audit::anonymize_user(&state.data_dir, &name);
        let n = name.clone();
        let _ = tokio::task::spawn_blocking(move || crate::applog::anonymize_user(&n)).await;
    }
    audit(&state, &headers, "user.delete", &id);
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
    state
        .auth
        .admin_disable_totp(&id)
        .map_err(ApiError::bad_request)?;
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
        "ack_alerts": g.ack_alerts,
        "members": members,
    })
}

pub async fn list_user_groups(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let groups: Vec<_> = state
        .auth
        .list_groups()
        .iter()
        .map(|g| group_json(&state, g))
        .collect();
    Ok(Json(json!(groups)))
}

#[derive(Deserialize)]
pub struct CreateUserGroupBody {
    pub name: String,
    pub admin: Option<bool>,
    pub ack_alerts: Option<bool>,
}

pub async fn create_user_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<CreateUserGroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let g = state
        .auth
        .create_group(
            &body.name,
            body.admin.unwrap_or(false),
            body.ack_alerts.unwrap_or(false),
        )
        .map_err(ApiError::bad_request)?;
    Ok(Json(group_json(&state, &g)))
}

#[derive(Deserialize)]
pub struct UpdateUserGroupBody {
    pub name: Option<String>,
    pub admin: Option<bool>,
    pub ack_alerts: Option<bool>,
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
        .update_group(&id, body.name.as_deref(), body.admin, body.ack_alerts)
        .map_err(ApiError::bad_request)?;
    Ok(Json(group_json(&state, &g)))
}

pub async fn delete_user_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    state
        .auth
        .delete_group(&id)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Gesamtzustand
// ---------------------------------------------------------------------------

pub async fn get_state(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    let store = state.store.rd();
    let au = auth_user(&state, &headers);
    // Verbindungsliste pro Benutzer filtern (Rechteverwaltung) + Zugangsdaten-Regeln
    let connections: Vec<_> = store
        .connections
        .iter()
        .filter(|c| can_see(&au, c))
        .map(|c| public_conn(fill_secrets(&state, &headers, c)))
        .collect();
    // Ordner nur anzeigen, wenn sie sichtbare Verbindungen enthalten (oder leer=ungrouped);
    // can_manage sagt der Oberfläche, ob Bearbeiten/Löschen angeboten werden darf
    let groups: Vec<_> = store
        .groups
        .iter()
        .filter(|g| {
            au.is_admin
                || connections
                    .iter()
                    .any(|c| c.group_id.as_deref() == Some(&g.id))
        })
        .map(|g| {
            let mut v = json!(g);
            v["can_manage"] = json!(can_manage_group(&au, g, &store.connections));
            v
        })
        .collect();
    // Verbindungen: can_edit = Besitzer oder Admin (wie require_owner_or_admin)
    let connections: Vec<_> = connections
        .into_iter()
        .map(|c| {
            let can_edit = au.is_admin
                || matches!((&c.owner, &au.username), (Some(o), Some(u)) if u.eq_ignore_ascii_case(o));
            let mut v = json!(c);
            v["can_edit"] = json!(can_edit);
            v
        })
        .collect();
    // Schlüssel: eigene + Legacy (Admin: alle) – fremde Schlüssel nicht auflisten
    let keys: Vec<_> = store
        .keys
        .iter()
        .filter(|k| key_usable(&au, k))
        .cloned()
        .collect();
    let snippets = visible_snippets_json(&au, &store);
    Json(json!({
        "groups": groups,
        "connections": connections,
        "keys": keys,
        "snippets": snippets,
        "forwards": forward::statuses(&state),
        "auth_required": !state.auth.open_access(),
        "version": env!("CARGO_PKG_VERSION"),
        "build_time": env!("AVPILOT_BUILD_TIME"),
        "base_path": crate::apphub::request_base(&headers),
        "network_mode": crate::apphub::network_mode(),
        "apphub": crate::apphub::apphub(),
    }))
}

/// Nur der Zustand der Port-Weiterleitungen (für die Aktualisierung alle paar Sekunden;
/// `/api/state` liefert dagegen alle Verbindungen samt eigener Zugangsdaten).
pub async fn get_forwards(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    let mut all = forward::statuses(&state);
    // nur Weiterleitungen von Verbindungen, die der Benutzer sehen darf
    let au = auth_user(&state, &headers);
    if !au.is_admin {
        let store = state.store.rd();
        if let Some(m) = all.as_object_mut() {
            m.retain(|k, _| {
                let cid = k.split('/').next().unwrap_or_default();
                store
                    .connections
                    .iter()
                    .any(|c| c.id == cid && can_see(&au, c))
            });
        }
    }
    Json(json!({ "forwards": all }))
}

// ---------------------------------------------------------------------------
// Gruppen
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct GroupBody {
    pub name: String,
    pub color: Option<String>,
}

/// Darf der Benutzer diesen Ordner ändern oder löschen? Admins immer; sonst nur der
/// Ersteller, und nur solange darin keine Verbindungen anderer Benutzer liegen
/// (Ordner gelten für alle, ein Umbenennen/Löschen träfe sonst fremde Verbindungen).
fn can_manage_group(au: &crate::auth::AuthUser, g: &Group, conns: &[Connection]) -> bool {
    if au.is_admin {
        return true;
    }
    let Some(me) = au.username.as_deref() else {
        return false;
    };
    g.owner.as_deref() == Some(me)
        && conns
            .iter()
            .filter(|c| c.group_id.as_deref() == Some(&g.id))
            .all(|c| c.owner.as_deref() == Some(me))
}

pub async fn create_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<GroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("Gruppenname darf nicht leer sein"));
    }
    let au = auth_user(&state, &headers);
    let g = Group {
        id: new_id(),
        name,
        color: body.color,
        owner: au.username.clone(),
    };
    audit(&state, &headers, "group.create", &g.name);
    state.store.wr().groups.push(g.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(g)))
}

pub async fn update_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<GroupBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let mut guard = state.store.wr();
    let store = &mut *guard;
    let g = store
        .groups
        .iter_mut()
        .find(|g| g.id == id)
        .ok_or_else(|| ApiError::not_found("Gruppe nicht gefunden"))?;
    if !can_manage_group(&au, g, &store.connections) {
        return Err(ApiError::forbidden(
            "Nur Admins oder der Ersteller dürfen diese Gruppe ändern",
        ));
    }
    if !body.name.trim().is_empty() {
        g.name = body.name.trim().to_string();
    }
    g.color = body.color.clone();
    let out = g.clone();
    drop(guard);
    audit(&state, &headers, "group.update", &out.name);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(out)))
}

pub async fn delete_group(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let mut store = state.store.wr();
    let g = store
        .groups
        .iter()
        .find(|g| g.id == id)
        .ok_or_else(|| ApiError::not_found("Gruppe nicht gefunden"))?;
    if !can_manage_group(&au, g, &store.connections) {
        return Err(ApiError::forbidden(
            "Nur Admins oder der Ersteller dürfen diese Gruppe löschen",
        ));
    }
    let name = g.name.clone();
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
    audit(&state, &headers, "group.delete", &name);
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

/// Weiterleitungsregeln vor dem Speichern vorbereiten und prüfen:
/// SOCKS5-Passwort hashen (bzw. bisherigen Hash übernehmen), Bind-Adresse
/// und SOCKS-Anmeldung gegen die Sicherheitsregeln prüfen.
fn prepare_forwards(
    state: &AppState,
    au: &crate::auth::AuthUser,
    old: Option<&Connection>,
    body: &mut Connection,
) -> Result<(), ApiError> {
    let owner_admin = match &body.owner {
        None => true,
        Some(o) => state.auth.open_access() || state.auth.is_admin_user(o),
    };
    for r in body.forwards.iter_mut() {
        if r.id.is_empty() {
            r.id = new_id();
        }
        r.bind_addr = r.bind_addr.trim().to_string();
        r.socks_user = r
            .socks_user
            .take()
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        if r.socks_user
            .as_deref()
            .map(|u| u.len() > 255)
            .unwrap_or(false)
        {
            return Err(ApiError::bad_request(
                "SOCKS5-Benutzername zu lang (max. 255)",
            ));
        }
        let new_pass = r.socks_pass.take().filter(|p| !p.is_empty());
        r.socks_pass_set = false;
        r.socks_pass_hash = match (&r.socks_user, new_pass) {
            (None, _) => None,
            (Some(_), Some(p)) => {
                if p.len() > 255 {
                    return Err(ApiError::bad_request("SOCKS5-Passwort zu lang (max. 255)"));
                }
                Some(crate::auth::hash_password(&p))
            }
            // Leeres Passwortfeld = bisheriges Passwort behalten
            (Some(_), None) => old
                .and_then(|o| o.forwards.iter().find(|x| x.id == r.id))
                .and_then(|x| x.socks_pass_hash.clone()),
        };
        forward::check_rule(r, au.is_admin || owner_admin)
            .map_err(|e| ApiError::bad_request(format!("{e:#}")))?;
    }
    Ok(())
}

/// Verbindung für die Ausgabe an den Browser: SOCKS5-Passwort-Hashes entfernen,
/// stattdessen nur "Passwort gesetzt" melden.
pub fn public_conn(mut c: Connection) -> Connection {
    for r in c.forwards.iter_mut() {
        r.socks_pass_set = r.socks_pass_hash.take().is_some();
        r.socks_pass = None;
    }
    c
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
    // Team-Verbindung: Zugangsdaten in den Team-Tresor (serverseitig, Mitglieder
    // können sie nutzen, aber nicht einsehen); sonst in die Benutzer-Vault.
    if conn.share_credentials {
        crate::vault::team_set(
            state.auth.data_dir(),
            &conn.id,
            &crate::vault::VaultEntry {
                password: conn.password.take(),
                key_passphrase: conn.key_passphrase.take(),
            },
        )
        .map_err(|e| ApiError::internal(e.into()))?;
        // Alte persönliche Vault-Einträge entfernen (Umzug ins Team)
        if let Some(key) = token.and_then(|t| state.auth.vault_key_for(t)) {
            let _ = crate::vault::delete(state.auth.data_dir(), &owner, &conn.id);
            let _ = key;
        }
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
    // Umzug aus dem Team-Tresor zurück in die persönliche Vault: Team-Eintrag weg
    let _ = crate::vault::team_delete(state.auth.data_dir(), &conn.id);
    Ok(())
}

pub async fn create_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(mut body): Json<Connection>,
) -> Result<Json<serde_json::Value>, ApiError> {
    validate_connection(&body)?;
    let au = auth_user(&state, &headers);
    require_key_usable(&state, &au, body.key_id.as_deref())?;
    validate_jump(&state, &au, &body)?;
    check_bind_device(&au, None, &mut body)?;
    if !au.is_admin {
        // Nicht-Admins dürfen keine Sichtbarkeitsbeschränkung setzen
        body.allowed_groups = Vec::new();
    }
    // Besitzer setzen: Zugangsdaten gehören nur dem Ersteller
    body.owner = au.username.clone();
    body.id = new_id();
    prepare_forwards(&state, &au, None, &mut body)?;
    let token = bearer_token(&headers);
    store_secrets(&state, token.as_deref(), &mut body)?;
    audit(
        &state,
        &headers,
        "conn.create",
        &format!("{} ({}:{})", body.name, body.host, body.port),
    );
    state.store.wr().connections.push(body.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(public_conn(body))))
}

pub async fn get_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let c = visible_conn(&state, &headers, &id)?;
    Ok(Json(json!(public_conn(c))))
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
    require_key_usable(&state, &au, body.key_id.as_deref())?;
    validate_jump(&state, &au, &body)?;
    body.id = id.clone();
    validate_connection(&body)?;
    check_bind_device(&au, old.bind_device.as_deref(), &mut body)?;
    body.owner = old.owner.clone();
    if !au.is_admin {
        body.allowed_groups = old.allowed_groups.clone();
    }
    prepare_forwards(&state, &au, Some(&old), &mut body)?;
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
    let mut store = state.store.wr();
    let pos = store
        .connections
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| ApiError::not_found("Verbindung nicht gefunden"))?;
    store.connections[pos] = body.clone();
    drop(store);
    audit(
        &state,
        &headers,
        "conn.update",
        &format!("{} ({}:{})", body.name, body.host, body.port),
    );
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(public_conn(body))))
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
    let _ = crate::vault::team_delete(state.auth.data_dir(), &id);
    let mut store = state.store.wr();
    let before = store.connections.len();
    store.connections.retain(|c| c.id != id);
    if store.connections.len() == before {
        return Err(ApiError::not_found("Verbindung nicht gefunden"));
    }
    drop(store);
    audit(&state, &headers, "conn.delete", &conn.name);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true})))
}

pub async fn test_connection(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn_for_use(&state, &headers, &id)?;
    if conn.protocol != Protocol::Ssh {
        return test_desktop_connection(&conn).await;
    }
    let data_dir = state.data_dir.clone();
    let result = tokio::task::spawn_blocking(move || {
        ssh_client::run_command(
            &conn,
            &data_dir,
            "echo AVPILOT_OK && uname -srmo 2>/dev/null || true",
        )
    })
    .await
    .map_err(|e| ApiError::internal(anyhow!(e)))?;
    match result {
        Ok((out, _)) if out.contains("AVPILOT_OK") => Ok(Json(
            json!({"ok": true, "message": out.replace("AVPILOT_OK", "").trim()}),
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
    let name = body.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad_request("Schlüsselname darf nicht leer sein"));
    }
    let kt = body
        .key_type
        .clone()
        .unwrap_or_else(|| "ed25519".to_string());
    let data_dir = state.data_dir.clone();
    let owner = session_user(&state, &headers);
    let rec = tokio::task::spawn_blocking(move || -> Result<KeyRecord> {
        let mut rng = crate::rng::crypto_rng();
        let algo = match kt.as_str() {
            "rsa" => ssh_key::Algorithm::Rsa {
                hash: Some(ssh_key::HashAlg::Sha512),
            },
            "ed25519" => ssh_key::Algorithm::Ed25519,
            other => anyhow::bail!("Unbekannter Schlüsseltyp: {other}"),
        };
        let key = ssh_key::PrivateKey::random(&mut rng, algo)
            .map_err(|e| anyhow!("Schlüsselgenerierung fehlgeschlagen: {e}"))?;
        let has_pp = body
            .passphrase
            .as_deref()
            .map(|p| !p.is_empty())
            .unwrap_or(false);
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
    audit(
        &state,
        &headers,
        "key.generate",
        &format!("{} ({})", rec.name, rec.key_type),
    );
    state.store.wr().keys.push(rec.clone());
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
    let owner = session_user(&state, &headers);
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
    audit(&state, &headers, "key.import", &rec.name);
    state.store.wr().keys.push(rec.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!(rec)))
}

pub async fn delete_key(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    // Löschrecht: Besitzer oder Admin; Legacy-Schlüssel (ohne Besitzer) nur Admin.
    {
        let store = state.store.rd();
        let rec = store
            .keys
            .iter()
            .find(|k| k.id == id)
            .ok_or_else(|| ApiError::not_found("Schlüssel nicht gefunden"))?;
        let au = auth_user(&state, &headers);
        if !au.is_admin && !key_is_own(&au, rec) {
            return Err(ApiError::not_found("Schlüssel nicht gefunden"));
        }
    }
    {
        let store = state.store.rd();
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
    let mut store = state.store.wr();
    let before = store.keys.len();
    store.keys.retain(|k| k.id != id);
    if store.keys.len() == before {
        return Err(ApiError::not_found("Schlüssel nicht gefunden"));
    }
    drop(store);
    let keys_dir = state.data_dir.join("keys");
    let _ = std::fs::remove_file(keys_dir.join(&id));
    let _ = std::fs::remove_file(keys_dir.join(format!("{id}.pub")));
    audit(&state, &headers, "key.delete", &id);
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
    let conn = visible_conn_for_use(&state, &headers, &conn_id)?;
    require_ssh(&conn)?;
    let au = auth_user(&state, &headers);
    let pubkey = {
        let store = state.store.rd();
        store
            .keys
            .iter()
            .find(|k| k.id == body.key_id && key_usable(&au, k))
            .ok_or_else(|| ApiError::not_found("Schlüssel nicht gefunden"))?
            .public_key
            .clone()
    };
    let data_dir = state.data_dir.clone();
    let msg = tokio::task::spawn_blocking(move || {
        ssh_client::install_public_key(&conn, &data_dir, &pubkey)
    })
    .await
    .map_err(|e| ApiError::internal(anyhow!(e)))?
    .map_err(ApiError::internal)?;
    Ok(Json(json!({"ok": true, "message": msg})))
}

// ---------------------------------------------------------------------------
// Befehls-Snippets (Bibliothek)
// ---------------------------------------------------------------------------

fn is_own(au: &crate::auth::AuthUser, s: &Snippet) -> bool {
    matches!((&s.owner, &au.username), (Some(o), Some(u)) if o.eq_ignore_ascii_case(u))
}

/// Sichtbarkeit: eigene + Legacy + freigegebene (alle bzw. nur `allowed_groups`); Admin: alle.
fn snippet_visible(au: &crate::auth::AuthUser, s: &Snippet) -> bool {
    au.is_admin
        || s.owner.is_none()
        || is_own(au, s)
        || (s.shared
            && (s.allowed_groups.is_empty()
                || s.allowed_groups.iter().any(|g| au.groups.contains(g))))
}

/// Bearbeiten/Löschen: Besitzer oder Admin; Legacy und fremde Freigaben nur Admin.
fn snippet_editable(au: &crate::auth::AuthUser, s: &Snippet) -> bool {
    au.is_admin || is_own(au, s)
}

/// Eintrag für die Ausgabe: `editable` für das Frontend ergänzen.
fn snippet_json(au: &crate::auth::AuthUser, s: &Snippet) -> serde_json::Value {
    let mut v = json!(s);
    v["editable"] = json!(snippet_editable(au, s));
    v
}

pub fn visible_snippets_json(au: &crate::auth::AuthUser, store: &Store) -> Vec<serde_json::Value> {
    store
        .snippets
        .iter()
        .filter(|s| snippet_visible(au, s))
        .map(|s| snippet_json(au, s))
        .collect()
}

pub async fn list_snippets(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let store = state.store.rd();
    Ok(Json(json!(visible_snippets_json(&au, &store))))
}

pub async fn create_snippet(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(mut body): Json<Snippet>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::macros::validate(&mut body).map_err(ApiError::bad_request)?;
    let au = auth_user(&state, &headers);
    body.id = new_id();
    body.owner = au.username.clone();
    body.created_at = now_epoch();
    body.updated_at = body.created_at;
    if !au.is_admin {
        body.allowed_groups.clear();
    }
    audit(&state, &headers, "snippet.create", &body.name);
    state.store.wr().snippets.push(body.clone());
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(snippet_json(&au, &body)))
}

/// Existierendes Snippet laden und Bearbeitungsrecht prüfen (404 ohne Leak).
fn editable_snippet(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    id: &str,
) -> Result<Snippet, ApiError> {
    let au = auth_user(state, headers);
    let store = state.store.rd();
    let s = store
        .snippets
        .iter()
        .find(|s| s.id == id && snippet_visible(&au, s))
        .cloned()
        .ok_or_else(|| ApiError::not_found("Snippet nicht gefunden"))?;
    if !snippet_editable(&au, &s) {
        return Err(ApiError::not_found("Snippet nicht gefunden"));
    }
    Ok(s)
}

pub async fn update_snippet(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(mut body): Json<Snippet>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let old = editable_snippet(&state, &headers, &id)?;
    let au = auth_user(&state, &headers);
    body.id = id.clone();
    body.owner = old.owner.clone();
    body.created_at = old.created_at;
    body.updated_at = now_epoch();
    if !au.is_admin {
        // Gruppen-Einschränkung setzen nur Admins (wie bei Verbindungen)
        body.allowed_groups = old.allowed_groups.clone();
    }
    crate::macros::validate(&mut body).map_err(ApiError::bad_request)?;
    let mut store = state.store.wr();
    let pos = store
        .snippets
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| ApiError::not_found("Snippet nicht gefunden"))?;
    store.snippets[pos] = body.clone();
    drop(store);
    audit(&state, &headers, "snippet.update", &body.name);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(snippet_json(&au, &body)))
}

pub async fn delete_snippet(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let old = editable_snippet(&state, &headers, &id)?;
    state.store.wr().snippets.retain(|s| s.id != id);
    audit(&state, &headers, "snippet.delete", &old.name);
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct SnippetImportBody {
    pub filename: String,
    pub content: String,
    #[serde(default)]
    pub folder: String,
}

/// Datei (.txt, .json, ohne Endung) in die Bibliothek übernehmen; Einträge gehören
/// dem importierenden Benutzer, gleiche Namen im selben Ordner bekommen „(2)“ usw.
pub async fn import_snippets(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<SnippetImportBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let items = crate::macros::parse_import(&body.filename, &body.content, &body.folder)
        .map_err(ApiError::bad_request)?;
    let mut store = state.store.wr();
    let mut existing: Vec<(String, String)> = store
        .snippets
        .iter()
        .filter(|s| snippet_visible(&au, s))
        .map(|s| (s.name.clone(), s.category.clone()))
        .collect();
    let now = now_epoch();
    let mut out = Vec::new();
    for mut s in items {
        s.name = crate::macros::unique_name(&s.name, &s.category, &existing);
        existing.push((s.name.clone(), s.category.clone()));
        s.id = new_id();
        s.owner = au.username.clone();
        s.created_at = now;
        s.updated_at = now;
        out.push(snippet_json(&au, &s));
        store.snippets.push(s);
    }
    drop(store);
    audit(
        &state,
        &headers,
        "snippet.import",
        &format!("{} ({} Einträge)", body.filename, out.len()),
    );
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true, "imported": out})))
}

#[derive(Deserialize)]
pub struct SnippetExportBody {
    #[serde(default)]
    pub ids: Vec<String>,
    /// Ganzen Ordner (samt Unterordnern) exportieren; "" mit `all` = alles Sichtbare.
    #[serde(default)]
    pub folder: Option<String>,
    pub format: String,
}

/// Export als Datei-Inhalt (Frontend speichert ihn per Blob): txt, json oder raw (ohne Endung).
pub async fn export_snippets(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<SnippetExportBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let base = match &body.folder {
        Some(f) => crate::macros::normalize_folder(f).map_err(ApiError::bad_request)?,
        None => String::new(),
    };
    let items: Vec<Snippet> = {
        let store = state.store.rd();
        store
            .snippets
            .iter()
            .filter(|s| snippet_visible(&au, s))
            .filter(|s| match &body.folder {
                Some(_) => base.is_empty() || crate::macros::in_folder(&s.category, &base),
                None => body.ids.contains(&s.id),
            })
            .cloned()
            .collect()
    };
    // Ordner/alles immer als Paket, damit die Ordnerstruktur erhalten bleibt
    let format = if body.folder.is_some() && items.len() > 1 {
        "json"
    } else {
        body.format.as_str()
    };
    let (filename, content, mime) =
        crate::macros::export(&items, format, &base).map_err(ApiError::bad_request)?;
    audit(
        &state,
        &headers,
        "snippet.export",
        &format!("{filename} ({} Einträge)", items.len()),
    );
    Ok(Json(
        json!({"filename": filename, "content": content, "mime": mime, "count": items.len()}),
    ))
}

#[derive(Deserialize)]
pub struct SnippetFolderBody {
    pub action: String,
    pub path: String,
    #[serde(default)]
    pub to: String,
}

/// Ordner umbenennen/verschieben (`rename`, Ziel `to`) oder samt Inhalt löschen (`delete`).
/// Betrifft nur Einträge, die der Benutzer bearbeiten darf; fremde bleiben, wo sie sind.
pub async fn snippet_folders(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<SnippetFolderBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let path = crate::macros::normalize_folder(&body.path).map_err(ApiError::bad_request)?;
    if path.is_empty() {
        return Err(ApiError::bad_request("Ordner fehlt"));
    }
    let mut store = state.store.wr();
    let (mut changed, mut skipped) = (0usize, 0usize);
    match body.action.as_str() {
        "rename" => {
            let to = crate::macros::normalize_folder(&body.to).map_err(ApiError::bad_request)?;
            if crate::macros::in_folder(&to, &path) && to != path {
                return Err(ApiError::bad_request(
                    "Ein Ordner kann nicht in sich selbst verschoben werden",
                ));
            }
            let now = now_epoch();
            // Erst alle neuen Pfade prüfen, dann übernehmen (nie halb umbenannt)
            let mut plan = Vec::new();
            for (i, s) in store.snippets.iter().enumerate() {
                if !snippet_visible(&au, s) || !crate::macros::in_folder(&s.category, &path) {
                    continue;
                }
                if !snippet_editable(&au, s) {
                    skipped += 1;
                    continue;
                }
                let new = crate::macros::rename_folder(&s.category, &path, &to);
                plan.push((
                    i,
                    crate::macros::normalize_folder(&new).map_err(ApiError::bad_request)?,
                ));
            }
            for (i, new) in plan {
                store.snippets[i].category = new;
                store.snippets[i].updated_at = now;
                changed += 1;
            }
        }
        "delete" => {
            let before = store.snippets.len();
            store.snippets.retain(|s| {
                let hit = snippet_visible(&au, s) && crate::macros::in_folder(&s.category, &path);
                if hit && !snippet_editable(&au, s) {
                    skipped += 1;
                    return true;
                }
                !hit
            });
            changed = before - store.snippets.len();
        }
        _ => return Err(ApiError::bad_request("Aktion muss rename oder delete sein")),
    }
    drop(store);
    audit(
        &state,
        &headers,
        &format!("snippet.folder.{}", body.action),
        &format!("{path} → {} ({changed} Einträge)", body.to),
    );
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(
        json!({"ok": true, "changed": changed, "skipped": skipped}),
    ))
}

/// Verbindungstest für RDP/VNC (TCP-Erreichbarkeit + Protokoll-Banner).
async fn test_desktop_connection(conn: &Connection) -> Result<Json<serde_json::Value>, ApiError> {
    use std::io::Read;
    use std::net::ToSocketAddrs;
    use std::time::Duration;

    let addr_str = format!("{}:{}", conn.host, conn.port);
    let protocol = conn.protocol;
    let bind_device = conn.bind_device.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<(bool, String)> {
        let addr = addr_str
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| anyhow!("keine Adresse"))?;
        let mut tcp = crate::ssh_client::tcp_connect(addr, bind_device.as_deref())?;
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
            let n = tcp.read(&mut banner).unwrap_or_default();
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

fn build_export(state: &AppState, include_secrets: bool, au: &crate::auth::AuthUser) -> ExportFile {
    let store = state.store.rd();
    // Schlüssel: nur nutzbare (eigene + Legacy; Admin: alle). Privates Material
    // nur für den Besitzer – Legacy-Schlüssel und fremde Bestände nur für Admins.
    let keys = store
        .keys
        .iter()
        .filter(|k| key_usable(au, k))
        .map(|k| {
            let may_read_private = include_secrets && (au.is_admin || key_is_own(au, k));
            let private_key = if may_read_private {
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
    // Verbindungen: nur sichtbare (Admin: alle); Zugangsdaten nur für eigene,
    // Legacy-Zugangsdaten nur für Admins (sonst Datenabfluss über den Export).
    let mut connections: Vec<Connection> = store
        .connections
        .iter()
        .filter(|c| can_see(au, c))
        .cloned()
        .collect();
    for c in connections.iter_mut() {
        let is_own = match (&c.owner, &au.username) {
            (None, _) => au.is_admin, // Legacy-Verbindung
            (Some(o), Some(r)) => o.eq_ignore_ascii_case(r),
            _ => false,
        };
        if !include_secrets || !is_own {
            c.password = None;
            c.key_passphrase = None;
            for r in c.forwards.iter_mut() {
                r.socks_pass_hash = None;
            }
        }
    }
    ExportFile {
        format: "avpilot-export".to_string(),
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
    let secrets = q
        .secrets
        .as_deref()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let au = auth_user(&state, &headers);
    let ef = build_export(&state, secrets, &au);
    audit(
        &state,
        &headers,
        if secrets { "export.secrets" } else { "export" },
        "",
    );
    export_response(&ef, &format!("avpilot-export-{}.json", now_epoch()))
}

/// Prüft alle IDs eines Imports, bevor irgendetwas geschrieben oder gelöscht
/// wird. Schlüssel-IDs werden als Dateinamen verwendet (`keys/<id>`), ein
/// präparierter Import mit `../…` könnte sonst Dateien außerhalb von `keys/`
/// überschreiben.
fn validate_import_ids(ef: &ExportFile) -> Result<()> {
    let check = |kind: &str, id: &str| -> Result<()> {
        if crate::models::is_safe_id(id) {
            Ok(())
        } else {
            anyhow::bail!(
                "Ungültige {kind}-ID im Import: {:?}",
                id.chars().take(80).collect::<String>()
            )
        }
    };
    for g in &ef.groups {
        check("Gruppen", &g.id)?;
    }
    for k in &ef.keys {
        check("Schlüssel", &k.record.id)?;
    }
    for c in &ef.connections {
        check("Verbindungs", &c.id)?;
        for (kind, r) in [
            ("Gruppen", &c.group_id),
            ("Schlüssel", &c.key_id),
            ("Jump-Host", &c.jump_id),
        ] {
            if let Some(id) = r.as_deref().filter(|s| !s.is_empty()) {
                check(kind, id)?;
            }
        }
    }
    Ok(())
}

fn do_import(state: &AppState, ef: ExportFile, mode: &str) -> Result<(usize, usize)> {
    // "sshpilot-export" = Exporte aus Versionen vor 1.30 (SSH Pilot Web)
    if ef.format != "avpilot-export" && ef.format != "sshpilot-export" {
        anyhow::bail!("Kein AV-Pilot-Export (Format: {})", ef.format);
    }
    validate_import_ids(&ef)?;
    let replace = mode == "replace";
    let mut store = state.store.wr();
    if replace {
        for k in store.keys.drain(..) {
            let _ = std::fs::remove_file(state.keys_dir().join(&k.id));
            let _ = std::fs::remove_file(state.keys_dir().join(format!("{}.pub", k.id)));
        }
        store.groups.clear();
        store.connections.clear();
    }
    let mut imported = 0usize;
    let mut skipped = 0usize;

    for g in ef.groups {
        if store
            .groups
            .iter()
            .any(|x| x.id == g.id || x.name == g.name)
        {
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
                ssh_client::write_private_file(
                    state.keys_dir().join(&k.record.id).as_path(),
                    pk.as_bytes(),
                )?;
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
        if store
            .connections
            .iter()
            .any(|x| x.id == c.id || x.name == c.name)
        {
            skipped += 1;
        } else {
            store.connections.push(c);
            imported += 1;
        }
    }
    drop(store);
    state.save()?;
    // Importierte Verbindungen ohne Besitzer sofort absichern
    migrate_legacy_connections(state);
    Ok((imported, skipped))
}

#[derive(Deserialize)]
pub struct ImportArchiveBody {
    pub content: String,
    pub mode: Option<String>, // "merge" (Standard) | "replace"
    /// Passphrase, falls der Inhalt verschlüsselt ist (avpilot-enc-v1)
    pub passphrase: Option<String>,
}

/// Importiert einen zuvor exportierten JSON-Stand (nur Admins – Replace-Modus
/// kann den Gesamtbestand ersetzen, Importe enthalten ggf. Zugangsdaten).
pub async fn import_archive(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<ImportArchiveBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    // Verschlüsselter Inhalt (avpilot-enc-v1) zuerst entschlüsseln
    let content = if crate::vault::is_encrypted_export(&body.content) {
        let pp = body
            .passphrase
            .as_deref()
            .filter(|p| !p.is_empty())
            .ok_or_else(|| {
                ApiError::bad_request("Inhalt ist verschlüsselt – Passphrase erforderlich")
            })?;
        crate::vault::decrypt_export(
            &serde_json::from_str(&body.content)
                .map_err(|e| ApiError::bad_request(e.to_string()))?,
            pp,
        )
        .map_err(ApiError::bad_request)?
    } else {
        body.content.clone()
    };
    let ef: ExportFile = serde_json::from_str(&content)
        .map_err(|e| ApiError::bad_request(format!("Ungültige Export-Datei: {e}")))?;
    let mode = body.mode.as_deref().unwrap_or("merge");
    let (imported, skipped) = do_import(&state, ef, mode).map_err(ApiError::internal)?;
    audit(
        &state,
        &headers,
        "archive.import",
        &format!("modus={mode}, importiert={imported}, übersprungen={skipped}"),
    );
    Ok(Json(
        json!({"ok": true, "imported": imported, "skipped": skipped, "mode": mode}),
    ))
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
    /// Optional: Archiv mit dieser Passphrase verschlüsseln (DSGVO-Backups)
    pub passphrase: Option<String>,
}

/// Legt ein Archiv (vollständiger Stand inkl. Zugangsdaten) in data/archives ab.
/// Nur Admins: Archive enthalten Legacy-Zugangsdaten und private Schlüssel.
/// Mindestlänge der Archiv-Passphrase.
const ARCHIVE_MIN_PASS: usize = 8;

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
                .map(|c| {
                    if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                        c
                    } else {
                        '-'
                    }
                })
                .collect();
            if base.ends_with(".json") {
                base
            } else {
                format!("{base}.json")
            }
        })
        .unwrap_or_else(|| format!("archiv-{}.json", now_epoch()));
    let name = sanitize_archive_name(&name)?;
    let dir = archives_dir(&state);
    std::fs::create_dir_all(&dir).map_err(|e| ApiError::internal(e.into()))?;
    // Archive: Legacy-Zugangsdaten enthalten; Vault-Inhalte bleiben verschlüsselt am Server
    let au = auth_user(&state, &headers);
    let ef = build_export(&state, true, &au);
    let json = serde_json::to_string_pretty(&ef).map_err(|e| ApiError::internal(e.into()))?;
    // Archive enthalten private Schlüssel und Legacy-Zugangsdaten: immer mit
    // Passphrase verschlüsseln (Audit N10), nie im Klartext ablegen.
    let pp = body
        .passphrase
        .as_deref()
        .filter(|p| p.chars().count() >= ARCHIVE_MIN_PASS)
        .ok_or_else(|| {
            ApiError::bad_request(format!(
                "Archive werden immer verschlüsselt: Passphrase mit mindestens {ARCHIVE_MIN_PASS} Zeichen angeben"
            ))
        })?;
    let content = serde_json::to_string_pretty(&crate::vault::encrypt_export(&json, pp))
        .map_err(|e| ApiError::internal(e.into()))?;
    crate::fsutil::atomic_write(&dir.join(&name), content.as_bytes())
        .map_err(|e| ApiError::internal(e.into()))?;
    audit(&state, &headers, "archive.create", &name);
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
    let content =
        std::fs::read_to_string(&path).map_err(|_| ApiError::not_found("Archiv nicht gefunden"))?;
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
    /// Passphrase, falls das Archiv verschlüsselt ist (avpilot-enc-v1)
    pub passphrase: Option<String>,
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
    let content =
        std::fs::read_to_string(&path).map_err(|_| ApiError::not_found("Archiv nicht gefunden"))?;
    // Verschlüsselte Archive (avpilot-enc-v1) zuerst entschlüsseln
    let content = if crate::vault::is_encrypted_export(&content) {
        let pp = body
            .passphrase
            .as_deref()
            .filter(|p| !p.is_empty())
            .ok_or_else(|| {
                ApiError::bad_request("Archiv ist verschlüsselt – Passphrase erforderlich")
            })?;
        crate::vault::decrypt_export(
            &serde_json::from_str(&content).map_err(|e| ApiError::bad_request(e.to_string()))?,
            pp,
        )
        .map_err(ApiError::bad_request)?
    } else {
        content
    };
    let ef: ExportFile = serde_json::from_str(&content)
        .map_err(|e| ApiError::bad_request(format!("Archiv beschädigt: {e}")))?;
    let mode = body.mode.as_deref().unwrap_or("merge");
    let (imported, skipped) = do_import(&state, ef, mode).map_err(ApiError::internal)?;
    audit(
        &state,
        &headers,
        "archive.restore",
        &format!("{name} (modus={mode})"),
    );
    Ok(Json(
        json!({"ok": true, "imported": imported, "skipped": skipped, "mode": mode}),
    ))
}

// ---------------------------------------------------------------------------
// Multi-Exec: Befehle auf mehreren SSH-Verbindungen ausführen
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct MultiExecBody {
    pub connection_ids: Vec<String>,
    pub commands: Vec<String>,
    /// "script": `commands` sind die unveränderten Zeilen eines Skripts (siehe macros::script_command).
    #[serde(default)]
    pub kind: Option<String>,
}

/// Laufzeitgrenze je Verbindung in Multi-Exec (Einstellung MULTIEXEC_TIMEOUT, Sekunden).
fn multiexec_timeout() -> std::time::Duration {
    let secs = crate::appcfg::var("MULTIEXEC_TIMEOUT")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(60)
        .clamp(5, 3600);
    std::time::Duration::from_secs(secs)
}

/// Führt Befehle parallel auf mehreren SSH-Verbindungen aus (sichtbare
/// Verbindungen; Team-Credentials werden genutzt, niemals ausgegeben).
pub async fn multiexec(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<MultiExecBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if body.connection_ids.is_empty() || body.connection_ids.len() > 20 {
        return Err(ApiError::bad_request("1–20 Verbindungen erforderlich"));
    }
    let is_script = body.kind.as_deref() == Some("script");
    let max_lines = if is_script {
        crate::macros::MAX_LINES
    } else {
        50
    };
    if body.commands.is_empty() || body.commands.len() > max_lines {
        return Err(ApiError::bad_request(format!(
            "1–{max_lines} Befehle erforderlich"
        )));
    }
    if body.commands.iter().map(|c| c.len() + 1).sum::<usize>() > crate::macros::MAX_BYTES {
        return Err(ApiError::bad_request("Höchstens 64 KB Befehle"));
    }
    let cmd = if is_script {
        crate::macros::script_command(&body.commands).map_err(ApiError::bad_request)?
    } else {
        body.commands
            .iter()
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    };
    if cmd.trim().is_empty() {
        return Err(ApiError::bad_request("1–50 Befehle erforderlich"));
    }
    let max_runtime = multiexec_timeout();
    let mut tasks = Vec::new();
    for cid in body.connection_ids.clone() {
        let state = state.clone();
        let headers = headers.clone();
        let cmd = cmd.clone();
        tasks.push(tokio::spawn(async move {
            let conn = visible_conn_for_use(&state, &headers, &cid);
            match conn {
                Ok(conn) if conn.protocol == Protocol::Ssh => {
                    let name = conn.name.clone();
                    let data_dir = state.data_dir.clone();
                    // {host}, {username}, {port} je Verbindung ersetzen (wie im Terminal)
                    let cmd = substitute_placeholders(&cmd, &conn);
                    let result = tokio::task::spawn_blocking(move || {
                        ssh_client::run_command_full(&conn, &data_dir, &cmd, max_runtime)
                    })
                    .await;
                    match result {
                        // Erfolg nur bei Exit-Status 0 (bei mehreren Zeilen: der letzten)
                        Ok(Ok(r)) => json!({
                            "id": cid, "name": name,
                            "ok": r.status == 0 && !r.timed_out,
                            "output": r.stdout, "stderr": r.stderr,
                            "exit_status": r.status,
                            "truncated": r.truncated,
                            "timed_out": r.timed_out,
                            "timeout_secs": max_runtime.as_secs(),
                        }),
                        Ok(Err(e)) => json!({"id": cid, "name": name, "ok": false, "error": format!("{e:#}")}),
                        Err(e) => json!({"id": cid, "name": name, "ok": false, "error": format!("{e}")}),
                    }
                }
                Ok(conn) => json!({"id": cid, "name": conn.name, "ok": false, "error": "Nur SSH-Verbindungen unterstützt"}),
                Err(_) => json!({"id": cid, "name": cid, "ok": false, "error": "Verbindung nicht gefunden"}),
            }
        }));
    }
    let mut results = Vec::new();
    for t in tasks {
        if let Ok(r) = t.await {
            results.push(r);
        }
    }
    let ok_count = results
        .iter()
        .filter(|r| r["ok"].as_bool().unwrap_or(false))
        .count();
    audit(
        &state,
        &headers,
        "multiexec.run",
        &format!("{} Verbindungen, {} erfolgreich", results.len(), ok_count),
    );
    Ok(Json(json!({"results": results})))
}

// ---------------------------------------------------------------------------
// Firmware-Repository (Ablage für AV-Geräte; Download per TFTP/SFTP, siehe fwsvc)
// ---------------------------------------------------------------------------

/// Erlaubte Pfad-Bestandteile (Gerätetyp, Version, Dateiname) validieren:
/// nur alphanumerisch + -_.() und Leerzeichen; kein "..", kein führender Punkt, max. 64 Zeichen.
fn sanitize_fw_part(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.len() > 64 || s.starts_with('.') || s.contains("..") {
        return None;
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.() ".contains(c))
    {
        return None;
    }
    Some(s.to_string())
}

pub fn firmware_visible(au: &crate::auth::AuthUser, f: &FirmwareFile) -> bool {
    au.is_admin
        || f.allowed_groups.is_empty()
        || f.allowed_groups.iter().any(|g| au.groups.contains(g))
}

fn firmware_path(state: &AppState, f: &FirmwareFile) -> std::path::PathBuf {
    state
        .data_dir
        .join("firmware")
        .join(&f.device_type)
        .join(&f.version)
        .join(&f.filename)
}

/// GET /api/firmware – Liste (Sichtbarkeit pro Benutzergruppe).
pub async fn list_firmware(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let au = auth_user(&state, &headers);
    let store = state.store.rd();
    let mut out: Vec<_> = store
        .firmware
        .iter()
        .filter(|f| firmware_visible(&au, f))
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        a.device_type
            .cmp(&b.device_type)
            .then(b.uploaded_at.cmp(&a.uploaded_at))
    });
    Ok(Json(json!(out)))
}

#[derive(Deserialize)]
pub struct FirmwareUploadQuery {
    pub device_type: String,
    pub version: String,
    pub filename: String,
    pub notes: Option<String>,
    /// Nach dem Hochladen bereitstellen über TFTP (Dienst starten)
    #[serde(default)]
    pub serve_tftp: Option<bool>,
    /// Nach dem Hochladen bereitstellen über SFTP (Dienst starten)
    #[serde(default)]
    pub serve_sftp: Option<bool>,
}

/// Anfrage-Inhalt stückweise in eine Datei schreiben (mit fsync); liefert Größe und SHA-256.
/// Für andere Module (backup.rs): Upload-Body gestreamt in eine Datei schreiben.
pub(crate) async fn stream_to_file_pub(
    body: axum::body::Body,
    path: &std::path::Path,
    max: u64,
) -> Result<(u64, String), ApiError> {
    stream_to_file(body, path, max).await
}

async fn stream_to_file(
    body: axum::body::Body,
    path: &std::path::Path,
    max: u64,
) -> Result<(u64, String), ApiError> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let mut opts = tokio::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    opts.mode(0o600);
    let mut f = opts
        .open(path)
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    let mut hasher = sha2::Sha256::new();
    let mut size: u64 = 0;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ApiError::bad_request(format!("Upload abgebrochen: {e}")))?;
        size += chunk.len() as u64;
        if size > max {
            return Err(ApiError::bad_request(format!(
                "Datei zu groß (max. {} MB)",
                max / 1_048_576
            )));
        }
        hasher.update(&chunk);
        f.write_all(&chunk)
            .await
            .map_err(|e| ApiError::internal(e.into()))?;
    }
    f.sync_all()
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok((
        size,
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    ))
}

/// PUT /api/firmware – Upload (nur Admins, Binärbody). SHA-256 wird berechnet;
/// gleiche Typ/Version/Datei-Kombination wird aktualisiert statt dupliziert.
pub async fn upload_firmware(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(q): axum::extract::Query<FirmwareUploadQuery>,
    body: axum::body::Body,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let (Some(device_type), Some(version), Some(filename)) = (
        sanitize_fw_part(&q.device_type),
        sanitize_fw_part(&q.version),
        sanitize_fw_part(&q.filename),
    ) else {
        return Err(ApiError::bad_request(
            "Ungültiger Gerätetyp, Version oder Dateiname",
        ));
    };
    let user = session_user(&state, &headers).unwrap_or_else(|| "admin".to_string());
    // Höchstens 5 Versionen je Gerätetyp (eine vorhandene Version darf ersetzt werden)
    {
        let store = state.store.rd();
        let mut versions: Vec<&str> = store
            .firmware
            .iter()
            .filter(|f| f.device_type == device_type)
            .map(|f| f.version.as_str())
            .collect();
        versions.sort();
        versions.dedup();
        let max = crate::fwjobs::MAX_VERSIONS_PER_TYPE;
        if versions.len() >= max && !versions.contains(&version.as_str()) {
            return Err(ApiError {
                status: StatusCode::CONFLICT,
                msg: format!(
                    "Für Gerätetyp {device_type} sind bereits {max} Versionen abgelegt ({}). \
                     Bitte zuerst eine Version löschen.",
                    versions.join(", ")
                ),
            });
        }
    }
    // Firmware direkt auf die Platte schreiben (nicht bis 512 MB im Arbeitsspeicher puffern)
    let dir = state
        .data_dir
        .join("firmware")
        .join(&device_type)
        .join(&version);
    std::fs::create_dir_all(&dir).map_err(|e| ApiError::internal(e.into()))?;
    let tmp = dir.join(format!(".upload-{}.tmp", uuid::Uuid::new_v4().simple()));
    let (size, sha) = match stream_to_file(body, &tmp, crate::FIRMWARE_MAX_BYTES).await {
        Ok(x) => x,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    if size == 0 {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApiError::bad_request("Leere Datei"));
    }
    let rec = FirmwareFile {
        id: new_id(),
        device_type: device_type.clone(),
        version: version.clone(),
        filename: filename.clone(),
        size,
        sha256: sha,
        notes: q.notes.unwrap_or_default().chars().take(300).collect(),
        allowed_groups: Vec::new(),
        uploaded_by: user,
        uploaded_at: now_epoch(),
        is_current: false,
    };
    let path = firmware_path(&state, &rec);
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApiError::internal(e.into()));
    }
    let mut rec = rec;
    {
        let mut store = state.store.wr();
        // Bestehende Datei gleicher Adresse ersetzen (ID stabil halten)
        let existing = store.firmware.iter().position(|f| {
            f.device_type == rec.device_type
                && f.version == rec.version
                && f.filename == rec.filename
        });
        if let Some(pos) = existing {
            rec.id = store.firmware[pos].id.clone();
            rec.is_current = store.firmware[pos].is_current;
            store.firmware[pos] = rec.clone();
        } else {
            store.firmware.push(rec.clone());
        }
    }
    audit(
        &state,
        &headers,
        "firmware.upload",
        &format!("{}/{}: {}", device_type, version, filename),
    );
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    // Gewählte Download-Dienste starten: läuft der Dienst schon (auf irgendeiner
    // Schnittstelle), bleibt alles, wie es ist; sonst auf allen LAN-/WLAN-Schnittstellen
    let mut started = Vec::new();
    let mut service_errors = Vec::new();
    for (svc, want) in [
        (crate::fwsvc::Svc::Tftp, q.serve_tftp),
        (crate::fwsvc::Svc::Sftp, q.serve_sftp),
    ] {
        if want != Some(true) || crate::fwsvc::is_running(svc) {
            continue;
        }
        match crate::fwsvc::enable_default(&state, svc).await {
            Ok(ifaces) => {
                for i in &ifaces {
                    audit(
                        &state,
                        &headers,
                        "firmware.service.start",
                        &format!("{}@{i}", svc.name()),
                    );
                }
                started.push(svc.name());
            }
            Err(e) => service_errors.push(e),
        }
    }
    let mut out = json!(rec);
    out["services_started"] = json!(started);
    out["service_errors"] = json!(service_errors);
    Ok(Json(out))
}

/// Sichtbare Firmware laden (404 ohne Existenz-Leak).
fn visible_firmware(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    id: &str,
) -> Result<FirmwareFile, ApiError> {
    let au = auth_user(state, headers);
    let store = state.store.rd();
    store
        .firmware
        .iter()
        .find(|f| f.id == id && firmware_visible(&au, f))
        .cloned()
        .ok_or_else(|| ApiError::not_found("Firmware nicht gefunden"))
}

/// GET /api/firmware/{id}/download – Binärdownload (Sichtbarkeit geprüft).
pub async fn download_firmware(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<axum::response::Response, ApiError> {
    let rec = visible_firmware(&state, &headers, &id)?;
    let path = firmware_path(&state, &rec);
    let data = std::fs::read(&path).map_err(|_| ApiError::not_found("Datei fehlt am Server"))?;
    audit(
        &state,
        &headers,
        "firmware.download",
        &format!("{}/{}: {}", rec.device_type, rec.version, rec.filename),
    );
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (
                header::CONTENT_DISPOSITION,
                &format!("attachment; filename=\"{}\"", rec.filename),
            ),
        ],
        data,
    )
        .into_response())
}

/// DELETE /api/firmware/{id} – Löschen (nur Admins).
pub async fn delete_firmware(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let rec = visible_firmware(&state, &headers, &id)?;
    let in_use = crate::fwjobs::firmware_in_use(&id);
    if in_use > 0 {
        return Err(ApiError {
            status: StatusCode::CONFLICT,
            msg: format!(
                "Firmware wird von {in_use} geplanten oder laufenden Installation(en) verwendet – \
                 diese zuerst abbrechen oder abwarten"
            ),
        });
    }
    let path = firmware_path(&state, &rec);
    let _ = std::fs::remove_file(&path);
    state.store.wr().firmware.retain(|f| f.id != id);
    audit(
        &state,
        &headers,
        "firmware.delete",
        &format!("{}/{}: {}", rec.device_type, rec.version, rec.filename),
    );
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    // Ablage leer → in der Oberfläche gestartete Download-Dienste wieder stoppen
    let stopped: Vec<String> = crate::fwsvc::stop_if_repository_empty(&state).await;
    for name in &stopped {
        audit(&state, &headers, "firmware.service.stop", name);
    }
    Ok(Json(json!({"ok": true, "services_stopped": stopped})))
}

/// POST /api/firmware/{id}/current – als empfohlene Version des Typs setzen
/// (nur Admins; bisherige "current"-Markierungen des Typs werden entfernt).
pub async fn set_firmware_current(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let rec = visible_firmware(&state, &headers, &id)?;
    let mut store = state.store.wr();
    for f in store.firmware.iter_mut() {
        if f.device_type == rec.device_type {
            f.is_current = f.id == rec.id;
        }
    }
    drop(store);
    audit(
        &state,
        &headers,
        "firmware.current",
        &format!("{}/{}: {}", rec.device_type, rec.version, rec.filename),
    );
    state.save().map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({"ok": true})))
}

/// GET /api/user-export – Auskunft über die eigenen Daten (DSGVO Art. 15/20).
/// Enthält Account, eigene Verbindungen/Snippets/Schlüssel (nur öffentliche
/// Metadaten, KEINE Passwörter oder privaten Schlüssel) und Audit-Ereignisse.
pub async fn user_export(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let token = bearer_token(&headers).ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    let username = state
        .auth
        .session_username(&token)
        .ok_or_else(|| ApiError::unauthorized("not_authorized"))?;
    let au = auth_user(&state, &headers);
    let uname = username.clone();
    let log_entries =
        tokio::task::spawn_blocking(move || crate::applog::entries_for_user(&uname, 1000))
            .await
            .unwrap_or_default();
    let store = state.store.rd();
    let connections: Vec<Connection> = store
        .connections
        .iter()
        .filter(|c| can_see(&au, c))
        .cloned()
        .map(|mut c| {
            c.password = None;
            c.key_passphrase = None;
            c.jump = None;
            c
        })
        .collect();
    let snippets = visible_snippets_json(&au, &store);
    let keys: Vec<_> = store
        .keys
        .iter()
        .filter(|k| key_usable(&au, k))
        .cloned()
        .collect();
    let user_info = state
        .auth
        .list_users()
        .iter()
        .find(|u| u.username.eq_ignore_ascii_case(&username))
        .cloned();
    let events = crate::audit::events_for_user(&state.data_dir, &username, 1000);
    audit(&state, &headers, "user.export", "");
    Ok(Json(json!({
        "format": "avpilot-user-export",
        "version": 1,
        "exported_at": now_epoch(),
        "account": user_info.map(|u| json!({
            "username": u.username,
            "groups": au.groups,
            "is_admin": au.is_admin,
            "ldap": u.ldap,
            "totp_enabled": u.totp_secret.is_some(),
            "created_at": u.created_at,
        })),
        "connections": connections,
        "snippets": snippets,
        "keys": keys,
        "audit_events": events,
        "log_entries": log_entries,
    })))
}

/// GET /api/firmware/servers – Adressen, unter denen Clients Firmware laden
/// können: Schnittstellen-IPs (DHCP-aktuell), aktive Dienste mit Port und die
/// pro Adresse erreichbaren Dienste (unter Beachtung der *_LISTEN_ADDR).
/// PUBLIC_HOSTS überschreibt die Adressen (z. B. im Docker-Bridge-Modus).
pub async fn firmware_servers(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let _ = state;
    use crate::fwsvc::{iface_status, serves_addr, status_json, Svc};
    let tftp_status = status_json(Svc::Tftp);
    let sftp_status = status_json(Svc::Sftp);
    let tftp_on = tftp_status["running"].as_bool().unwrap_or(false);
    let sftp_on = sftp_status["running"].as_bool().unwrap_or(false);

    // Schnittstellen mit Zustand je Dienst (Schalter pro NIC); eingeschaltete
    // Schnittstellen ohne Adresse (Kabel ab, DHCP ausstehend) bleiben sichtbar
    let ifs = crate::fwsvc::interfaces();
    let mut names: Vec<(String, serde_json::Value, Vec<String>)> = ifs
        .iter()
        .map(|i| {
            (
                i.name.clone(),
                json!(i.kind),
                i.ipv4.iter().map(|a| a.to_string()).collect(),
            )
        })
        .collect();
    for svc in [Svc::Tftp, Svc::Sftp] {
        for n in crate::fwsvc::chosen(svc) {
            if !names.iter().any(|(x, _, _)| *x == n) {
                names.push((n, json!(null), Vec::new()));
            }
        }
    }
    let interfaces: Vec<serde_json::Value> = names
        .iter()
        .map(|(n, kind, ips)| {
            json!({
                "name": n,
                "kind": kind,
                "ipv4": ips,
                "tftp": iface_status(Svc::Tftp, n),
                "sftp": iface_status(Svc::Sftp, n),
            })
        })
        .collect();

    // Explizit konfigurierte öffentliche Adressen haben Vorrang
    let public: Vec<String> = crate::appcfg::var("PUBLIC_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut addresses = Vec::new();
    if public.is_empty() {
        for (name, _, ips) in &names {
            for addr in ips {
                let tftp = serves_addr(Svc::Tftp, name, addr);
                let sftp = serves_addr(Svc::Sftp, name, addr);
                addresses.push(json!({"name": name, "addr": addr, "tftp": tftp, "sftp": sftp}));
            }
        }
    } else {
        for addr in &public {
            addresses.push(
                json!({"name": "PUBLIC_HOSTS", "addr": addr, "tftp": tftp_on, "sftp": sftp_on}),
            );
        }
    }

    // Docker-Bridge-Verdacht: im Container und alle IPv4 im Docker-Netz 172.16/12
    let in_container = std::path::Path::new("/.dockerenv").exists();
    let docker_net: (std::net::IpAddr, u8) = ("172.16.0.0".parse().unwrap(), 12);
    let all_docker = !addresses.is_empty()
        && addresses.iter().all(|a| {
            a["addr"]
                .as_str()
                .and_then(|s| s.parse::<std::net::IpAddr>().ok())
                .map(|ip| crate::tftp::ip_in_cidr(ip, docker_net.0, docker_net.1))
                .unwrap_or(false)
        });
    let bridge_suspected =
        public.is_empty() && ((in_container && all_docker) || crate::apphub::bridge_mode());

    Json(json!({
        "addresses": addresses,
        "tftp": tftp_status,
        "sftp": sftp_status,
        "interfaces": interfaces,
        "public_hosts": !public.is_empty(),
        "bridge_suspected": bridge_suspected,
    }))
}

#[derive(Deserialize)]
pub struct FirmwareServiceBody {
    pub service: String,
    pub enabled: bool,
    /// Schnittstelle (eth0 …); fehlt sie, gilt der Schalter für alle
    /// LAN-/WLAN-Schnittstellen (ein) bzw. alle eingeschalteten (aus).
    #[serde(default)]
    pub iface: Option<String>,
}

/// POST /api/firmware/services – TFTP/SFTP-Download-Dienst je Schnittstelle ohne
/// Neustart starten oder stoppen (nur Admins). Per TFTP_SERVER/SFTP_SERVER=on
/// erzwungene Dienste lassen sich nicht schalten.
pub async fn set_firmware_service(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<FirmwareServiceBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let svc = crate::fwsvc::Svc::parse(&body.service)
        .ok_or_else(|| ApiError::bad_request("Unbekannter Dienst (tftp oder sftp)"))?;
    let action = if body.enabled {
        "firmware.service.start"
    } else {
        "firmware.service.stop"
    };
    let changed: Vec<String> = match body.iface.as_deref().map(str::trim) {
        Some(iface) if !iface.is_empty() => {
            let before = crate::fwsvc::chosen(svc).iter().any(|n| n == iface);
            crate::fwsvc::set_iface(&state, svc, iface, body.enabled)
                .await
                .map_err(ApiError::bad_request)?;
            if before != body.enabled {
                vec![iface.to_string()]
            } else {
                Vec::new()
            }
        }
        _ if body.enabled => {
            if crate::fwsvc::is_running(svc) {
                Vec::new()
            } else {
                crate::fwsvc::enable_default(&state, svc)
                    .await
                    .map_err(ApiError::bad_request)?
            }
        }
        _ => crate::fwsvc::disable_all(&state, svc)
            .await
            .map_err(ApiError::bad_request)?,
    };
    for i in &changed {
        audit(&state, &headers, action, &format!("{}@{i}", svc.name()));
    }
    let mut out = crate::fwsvc::status_json(svc);
    if let Some(i) = body.iface.as_deref() {
        out["iface"] = crate::fwsvc::iface_status(svc, i.trim());
    }
    Ok(Json(out))
}

/// GET /api/netifs – lokale Schnittstellen (Multi-LAN-Dropdown im Editor).
pub async fn list_netifs(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Json<serde_json::Value> {
    let au = auth_user(&state, &headers);
    let allowed = user_ifaces();
    let list: Vec<crate::netif::NetIf> = crate::netif::list()
        .into_iter()
        .filter(|i| iface_allowed_for(&au, &allowed, &i.name))
        .collect();
    Json(json!(list))
}

/// Schnittstellen, an die Nicht-Admins Verbindungen binden dürfen
/// (`USER_IFACES`, Komma-Liste; leer = alle vorhandenen).
fn user_ifaces() -> Vec<String> {
    crate::appcfg::var("USER_IFACES")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn iface_allowed_for(au: &crate::auth::AuthUser, allowed: &[String], name: &str) -> bool {
    au.is_admin || allowed.is_empty() || allowed.iter().any(|a| a == name)
}

/// Gültiger Schnittstellenname (Zeichen wie bei Linux/macOS, max. 64 Zeichen).
fn valid_iface_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:@".contains(c))
}

/// N1: `bind_device` einer Verbindung prüfen. Neu gesetzte Schnittstellen müssen
/// existieren; Nicht-Admins nur freigegebene (`USER_IFACES`). Ein unveränderter
/// Wert bleibt erlaubt (z. B. Schnittstelle gerade nicht aktiv).
fn check_bind_device(
    au: &crate::auth::AuthUser,
    old: Option<&str>,
    body: &mut Connection,
) -> Result<(), ApiError> {
    body.bind_device = body
        .bind_device
        .take()
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty());
    let Some(dev) = body.bind_device.as_deref() else {
        return Ok(());
    };
    if !valid_iface_name(dev) {
        return Err(ApiError::bad_request("Ungültiger Schnittstellenname"));
    }
    if old == Some(dev) {
        return Ok(());
    }
    if !crate::netif::exists(dev) {
        return Err(ApiError::bad_request(format!(
            "Schnittstelle {dev} gibt es auf diesem Gerät nicht"
        )));
    }
    if !iface_allowed_for(au, &user_ifaces(), dev) {
        return Err(ApiError::forbidden(format!(
            "Schnittstelle {dev} ist für Ihr Konto nicht freigegeben (Einstellung USER_IFACES)"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Netzwerk-Discovery (nur Admins)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct DiscoveryScanBody {
    pub target: String,
    pub ports: Option<Vec<u16>>,
    /// Optionale Schnittstelle (Multi-LAN), z. B. "eth2". Leer = Routing-Tabelle.
    pub interface: Option<String>,
    /// Optionale SNMP-Abfrage (sysDescr/sysObjectID/sysName) je Ziel
    pub snmp: Option<DiscoverySnmp>,
    /// AV-Proben (mDNS/DNS-SD, SAP, Q-SYS QDP), Standard: an
    pub av: Option<bool>,
    /// Lichtsteuerung (sACN mithören, Art-Net-ArtPoll senden), Standard: an
    pub light: Option<bool>,
    /// Codecs und Steuerungen (Crestron, AMX/SVSI, Matrox, Lightware), Standard: an
    pub platforms: Option<bool>,
    /// eigene AV-Standards (zusätzliche Ports, mDNS-Typen, HTTP-Abfragen), Standard: an
    pub custom: Option<bool>,
    /// weitere Standards (PTP, ONVIF, PJLink, VISCA, UPnP/SSDP, LLDP, KNX, PSN, Ember+), Standard: an
    pub more: Option<bool>,
}

/// SNMP-Zugangsdaten nur für diesen Scan (werden weder gespeichert noch geloggt).
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DiscoverySnmp {
    pub enabled: bool,
    pub version: crate::devices::SnmpVersion,
    pub port: Option<u16>,
    pub communities: Vec<String>,
    pub v3_user: String,
    pub auth: crate::snmp::AuthProto,
    pub auth_pass: String,
    pub privp: crate::snmp::PrivProto,
    pub priv_pass: String,
}

impl DiscoverySnmp {
    /// Liste der zu probierenden Zugangsdaten (max. 5 Communities).
    fn credentials(&self) -> Result<Vec<crate::snmp::Credentials>, ApiError> {
        use crate::devices::SnmpVersion;
        use crate::snmp::Credentials;
        let list: Vec<Credentials> = match self.version {
            SnmpVersion::V1 | SnmpVersion::V2c => {
                let comms: Vec<&String> = self
                    .communities
                    .iter()
                    .filter(|c| !c.is_empty())
                    .take(5)
                    .collect();
                if comms.is_empty() {
                    return Err(ApiError::bad_request(
                        "Mindestens eine SNMP-Community angeben",
                    ));
                }
                comms
                    .into_iter()
                    .map(|c| {
                        if self.version == SnmpVersion::V1 {
                            Credentials::V1(c.clone())
                        } else {
                            Credentials::V2c(c.clone())
                        }
                    })
                    .collect()
            }
            SnmpVersion::V3 => vec![Credentials::V3(crate::snmp::V3Creds {
                user: self.v3_user.trim().to_string(),
                auth: self.auth,
                auth_pass: self.auth_pass.clone(),
                privp: if self.auth == crate::snmp::AuthProto::None {
                    crate::snmp::PrivProto::None
                } else {
                    self.privp
                },
                priv_pass: self.priv_pass.clone(),
                context: String::new(),
            })],
        };
        for c in &list {
            c.validate()
                .map_err(|e| ApiError::bad_request(e.to_string()))?;
        }
        Ok(list)
    }
}

/// SNMP-Systemgruppe aller Ziele abfragen (parallel, kurze Timeouts).
/// Liefert IP → (Index der passenden Zugangsdaten, SysInfo).
async fn discovery_snmp(
    targets: &[std::net::IpAddr],
    creds: Vec<crate::snmp::Credentials>,
    port: u16,
    iface: Option<String>,
    nets: &[(String, std::net::Ipv4Addr, u8, crate::netif::IfKind)],
) -> std::collections::HashMap<std::net::IpAddr, (usize, crate::snmp::SysInfo)> {
    let sem = Arc::new(tokio::sync::Semaphore::new(64));
    let creds = Arc::new(creds);
    let mut tasks = Vec::new();
    for ip in targets.iter().copied() {
        let (sem, creds, iface) = (sem.clone(), creds.clone(), iface.clone());
        // über WLAN länger warten (Funk-Latenz, Energiesparmodus)
        let wait = if crate::netif::via_wireless(ip, iface.as_deref(), nets) {
            1600
        } else {
            800
        };
        tasks.push(tokio::spawn(async move {
            let _p = sem.acquire().await.ok()?;
            let opts = crate::snmp::ClientOpts {
                timeout: std::time::Duration::from_millis(wait),
                retries: 0,
                iface,
            };
            for (i, c) in creds.iter().enumerate() {
                if let Ok(si) =
                    crate::snmp::get_sysinfo(std::net::SocketAddr::new(ip, port), c, &opts).await
                {
                    return Some((ip, i, si));
                }
            }
            None
        }));
    }
    let mut out = std::collections::HashMap::new();
    for t in tasks {
        if let Ok(Some((ip, i, si))) = t.await {
            out.insert(ip, (i, si));
        }
    }
    out
}

/// Scannt Subnetz/Bereich auf Dienste, optional SNMP und AV-Protokolle (nur Admins).
pub async fn discovery_scan(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<DiscoveryScanBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let targets = crate::discovery::parse_targets(&body.target)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let mut ports = body
        .ports
        .filter(|p| !p.is_empty() && p.len() <= 10 && p.iter().all(|x| *x > 0))
        .unwrap_or_else(|| vec![22, 23, 3389, 5900]);
    // eigene Standards: deren TCP-Ports zusätzlich prüfen (insgesamt begrenzt, siehe customstd)
    let custom_on = body.custom.unwrap_or(true) && !crate::customstd::all().is_empty();
    if custom_on {
        for p in crate::customstd::scan_ports() {
            if !ports.contains(&p) {
                ports.push(p);
            }
        }
    }
    let iface = body
        .interface
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(name) = &iface {
        if !crate::netif::exists(name) {
            return Err(ApiError::bad_request(format!(
                "Unbekannte Schnittstelle: {name}"
            )));
        }
        if let Some(first) = targets.first() {
            crate::discovery::check_interface(name, *first)
                .map_err(|e| ApiError::bad_request(e.to_string()))?;
        }
    }
    let snmp_cfg = body.snmp.filter(|s| s.enabled);
    let snmp_creds = match &snmp_cfg {
        Some(s) => Some(s.credentials()?),
        None => None,
    };
    let snmp_port = snmp_cfg
        .as_ref()
        .and_then(|s| s.port)
        .filter(|p| *p > 0)
        .unwrap_or(161);
    let av = body.av.unwrap_or(true);
    // ArtPoll nur in die gescannten Netze (bzw. Unicast an geroutete Ziele),
    // bei gewählter Schnittstelle ausschließlich über diese
    let light = body.light.unwrap_or(true).then(|| crate::av::LightProbe {
        artpoll_to: crate::av::artpoll_targets(iface.as_deref(), &targets),
    });
    let light_on = light.is_some();
    // Crestron-Autodiscovery ebenfalls nur in die gescannten Netze
    let plat_on = body.platforms.unwrap_or(true);
    let plat = plat_on.then(|| crate::av::PlatformProbe {
        crestron_to: crate::av::artpoll_targets(iface.as_deref(), &targets),
    });
    // Hersteller-APIs (LW3, SVSI, CIP, ICSP): bei kleinen Scans gleich alle Ziele parallel,
    // bei großen nur die Hosts, die sich im Scan gemeldet haben (siehe unten)
    let plat_all = plat_on && targets.len() <= 256;
    // weitere Standards: Suchanfragen in die gescannten Netze, Abfragen je Host wie oben
    let more_on = body.more.unwrap_or(true);
    let more_bcast = if more_on {
        crate::av::artpoll_targets(iface.as_deref(), &targets)
    } else {
        Vec::new()
    };
    let more_all = more_on && targets.len() <= 256;
    let lldp_creds = if more_on { snmp_creds.clone() } else { None };

    // WLAN beteiligt? Dann länger lauschen (Multicast über Funk kommt oft
    // verzögert: DTIM-Intervall, Energiesparmodus der Clients)
    let nets = crate::netif::v4_nets();
    let wlan_any = targets
        .iter()
        .any(|ip| crate::netif::via_wireless(*ip, iface.as_deref(), &nets))
        || (iface.is_none() && nets.iter().any(|n| n.3 == crate::netif::IfKind::Wireless) && av);
    let passive_ms = if wlan_any { 5500 } else { 3500 };

    // TCP-Scan, SNMP und passive AV-Proben laufen parallel
    let tcp = crate::discovery::scan(targets.clone(), ports.clone(), iface.clone());
    let plat_fut = async {
        if plat_all {
            crate::platforms::active_probe(targets.clone(), iface.clone()).await
        } else {
            Default::default()
        }
    };
    let snmp_fut = async {
        match snmp_creds {
            Some(c) => discovery_snmp(&targets, c, snmp_port, iface.clone(), &nets).await,
            None => Default::default(),
        }
    };
    // Ohne Host-Netz (Bridge, Align-AppHub-Standard) erreichen Multicast und Broadcast
    // den Container nicht: passive Proben überspringen statt vergeblich zu lauschen
    let bridge = crate::apphub::bridge_mode();
    let passive_fut = async {
        if (av || light_on || plat_on) && !bridge {
            crate::av::passive_probe(
                iface.clone(),
                std::time::Duration::from_millis(passive_ms),
                av,
                light,
                plat,
            )
            .await
        } else {
            Default::default()
        }
    };
    let more_mc_fut = async {
        if more_on && !bridge {
            crate::avmore::multicast_probe(
                iface.clone(),
                std::time::Duration::from_millis(passive_ms),
                more_bcast.clone(),
            )
            .await
        } else {
            Default::default()
        }
    };
    let more_act_fut = async {
        if more_all {
            crate::avmore::active_probe(targets.clone(), iface.clone()).await
        } else {
            Default::default()
        }
    };
    let (hits, snmp_res, passive, mut plat_res, more_mc, mut more_act) = tokio::join!(
        tcp,
        snmp_fut,
        passive_fut,
        plat_fut,
        more_mc_fut,
        more_act_fut
    );
    let arp = crate::av::arp_table();
    let target_set: std::collections::HashSet<std::net::IpAddr> = targets.iter().copied().collect();
    if plat_on && !plat_all {
        let mut alive: std::collections::BTreeSet<std::net::IpAddr> =
            hits.iter().filter_map(|h| h.host.parse().ok()).collect();
        alive.extend(snmp_res.keys().copied());
        alive.extend(passive.keys().copied().filter(|ip| target_set.contains(ip)));
        alive.extend(arp.keys().copied().filter(|ip| target_set.contains(ip)));
        plat_res = crate::platforms::active_probe(alive.into_iter().collect(), iface.clone()).await;
    }
    if more_on && !more_all {
        let mut alive: std::collections::BTreeSet<std::net::IpAddr> =
            hits.iter().filter_map(|h| h.host.parse().ok()).collect();
        alive.extend(snmp_res.keys().copied());
        alive.extend(passive.keys().copied().filter(|ip| target_set.contains(ip)));
        alive.extend(arp.keys().copied().filter(|ip| target_set.contains(ip)));
        more_act = crate::avmore::active_probe(alive.into_iter().collect(), iface.clone()).await;
    }
    // LLDP-Nachbarn aus der LLDP-MIB der per SNMP erreichten Switches
    let more_lldp = match &lldp_creds {
        Some(creds) if !snmp_res.is_empty() => {
            let hosts = snmp_res
                .iter()
                .filter_map(|(ip, (i, si))| {
                    Some((
                        *ip,
                        creds.get(*i)?.clone(),
                        si.name.clone().unwrap_or_default(),
                    ))
                })
                .collect();
            crate::avmore::lldp_neighbors(hosts, snmp_port, iface.clone()).await
        }
        _ => Default::default(),
    };
    let mut more: std::collections::HashMap<std::net::IpAddr, crate::avmore::MoreFinding> = more_mc;
    for (ip, f) in more_act.into_iter().chain(more_lldp) {
        more.entry(ip).or_default().merge(f);
    }

    // NMOS-Nodes (aus mDNS) per IS-04 auf IPMX-Merkmale prüfen (parallel, max. 64)
    let nmos_targets: Vec<(std::net::IpAddr, u16)> = passive
        .iter()
        .filter_map(|(ip, f)| {
            let port = f
                .mdns
                .as_ref()?
                .ports
                .get("_nmos-node._tcp.local")
                .copied()?;
            Some((*ip, port))
        })
        .take(64)
        .collect();
    #[allow(clippy::type_complexity)]
    let nmos_res: std::collections::HashMap<
        std::net::IpAddr,
        (Vec<crate::av::Evidence>, Vec<crate::avvar::Variant>),
    > = {
        let mut tasks = Vec::new();
        for (ip, port) in nmos_targets {
            let iface = iface.clone();
            tasks.push(tokio::spawn(async move {
                (ip, crate::av::probe_nmos_ipmx(ip, port, iface).await)
            }));
        }
        let mut m = std::collections::HashMap::new();
        for t in tasks {
            if let Ok((ip, ev)) = t.await {
                if !ev.0.is_empty() || !ev.1.is_empty() {
                    m.insert(ip, ev);
                }
            }
        }
        m
    };
    // NDI-Hosts (mDNS _ndi._tcp oder TCP 5960): Discovery Server (5959) und Bridge (5990) prüfen
    let ndi_res: std::collections::HashMap<std::net::IpAddr, Vec<crate::avvar::Variant>> = {
        let mut cand: std::collections::BTreeSet<std::net::IpAddr> = passive
            .iter()
            .filter(|(ip, f)| {
                target_set.contains(ip)
                    && f.mdns
                        .as_ref()
                        .is_some_and(|m| m.services.contains("_ndi._tcp.local"))
            })
            .map(|(ip, _)| *ip)
            .collect();
        cand.extend(
            hits.iter()
                .filter(|h| h.port == 5960)
                .filter_map(|h| h.host.parse::<std::net::IpAddr>().ok()),
        );
        let mut tasks = Vec::new();
        for ip in cand.into_iter().take(64) {
            let iface = iface.clone();
            let wlan = crate::netif::via_wireless(ip, iface.as_deref(), &nets);
            tasks.push(tokio::spawn(async move {
                (ip, crate::avvar::probe_ndi(ip, iface, wlan).await)
            }));
        }
        let mut m = std::collections::HashMap::new();
        for t in tasks {
            if let Ok((ip, v)) = t.await {
                if !v.is_empty() {
                    m.insert(ip, v);
                }
            }
        }
        m
    };

    // Pro Host zusammenführen und klassifizieren
    let mut ips: std::collections::BTreeSet<std::net::IpAddr> =
        hits.iter().filter_map(|h| h.host.parse().ok()).collect();
    ips.extend(snmp_res.keys().copied());
    ips.extend(passive.keys().copied().filter(|ip| target_set.contains(ip)));
    ips.extend(plat_res.keys().copied());
    ips.extend(more.keys().copied().filter(|ip| target_set.contains(ip)));
    // HTTP-Abfragen eigener Standards an alle gefundenen Hosts (+ ARP-Nachbarn im Ziel)
    let custom_http = if custom_on {
        let mut h = ips.clone();
        h.extend(arp.keys().copied().filter(|ip| target_set.contains(ip)));
        crate::customstd::http_probe(h.into_iter().collect(), iface.clone(), None).await
    } else {
        Default::default()
    };
    ips.extend(custom_http.keys().copied());
    let known = crate::devices::list_hosts(&state);
    let mut hosts = Vec::new();
    for ip in &ips {
        let ip_s = ip.to_string();
        let services: Vec<&crate::discovery::DiscoveryHit> =
            hits.iter().filter(|h| h.host == ip_s).collect();
        let mut evidence: Vec<crate::av::Evidence> = Vec::new();
        for (port, std, label) in crate::av::PORT_HINTS {
            if services.iter().any(|h| h.port == *port) {
                evidence.push(crate::av::Evidence {
                    standard: *std,
                    source: label.to_string(),
                });
            }
        }
        let open: Vec<u16> = services.iter().map(|h| h.port).collect();
        evidence.extend(crate::customstd::port_matches(&open));
        if let Some(ev) = custom_http.get(ip) {
            evidence.extend(ev.iter().cloned());
        }
        for h in &services {
            if let Some(b) = &h.banner {
                evidence.extend(crate::av::text_hints(b, &format!("Banner Port {}", h.port)));
            }
        }
        let pf = passive.get(ip);
        // Hersteller-Daten: Antworten der APIs (LW3/SVSI) + Autodiscovery/Beacon
        let hp = plat_res.get(ip);
        let platform: Option<crate::platforms::PlatformInfo> = {
            let mut p = hp.and_then(|h| h.info.clone());
            if let Some(x) = pf.and_then(|f| f.platform.clone()) {
                match &mut p {
                    Some(p) => p.merge(x),
                    None => p = Some(x),
                }
            }
            // weitere Standards (PJLink, ONVIF, KNX, UPnP …): nur leere Felder ergänzen
            if let Some(x) = more.get(ip).and_then(|m| m.info()) {
                match &mut p {
                    Some(p) => p.merge(x),
                    None => p = Some(x),
                }
            }
            p
        };
        let mf = more.get(ip);
        if let Some(m) = mf {
            evidence.extend(m.evidence.iter().cloned());
        }
        if let Some(h) = hp {
            evidence.extend(h.evidence.iter().cloned());
        }
        if let Some(p) = &platform {
            evidence.extend(
                crate::av::text_hints(&format!("{} {}", p.model, p.name), "Gerätename/Modell")
                    .into_iter()
                    .filter(|e| e.standard.is_platform()),
            );
        }
        // MAC aus der ARP-Tabelle, sonst aus der ArtPollReply bzw. den Herstellerdaten
        let mac = arp
            .get(ip)
            .cloned()
            .or_else(|| pf.and_then(|p| p.light.as_ref()?.artnet.as_ref()?.mac.clone()))
            .or_else(|| {
                platform
                    .as_ref()
                    .map(|p| p.mac.clone())
                    .filter(|m| !m.is_empty())
            });
        let vendor = mac.as_deref().and_then(crate::av::oui_vendor);
        if let Some((v, Some(std))) = vendor {
            evidence.push(crate::av::Evidence {
                standard: std,
                source: format!("MAC-OUI ({v})"),
            });
        }
        if let Some(m) = &mac {
            evidence.extend(crate::customstd::oui_matches(m));
        }
        let snmp_hit = snmp_res.get(ip);
        if let Some((_, si)) = snmp_hit {
            evidence.extend(crate::av::snmp_hints(
                si.descr.as_deref(),
                si.object_id.as_deref(),
            ));
        }
        if let Some((ev, _)) = nmos_res.get(ip) {
            evidence.extend(ev.iter().cloned());
        }
        if let Some(pf) = pf {
            evidence.extend(pf.evidence.iter().cloned());
            if let Some(m) = &pf.mdns {
                for inst in &m.instances {
                    evidence.extend(crate::av::text_hints(inst, "mDNS-Name"));
                }
            }
        }
        evidence.sort();
        evidence.dedup();
        // Versionen/Varianten der erkannten Standards (NDI 5/HX, Milan, ST 2110-xx, IS-xx …)
        let variants = {
            use crate::avvar::{extend, from_mdns, from_text};
            let ndi = evidence
                .iter()
                .any(|e| e.standard == crate::av::AvStandard::Ndi);
            let mut v: Vec<crate::avvar::Variant> = Vec::new();
            if let Some(pf) = pf {
                extend(&mut v, pf.variants.iter().cloned());
                if let Some(m) = &pf.mdns {
                    extend(&mut v, from_mdns(m));
                }
            }
            if let Some(m) = mf {
                extend(&mut v, m.variants.iter().cloned());
            }
            if let Some((_, nv)) = nmos_res.get(ip) {
                extend(&mut v, nv.iter().cloned());
            }
            if let Some(nv) = ndi_res.get(ip) {
                extend(&mut v, nv.iter().cloned());
            }
            for h in &services {
                if let Some(b) = &h.banner {
                    extend(
                        &mut v,
                        from_text(b, &format!("Banner Port {}", h.port), ndi),
                    );
                }
            }
            if let Some((_, si)) = snmp_hit {
                if let Some(d) = &si.descr {
                    extend(&mut v, from_text(d, "sysDescr", ndi));
                }
            }
            if let Some(p) = &platform {
                extend(
                    &mut v,
                    from_text(&format!("{} {}", p.model, p.name), "Gerätename/Modell", ndi),
                );
            }
            crate::avvar::finish(v, &evidence)
        };
        hosts.push(json!({
            "host": ip_s,
            "mac": mac,
            "vendor": vendor.map(|v| v.0.to_string()).or_else(|| platform.as_ref().map(|p| p.make.clone()).filter(|m| !m.is_empty())),
            "services": services.iter().map(|h| json!({"port": h.port, "banner": h.banner})).collect::<Vec<_>>(),
            "snmp": snmp_hit.map(|(i, si)| json!({"cred_index": i, "sys": si})),
            "mdns": pf.and_then(|p| p.mdns.clone()),
            "sap_sessions": pf.map(|p| p.sap_sessions.clone()).unwrap_or_default(),
            "sap_sdp": pf.map(|p| p.sap_sdp.clone()).unwrap_or_default(),
            "qdp": pf.and_then(|p| p.qdp.clone()),
            "light": pf.and_then(|p| p.light.clone()),
            "platform": platform,
            "more": mf.map(|m| m.lines.clone()).unwrap_or_default(),
            "standards": crate::av::standards_of(&evidence),
            "evidence": evidence,
            "variants": variants,
            "device_id": known.get(&ip_s),
            // über welche Schnittstelle (LAN/WLAN) der Host erreichbar ist
            "via": match iface.as_deref() {
                Some(n) => Some(json!({"name": n, "kind": crate::netif::kind_of(n)})),
                None => crate::netif::iface_for(*ip, &nets).map(|(n, k)| json!({"name": n, "kind": k})),
            },
        }));
    }
    let via = iface
        .as_deref()
        .map(|n| format!(" über {n}"))
        .unwrap_or_default();
    let snmp_note = snmp_cfg
        .as_ref()
        .map(|s| {
            format!(
                ", SNMP {}",
                match s.version {
                    crate::devices::SnmpVersion::V1 => "v1",
                    crate::devices::SnmpVersion::V2c => "v2c",
                    crate::devices::SnmpVersion::V3 => "v3",
                }
            )
        })
        .unwrap_or_default();
    audit(
        &state,
        &headers,
        "discovery.scan",
        &format!(
            "{}{}{} ({} Treffer, {} Hosts)",
            body.target,
            via,
            snmp_note,
            hits.len(),
            hosts.len()
        ),
    );
    audit(
        &state,
        &headers,
        "discovery.scan",
        &format!(
            "{} ({} Adressen{}): {} Hosts gefunden",
            body.target,
            targets.len(),
            iface
                .as_deref()
                .map(|i| format!(", Schnittstelle {i}"))
                .unwrap_or_default(),
            hosts.len()
        ),
    );
    Ok(Json(
        json!({"hits": hits, "hosts": hosts, "ports": ports, "interface": iface}),
    ))
}

// ---------------------------------------------------------------------------
// Audit-Log (nur Admins)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct AuditQuery {
    pub limit: Option<usize>,
}

/// Letzte Audit-Ereignisse (neueste zuerst) – Logins, Änderungen, Sitzungen.
pub async fn audit_list(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    axum::extract::Query(q): axum::extract::Query<AuditQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let limit = q.limit.unwrap_or(200).min(1000);
    Ok(Json(json!(crate::audit::read_recent(
        &state.data_dir,
        limit
    ))))
}

// ---------------------------------------------------------------------------
// Gespeicherte Server-Schlüssel (SSH known_hosts / RDP-Zertifikat)
// ---------------------------------------------------------------------------

/// Gespeicherten Server-Schlüssel einer Verbindung anzeigen (RDP-Fingerprint).
pub async fn get_hostkey(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn(&state, &headers, &id)?;
    let fp = match conn.protocol {
        Protocol::Rdp => crate::hostkeys::rdp_fingerprint(&state.data_dir, &conn.host, conn.port),
        _ => None,
    };
    Ok(Json(json!({"fingerprint": fp})))
}

/// Gespeicherten Server-Schlüssel vergessen (nur Admin): nach einem erwarteten
/// Schlüsselwechsel wird beim nächsten Verbinden der neue Schlüssel gelernt.
/// Nur Admins, weil die Einträge für alle Benutzer gelten – sonst könnte ein
/// Benutzer den Schutz gegen Man-in-the-Middle für andere aushebeln.
pub async fn forget_hostkey(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_admin(&state, &headers)?;
    let conn = visible_conn(&state, &headers, &id)?;
    let removed = match conn.protocol {
        Protocol::Rdp => crate::hostkeys::forget_rdp(&state.data_dir, &conn.host, conn.port)
            .map_err(ApiError::internal)? as usize,
        Protocol::Ssh => crate::hostkeys::forget_ssh(&state.data_dir, &conn.host, conn.port)
            .map_err(ApiError::internal)?,
        _ => 0,
    };
    audit(
        &state,
        &headers,
        "hostkey.forget",
        &format!("{} ({}:{})", conn.name, conn.host, conn.port),
    );
    Ok(Json(json!({"ok": true, "removed": removed})))
}

// ---------------------------------------------------------------------------
// Port-Weiterleitungen
// ---------------------------------------------------------------------------

pub async fn start_forward(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath((cid, fid)): AxPath<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = visible_conn_for_use(&state, &headers, &cid)?;
    let au = auth_user(&state, &headers);
    forward::start_forward(&state, &conn, &fid, au.is_admin).map_err(ApiError::internal)?;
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
mod import_tests {
    use super::*;

    fn export_with_key_id(id: &str) -> ExportFile {
        serde_json::from_value(serde_json::json!({
            "format": "sshpilot-export",
            "version": 1,
            "exported_at": 0,
            "keys": [{
                "id": id,
                "name": "k",
                "key_type": "ed25519",
                "public_key": "ssh-ed25519 AAAA",
                "fingerprint": "SHA256:x",
                "has_passphrase": false,
                "created_at": 0,
                "private_key": "-----BEGIN OPENSSH PRIVATE KEY-----"
            }]
        }))
        .unwrap()
    }

    #[test]
    fn import_rejects_path_traversal_key_id() {
        assert!(validate_import_ids(&export_with_key_id("../known_hosts")).is_err());
        assert!(validate_import_ids(&export_with_key_id("../../etc/passwd")).is_err());
    }

    #[test]
    fn import_accepts_normal_ids() {
        assert!(validate_import_ids(&export_with_key_id(&crate::models::new_id())).is_ok());
    }
}

#[cfg(test)]
mod client_ip_tests {
    use super::*;
    use axum::http::{HeaderMap, HeaderValue};

    fn headers(xff: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", HeaderValue::from_str(xff).unwrap());
        h
    }

    #[test]
    fn ignores_proxy_headers_without_trusted_proxies() {
        // Standard: kein vertrauenswürdiger Proxy → Peer-Adresse, auch aus dem LAN
        let ip = client_ip_with(&headers("10.9.9.9"), "192.168.1.50".parse().unwrap(), &[]);
        assert_eq!(ip, "192.168.1.50");
    }

    #[test]
    fn ignores_proxy_headers_from_untrusted_peer() {
        let trusted = crate::forward::parse_cidr_list("192.168.1.1");
        let ip = client_ip_with(
            &headers("10.9.9.9"),
            "192.168.1.50".parse().unwrap(),
            &trusted,
        );
        assert_eq!(ip, "192.168.1.50");
    }

    #[test]
    fn takes_rightmost_untrusted_address_from_trusted_proxy() {
        let trusted = crate::forward::parse_cidr_list("192.168.1.1,10.0.0.0/8");
        // Client trägt links "1.2.3.4" ein, Proxy-Kette hängt rechts an
        let h = headers("1.2.3.4, 192.168.1.77, 10.0.0.5");
        let ip = client_ip_with(&h, "192.168.1.1".parse().unwrap(), &trusted);
        assert_eq!(ip, "192.168.1.77");
    }

    #[test]
    fn x_real_ip_only_from_trusted_proxy() {
        let trusted = crate::forward::parse_cidr_list("127.0.0.1");
        let mut h = HeaderMap::new();
        h.insert("x-real-ip", HeaderValue::from_static("192.168.5.5"));
        assert_eq!(
            client_ip_with(&h, "127.0.0.1".parse().unwrap(), &trusted),
            "192.168.5.5"
        );
        assert_eq!(
            client_ip_with(&h, "192.168.1.9".parse().unwrap(), &trusted),
            "192.168.1.9"
        );
    }

    #[test]
    fn mapped_ipv6_peer_is_canonical() {
        let ip = client_ip_with(
            &HeaderMap::new(),
            "::ffff:192.168.1.50".parse().unwrap(),
            &[],
        );
        assert_eq!(ip, "192.168.1.50");
    }
}

#[cfg(test)]
mod ownership_tests {
    use super::*;

    fn state() -> (Arc<AppState>, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("avpilot-api-{}", uuid::Uuid::new_v4().simple()));
        let st = AppState::load(dir.clone()).unwrap();
        (st, dir)
    }

    fn conn(v: serde_json::Value) -> Connection {
        serde_json::from_value(v).unwrap()
    }

    fn user(name: &str, admin: bool) -> crate::auth::AuthUser {
        crate::auth::AuthUser {
            username: Some(name.to_string()),
            is_admin: admin,
            groups: Vec::new(),
            must_change_password: false,
        }
    }

    #[test]
    fn bind_device_checked() {
        let lo = crate::netif::list()
            .into_iter()
            .map(|i| i.name)
            .next()
            .unwrap_or_else(|| "lo".into());
        let mk = |dev: Option<&str>| {
            conn(serde_json::json!({
                "id": "c", "name": "x", "host": "10.0.0.1", "username": "root",
                "bind_device": dev
            }))
        };
        let u = user("bob", false);
        // leer/Leerzeichen = automatisch
        let mut c = mk(Some("  "));
        assert!(check_bind_device(&u, None, &mut c).is_ok());
        assert!(c.bind_device.is_none());
        // ungültige Namen und unbekannte Schnittstellen
        for bad in ["eth0;rm", "../x", "a b"] {
            assert!(
                check_bind_device(&u, None, &mut mk(Some(bad))).is_err(),
                "{bad}"
            );
        }
        assert!(check_bind_device(&u, None, &mut mk(Some("gibtsnicht9"))).is_err());
        // unveränderter Wert bleibt erlaubt (Schnittstelle gerade weg)
        assert!(check_bind_device(&u, Some("gibtsnicht9"), &mut mk(Some("gibtsnicht9"))).is_ok());
        // vorhandene Schnittstelle (USER_IFACES leer = alle)
        assert!(check_bind_device(&u, None, &mut mk(Some(&lo))).is_ok());
        // Freigabeliste
        assert!(iface_allowed_for(&u, &["eth1".into()], "eth1"));
        assert!(!iface_allowed_for(&u, &["eth1".into()], "eth2"));
        assert!(iface_allowed_for(
            &user("adm", true),
            &["eth1".into()],
            "eth2"
        ));
    }

    #[test]
    fn ownership_follows_rename_and_does_not_outlive_the_account() {
        let (st, dir) = state();
        st.auth
            .create_user("anna", "geheim-12345", Vec::new())
            .unwrap();
        {
            let mut s = st.store.wr();
            s.connections.push(conn(serde_json::json!({
                "id": "c1", "name": "A", "host": "10.0.0.1", "username": "root", "owner": "anna"
            })));
            s.connections.push(conn(serde_json::json!({
                "id": "c2", "name": "B", "host": "10.0.0.2", "username": "root", "owner": "admin"
            })));
            s.groups.push(Group {
                id: "g1".into(),
                name: "Ordner".into(),
                color: None,
                owner: Some("Anna".into()),
            });
        }
        // Umbenennen: Besitz zieht mit (Groß-/Kleinschreibung egal)
        assert_eq!(move_ownership(&mut st.store.wr(), "anna", "anna.b"), 2);
        assert_eq!(
            st.store.rd().connections[0].owner.as_deref(),
            Some("anna.b")
        );
        assert_eq!(st.store.rd().groups[0].owner.as_deref(), Some("anna.b"));
        assert_eq!(st.store.rd().connections[1].owner.as_deref(), Some("admin"));
        // Besitzer ohne Konto (anna.b gibt es nicht): Einträge gehen an den ersten Admin,
        // der Tresor unter diesem Namen verschwindet
        let vault = crate::vault::vault_path(&dir, "anna.b");
        std::fs::create_dir_all(vault.parent().unwrap()).unwrap();
        std::fs::write(&vault, b"{}").unwrap();
        assert_eq!(release_orphaned_ownership(&st), 2);
        assert_eq!(st.store.rd().connections[0].owner.as_deref(), Some("admin"));
        assert_eq!(st.store.rd().groups[0].owner.as_deref(), Some("admin"));
        assert!(!vault.exists());
        // … aber nicht gelöscht: beiseitegelegt und damit wiederherstellbar
        let aside = std::fs::read_dir(vault.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".verwaist-"))
            .count();
        assert_eq!(aside, 1);
        // nach Ablauf der Frist wird die Datei endgültig gelöscht, vorher nicht
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let day = 86_400;
        assert_eq!(crate::vault::purge_set_aside(&dir, now + 29 * day), 0);
        assert_eq!(crate::vault::purge_set_aside(&dir, now + 31 * day), 1);
        // vorhandene Konten behalten ihren Besitz
        st.store.wr().connections[0].owner = Some("ANNA".into());
        assert_eq!(release_orphaned_ownership(&st), 0);
        assert_eq!(st.store.rd().connections[0].owner.as_deref(), Some("ANNA"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn legacy_connections_are_migrated_to_team_vault() {
        let (st, dir) = state();
        st.store.wr().connections.push(conn(serde_json::json!({
            "id": "legacy-1", "name": "Alt", "host": "10.0.0.1", "username": "root",
            "password": "geheim"
        })));
        assert_eq!(migrate_legacy_connections(&st), 1);
        let c = st.store.rd().connections[0].clone();
        assert_eq!(c.owner.as_deref(), Some("admin"));
        assert!(c.password.is_none() && c.share_credentials);
        let e = crate::vault::team_get(&dir, "legacy-1").unwrap();
        assert_eq!(e.password.as_deref(), Some("geheim"));
        // Auf der Platte steht kein Klartext mehr
        let on_disk = std::fs::read_to_string(dir.join("store.json")).unwrap();
        assert!(!on_disk.contains("geheim"));
        // Zweiter Lauf: nichts mehr zu tun
        assert_eq!(migrate_legacy_connections(&st), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn foreign_keys_are_not_usable() {
        let (st, dir) = state();
        st.store.wr().keys.push(KeyRecord {
            id: "k1".into(),
            name: "anna".into(),
            key_type: "ed25519".into(),
            public_key: String::new(),
            fingerprint: String::new(),
            has_passphrase: false,
            created_at: 0,
            owner: Some("anna".into()),
        });
        let mut c = conn(serde_json::json!({
            "id": "c1", "name": "Server", "host": "10.0.0.2", "username": "root",
            "auth_method": "key", "key_id": "k1", "owner": "anna"
        }));
        assert!(require_key_for_use(&st, &user("anna", false), &c).is_ok());
        assert!(require_key_for_use(&st, &user("admin", true), &c).is_ok());
        assert!(require_key_for_use(&st, &user("bob", false), &c).is_err());
        // Als Team-Verbindung freigegeben: Nutzung erlaubt
        c.share_credentials = true;
        assert!(require_key_for_use(&st, &user("bob", false), &c).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
