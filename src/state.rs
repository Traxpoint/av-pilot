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
    pub token: Option<String>,
    /// OIDC/SSO: ausstehende Logins, Discovery-/JWKS-Cache
    pub oidc: crate::oidc::OidcState,
    /// Geräte-Inventar, SNMP-Status und Trap-Log
    pub devices: crate::devices::Devices,
}

impl AppState {
    pub fn load(data_dir: PathBuf) -> io::Result<Arc<Self>> {
        fs::create_dir_all(data_dir.join("keys"))?;
        let store_path = data_dir.join("store.json");
        let store = if store_path.exists() {
            let content = fs::read_to_string(&store_path)?;
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            Store::default()
        };
        let token = crate::auth::initial_token_env()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let auth = Auth::load(&data_dir);
        let devices = crate::devices::Devices::load(&data_dir);
        Ok(Arc::new(Self {
            data_dir,
            store: RwLock::new(store),
            forwards: Mutex::new(HashMap::new()),
            auth,
            token,
            oidc: crate::oidc::OidcState::default(),
            devices,
        }))
    }

    pub fn save(&self) -> io::Result<()> {
        let store = self.store.rd();
        let json = serde_json::to_string_pretty(&*store)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        drop(store);
        let tmp = self.data_dir.join("store.json.tmp");
        let final_path = self.data_dir.join("store.json");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &final_path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&final_path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn keys_dir(&self) -> PathBuf {
        self.data_dir.join("keys")
    }
}
