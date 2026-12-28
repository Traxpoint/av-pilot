//! Sicheres Schreiben und Lesen der Konfigurationsdateien.
//!
//! - [`atomic_write`]: eindeutige tmp-Datei (0600 ab dem Anlegen), `fsync`, `rename`,
//!   danach `fsync` des Verzeichnisses. Ein Stromausfall hinterlässt entweder die alte
//!   oder die neue Fassung, nie eine halbe oder leere Datei.
//! - [`load_json`]: Fehlt die Datei, gilt der Standardwert. Ist sie unlesbar oder
//!   kaputt, wird sie nach `<name>.defekt-<Zeit>` verschoben, die Sicherung
//!   `<name>.bak` (letzte gute Fassung) versucht und laut gemeldet. Eine kaputte
//!   Datei wird nie still durch leere Daten ersetzt.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Pfad der Sicherung (letzte erfolgreich gelesene Fassung).
pub fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

/// Datei mit Modus 0600 neu anlegen (schlägt fehl, wenn sie existiert).
pub fn create_private(path: &Path) -> io::Result<fs::File> {
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}

fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = fs::File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Neue Dateien und Verzeichnisse des Prozesses nur für den eigenen Benutzer
/// anlegen (umask 077). Betrifft auch Dateien, die Bibliotheken selbst anlegen,
/// etwa die Begleitdateien der SQLite-Datenbanken.
pub fn private_umask() {
    #[cfg(unix)]
    // SAFETY: umask setzt nur die Dateimodus-Maske des Prozesses und hat keine
    // Speicher-Vorbedingungen; Aufruf einmalig beim Start vor allen Dateizugriffen.
    unsafe {
        libc::umask(0o077);
    }
}

/// Vorhandene Unterverzeichnisse und Datenbank-Begleitdateien im Datenverzeichnis
/// auf den eigenen Benutzer beschränken (Bestand aus älteren Versionen). Das
/// Datenverzeichnis selbst bleibt unberührt (oft ein Einhängepunkt der Plattform).
pub fn tighten_data_dir(data_dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Ok(rd) = fs::read_dir(data_dir) else {
            return;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name();
            let name = name.to_string_lossy();
            let mode = if ft.is_dir() {
                0o700
            } else if ft.is_file() && (name.ends_with("-wal") || name.ends_with("-shm")) {
                0o600
            } else {
                continue;
            };
            let _ = fs::set_permissions(e.path(), fs::Permissions::from_mode(mode));
        }
    }
    #[cfg(not(unix))]
    let _ = data_dir;
}

/// Schreibt `data` atomar und dauerhaft nach `path` (Modus 0600).
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("datei");
    let tmp = dir.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let res = (|| {
        let mut f = create_private(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_dir(dir);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Kopie einer kaputten Datei als `<name>.defekt-<Zeit>` ablegen (gleicher Inhalt
/// nur einmal, z. B. bei wiederholten Startversuchen). Das Original bleibt liegen.
pub fn keep_copy(path: &Path) -> Option<PathBuf> {
    let data = fs::read(path).ok()?;
    let dir = path.parent()?;
    let prefix = format!("{}.defekt-", path.file_name()?.to_string_lossy());
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefix)
                && fs::read(e.path()).ok().as_deref() == Some(&data[..])
            {
                return Some(e.path());
            }
        }
    }
    let to = with_suffix(path, &format!(".defekt-{}", now()));
    atomic_write(&to, &data).ok().map(|_| to)
}

/// Kaputte Datei beiseitelegen; liefert den neuen Pfad.
pub fn quarantine(path: &Path) -> Option<PathBuf> {
    let to = with_suffix(path, &format!(".defekt-{}", now()));
    fs::rename(path, &to).ok().map(|_| to)
}

fn report(msg: &str) {
    tracing::error!("{msg}");
    crate::applog::app(
        crate::applog::Level::Error,
        "system",
        "file.corrupt",
        msg,
        None,
    );
}

/// Ergebnis von [`load_json`].
pub enum Loaded<T> {
    /// Datei fehlt (Erststart): Standardwert
    Missing,
    /// Datei gelesen (ggf. aus der Sicherung)
    Ok(T),
}

/// Liest eine JSON-Datei mit `parse`. Kaputte Datei → beiseitelegen, Sicherung
/// versuchen; ist auch die unbrauchbar, Fehler (der Aufrufer darf dann NICHT mit
/// Standardwerten weitermachen und die Datei überschreiben).
pub fn load_json<T>(
    path: &Path,
    parse: impl Fn(&str) -> Result<T, String>,
) -> io::Result<Loaded<T>> {
    let bak = backup_path(path);
    let primary = match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => Some(Err(e.to_string())),
        Ok(text) => Some(parse(&text)),
    };
    let had_primary = primary.is_some();
    match primary {
        Some(Ok(v)) => {
            // letzte gute Fassung sichern
            if let Ok(text) = fs::read(path) {
                let _ = atomic_write(&bak, &text);
            }
            return Ok(Loaded::Ok(v));
        }
        Some(Err(e)) => {
            // Original bleibt liegen (sonst gälte es beim nächsten Start als „fehlt“),
            // eine Kopie geht beiseite
            let moved = keep_copy(path);
            report(&format!(
                "{} ist unlesbar oder beschädigt ({e}) – Kopie gesichert als {}",
                path.display(),
                moved
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "(Verschieben fehlgeschlagen)".into())
            ));
        }
        None => {}
    }
    match fs::read_to_string(&bak) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if !had_primary {
                Ok(Loaded::Missing)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "{} beschädigt und keine Sicherung vorhanden",
                        path.display()
                    ),
                ))
            }
        }
        Err(e) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Sicherung {}: {e}", bak.display()),
        )),
        Ok(text) => match parse(&text) {
            Ok(v) => {
                report(&format!(
                    "{} aus der Sicherung {} wiederhergestellt",
                    path.display(),
                    bak.display()
                ));
                atomic_write(path, text.as_bytes())?;
                Ok(Loaded::Ok(v))
            }
            Err(e) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} und Sicherung beschädigt: {e}", path.display()),
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("avp-fsutil-{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn parse(s: &str) -> Result<Vec<u32>, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }

    #[cfg(unix)]
    #[test]
    fn tighten_data_dir_restricts_subdirs_and_db_sidecars() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp("tight");
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let set = |p: &Path, m| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
        fs::create_dir_all(d.join("keys")).unwrap();
        fs::write(d.join("manuals.db-wal"), b"x").unwrap();
        fs::write(d.join("notiz.txt"), b"x").unwrap();
        set(&d, 0o755);
        set(&d.join("keys"), 0o755);
        set(&d.join("manuals.db-wal"), 0o644);
        set(&d.join("notiz.txt"), 0o644);
        tighten_data_dir(&d);
        assert_eq!(mode(&d.join("keys")), 0o700);
        assert_eq!(mode(&d.join("manuals.db-wal")), 0o600);
        // Datenverzeichnis selbst und andere Dateien bleiben unverändert
        assert_eq!(mode(&d), 0o755);
        assert_eq!(mode(&d.join("notiz.txt")), 0o644);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn atomic_write_replaces_and_is_private() {
        let d = tmp("aw");
        let p = d.join("x.json");
        atomic_write(&p, b"[1]").unwrap();
        atomic_write(&p, b"[2]").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "[2]");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let left: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(left.is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_then_good_then_corrupt_uses_backup() {
        let d = tmp("lj");
        let p = d.join("x.json");
        assert!(matches!(load_json(&p, parse).unwrap(), Loaded::Missing));
        fs::write(&p, "[1,2]").unwrap();
        assert!(matches!(load_json(&p, parse).unwrap(), Loaded::Ok(v) if v == vec![1, 2]));
        fs::write(&p, "[1,").unwrap();
        assert!(matches!(load_json(&p, parse).unwrap(), Loaded::Ok(v) if v == vec![1, 2]));
        // Original wiederhergestellt, kaputte Fassung beiseitegelegt
        assert_eq!(fs::read_to_string(&p).unwrap(), "[1,2]");
        assert!(fs::read_dir(&d)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains(".defekt-")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn corrupt_without_backup_is_an_error() {
        let d = tmp("nb");
        let p = d.join("x.json");
        fs::write(&p, "{kaputt").unwrap();
        assert!(load_json(&p, parse).is_err());
        // bleibt liegen, damit der nächste Start nicht „fehlt“ annimmt; Kopie nur einmal
        assert!(load_json(&p, parse).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "{kaputt");
        let copies = fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".defekt-"))
            .count();
        assert_eq!(copies, 1);
        let _ = fs::remove_dir_all(&d);
    }
}
