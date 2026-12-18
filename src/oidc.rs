//! OpenID-Connect-Login (Authorization Code Flow mit PKCE).
//!
//! Ablauf: /api/auth/oidc/login → Redirect zum IdP → Callback tauscht Code
//! gegen Tokens, validiert das ID-Token (Signatur via JWKS, iss, aud, exp,
//! nonce) und provisioniert den Benutzer. Discovery-Dokument und JWKS werden
//! für 60 Minuten gecacht.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use base64ct::{Base64UrlUnpadded, Encoding};
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;

use crate::auth::Auth;

const CACHE_SECS: i64 = 3600;
/// Gültigkeit einer begonnenen Anmeldung
const PENDING_SECS: i64 = 600;
/// Höchstzahl gleichzeitig offener Anmeldungen. /api/auth/oidc/login ist öffentlich;
/// ohne Grenze könnte jeder im Netz die Liste beliebig wachsen lassen.
const MAX_PENDING: usize = 2000;
/// Unbekannte Schlüssel-ID: JWKS höchstens so oft neu laden (Sekunden)
const JWKS_RELOAD_MIN_SECS: i64 = 30;

/// Eine begonnene Anmeldung (zwischen Redirect zum IdP und Callback).
#[derive(Debug, Clone)]
struct Pending {
    verifier: String,
    nonce: String,
    redirect_uri: String,
    /// Zufallswert, den nur der Browser kennt, der die Anmeldung begonnen hat (Cookie)
    binder: String,
    created: i64,
}

#[derive(Debug, Default)]
pub struct OidcState {
    pending: Mutex<HashMap<String, Pending>>,
    /// (geladen_am, Aussteller, Dokument)
    discovery: Mutex<Option<(i64, String, OidcDiscovery)>>,
    /// (geladen_am, Aussteller, Schlüssel)
    jwks: Mutex<Option<(i64, String, jsonwebtoken::jwk::JwkSet)>>,
    /// Zeitpunkt des letzten erzwungenen Neuladens der Schlüssel
    jwks_forced: Mutex<i64>,
}

impl OidcState {
    /// Zwischenspeicher leeren (nach jeder Änderung der OIDC-Konfiguration): sonst
    /// würden Adressen und Schlüssel des alten Ausstellers bis zu 60 Minuten weiter gelten.
    pub fn reset(&self) {
        *self.discovery.lk() = None;
        *self.jwks.lk() = None;
        *self.jwks_forced.lk() = 0;
        self.pending.lk().clear();
    }
}

/// Aussteller-Adresse ohne abschließenden Schrägstrich (Vergleichsform).
fn issuer_base(issuer: &str) -> String {
    issuer.trim().trim_end_matches('/').to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct OidcDiscovery {
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    id_token: String,
}

#[derive(Debug, Deserialize)]
struct IdpClaims {
    sub: Option<String>,
    preferred_username: Option<String>,
    email: Option<String>,
    /// Manche IdPs liefern den Wert als String ("true")
    #[serde(default)]
    email_verified: serde_json::Value,
    nonce: Option<String>,
    /// Alle übrigen Claims (darunter der konfigurierte Gruppen-Claim)
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

/// Gruppen aus dem konfigurierten Claim lesen. Der Name wird zuerst wörtlich gesucht
/// (auch Namen mit Punkten wie "https://firma.de/groups"), sonst als Pfad
/// ("realm_access.roles"). Wert: Liste oder komma-/leerzeichengetrennter Text.
fn claim_groups(extra: &serde_json::Map<String, serde_json::Value>, claim: &str) -> Vec<String> {
    let claim = claim.trim();
    let claim = if claim.is_empty() { "groups" } else { claim };
    let value = extra.get(claim).or_else(|| {
        let mut parts = claim.split('.');
        let mut cur = extra.get(parts.next()?)?;
        for p in parts {
            cur = cur.as_object()?.get(p)?;
        }
        Some(cur)
    });
    match value {
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|g| g.as_str().map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
            .collect(),
        Some(serde_json::Value::String(s)) => s
            .split([',', ' '])
            .filter(|x| !x.is_empty())
            .map(|x| x.to_string())
            .collect(),
        _ => Vec::new(),
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .expect("reqwest client")
}

/// Discovery-Dokument laden (60 Minuten Cache).
async fn discovery(auth: &Auth, state: &OidcState) -> Result<OidcDiscovery> {
    let cfg = auth.get_oidc_config().context("oidc_disabled")?;
    let issuer = issuer_base(&cfg.issuer);
    if let Some((ts, iss, doc)) = state.discovery.lk().as_ref() {
        if crate::models::now_epoch() - ts < CACHE_SECS && *iss == issuer {
            return Ok(doc.clone());
        }
    }
    let url = format!("{issuer}/.well-known/openid-configuration");
    let doc: OidcDiscovery = client()
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    state
        .discovery
        .lk()
        .replace((crate::models::now_epoch(), issuer, doc.clone()));
    Ok(doc)
}

/// Signaturschlüssel des IdP (60 Minuten Cache). `reload`: Cache übergehen, weil das
/// Token eine unbekannte Schlüssel-ID trägt (der IdP hat seine Schlüssel getauscht);
/// höchstens alle 30 Sekunden, damit gefälschte Tokens keine Abrufflut auslösen.
async fn jwks(auth: &Auth, state: &OidcState, reload: bool) -> Result<jsonwebtoken::jwk::JwkSet> {
    let issuer = issuer_base(&auth.get_oidc_config().context("oidc_disabled")?.issuer);
    let now = crate::models::now_epoch();
    let force = reload && {
        let mut last = state.jwks_forced.lk();
        let due = now - *last >= JWKS_RELOAD_MIN_SECS;
        if due {
            *last = now;
        }
        due
    };
    if !force {
        if let Some((ts, iss, keys)) = state.jwks.lk().as_ref() {
            if now - ts < CACHE_SECS && *iss == issuer {
                return Ok(keys.clone());
            }
        }
    }
    let doc = discovery(auth, state).await?;
    let keys: jsonwebtoken::jwk::JwkSet = client()
        .get(&doc.jwks_uri)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    state
        .jwks
        .lk()
        .replace((crate::models::now_epoch(), issuer, keys.clone()));
    Ok(keys)
}

fn random_hex(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    crate::rng::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Eine begonnene Anmeldung: Adresse beim IdP und das Cookie, das sie an den Browser bindet.
#[derive(Debug)]
pub struct OidcStart {
    pub url: String,
    pub cookie_name: String,
    pub cookie_value: String,
}

/// Name des Bindungs-Cookies zu einem `state` (je Anmeldung eigen, damit zwei
/// gleichzeitig offene Anmeldefenster einander nicht stören).
pub fn binder_cookie_name(state_id: &str) -> String {
    let short: String = state_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(16)
        .collect();
    format!("avp_oidc_{short}")
}

/// Älteste Einträge entfernen, bis wieder Platz für einen neuen ist.
fn trim_pending(map: &mut HashMap<String, Pending>, now: i64, max: usize) {
    map.retain(|_, p| now - p.created < PENDING_SECS);
    while map.len() >= max {
        let Some(oldest) = map
            .iter()
            .min_by_key(|(_, p)| p.created)
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        map.remove(&oldest);
    }
}

/// Login beginnen: Authorization-URL mit state, nonce und PKCE (S256).
pub async fn begin(auth: &Auth, state: &OidcState, redirect_uri: &str) -> Result<OidcStart> {
    let cfg = auth.get_oidc_config().context("oidc_disabled")?;
    let doc = discovery(auth, state).await?;
    let state_id = random_hex(24);
    let nonce = random_hex(24);
    let verifier = random_hex(48);
    let challenge = {
        let digest = sha2::Sha256::digest(verifier.as_bytes());
        Base64UrlUnpadded::encode_string(&digest)
    };
    let binder = random_hex(24);
    {
        let now = crate::models::now_epoch();
        let mut pending = state.pending.lk();
        // Abgelaufene aufräumen (10 Minuten), Liste begrenzen
        trim_pending(&mut pending, now, MAX_PENDING);
        pending.insert(
            state_id.clone(),
            Pending {
                verifier,
                nonce: nonce.clone(),
                redirect_uri: redirect_uri.to_string(),
                binder: binder.clone(),
                created: now,
            },
        );
    }
    let url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
        doc.authorization_endpoint,
        urlenc(&cfg.client_id),
        urlenc(redirect_uri),
        urlenc(&cfg.scopes),
        state_id,
        nonce,
        challenge
    );
    Ok(OidcStart {
        url,
        cookie_name: binder_cookie_name(&state_id),
        cookie_value: binder,
    })
}

/// Callback: Code einlösen, ID-Token validieren, Benutzer + Gruppen extrahieren.
/// Ergebnis eines erfolgreichen OIDC-Logins.
#[derive(Debug)]
pub struct OidcIdentity {
    /// Vorschlag für den lokalen Benutzernamen (nur Anzeige/Neuanlage)
    pub username: String,
    /// Feste Identität "<issuer>|<sub>" für die Kontozuordnung
    pub subject: String,
    pub groups: Vec<String>,
}

pub async fn finish(
    auth: &Auth,
    state: &OidcState,
    code: &str,
    state_id: &str,
    binder: Option<&str>,
) -> Result<OidcIdentity> {
    let cfg = auth.get_oidc_config().context("oidc_disabled")?;
    let Pending {
        verifier,
        nonce: expected_nonce,
        redirect_uri,
        binder: expected_binder,
        created,
    } = state
        .pending
        .lk()
        .remove(state_id)
        .context("Ungültiger oder abgelaufener state")?;
    if crate::models::now_epoch() - created > PENDING_SECS {
        bail!("Login-State abgelaufen");
    }
    // Die Rückkehr muss im selben Browser ankommen, der die Anmeldung begonnen hat.
    // Sonst könnte jemand einem Opfer einen Link mit dem EIGENEN Anmeldecode schicken
    // und es so unbemerkt in sein Konto einloggen (Login-CSRF).
    let same_browser = binder.is_some_and(|b| {
        b.len() == expected_binder.len()
            && b.bytes()
                .zip(expected_binder.bytes())
                .fold(0u8, |acc, (x, y)| acc | (x ^ y))
                == 0
    });
    if !same_browser {
        bail!("Anmeldung wurde in einem anderen Browser begonnen (Bindungs-Cookie fehlt)");
    }
    let doc = discovery(auth, state).await?;
    let mut form = vec![
        ("grant_type", "authorization_code".to_string()),
        ("code", code.to_string()),
        ("redirect_uri", redirect_uri),
        ("client_id", cfg.client_id.clone()),
        ("code_verifier", verifier),
    ];
    if let Some(secret) = &cfg.client_secret {
        form.push(("client_secret", secret.clone()));
    }
    let resp = client()
        .post(&doc.token_endpoint)
        .form(&form)
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        bail!("Token-Endpunkt: HTTP {status}: {text}");
    }
    let tokens: TokenResponse = resp.json().await?;
    let header = decode_header(&tokens.id_token)?;
    let mut keys = jwks(auth, state, false).await?;
    if let Some(kid) = header.kid.as_deref() {
        if keys.find(kid).is_none() {
            // Der IdP hat seine Schlüssel getauscht: einmal frisch laden
            keys = jwks(auth, state, true).await?;
        }
    }
    let jwk = match header.kid.as_deref() {
        Some(kid) => keys
            .find(kid)
            .context("Passender JWKS-Schlüssel nicht gefunden")?,
        None => keys.keys.first().context("JWKS leer")?,
    };
    let alg = match header.alg {
        Algorithm::RS256 => Algorithm::RS256,
        Algorithm::RS384 => Algorithm::RS384,
        Algorithm::RS512 => Algorithm::RS512,
        Algorithm::ES256 => Algorithm::ES256,
        Algorithm::ES384 => Algorithm::ES384,
        other => bail!("Nicht unterstützter Signaturalgorithmus: {other:?}"),
    };
    let mut validation = Validation::new(alg);
    // Manche IdPs nennen sich mit, manche ohne abschließenden Schrägstrich
    let issuer = issuer_base(&cfg.issuer);
    validation.set_issuer(&[issuer.clone(), format!("{issuer}/")]);
    validation.set_audience(std::slice::from_ref(&cfg.client_id));
    let key = DecodingKey::from_jwk(jwk)?;
    let data = decode::<IdpClaims>(&tokens.id_token, &key, &validation)?;
    let claims = data.claims;
    if claims.nonce.as_deref() != Some(expected_nonce.as_str()) {
        tracing::debug!(
            "OIDC nonce mismatch: erwartet={expected_nonce:?}, erhalten={:?}",
            claims.nonce
        );
        bail!("Nonce stimmt nicht überein");
    }
    // Zuordnung nur über iss+sub (unveränderlich pro IdP-Konto). Der Name ist
    // nur ein Vorschlag für neue Konten; der frei änderbare Anzeigename (`name`)
    // wird nie genutzt, E-Mail nur mit email_verified.
    let sub = claims
        .sub
        .filter(|s| !s.trim().is_empty())
        .context("ID-Token ohne sub")?;
    let subject = format!("{issuer}|{sub}");
    let username = pick_username(
        claims.preferred_username,
        claims.email,
        &claims.email_verified,
        &sub,
    );
    let groups = claim_groups(&claims.extra, &cfg.group_claim);
    Ok(OidcIdentity {
        username,
        subject,
        groups,
    })
}

/// Benutzername-Vorschlag: preferred_username, sonst verifizierte E-Mail, sonst sub.
fn pick_username(
    preferred: Option<String>,
    email: Option<String>,
    email_verified: &serde_json::Value,
    sub: &str,
) -> String {
    let verified = match email_verified {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::String(s) => s.eq_ignore_ascii_case("true"),
        _ => false,
    };
    preferred
        .filter(|s| !s.trim().is_empty())
        .or(email.filter(|e| verified && !e.trim().is_empty()))
        .unwrap_or_else(|| sub.to_string())
}

fn urlenc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "%20".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// sha2-Import für PKCE (S256)
use sha2::Digest;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_ignores_unverified_email_and_name() {
        let v = serde_json::Value::Null;
        assert_eq!(pick_username(None, Some("a@b.de".into()), &v, "s1"), "s1");
        let t = serde_json::Value::Bool(true);
        assert_eq!(
            pick_username(None, Some("a@b.de".into()), &t, "s1"),
            "a@b.de"
        );
        let ts = serde_json::Value::String("true".into());
        assert_eq!(
            pick_username(None, Some("a@b.de".into()), &ts, "s1"),
            "a@b.de"
        );
        assert_eq!(
            pick_username(Some("anna".into()), Some("a@b.de".into()), &t, "s1"),
            "anna"
        );
        assert_eq!(pick_username(Some(" ".into()), None, &t, "s1"), "s1");
    }

    #[test]
    fn groups_come_from_configured_claim() {
        let claims: IdpClaims = serde_json::from_value(serde_json::json!({
            "sub": "s1",
            "groups": ["standard"],
            "roles": ["av-admins", "", 7],
            "realm_access": {"roles": ["netz", "licht"]},
            "https://firma.de/groups": "a, b c",
        }))
        .unwrap();
        assert_eq!(claim_groups(&claims.extra, "groups"), ["standard"]);
        assert_eq!(claim_groups(&claims.extra, ""), ["standard"]);
        assert_eq!(claim_groups(&claims.extra, "roles"), ["av-admins"]);
        assert_eq!(
            claim_groups(&claims.extra, "realm_access.roles"),
            ["netz", "licht"]
        );
        assert_eq!(
            claim_groups(&claims.extra, "https://firma.de/groups"),
            ["a", "b", "c"]
        );
        assert!(claim_groups(&claims.extra, "gibt.es.nicht").is_empty());
        assert!(claim_groups(&claims.extra, "sub.x").is_empty());
    }

    #[test]
    fn pending_list_is_capped_and_drops_oldest() {
        let mut map = HashMap::new();
        let now = 10_000;
        for i in 0..5 {
            map.insert(
                format!("s{i}"),
                Pending {
                    verifier: String::new(),
                    nonce: String::new(),
                    redirect_uri: String::new(),
                    binder: String::new(),
                    created: now - 100 + i,
                },
            );
        }
        map.get_mut("s4").unwrap().created = now - PENDING_SECS - 1; // abgelaufen
        trim_pending(&mut map, now, 3);
        // s4 abgelaufen, danach die ältesten (s0, s1) entfernt: Platz für einen neuen
        assert_eq!(map.len(), 2);
        assert!(map.contains_key("s2") && map.contains_key("s3"));
    }

    #[test]
    fn cache_reset_and_cookie_name() {
        let st = OidcState::default();
        st.pending.lk().insert(
            "x".into(),
            Pending {
                verifier: String::new(),
                nonce: String::new(),
                redirect_uri: String::new(),
                binder: String::new(),
                created: 0,
            },
        );
        st.reset();
        assert!(st.pending.lk().is_empty());
        assert_eq!(
            issuer_base(" https://idp.test/realm/ "),
            "https://idp.test/realm"
        );
        assert_eq!(binder_cookie_name("ab12;=cd"), "avp_oidc_ab12cd");
    }
}
