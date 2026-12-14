//! Sperrdatei `<datei>.lock` für den einzigen Schreiber (A04, A16). Inhalt: `pid@host`.
//! Eine verwaiste Sperre (Prozess auf diesem Rechner existiert nicht mehr) wird übernommen.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error("Projekt ist bereits zum Schreiben geöffnet ({holder}); nur Lesen möglich")]
    Held { holder: String },
    #[error("Sperrdatei: {0}")]
    Io(#[from] std::io::Error),
}

/// Gehaltene Sperre; wird beim Drop entfernt.
#[derive(Debug)]
pub struct LockFile {
    path: PathBuf,
}

fn host() -> String {
    fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "local".into())
}

fn is_stale(content: &str) -> bool {
    let Some((pid, h)) = content.trim().split_once('@') else {
        return true;
    };
    if h != host() {
        return false; // fremder Rechner: nie automatisch übernehmen
    }
    #[cfg(target_os = "linux")]
    {
        !Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        false
    }
}

impl LockFile {
    pub fn acquire(db: &Path) -> Result<Self, LockError> {
        let mut path = db.as_os_str().to_owned();
        path.push(".lock");
        let path = PathBuf::from(path);
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    write!(f, "{}@{}", std::process::id(), host())?;
                    f.sync_all()?;
                    return Ok(LockFile { path });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let holder = fs::read_to_string(&path).unwrap_or_default();
                    if is_stale(&holder) {
                        fs::remove_file(&path)?;
                        continue;
                    }
                    return Err(LockError::Held {
                        holder: holder.trim().to_string(),
                    });
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(LockError::Held {
            holder: "unbekannt".into(),
        })
    }
}

impl Drop for LockFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
