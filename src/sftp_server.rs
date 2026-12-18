//! SFTP-Server (russh + russh-sftp) für Firmware-Distribution an AV-Geräte.
//!
//! - Auth: App-Benutzer (PBKDF2, gleiche Login-Bremse wie im Web; nicht für
//!   Konten mit TOTP oder ausstehendem Passwortwechsel) + eigene SSH-Publickeys
//! - Sichtbarkeit: nur Firmware, die der Benutzer auch in der Web-UI sieht
//! - Read-only Virtual FS über dem Firmware-Repository (Jail, kein Schreiben)
//! - Pfade: /<typ>/<version>/<datei> und /<typ>/current/<datei>
//! - Host-Key: ed25519, persistent in data/ssh_host_ed25519 (0600)

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context, Result};
use russh::server::{
    Auth, ChannelOpenHandle, Handler, Msg, Server as _, Session, VerifiedPublicKey,
};
use russh::{Channel, ChannelId};
use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, SftpHandle, Status, StatusCode,
    Version,
};
use russh_sftp::server::Handler as SftpHandler;
use tokio::sync::Mutex;

use crate::state::AppState;

/// SFTP-Handles sind seit russh-sftp 4 Bytefolgen; intern als String verwaltet.
fn handle_key(h: &SftpHandle) -> String {
    String::from_utf8_lossy(h.as_bytes()).into_owned()
}

/// Größte auslieferbare Datei: dieselbe Grenze wie beim Hochladen in die
/// Firmware-Ablage (gelesen wird blockweise, nicht am Stück).
const MAX_FILE_BYTES: u64 = crate::FIRMWARE_MAX_BYTES;
/// Höchstens so viele offene Handles pro SFTP-Sitzung (Audit N9).
const MAX_HANDLES: usize = 32;
/// Größter Block pro READ-Anfrage (Clients fragen üblich 32–256 KiB an).
const MAX_READ_CHUNK: u32 = 256 * 1024;

// ---------------------------------------------------------------------------
// Host-Key
// ---------------------------------------------------------------------------

fn host_key(state: &AppState) -> Result<russh::keys::PrivateKey> {
    let path = state.data_dir.join("ssh_host_ed25519");
    if path.exists() {
        let text = std::fs::read_to_string(&path)?;
        return russh::keys::PrivateKey::from_openssh(&text).context("Host-Key lesen");
    }
    let mut rng = crate::rng::crypto_rng();
    let key = ssh_key::PrivateKey::random(&mut rng, ssh_key::Algorithm::Ed25519)?;
    let text = key.to_openssh(ssh_key::LineEnding::LF)?;
    crate::fsutil::atomic_write(&path, text.as_bytes())?;
    russh::keys::PrivateKey::from_openssh(text.as_str()).context("Host-Key erzeugen")
}

// ---------------------------------------------------------------------------
// Server + SSH-Handler (Auth, Channel, Subsystem)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SshServer {
    state: Arc<AppState>,
}

impl russh::server::Server for SshServer {
    type Handler = SshSession;

    fn new_client(&mut self, peer: Option<SocketAddr>) -> Self::Handler {
        SshSession::new(self.state.clone(), peer)
    }
}

struct SshSession {
    state: Arc<AppState>,
    clients: Arc<Mutex<HashMap<ChannelId, Channel<Msg>>>>,
    username: Option<String>,
    peer_ip: String,
}

impl SshSession {
    fn new(state: Arc<AppState>, peer: Option<SocketAddr>) -> Self {
        Self {
            state,
            clients: Arc::new(Mutex::new(HashMap::new())),
            username: None,
            peer_ip: peer
                .map(|p| p.ip().to_canonical().to_string())
                .unwrap_or_else(|| "-".to_string()),
        }
    }
}

impl Handler for SshSession {
    type Error = anyhow::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        match self
            .state
            .auth
            .verify_sftp_password(user, password, &self.peer_ip)
        {
            Ok(name) => {
                crate::audit::log(
                    &self.state.data_dir,
                    &name,
                    "sftp.login.ok",
                    "Passwort",
                    Some(&self.peer_ip),
                );
                self.username = Some(name);
                Ok(Auth::Accept)
            }
            Err(e) => {
                crate::audit::log(
                    &self.state.data_dir,
                    user,
                    "sftp.login.fail",
                    e,
                    Some(&self.peer_ip),
                );
                Ok(Auth::reject())
            }
        }
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        verified: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        // Seit russh 0.65 erst nach geprüfter Signatur aufgerufen
        // Nur Schlüssel, die diesem Benutzer gehören (Legacy-Schlüssel ohne
        // Besitzer gelten für niemanden).
        let presented = verified.public_key.to_openssh().unwrap_or_default();
        let Some(access) = self.state.auth.user_access(user) else {
            return Ok(Auth::reject());
        };
        let name = access.username.clone().unwrap_or_default();
        let key_ok = {
            let store = self.state.store.rd();
            store.keys.iter().any(|k| {
                k.public_key.trim() == presented.trim()
                    && k.owner
                        .as_deref()
                        .map(|o| o.eq_ignore_ascii_case(&name))
                        .unwrap_or(false)
            })
        };
        if key_ok {
            crate::audit::log(
                &self.state.data_dir,
                &name,
                "sftp.login.ok",
                "Schlüssel",
                Some(&self.peer_ip),
            );
            self.username = Some(name);
            return Ok(Auth::Accept);
        }
        Ok(Auth::reject())
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.clients.lock().await.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.close(channel)?;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel_id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if name == "sftp" {
            let Some(channel) = self.clients.lock().await.remove(&channel_id) else {
                session.channel_failure(channel_id)?;
                return Ok(());
            };
            let vfs = Vfs::new(
                self.state.clone(),
                self.username.clone().unwrap_or_default(),
                self.peer_ip.clone(),
            );
            session.channel_success(channel_id)?;
            russh_sftp::server::run(channel.into_stream(), vfs).await;
        } else {
            session.channel_failure(channel_id)?;
        }
        Ok(())
    }
}

/// Server-Konfiguration mit dem persistenten Host-Key.
pub fn config(state: &AppState) -> Result<Arc<russh::server::Config>> {
    Ok(Arc::new(russh::server::Config {
        keys: vec![host_key(state)?],
        ..Default::default()
    }))
}

/// SFTP-Server auf einem bereits gebundenen Listener betreiben (Task); läuft, bis
/// der Task abgebrochen wird (Dienst in der Firmware-Ablage ausgeschaltet, siehe
/// `fwsvc`). Bestehende Sitzungen laufen in eigenen Tasks zu Ende.
pub async fn run(
    state: Arc<AppState>,
    listener: tokio::net::TcpListener,
    config: Arc<russh::server::Config>,
) -> Result<()> {
    if let Ok(addr) = listener.local_addr() {
        tracing::info!("SFTP-Server (read-only, Firmware) läuft auf {addr}");
    }
    SshServer { state }
        .run_on_socket(config, &listener)
        .await
        .context("SFTP-Server")
}

// ---------------------------------------------------------------------------
// Read-only Virtual FS (Firmware-Repository)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct DirEntry {
    name: String,
    attrs: FileAttributes,
}

struct Vfs {
    state: Arc<AppState>,
    username: String,
    /// Adresse des Geräts (Zuordnung zu Firmware-Installationen)
    peer_ip: String,
    /// Offene Dateien: (Datei, Größe). Gelesen wird blockweise direkt aus der
    /// Datei – nie die ganze Firmware in den RAM (Audit N9).
    files: HashMap<String, (std::fs::File, u64)>,
    dirs: HashMap<String, (Vec<DirEntry>, usize)>,
    next_handle: u64,
}

impl Vfs {
    fn new(state: Arc<AppState>, username: String, peer_ip: String) -> Self {
        Self {
            state,
            username,
            peer_ip,
            files: HashMap::new(),
            dirs: HashMap::new(),
            next_handle: 1,
        }
    }

    /// Grenze für gleichzeitig offene Handles pro Sitzung (Datei + Verzeichnis).
    fn handle_available(&self) -> bool {
        self.files.len() + self.dirs.len() < MAX_HANDLES
    }

    fn handle(&mut self) -> String {
        let h = format!("h{}", self.next_handle);
        self.next_handle += 1;
        h
    }

    fn file_attrs(size: u64) -> FileAttributes {
        FileAttributes {
            size: Some(size),
            // S_IFREG (0o100000) + Leserechte
            permissions: Some(0o100000 | 0o444),
            ..Default::default()
        }
    }

    fn dir_attrs() -> FileAttributes {
        FileAttributes {
            size: Some(0),
            // S_IFDIR (0o40000) + Lese-/Traverse-Rechte
            permissions: Some(0o40000 | 0o555),
            ..Default::default()
        }
    }

    /// Pfad normalisieren: "." und leere Segmente entfernen, ".." kollabieren
    /// (niemals über die Wurzel hinaus).
    fn normalize(path: &str) -> String {
        let mut out: Vec<&str> = Vec::new();
        for seg in path.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    out.pop();
                }
                s => out.push(s),
            }
        }
        out.join("/")
    }

    /// Firmware-Einträge, die der Benutzer sehen darf (wie in der Web-UI:
    /// Admin alles, sonst ohne Einschränkung oder mit passender Gruppe).
    fn visible(&self) -> Vec<crate::models::FirmwareFile> {
        let Some(au) = self.state.auth.user_access(&self.username) else {
            return Vec::new();
        };
        let store = self.state.store.rd();
        store
            .firmware
            .iter()
            .filter(|f| crate::api::firmware_visible(&au, f))
            .cloned()
            .collect()
    }

    /// Verzeichnisinhalt: / = Gerätetypen, /<typ> = Versionen + current,
    /// /<typ>/<version> = Dateien.
    fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>, StatusCode> {
        let firmware = self.visible();
        let path = Self::normalize(path);
        if path.is_empty() {
            let mut types: Vec<String> = firmware.iter().map(|f| f.device_type.clone()).collect();
            types.sort();
            types.dedup();
            return Ok(types
                .into_iter()
                .map(|name| DirEntry {
                    name,
                    attrs: Self::dir_attrs(),
                })
                .collect());
        }
        let parts: Vec<&str> = path.split('/').collect();
        match parts.len() {
            1 => {
                let typ = parts[0];
                let mut versions: Vec<String> = firmware
                    .iter()
                    .filter(|f| f.device_type == typ)
                    .map(|f| f.version.clone())
                    .collect();
                if firmware
                    .iter()
                    .any(|f| f.device_type == typ && f.is_current)
                {
                    versions.push("current".to_string());
                }
                versions.sort();
                versions.dedup();
                if versions.is_empty() {
                    return Err(StatusCode::NoSuchFile);
                }
                Ok(versions
                    .into_iter()
                    .map(|name| DirEntry {
                        name,
                        attrs: Self::dir_attrs(),
                    })
                    .collect())
            }
            2 => {
                let (typ, version) = (parts[0], parts[1]);
                let files: Vec<DirEntry> = firmware
                    .iter()
                    .filter(|f| {
                        f.device_type == typ
                            && (f.version == version || (version == "current" && f.is_current))
                    })
                    .map(|f| DirEntry {
                        name: f.filename.clone(),
                        attrs: Self::file_attrs(f.size),
                    })
                    .collect();
                if files.is_empty() {
                    return Err(StatusCode::NoSuchFile);
                }
                Ok(files)
            }
            _ => Err(StatusCode::NoSuchFile),
        }
    }

    fn resolve(&self, path: &str) -> Result<(std::fs::File, u64, String), StatusCode> {
        let clean = path.trim_start_matches('/');
        let (rec, fs_path) =
            crate::tftp::resolve_firmware(&self.state, clean).ok_or(StatusCode::NoSuchFile)?;
        if !self.visible().iter().any(|f| f.id == rec.id) {
            return Err(StatusCode::NoSuchFile);
        }
        let file = std::fs::File::open(&fs_path).map_err(|_| StatusCode::Failure)?;
        let size = file.metadata().map_err(|_| StatusCode::Failure)?.len();
        if size > MAX_FILE_BYTES {
            tracing::warn!(
                "SFTP-Server: {} ist mit {size} Bytes größer als die Grenze von {MAX_FILE_BYTES} Bytes – wird nicht ausgeliefert",
                rec.filename
            );
            return Err(StatusCode::Failure);
        }
        Ok((
            file,
            size,
            format!("{}/{}: {}", rec.device_type, rec.version, rec.filename),
        ))
    }
}

impl SftpHandler for Vfs {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, Self::Error> {
        Ok(Version::new())
    }

    async fn close(&mut self, _id: u32, handle: SftpHandle) -> Result<Status, Self::Error> {
        let handle = handle_key(&handle);
        self.files.remove(&handle);
        self.dirs.remove(&handle);
        Ok(Status {
            id: _id,
            status_code: StatusCode::Ok,
            error_message: "Ok".to_string(),
            language_tag: "en-US".to_string(),
        })
    }

    async fn open(
        &mut self,
        id: u32,
        filename: String,
        _pflags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, Self::Error> {
        if !self.handle_available() {
            return Err(StatusCode::Failure);
        }
        let (file, size, audit_path) = self.resolve(&filename)?;
        if let (Ok(ip), Some((rec, _))) = (
            self.peer_ip.parse::<std::net::IpAddr>(),
            crate::tftp::resolve_firmware(&self.state, filename.trim_start_matches('/')),
        ) {
            crate::fwjobs::note_download(ip, &rec, "SFTP", "start");
        }
        crate::audit::log(
            &self.state.data_dir,
            &self.username,
            "sftp.download",
            &audit_path,
            None,
        );
        let handle = self.handle();
        self.files.insert(handle.clone(), (file, size));
        Ok(Handle {
            id,
            handle: handle.into(),
        })
    }

    async fn read(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        len: u32,
    ) -> Result<Data, Self::Error> {
        let handle = handle_key(&handle);
        let (file, size) = self.files.get_mut(&handle).ok_or(StatusCode::NoSuchFile)?;
        // Dateiende: mit Eof-Status antworten (nicht mit leerem DATA-Paket)
        if offset >= *size {
            return Err(StatusCode::Eof);
        }
        let want = (len.min(MAX_READ_CHUNK) as u64).min(*size - offset) as usize;
        let mut buf = vec![0u8; want];
        use std::io::{Read, Seek, SeekFrom};
        file.seek(SeekFrom::Start(offset))
            .map_err(|_| StatusCode::Failure)?;
        let mut got = 0;
        while got < want {
            match file.read(&mut buf[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(_) => return Err(StatusCode::Failure),
            }
        }
        if got == 0 {
            return Err(StatusCode::Eof);
        }
        buf.truncate(got);
        Ok(Data { id, data: buf })
    }

    async fn fstat(&mut self, id: u32, handle: SftpHandle) -> Result<Attrs, Self::Error> {
        let handle = handle_key(&handle);
        let (_, size) = self.files.get(&handle).ok_or(StatusCode::NoSuchFile)?;
        Ok(Attrs {
            id,
            attrs: Self::file_attrs(*size),
        })
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let clean = Self::normalize(&path);
        if clean.is_empty() || self.list_dir(&clean).is_ok() {
            return Ok(Attrs {
                id,
                attrs: Self::dir_attrs(),
            });
        }
        let (rec, fs_path) =
            crate::tftp::resolve_firmware(&self.state, &clean).ok_or(StatusCode::NoSuchFile)?;
        if !self.visible().iter().any(|f| f.id == rec.id) {
            return Err(StatusCode::NoSuchFile);
        }
        let meta = std::fs::metadata(&fs_path).map_err(|_| StatusCode::NoSuchFile)?;
        Ok(Attrs {
            id,
            attrs: Self::file_attrs(meta.len()),
        })
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        self.stat(id, path).await
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, Self::Error> {
        if !self.handle_available() {
            return Err(StatusCode::Failure);
        }
        let entries = self.list_dir(&path)?;
        let handle = self.handle();
        self.dirs.insert(handle.clone(), (entries, 0));
        Ok(Handle {
            id,
            handle: handle.into(),
        })
    }

    async fn readdir(&mut self, id: u32, handle: SftpHandle) -> Result<Name, Self::Error> {
        let handle = handle_key(&handle);
        let (entries, pos) = self.dirs.get_mut(&handle).ok_or(StatusCode::NoSuchFile)?;
        if *pos >= entries.len() {
            return Err(StatusCode::Eof);
        }
        let end = (*pos + 32).min(entries.len());
        let files: Vec<File> = entries[*pos..end]
            .iter()
            .map(|e| File {
                filename: e.name.clone(),
                longname: e.name.clone(),
                attrs: e.attrs.clone(),
            })
            .collect();
        *pos = end;
        Ok(Name { id, files })
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, Self::Error> {
        let clean = format!("/{}", Self::normalize(&path));
        Ok(Name {
            id,
            files: vec![File {
                filename: clean,
                longname: String::new(),
                attrs: Self::dir_attrs(),
            }],
        })
    }
}
