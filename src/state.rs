#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use crate::auth::Auth;
use crate::forward::ForwardHandle;
use crate::models::Store;

pub struct AppState {
    pub data_dir: PathBuf,
    pub store: RwLock<Store>,
    /// Laufende Port-Weiterleitungen, Schlüssel: "connection_id/rule_id"
    pub forwards: Mutex<HashMap<String, Arc<ForwardHandle>>>,
    /// Login-Verwaltung (Passwort/TOTP/Sessions)
    pub auth: Auth,
    /// Legacy: AVPILOT_TOKEN (früher SSHPILOT_TOKEN) (wird beim ersten Start als Passwort migriert)
    #[allow(dead_code)] // nur beim ersten Start (Migration) gelesen
    pub token: Option<String>,
    /// OIDC/SSO: ausstehende Logins, Discovery-/JWKS-Cache
    pub oidc: crate::oidc::OidcState,
    /// Geräte-Inventar, SNMP-Status und Trap-Log
    pub devices: crate::devices::Devices,
    /// Handbücher, Datenblätter und technische Dokumentation (manuals.db + manuals/)
    pub manuals: crate::manuals::Manuals,
}

impl AppState {
    pub fn load(data_dir: PathBuf) -> io::Result<Arc<Self>> {
        fs::create_dir_all(data_dir.join("keys"))?;
        crate::fsutil::tighten_data_dir(&data_dir);
        let store_path = data_dir.join("store.json");
        // Kaputte store.json nie still durch eine leere ersetzen (siehe fsutil)
        // Ohne Sicherung startet die App mit leerer Liste weiter (Überwachung läuft), die
        // kaputte Datei bleibt als store.json.defekt-<Zeit> erhalten.
        let store = match crate::fsutil::load_json(&store_path, |t| {
            serde_json::from_str::<Store>(t).map_err(|e| e.to_string())
        }) {
            Ok(crate::fsutil::Loaded::Ok(s)) => s,
            Ok(crate::fsutil::Loaded::Missing) => Store::default(),
            Err(e) => {
                tracing::error!("Verbindungen nicht ladbar: {e} – starte mit leerer Liste");
                Store::default()
            }
        };
        let token = crate::auth::initial_token_env()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let auth = Auth::load(&data_dir)?;
        let devices = crate::devices::Devices::load(&data_dir);
        let manuals = crate::manuals::Manuals::load(&data_dir);
        Ok(Arc::new(Self {
            data_dir,
            store: RwLock::new(store),
            forwards: Mutex::new(HashMap::new()),
            auth,
            token,
            oidc: crate::oidc::OidcState::default(),
            devices,
            manuals,
        }))
    }

    pub fn save(&self) -> io::Result<()> {
        let store = self.store.rd();
        let json = serde_json::to_string_pretty(&*store).map_err(io::Error::other)?;
        drop(store);
        crate::fsutil::atomic_write(&self.data_dir.join("store.json"), json.as_bytes())?;
        Ok(())
    }

    pub fn keys_dir(&self) -> PathBuf {
        self.data_dir.join("keys")
    }
}
