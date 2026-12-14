//! Projektdatei `.stk` (A04, B-4.8): SQLite im WAL-Modus, `synchronous=FULL`, Sperrdatei für den
//! einzigen Schreiber (A16, A19), vorwärts gerichtete Migrationen, Audit mit Hash-Kette (K09).
//!
//! Dieses Crate kennt nur Zeilen und Transaktionen. Was ein Changeset bedeutet, entscheidet
//! `stk-core` (Paket 8).

mod lock;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde_json::json;
use stk_foundation::canon;

pub use lock::{LockError, LockFile};

/// `PRAGMA application_id` = ASCII «STRK».
pub const APPLICATION_ID: i64 = 0x5354_524B;
/// Höchste Format-Hauptversion, die dieser Code lesen und schreiben kann (B-4.17).
pub const FORMAT_VERSION: i64 = 1;
/// Feste ID der Hauptlinie `main`.
pub const MAIN_VARIANT: [u8; 16] = [0; 16];

const MIGRATIONS: &[(i64, &str)] = &[(1, include_str!("schema_v1.sql"))];

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Datei existiert bereits: {0}")]
    AlreadyExists(PathBuf),
    #[error("keine Struktura-Datei (application_id {0:#x})")]
    NotAStkFile(i64),
    #[error(
        "Datei hat Format {found}, dieses Programm kann höchstens {supported}: bitte Struktura aktualisieren"
    )]
    TooNew { found: i64, supported: i64 },
    #[error("Datei ist schreibgeschützt geöffnet")]
    ReadOnly,
    #[error(transparent)]
    Lock(#[from] LockError),
    #[error("SQLite: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("Hash: {0}")]
    Canon(#[from] canon::CanonError),
    #[error("Audit-Kette gebrochen bei Eintrag {0}")]
    AuditBroken(i64),
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Öffnungsart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Einziger Schreiber: hält die Sperrdatei.
    Write,
    /// Zweite Instanz, CLI, Viewer: liest über WAL, schreibt nie.
    Read,
}

/// Eine geöffnete Projektdatei.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
    path: PathBuf,
    mode: Mode,
    _lock: Option<LockFile>,
}

/// Eine Changeset-Zeile, wie sie die Persistenz sieht (B-4.8). Inhalt und Bedeutung: `stk-core`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangesetRow {
    pub id: [u8; 16],
    pub short_id: Option<String>,
    pub variant: [u8; 16],
    pub kind: String,
    pub state: String,
    pub base_rev: i64,
    pub rev: Option<i64>,
    pub author_kind: String,
    pub author: String,
    pub session: Option<String>,
    pub reason: Option<String>,
    pub commands: String,
    pub ops: Vec<u8>,
    pub reads: Option<Vec<u8>>,
    pub inverse: Option<Vec<u8>>,
    pub undo_of: Option<[u8; 16]>,
    pub created_at: String,
}

impl Store {
    /// Neue, leere Projektdatei anlegen (Schreibmodus).
    pub fn create(path: &Path, project_id: &str, created_with: &str) -> Result<Self> {
        if path.exists() {
            return Err(StoreError::AlreadyExists(path.to_path_buf()));
        }
        let lock = LockFile::acquire(path)?;
        let mut conn = Connection::open(path)?;
        set_pragmas(&conn)?;
        conn.pragma_update(None, "application_id", APPLICATION_ID)?;
        migrate(&mut conn)?;
        let tx = conn.transaction()?;
        for (k, v) in [
            ("format_version", "1.0"),
            ("min_reader_version", "1.0"),
            ("created_with", created_with),
            ("project_id", project_id),
        ] {
            tx.execute(
                "INSERT INTO meta(key, value) VALUES (?1, ?2)",
                params![k, v],
            )?;
        }
        tx.execute(
            "INSERT INTO variant(id, name, kind, parent, fork_rev, merge_base_rev, head_rev, owner, status)
             VALUES (?1, 'main', 'main', NULL, NULL, NULL, 0, 'system', 'open')",
            params![&MAIN_VARIANT[..]],
        )?;
        tx.commit()?;
        Ok(Store {
            conn,
            path: path.to_path_buf(),
            mode: Mode::Write,
            _lock: Some(lock),
        })
    }

    /// Bestehende Datei öffnen. `Write` nimmt die Sperre und migriert vorwärts.
    pub fn open(path: &Path, mode: Mode) -> Result<Self> {
        let lock = match mode {
            Mode::Write => Some(LockFile::acquire(path)?),
            Mode::Read => None,
        };
        let flags = match mode {
            Mode::Write => OpenFlags::SQLITE_OPEN_READ_WRITE,
            Mode::Read => OpenFlags::SQLITE_OPEN_READ_ONLY,
        } | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mut conn = Connection::open_with_flags(path, flags)?;
        let app: i64 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if app != APPLICATION_ID {
            return Err(StoreError::NotAStkFile(app));
        }
        let ver: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if ver > FORMAT_VERSION {
            return Err(StoreError::TooNew {
                found: ver,
                supported: FORMAT_VERSION,
            });
        }
        if mode == Mode::Write {
            set_pragmas(&conn)?;
            migrate(&mut conn)?;
        } else {
            conn.pragma_update(None, "query_only", true)?;
        }
        Ok(Store {
            conn,
            path: path.to_path_buf(),
            mode,
            _lock: lock,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn format_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    /// Aktueller Stand einer Variante.
    pub fn head_rev(&self, variant: &[u8; 16]) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT head_rev FROM variant WHERE id = ?1",
            [&variant[..]],
            |r| r.get(0),
        )?)
    }

    /// Schreibtransaktion. Alles, was eine Übernahme schreibt, geschieht in genau einer davon.
    pub fn write<T>(&mut self, f: impl FnOnce(&WriteTx<'_>) -> Result<T>) -> Result<T> {
        if self.mode != Mode::Write {
            return Err(StoreError::ReadOnly);
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let w = WriteTx { tx };
        let out = f(&w)?;
        w.tx.commit()?;
        Ok(out)
    }

    /// Changeset per ID lesen (Testhilfe und Replay).
    pub fn changeset_exists(&self, id: &[u8; 16]) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT 1 FROM changeset WHERE id = ?1", [&id[..]], |_| {
                Ok(())
            })
            .optional()?
            .is_some())
    }

    pub fn changeset_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM changeset", [], |r| r.get(0))?)
    }

    /// Prüft die Hash-Kette des Audits (K09). Liefert die Anzahl Einträge.
    pub fn verify_audit(&self) -> Result<i64> {
        let mut stmt = self.conn.prepare(
            "SELECT seq, at, principal, session, command, changeset, detail, prev_hash, hash FROM audit ORDER BY seq",
        )?;
        let mut rows = stmt.query([])?;
        let mut prev = vec![0u8; 32];
        let mut n = 0;
        while let Some(r) = rows.next()? {
            let seq: i64 = r.get(0)?;
            let entry = AuditEntry {
                at: r.get(1)?,
                principal: r.get(2)?,
                session: r.get(3)?,
                command: r.get(4)?,
                changeset: r.get(5)?,
                detail: r.get(6)?,
            };
            let prev_hash: Vec<u8> = r.get(7)?;
            let hash: Vec<u8> = r.get(8)?;
            if prev_hash != prev || hash != entry.hash(&prev)? {
                return Err(StoreError::AuditBroken(seq));
            }
            prev = hash;
            n += 1;
        }
        Ok(n)
    }

    /// Lesezugriff für `stk-core` (Laden des Arbeitsstands, Replay). Schreiben nur über [`Store::write`].
    pub fn sql(&self) -> &Connection {
        &self.conn
    }

    /// Direkter Lesezugriff für Integritätsprüfungen in Tests und `struktura doctor`.
    pub fn integrity_check(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?)
    }
}

/// Eine laufende Schreibtransaktion.
#[derive(Debug)]
pub struct WriteTx<'c> {
    tx: Transaction<'c>,
}

/// Ein Audit-Eintrag (K09). `at` ist Metadatum und kommt von der Sitzung (keine Systemuhr im Kern).
#[derive(Debug, Clone, PartialEq)]
pub struct AuditEntry {
    pub at: String,
    pub principal: String,
    pub session: Option<String>,
    pub command: String,
    pub changeset: Option<Vec<u8>>,
    pub detail: Option<String>,
}

impl AuditEntry {
    fn hash(&self, prev: &[u8]) -> Result<Vec<u8>> {
        let body = json!({
            "prev": hex(prev),
            "at": self.at,
            "principal": self.principal,
            "session": self.session,
            "command": self.command,
            "changeset": self.changeset.as_deref().map(hex),
            "detail": self.detail,
        });
        let bytes = canon::to_canonical_bytes(&body)?;
        Ok(blake3::hash(&bytes).as_bytes().to_vec())
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl WriteTx<'_> {
    pub fn insert_changeset(&self, c: &ChangesetRow) -> Result<()> {
        self.tx.execute(
            "INSERT INTO changeset(id, short_id, variant, kind, state, base_rev, rev, author_kind, author,
                session, reason, commands, ops, reads, inverse, undo_of, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                &c.id[..],
                c.short_id,
                &c.variant[..],
                c.kind,
                c.state,
                c.base_rev,
                c.rev,
                c.author_kind,
                c.author,
                c.session,
                c.reason,
                c.commands,
                c.ops,
                c.reads,
                c.inverse,
                c.undo_of.as_ref().map(|u| &u[..]),
                c.created_at
            ],
        )?;
        Ok(())
    }

    pub fn set_head_rev(&self, variant: &[u8; 16], rev: i64) -> Result<()> {
        self.tx.execute(
            "UPDATE variant SET head_rev = ?2 WHERE id = ?1",
            params![&variant[..], rev],
        )?;
        Ok(())
    }

    /// Audit-Eintrag mit Hash-Kette anhängen.
    pub fn append_audit(&self, e: &AuditEntry) -> Result<()> {
        let prev: Vec<u8> = self
            .tx
            .query_row(
                "SELECT hash FROM audit ORDER BY seq DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_else(|| vec![0u8; 32]);
        let hash = e.hash(&prev)?;
        self.tx.execute(
            "INSERT INTO audit(at, principal, session, command, changeset, trace_id, detail, prev_hash, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8)",
            params![e.at, e.principal, e.session, e.command, e.changeset, e.detail, prev, hash],
        )?;
        Ok(())
    }

    /// Roher Zugriff für `stk-core` (Arbeitsstand-Tabellen). Nur innerhalb der Transaktion.
    pub fn sql(&self) -> &Connection {
        &self.tx
    }
}

fn set_pragmas(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (ver, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", ver)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: i64) -> ChangesetRow {
        let mut id = [0u8; 16];
        id[8..].copy_from_slice(&n.to_be_bytes());
        ChangesetRow {
            id,
            short_id: None,
            variant: MAIN_VARIANT,
            kind: "system".into(),
            state: "accepted".into(),
            base_rev: n - 1,
            rev: Some(n),
            author_kind: "system".into(),
            author: "test".into(),
            session: None,
            reason: None,
            commands: "[]".into(),
            ops: b"[]".to_vec(),
            reads: None,
            inverse: None,
            undo_of: None,
            created_at: "2026-12-14T00:00:00Z".into(),
        }
    }

    #[test]
    fn create_open_and_versions() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("a.stk");
        {
            let s = Store::create(&p, "PR-0001", "test").expect("create");
            assert_eq!(s.format_version().expect("v"), 1);
            assert_eq!(s.meta("project_id").expect("m").as_deref(), Some("PR-0001"));
            assert!(matches!(
                Store::create(&p, "x", "t"),
                Err(StoreError::AlreadyExists(_))
            ));
        }
        let s = Store::open(&p, Mode::Write).expect("open");
        assert_eq!(s.head_rev(&MAIN_VARIANT).expect("head"), 0);
        assert_eq!(s.integrity_check().expect("ic"), "ok");
    }

    #[test]
    fn second_writer_is_refused_reader_allowed() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("a.stk");
        let mut w = Store::create(&p, "PR-0001", "test").expect("create");
        assert!(matches!(
            Store::open(&p, Mode::Write),
            Err(StoreError::Lock(LockError::Held { .. }))
        ));
        w.write(|tx| {
            tx.insert_changeset(&row(1))?;
            tx.set_head_rev(&MAIN_VARIANT, 1)
        })
        .expect("write");
        let mut r = Store::open(&p, Mode::Read).expect("reader");
        assert_eq!(r.head_rev(&MAIN_VARIANT).expect("head"), 1);
        assert!(matches!(r.write(|_| Ok(())), Err(StoreError::ReadOnly)));
    }

    #[test]
    fn rejects_foreign_and_newer_files() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("fremd.db");
        Connection::open(&p)
            .expect("db")
            .execute_batch("CREATE TABLE x(a);")
            .expect("x");
        assert!(matches!(
            Store::open(&p, Mode::Read),
            Err(StoreError::NotAStkFile(0))
        ));
        let q = dir.path().join("neu.stk");
        drop(Store::create(&q, "P", "t").expect("create"));
        Connection::open(&q)
            .expect("db")
            .pragma_update(None, "user_version", 2)
            .expect("v");
        assert!(matches!(
            Store::open(&q, Mode::Read),
            Err(StoreError::TooNew {
                found: 2,
                supported: 1
            })
        ));
    }

    #[test]
    fn audit_chain_detects_tampering() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = dir.path().join("a.stk");
        let mut s = Store::create(&p, "P", "t").expect("create");
        for i in 0..5 {
            s.write(|tx| {
                tx.append_audit(&AuditEntry {
                    at: format!("2026-12-14T00:00:0{i}Z"),
                    principal: "u".into(),
                    session: None,
                    command: "entity.set".into(),
                    changeset: None,
                    detail: None,
                })
            })
            .expect("audit");
        }
        assert_eq!(s.verify_audit().expect("ok"), 5);
        drop(s);
        let c = Connection::open(&p).expect("db");
        c.execute("UPDATE audit SET principal = 'boese' WHERE seq = 3", [])
            .expect("tamper");
        drop(c);
        let s = Store::open(&p, Mode::Read).expect("open");
        assert!(matches!(s.verify_audit(), Err(StoreError::AuditBroken(3))));
    }
}
