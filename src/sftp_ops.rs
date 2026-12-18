use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path as AxPath, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::api::ApiError;
use crate::models::Connection;
use crate::ssh_client::open_session;
use crate::state::AppState;

const MAX_TRANSFER: u64 = 512 * 1024 * 1024; // 512 MB

// ---------------------------------------------------------------------------
// Kurzlebiger Vorrat an SFTP-Sitzungen: Liste, Umbenennen, Löschen und Ordner
// anlegen folgen im Dateibrowser dicht aufeinander. Ohne Vorrat wäre jede
// Aktion eine eigene SSH-Anmeldung am Gerät.
// ---------------------------------------------------------------------------

/// So lange bleibt eine unbenutzte Sitzung für die nächste Aktion offen.
const POOL_IDLE: std::time::Duration = std::time::Duration::from_secs(45);
/// Höchstzahl vorgehaltener Sitzungen (über alle Verbindungen).
const POOL_MAX: usize = 16;

struct Pooled {
    key: [u8; 32],
    // Reihenfolge: erst der SFTP-Kanal, dann die Sitzung schließen
    sftp: ssh2::Sftp,
    _sess: ssh2::Session,
    idle_since: std::time::Instant,
}

static POOL: std::sync::Mutex<Vec<Pooled>> = std::sync::Mutex::new(Vec::new());

fn pool_lock() -> std::sync::MutexGuard<'static, Vec<Pooled>> {
    POOL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Schlüssel über alle Verbindungsdaten: geänderte Zugangsdaten, anderer
/// Benutzer oder andere Bastion ergeben eine andere Sitzung.
fn pool_key(conn: &Connection) -> [u8; 32] {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(serde_json::to_vec(conn).unwrap_or_default());
    h.update(conn.password.as_deref().unwrap_or("").as_bytes());
    h.update([0u8]);
    h.update(conn.key_passphrase.as_deref().unwrap_or("").as_bytes());
    h.finalize().into()
}

fn pool_take(key: &[u8; 32]) -> Option<Pooled> {
    let mut pool = pool_lock();
    pool.retain(|p| p.idle_since.elapsed() < POOL_IDLE);
    let i = pool.iter().position(|p| &p.key == key)?;
    Some(pool.swap_remove(i))
}

fn pool_put(mut p: Pooled) {
    static REAPER: std::sync::Once = std::sync::Once::new();
    REAPER.call_once(|| {
        // Räumt abgelaufene Sitzungen auch dann ab, wenn niemand mehr SFTP nutzt
        std::thread::spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(10));
            let expired: Vec<Pooled> = {
                let mut pool = pool_lock();
                let (keep, old) = std::mem::take(&mut *pool)
                    .into_iter()
                    .partition(|p| p.idle_since.elapsed() < POOL_IDLE);
                *pool = keep;
                old
            };
            drop(expired); // Abmelden außerhalb der Sperre
        });
    });
    p.idle_since = std::time::Instant::now();
    let dropped = {
        let mut pool = pool_lock();
        let oldest = if pool.len() >= POOL_MAX {
            Some(pool.remove(0))
        } else {
            None
        };
        pool.push(p);
        oldest
    };
    drop(dropped);
}

/// true = der Server hat die Aktion abgelehnt (z. B. keine Rechte, Datei fehlt);
/// die Sitzung selbst ist in Ordnung. false = Transportfehler.
fn is_sftp_status(e: &ssh2::Error) -> bool {
    matches!(e.code(), ssh2::ErrorCode::SFTP(_))
}

/// Führt `f` auf einer SFTP-Sitzung aus: bevorzugt auf einer vorgehaltenen;
/// ist die inzwischen tot, einmal mit frischer Anmeldung.
fn with_sftp<T>(
    conn: &Connection,
    data_dir: &std::path::Path,
    f: impl Fn(&ssh2::Sftp) -> Result<T, ssh2::Error>,
) -> anyhow::Result<T> {
    let key = pool_key(conn);
    if let Some(p) = pool_take(&key) {
        match f(&p.sftp) {
            Ok(v) => {
                pool_put(p);
                return Ok(v);
            }
            Err(e) if is_sftp_status(&e) => {
                pool_put(p);
                return Err(e.into());
            }
            Err(_) => {} // Sitzung tot: verwerfen, neu anmelden
        }
    }
    let sess = open_session(conn, data_dir)?;
    let sftp = sess.sftp()?;
    let r = f(&sftp);
    if r.as_ref().map_or_else(is_sftp_status, |_| true) {
        pool_put(Pooled {
            key,
            sftp,
            _sess: sess,
            idle_since: std::time::Instant::now(),
        });
    }
    Ok(r?)
}

#[derive(Deserialize)]
pub struct PathQuery {
    pub path: Option<String>,
    /// "1"/"true" = Verzeichnis
    pub dir: Option<String>,
}

#[derive(Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub mtime: Option<u64>,
    pub permissions: Option<u32>,
}

fn get_conn(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    id: &str,
) -> Result<Connection, ApiError> {
    let conn = crate::api::visible_conn_for_use(state, headers, id)?;
    if conn.protocol != crate::models::Protocol::Ssh {
        return Err(ApiError::bad_request(
            "SFTP ist nur für SSH-Verbindungen verfügbar",
        ));
    }
    Ok(conn)
}

fn parent_path(path: &str) -> String {
    let p = path.trim_end_matches('/');
    match p.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => p[..i].to_string(),
        None => "/".to_string(),
    }
}

pub async fn sftp_list(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Query(q): Query<PathQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = get_conn(&state, &headers, &id)?;
    let data_dir = state.data_dir.clone();
    let path = q.path.unwrap_or_else(|| "/".to_string());
    let (entries, resolved) = tokio::task::spawn_blocking(move || {
        // Home-Verzeichnis auflösen, wenn kein Pfad angegeben
        let path = if path.is_empty() {
            "/".to_string()
        } else {
            path
        };
        let (real, list) = with_sftp(&conn, &data_dir, |sftp| {
            let real = sftp
                .realpath(PathBuf::from(&path).as_path())
                .unwrap_or(PathBuf::from(&path));
            let list = sftp.readdir(&real)?;
            Ok((real, list))
        })?;
        let mut entries: Vec<FileEntry> = list
            .into_iter()
            .filter_map(|(p, stat)| {
                let name = p.file_name()?.to_string_lossy().to_string();
                if name == "." || name == ".." {
                    return None;
                }
                Some(FileEntry {
                    name,
                    path: p.to_string_lossy().to_string(),
                    is_dir: stat.is_dir(),
                    size: stat.size,
                    mtime: stat.mtime,
                    permissions: stat.perm,
                })
            })
            .collect();
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok::<_, anyhow::Error>((entries, real.to_string_lossy().to_string()))
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    Ok(Json(serde_json::json!({
        "path": resolved,
        "parent": parent_path(&resolved),
        "entries": entries,
    })))
}

pub async fn sftp_download(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Query(q): Query<PathQuery>,
) -> Result<Response, ApiError> {
    let conn = get_conn(&state, &headers, &id)?;
    let data_dir = state.data_dir.clone();
    let path = q.path.ok_or_else(|| ApiError::bad_request("path fehlt"))?;
    // Datei stückweise vom Gerät zum Browser durchreichen (nicht bis 512 MB im
    // Arbeitsspeicher sammeln). Ein Thread liest per SFTP und füllt einen
    // kleinen Kanal; ist der Browser langsam, wartet das Lesen.
    type Opened = anyhow::Result<(String, Option<u64>)>;
    let (meta_tx, meta_rx) = tokio::sync::oneshot::channel::<Opened>();
    let (tx, rx) = tokio::sync::mpsc::channel::<std::io::Result<Bytes>>(8);
    tokio::task::spawn_blocking(move || {
        let opened = (|| {
            let sess = open_session(&conn, &data_dir)?;
            let sftp = sess.sftp()?;
            let p = PathBuf::from(&path);
            let stat = sftp.stat(&p)?;
            if stat.is_dir() {
                anyhow::bail!("Verzeichnisse können nicht heruntergeladen werden");
            }
            if stat.size.unwrap_or(0) > MAX_TRANSFER {
                anyhow::bail!("Datei zu groß (max. 512 MB)");
            }
            let f = sftp.open(&p)?;
            let fname = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "download".to_string());
            Ok::<_, anyhow::Error>((sess, sftp, f, fname, stat.size))
        })();
        let (_sess, _sftp, mut f, size) = match opened {
            Ok((sess, sftp, f, fname, size)) => {
                if meta_tx.send(Ok((fname, size))).is_err() {
                    return;
                }
                (sess, sftp, f, size)
            }
            Err(e) => {
                let _ = meta_tx.send(Err(e));
                return;
            }
        };
        // Der Server kann bei der Größe lügen: nie mehr als angekündigt und
        // nie mehr als MAX_TRANSFER senden (N9)
        let mut left = size.unwrap_or(MAX_TRANSFER).min(MAX_TRANSFER);
        let mut buf = vec![0u8; 64 * 1024];
        while left > 0 {
            let want = buf.len().min(left as usize);
            match f.read(&mut buf[..want]) {
                Ok(0) => break,
                Ok(n) => {
                    left -= n as u64;
                    if tx
                        .blocking_send(Ok(Bytes::copy_from_slice(&buf[..n])))
                        .is_err()
                    {
                        return; // Browser hat abgebrochen
                    }
                }
                Err(e) => {
                    let _ = tx.blocking_send(Err(e));
                    return;
                }
            }
        }
        if size.is_none() && left == 0 {
            let _ = tx.blocking_send(Err(std::io::Error::other("Datei zu groß (max. 512 MB)")));
        }
    });
    let (fname, size) = meta_rx
        .await
        .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    let data = axum::body::Body::from_stream(stream);

    let ascii_fallback: String = fname
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._- ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = fname
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"._- ".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let cd = format!("attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{encoded}");
    let mut resp = (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&cd).unwrap_or(HeaderValue::from_static("attachment")),
            ),
        ],
        data,
    )
        .into_response();
    if let Some(n) = size {
        resp.headers_mut()
            .insert(header::CONTENT_LENGTH, HeaderValue::from(n));
    }
    Ok(resp)
}

pub async fn sftp_upload(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Query(q): Query<PathQuery>,
    body: axum::body::Body,
) -> Result<Json<serde_json::Value>, ApiError> {
    use futures_util::StreamExt;
    let conn = get_conn(&state, &headers, &id)?;
    let data_dir = state.data_dir.clone();
    let path = q.path.ok_or_else(|| ApiError::bad_request("path fehlt"))?;
    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
    {
        if len > MAX_TRANSFER {
            return Err(ApiError::bad_request("Datei zu groß (max. 512 MB)"));
        }
    }
    // Inhalt stückweise an den SFTP-Thread weiterreichen (nicht bis 512 MB im Speicher puffern)
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Bytes>(8);
    let aborted = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let aborted_w = aborted.clone();
    let writer = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let sess = open_session(&conn, &data_dir)?;
        let sftp = sess.sftp()?;
        let target = PathBuf::from(&path);
        let mut f = sftp.create(target.as_path())?;
        let mut result = Ok(());
        while let Some(chunk) = rx.blocking_recv() {
            if let Err(e) = f.write_all(&chunk) {
                result = Err(e.into());
                break;
            }
        }
        // Abgebrochen (Browser weg, zu groß) oder Schreibfehler: die halbe
        // Datei am Ziel wieder entfernen, statt sie liegen zu lassen.
        if result.is_err() || aborted_w.load(std::sync::atomic::Ordering::SeqCst) {
            drop(f);
            let _ = sftp.unlink(target.as_path());
        }
        result
    });
    let mut size: u64 = 0;
    let mut stream = body.into_data_stream();
    let mut fail: Option<ApiError> = None;
    while let Some(chunk) = stream.next().await {
        let chunk = match chunk {
            Ok(c) => c,
            Err(e) => {
                fail = Some(ApiError::bad_request(format!("Upload abgebrochen: {e}")));
                break;
            }
        };
        size += chunk.len() as u64;
        if size > MAX_TRANSFER {
            fail = Some(ApiError::bad_request("Datei zu groß (max. 512 MB)"));
            break;
        }
        if tx.send(chunk).await.is_err() {
            break; // SFTP-Seite beendet (Fehler kommt unten)
        }
    }
    if fail.is_some() {
        aborted.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    drop(tx);
    let res = writer
        .await
        .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))?;
    if let Some(e) = fail {
        return Err(e);
    }
    res?;
    Ok(Json(serde_json::json!({"ok": true, "size": size})))
}

#[derive(Deserialize)]
pub struct MkdirBody {
    pub path: String,
}

pub async fn sftp_mkdir(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<MkdirBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = get_conn(&state, &headers, &id)?;
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        with_sftp(&conn, &data_dir, |sftp| {
            sftp.mkdir(PathBuf::from(&body.path).as_path(), 0o755)
        })
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct RenameBody {
    pub from: String,
    pub to: String,
}

pub async fn sftp_rename(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Json(body): Json<RenameBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = get_conn(&state, &headers, &id)?;
    let data_dir = state.data_dir.clone();
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        with_sftp(&conn, &data_dir, |sftp| {
            sftp.rename(
                PathBuf::from(&body.from).as_path(),
                PathBuf::from(&body.to).as_path(),
                None,
            )
        })
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    Ok(Json(serde_json::json!({"ok": true})))
}

pub async fn sftp_delete(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Query(q): Query<PathQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = get_conn(&state, &headers, &id)?;
    let data_dir = state.data_dir.clone();
    let path = q.path.ok_or_else(|| ApiError::bad_request("path fehlt"))?;
    let is_dir = q
        .dir
        .as_deref()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let p = PathBuf::from(&path);
        with_sftp(&conn, &data_dir, |sftp| {
            if is_dir {
                sftp.rmdir(p.as_path())
            } else {
                sftp.unlink(p.as_path())
            }
        })
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    Ok(Json(serde_json::json!({"ok": true})))
}
