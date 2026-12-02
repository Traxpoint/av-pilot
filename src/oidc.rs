//! OpenID-Connect-Login (Authorization Code Flow mit PKCE).
//!
//! Ablauf: /api/auth/oidc/login → Redirect zum IdP → Callback tauscht Code
//! gegen Tokens, validiert das ID-Token (Signatur via JWKS, iss, aud, exp,
//! nonce) und provisioniert den Benutzer. Discovery-Dokument und JWKS werden
//! für 60 Minuten gecacht.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use base64ct::{Base64UrlUnpadded, Encoding};
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;

use crate::auth::Auth;

const CACHE_SECS: i64 = 3600;

#[derive(Debug, Default)]
pub struct OidcState {
    /// state -> (pkce_verifier, nonce, redirect_uri, erstellt_am)
    pending: Mutex<HashMap<String, (String, String, String, i64)>>,
    discovery: Mutex<Option<(i64, OidcDiscovery)>>,
    jwks: Mutex<Option<(i64, jsonwebtoken::jwk::JwkSet)>>,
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
    name: Option<String>,
    nonce: Option<String>,
    #[serde(default)]
    groups: serde_json::Value,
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
    if let Some((ts, doc)) = state.discovery.lock().unwrap().as_ref() {
        if crate::models::now_epoch() - ts < CACHE_SECS {
            return Ok(doc.clone());
        }
    }
    let url = format!(
        "{}/.well-known/openid-configuration",
        cfg.issuer.trim_end_matches('/')
    );
    let doc: OidcDiscovery = client().get(&url).send().await?.error_for_status()?.json().await?;
    state
        .discovery
        .lock()
        .unwrap()
        .replace((crate::models::now_epoch(), doc.clone()));
    Ok(doc)
}

async fn jwks(auth: &Auth, state: &OidcState) -> Result<jsonwebtoken::jwk::JwkSet> {
    if let Some((ts, keys)) = state.jwks.lock().unwrap().as_ref() {
        if crate::models::now_epoch() - ts < CACHE_SECS {
            return Ok(keys.clone());
        }
    }
    let doc = discovery(auth, state).await?;
    let keys: jsonwebtoken::jwk::JwkSet = client().get(&doc.jwks_uri).send().await?.error_for_status()?.json().await?;
    state.jwks.lock().unwrap().replace((crate::models::now_epoch(), keys.clone()));
    Ok(keys)
}

fn random_hex(n: usize) -> String {
    let mut bytes = vec![0u8; n];
    ssh_key::rand_core::RngCore::fill_bytes(&mut ssh_key::rand_core::OsRng, &mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Login beginnen: Authorization-URL mit state, nonce und PKCE (S256).
pub async fn begin(auth: &Auth, state: &OidcState, redirect_uri: &str) -> Result<String> {
    let cfg = auth.get_oidc_config().context("oidc_disabled")?;
    let doc = discovery(auth, state).await?;
    let state_id = random_hex(24);
    let nonce = random_hex(24);
    let verifier = random_hex(48);
    let challenge = {
        let digest = sha2::Sha256::digest(verifier.as_bytes());
        Base64UrlUnpadded::encode_string(&digest)
    };
    state.pending.lock().unwrap().insert(
        state_id.clone(),
        (verifier, nonce.clone(), redirect_uri.to_string(), crate::models::now_epoch()),
    );
    // Abgelaufene States aufräumen (10 Minuten)
    let now = crate::models::now_epoch();
    state.pending.lock().unwrap().retain(|_, (_, _, _, ts)| now - *ts < 600);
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
    Ok(url)
}

/// Callback: Code einlösen, ID-Token validieren, Benutzer + Gruppen extrahieren.
pub async fn finish(auth: &Auth, state: &OidcState, code: &str, state_id: &str) -> Result<(String, Vec<String>)> {
    let cfg = auth.get_oidc_config().context("oidc_disabled")?;
    let (verifier, expected_nonce, redirect_uri, created) = state
        .pending
        .lock()
        .unwrap()
        .remove(state_id)
        .context("Ungültiger oder abgelaufener state")?;
    if crate::models::now_epoch() - created > 600 {
        bail!("Login-State abgelaufen");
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
    let resp = client().post(&doc.token_endpoint).form(&form).send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        bail!("Token-Endpunkt: HTTP {status}: {text}");
    }
    let tokens: TokenResponse = resp.json().await?;
    let header = decode_header(&tokens.id_token)?;
    let keys = jwks(auth, state).await?;
    let jwk = match header.kid.as_deref() {
        Some(kid) => keys.find(kid).context("Passender JWKS-Schlüssel nicht gefunden")?,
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
    validation.set_issuer(&[cfg.issuer.trim_end_matches('/')]);
    validation.set_audience(&[cfg.client_id.clone()]);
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
    let username = claims
        .preferred_username
        .or(claims.email)
        .or(claims.name)
        .or(claims.sub)
        .context("Kein Benutzername im ID-Token")?;
    // Gruppen: Array oder kommagetrennter String
    let groups: Vec<String> = match &claims.groups {
        serde_json::Value::Array(arr) => arr.iter().filter_map(|g| g.as_str().map(|s| s.to_string())).collect(),
        serde_json::Value::String(s) => s.split([',', ' ']).filter(|x| !x.is_empty()).map(|x| x.to_string()).collect(),
        _ => Vec::new(),
    };
    Ok((username, groups))
}

fn urlenc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "%20".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// sha2-Import für PKCE (S256)
use sha2::Digest;
