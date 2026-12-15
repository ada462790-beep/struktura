//! Bürobibliothek `library.stklib` (A25): eigene SQLite-Datei ausserhalb der `.stk`, eigenes Schema,
//! eigene Formatversion. Ein Katalog wird als Ganzes importiert und ersetzt seine frühere Version.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};
use serde_json::{Value, json};
use stk_model::Hash;

use crate::format::{self, Finding};

/// Formatversion der Bürobibliothek (nicht des Katalogformats).
pub const LIBRARY_SCHEMA: i64 = 1;

#[derive(Debug)]
pub enum LibraryError {
    Sqlite(rusqlite::Error),
    Lint(Vec<Finding>),
    Format(String),
}

impl std::fmt::Display for LibraryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibraryError::Sqlite(e) => write!(f, "Bürobibliothek: {e}"),
            LibraryError::Lint(v) => {
                write!(f, "Katalog verletzt Format v0:")?;
                for x in v {
                    write!(f, "\n  {}: {}", x.pointer, x.message)?;
                }
                Ok(())
            }
            LibraryError::Format(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for LibraryError {}

impl From<rusqlite::Error> for LibraryError {
    fn from(e: rusqlite::Error) -> Self {
        LibraryError::Sqlite(e)
    }
}

/// Standardort je Betriebssystem (A25); `STK_LIBRARY` überschreibt.
pub fn default_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("STK_LIBRARY") {
        return Some(PathBuf::from(p));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Struktura"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library/Application Support/Struktura"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|d| d.join("struktura"))
    }?;
    Some(base.join("library").join("library.stklib"))
}

/// Ein Typ, wie er in der Bibliothek liegt.
#[derive(Debug, Clone)]
pub struct TypeRow {
    pub key: String,
    pub catalog: String,
    pub version: String,
    pub trust: String,
    pub hash: String,
    pub doc: Value,
    pub catalog_doc: Value,
}

#[derive(Debug)]
pub struct Library {
    conn: Connection,
}

impl Library {
    /// Öffnet oder legt an (schreibend, für `library import`).
    pub fn create_or_open(path: &Path) -> Result<Self, LibraryError> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| LibraryError::Format(e.to_string()))?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS catalog (
               key TEXT PRIMARY KEY, version TEXT NOT NULL, trust TEXT NOT NULL,
               hash TEXT NOT NULL, doc TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS type (
               key TEXT PRIMARY KEY, catalog TEXT NOT NULL REFERENCES catalog(key),
               hash TEXT NOT NULL, doc TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS type_catalog ON type(catalog);",
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO meta(key, value) VALUES ('format', 'struktura-library'), ('schema', ?1)",
            params![LIBRARY_SCHEMA.to_string()],
        )?;
        Self::check_schema(&conn)?;
        Ok(Library { conn })
    }

    /// Öffnet nur lesend (Lesebefehle; die Bibliothek kann auf einem Büro-Laufwerk liegen).
    pub fn open_read(path: &Path) -> Result<Self, LibraryError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        Self::check_schema(&conn)?;
        Ok(Library { conn })
    }

    fn check_schema(conn: &Connection) -> Result<(), LibraryError> {
        let v: String = conn.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| {
            r.get(0)
        })?;
        if v != LIBRARY_SCHEMA.to_string() {
            return Err(LibraryError::Format(format!(
                "Bürobibliothek hat Schema {v}, erwartet {LIBRARY_SCHEMA}"
            )));
        }
        Ok(())
    }

    pub(crate) fn type_keys_except(&self, catalog: &str) -> Result<BTreeSet<String>, LibraryError> {
        let mut st = self
            .conn
            .prepare("SELECT key FROM type WHERE catalog <> ?1")?;
        let keys = st
            .query_map(params![catalog], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok(keys)
    }

    /// Importiert einen Katalog (Format v0). Lint-Befunde verhindern den Import. Liefert
    /// (Katalogschlüssel, Anzahl Typen, Inhalts-Hash).
    pub fn import(
        &mut self,
        doc: &Value,
        path: Option<&Path>,
    ) -> Result<(String, usize, String), LibraryError> {
        let cat = doc["catalog"]["key"].as_str().unwrap_or("").to_string();
        let known = self.type_keys_except(&cat)?;
        let findings = format::lint(doc, path, &known);
        if !findings.is_empty() {
            return Err(LibraryError::Lint(findings));
        }
        self.write_catalog(doc)
    }

    /// Schreibt einen geprüften Katalog (ersetzt dessen frühere Version).
    pub(crate) fn write_catalog(
        &mut self,
        doc: &Value,
    ) -> Result<(String, usize, String), LibraryError> {
        let cat = doc["catalog"]["key"].as_str().unwrap_or("").to_string();
        let hash = Hash::of(doc).to_hex();
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM type WHERE catalog = ?1", params![cat])?;
        tx.execute(
            "INSERT OR REPLACE INTO catalog(key, version, trust, hash, doc) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                cat,
                doc["catalog"]["version"].as_str().unwrap_or(""),
                doc["catalog"]["trust"].as_str().unwrap_or("untrusted"),
                hash,
                doc["catalog"].to_string()
            ],
        )?;
        let types = doc["types"].as_array().cloned().unwrap_or_default();
        for t in &types {
            tx.execute(
                "INSERT INTO type(key, catalog, hash, doc) VALUES (?1, ?2, ?3, ?4)",
                params![
                    t["key"].as_str().unwrap_or(""),
                    cat,
                    Hash::of(t).to_hex(),
                    t.to_string()
                ],
            )?;
        }
        tx.commit()?;
        Ok((cat, types.len(), hash))
    }

    /// Alle Typen, nach Schlüssel sortiert.
    pub fn types(&self) -> Result<Vec<TypeRow>, LibraryError> {
        let mut st = self.conn.prepare(
            "SELECT t.key, t.catalog, c.version, c.trust, t.hash, t.doc, c.doc
               FROM type t JOIN catalog c ON c.key = t.catalog ORDER BY t.key",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(TypeRow {
                    key: r.get(0)?,
                    catalog: r.get(1)?,
                    version: r.get(2)?,
                    trust: r.get(3)?,
                    hash: r.get(4)?,
                    doc: serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or(Value::Null),
                    catalog_doc: serde_json::from_str(&r.get::<_, String>(6)?)
                        .unwrap_or(Value::Null),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn get(&self, key: &str) -> Result<Option<TypeRow>, LibraryError> {
        Ok(self.types()?.into_iter().find(|t| t.key == key))
    }

    /// Übersicht für `session.info` u. ä.
    pub fn summary(&self) -> Result<Value, LibraryError> {
        let mut st = self
            .conn
            .prepare("SELECT key, version, trust FROM catalog ORDER BY key")?;
        let cats: Vec<Value> = st
            .query_map([], |r| {
                Ok(json!({"key": r.get::<_, String>(0)?, "version": r.get::<_, String>(1)?, "trust": r.get::<_, String>(2)?}))
            })?
            .collect::<Result<_, _>>()?;
        Ok(json!({"catalogs": cats}))
    }
}
