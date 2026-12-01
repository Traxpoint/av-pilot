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
    /// Legacy: SSHPILOT_TOKEN (wird beim ersten Start als Passwort migriert)
    pub token: Option<String>,
}

impl AppState {
    pub fn load(data_dir: PathBuf) -> io::Result<Arc<Self>> {
        fs::create_dir_all(data_dir.join("keys"))?;
        let store_path = data_dir.join("store.json");
        let mut store: Store = if store_path.exists() {
            let content = fs::read_to_string(&store_path)?;
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            Store::default()
        };
        let migrated = assign_key_owners(&mut store);
        let token = std::env::var("SSHPILOT_TOKEN")
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let auth = Auth::load(&data_dir);
        let state = Arc::new(Self {
            data_dir,
            store: RwLock::new(store),
            forwards: Mutex::new(HashMap::new()),
            auth,
            token,
        });
        if migrated > 0 {
            tracing::info!("{migrated} SSH-Schlüssel ihrem Besitzer zugeordnet");
            state.save()?;
        }
        Ok(state)
    }

    pub fn save(&self) -> io::Result<()> {
        let store = self.store.read().unwrap();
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

/// Migration: Schlüssel ohne Besitzer dem Benutzer zuordnen, dessen Verbindungen
/// ihn ausschließlich verwenden. Bleibt es mehrdeutig (mehrere Besitzer oder
/// Legacy-Verbindungen), bleibt der Schlüssel besitzerlos und damit nur für
/// Admins verwendbar. Rückgabe: Anzahl zugeordneter Schlüssel.
pub fn assign_key_owners(store: &mut Store) -> usize {
    let mut count = 0;
    for i in 0..store.keys.len() {
        if store.keys[i].owner.is_some() {
            continue;
        }
        let id = store.keys[i].id.clone();
        let mut owners = store
            .connections
            .iter()
            .filter(|c| c.key_id.as_deref() == Some(id.as_str()))
            .map(|c| c.owner.as_ref().map(|o| o.to_lowercase()));
        let Some(Some(first)) = owners.next() else { continue };
        if owners.all(|o| o.as_deref() == Some(first.as_str())) {
            // Originalschreibweise des Besitzers übernehmen
            let original = store
                .connections
                .iter()
                .find_map(|c| c.owner.clone().filter(|o| o.to_lowercase() == first))
                .unwrap_or(first);
            store.keys[i].owner = Some(original);
            count += 1;
        }
    }
    count
}
