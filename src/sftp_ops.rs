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
        let sess = open_session(&conn, &data_dir)?;
        let sftp = sess.sftp()?;
        // Home-Verzeichnis auflösen, wenn kein Pfad angegeben
        let path = if path.is_empty() {
            "/".to_string()
        } else {
            path
        };
        let real = sftp
            .realpath(PathBuf::from(&path).as_path())
            .unwrap_or(PathBuf::from(&path));
        let list = sftp.readdir(&real)?;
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
    let (data, fname) = tokio::task::spawn_blocking(move || {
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
        // Der Server kann bei der Größe lügen: höchstens MAX_TRANSFER lesen (N9)
        let mut buf = Vec::new();
        f.take(MAX_TRANSFER + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > MAX_TRANSFER {
            anyhow::bail!("Datei zu groß (max. 512 MB)");
        }
        let fname = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "download".to_string());
        Ok::<_, anyhow::Error>((buf, fname))
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;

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
    Ok((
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
        .into_response())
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
    let writer = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let sess = open_session(&conn, &data_dir)?;
        let sftp = sess.sftp()?;
        let mut f = sftp.create(PathBuf::from(&path).as_path())?;
        while let Some(chunk) = rx.blocking_recv() {
            f.write_all(&chunk)?;
        }
        Ok(())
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
        let sess = open_session(&conn, &data_dir)?;
        let sftp = sess.sftp()?;
        sftp.mkdir(PathBuf::from(&body.path).as_path(), 0o755)?;
        Ok(())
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
        let sess = open_session(&conn, &data_dir)?;
        let sftp = sess.sftp()?;
        sftp.rename(
            PathBuf::from(&body.from).as_path(),
            PathBuf::from(&body.to).as_path(),
            None,
        )?;
        Ok(())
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
        let sess = open_session(&conn, &data_dir)?;
        let sftp = sess.sftp()?;
        let p = PathBuf::from(&path);
        if is_dir {
            sftp.rmdir(p.as_path())?;
        } else {
            sftp.unlink(p.as_path())?;
        }
        Ok(())
    })
    .await
    .map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    Ok(Json(serde_json::json!({"ok": true})))
}
