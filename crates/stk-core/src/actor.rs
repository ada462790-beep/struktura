//! Model Actor (B-4.10 Schritte 13–15): der einzige Schreiber. Er prüft Vorbedingungen (Schreib-
//! und Lesemenge), wendet Ops an, bildet die Inverse und schreibt alles in einer Transaktion.
//! Er rechnet nie: Ops kommen fertig vom Befehl.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use rusqlite::{OptionalExtension, params};
use serde_json::json;
use stk_foundation::canon;
use stk_model::{Component, Entity, EntityId, Hash, Relation, ShortId, Snapshot, State};
use stk_store::{AuditEntry, ChangesetRow, MAIN_VARIANT, Mode, Store, StoreError, WriteTx};

use crate::changeset::{Author, AuthorKind, Changeset, Kind};
use crate::ops::{self, Applied, ApplyError, Op};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error(transparent)]
    Apply(#[from] ApplyError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("Basis-Stand {base} liegt nach dem Kopf {head}")]
    BaseAfterHead { base: i64, head: i64 },
    #[error("{0}")]
    Permission(String),
    #[error("nichts rückgängig zu machen")]
    NothingToUndo,
    #[error("gespeicherte Daten unlesbar: {0}")]
    Corrupt(String),
}

impl CoreError {
    /// Registercode (register/errors.toml).
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Apply(e) => e.code(),
            CoreError::Store(StoreError::Lock(stk_store::LockError::Held { .. })) => "E_LOCKED",
            CoreError::Store(_) | CoreError::Corrupt(_) => "E_INTERNAL",
            CoreError::BaseAfterHead { .. } => "E_VALIDATION",
            CoreError::Permission(_) => "E_PERMISSION",
            CoreError::NothingToUndo => "E_NOT_FOUND",
        }
    }
}

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        CoreError::Store(StoreError::Sql(e))
    }
}

impl From<canon::CanonError> for CoreError {
    fn from(e: canon::CanonError) -> Self {
        CoreError::Store(StoreError::Canon(e))
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;

fn b(id: &EntityId) -> [u8; 16] {
    *id.0.as_bytes()
}

fn id_from(bytes: &[u8]) -> Result<EntityId> {
    uuid::Uuid::from_slice(bytes)
        .map(EntityId)
        .map_err(|e| CoreError::Corrupt(e.to_string()))
}

/// Der Model Actor über einer geöffneten Projektdatei (Hauptlinie `main`).
#[derive(Debug)]
pub struct Actor {
    store: Store,
    snap: Snapshot,
}

impl Actor {
    pub fn create(path: &Path, project_id: &str, created_with: &str) -> Result<Self> {
        let store = Store::create(path, project_id, created_with)?;
        Ok(Actor {
            store,
            snap: Snapshot::default(),
        })
    }

    /// Öffnet zum Schreiben und lädt den Arbeitsstand.
    pub fn open(path: &Path) -> Result<Self> {
        let store = Store::open(path, Mode::Write)?;
        let snap = load_snapshot(&store)?;
        Ok(Actor { store, snap })
    }

    /// Aktueller Stand (billig zu klonen; Lesende arbeiten darauf, B-4.10).
    pub fn snapshot(&self) -> Snapshot {
        self.snap.clone()
    }

    pub fn head(&self) -> i64 {
        self.snap.rev
    }

    /// Übernimmt ein Changeset (B-4.10 Schritte 13–15). Liefert den neuen Stand.
    /// `at` ist der Zeitstempel der Sitzung (Metadatum, keine Systemuhr im Kern).
    pub fn accept(&mut self, cs: &Changeset, at: &str) -> Result<i64> {
        if matches!(cs.kind, Kind::Undo | Kind::Redo) {
            return Err(CoreError::Permission(
                "Undo und Redo laufen über history.undo/history.redo".into(),
            ));
        }
        self.commit(cs, at, None, None)
    }

    /// Macht das letzte (oder das genannte) eigene, noch nicht zurückgenommene Changeset des
    /// Prinzipals rückgängig (B-4.13). Fremde Changesets: `E_PERMISSION`.
    pub fn undo(
        &mut self,
        author: &Author,
        target: Option<EntityId>,
        new_id: EntityId,
        at: &str,
    ) -> Result<i64> {
        let entries: Vec<(i64, Vec<u8>)> = {
            let mut st = self.store.sql().prepare(
                "SELECT pos, changeset FROM undo_stack WHERE principal = ?1 AND variant = ?2 AND undone = 0 ORDER BY pos DESC",
            )?;
            st.query_map(params![author.id, &MAIN_VARIANT[..]], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<std::result::Result<_, _>>()?
        };
        let (pos, cs_bytes) = match target {
            None => entries.first().cloned().ok_or(CoreError::NothingToUndo)?,
            Some(t) => entries.iter().find(|(_, c)| c[..] == b(&t)[..]).cloned().ok_or_else(|| {
                CoreError::Permission(format!(
                    "Changeset {} ist nicht ein eigenes offenes Changeset von {}; fremde Arbeit nimmt history.revert als Vorschlag zurück",
                    t.0, author.id
                ))
            })?,
        };
        let target_id = id_from(&cs_bytes)?;
        let inverse: Option<Vec<u8>> = self.store.sql().query_row(
            "SELECT inverse FROM changeset WHERE id = ?1",
            [&cs_bytes],
            |r| r.get(0),
        )?;
        let inverse: Vec<Op> = serde_json::from_slice(
            &inverse.ok_or_else(|| CoreError::Corrupt("Inverse fehlt".into()))?,
        )
        .map_err(|e| CoreError::Corrupt(e.to_string()))?;
        let cs = Changeset {
            changeset_id: new_id,
            kind: Kind::Undo,
            base_revision: self.snap.rev,
            author: author.clone(),
            reason: None,
            commands: json!([{"name": "history.undo", "input": {"changeset": target_id}}]),
            ops: inverse,
            reads: vec![],
            undo_of: Some(target_id),
        };
        self.commit(&cs, at, Some(pos), None)
    }

    fn commit(
        &mut self,
        cs: &Changeset,
        at: &str,
        undo_pos: Option<i64>,
        decided_by: Option<&str>,
    ) -> Result<i64> {
        let head = self.snap.rev;
        if cs.base_revision > head {
            return Err(CoreError::BaseAfterHead {
                base: cs.base_revision,
                head,
            });
        }
        // Schritt 13: Vorbedingungen gegen den Kopf. Ist der Kopf weiter als base_revision, gelten
        // dieselben Prüfungen (pre, pre_in, reads); eine Neuvalidierung der Ableitungen folgt mit
        // dem Compute-Pool (Paket 9 ff.).
        ops::check_reads(&self.snap.state, &cs.reads)?;
        let applied = ops::apply(&self.snap.state, &cs.ops)?;
        let rev = head + 1;
        let row = ChangesetRow {
            id: b(&cs.changeset_id),
            short_id: None,
            variant: MAIN_VARIANT,
            kind: enum_str(&cs.kind),
            state: "accepted".into(),
            base_rev: cs.base_revision,
            rev: Some(rev),
            author_kind: enum_str(&cs.author.kind),
            author: cs.author.id.clone(),
            session: cs.author.session.clone(),
            reason: cs.reason.clone(),
            commands: String::from_utf8(canon::to_canonical_bytes(&cs.commands)?)
                .unwrap_or_default(),
            ops: canon::to_canonical_bytes(&cs.ops)?,
            reads: if cs.reads.is_empty() {
                None
            } else {
                Some(canon::to_canonical_bytes(&cs.reads)?)
            },
            inverse: Some(canon::to_canonical_bytes(&applied.inverse)?),
            undo_of: cs.undo_of.as_ref().map(b),
            created_at: at.to_string(),
        };
        let audit = AuditEntry {
            at: at.to_string(),
            principal: decided_by.map_or_else(|| cs.author.id.clone(), str::to_string),
            session: cs.author.session.clone(),
            command: if decided_by.is_some() {
                "proposal.accept".to_string()
            } else {
                cs.command_label()
            },
            changeset: Some(row.id.to_vec()),
            detail: Some(format!("{{\"rev\":{rev},\"ops\":{}}}", cs.ops.len())),
        };
        let on_stack = !matches!(cs.kind, Kind::Undo | Kind::Redo | Kind::Calc);
        let principal = cs.author.id.clone();
        self.store.write(|tx: &WriteTx<'_>| {
            match decided_by {
                None => tx.insert_changeset(&row)?,
                Some(by) => {
                    let n = tx
                        .sql()
                        .execute(
                            "UPDATE changeset SET state = 'accepted', rev = ?2, base_rev = ?3, inverse = ?4,
                               decided_at = ?5, decided_by = ?6 WHERE id = ?1 AND state IN ('pending', 'awaiting_confirmation')",
                            params![&row.id[..], rev, row.base_rev, row.inverse, at, by],
                        )
                        .map_err(StoreError::Sql)?;
                    if n != 1 {
                        return Err(StoreError::Sql(rusqlite::Error::QueryReturnedNoRows));
                    }
                }
            }
            persist(tx, &applied, rev).map_err(sql_err)?;
            for (e, k) in &applied.touched {
                tx.sql()
                    .execute("INSERT OR IGNORE INTO changeset_touch(changeset, entity, key) VALUES (?1, ?2, ?3)", params![&row.id[..], &b(e)[..], k])
                    .map_err(StoreError::Sql)?;
            }
            if on_stack {
                push_undo(tx, &principal, &row.id).map_err(sql_err)?;
            }
            if let Some(pos) = undo_pos {
                tx.sql()
                    .execute(
                        "UPDATE undo_stack SET undone = 1 WHERE principal = ?1 AND variant = ?2 AND pos = ?3",
                        params![principal, &MAIN_VARIANT[..], pos],
                    )
                    .map_err(StoreError::Sql)?;
            }
            tx.append_audit(&audit)?;
            tx.set_head_rev(&MAIN_VARIANT, rev)
        })?;
        // Schritt 15: neuen Stand publizieren (Arc-Tausch).
        self.snap = Snapshot {
            rev,
            state: Arc::new(applied.state),
        };
        Ok(rev)
    }

    /// Nächste Kurz-ID eines Präfixes (A07); `reserve` schreibt den Zähler fort.
    pub fn next_short_id(&mut self, prefix: &str, reserve: bool) -> Result<ShortId> {
        let next: i64 = self
            .store
            .sql()
            .query_row(
                "SELECT next FROM short_id_seq WHERE prefix = ?1",
                [prefix],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(1);
        // Auch bestehende Kurz-IDs berücksichtigen (z. B. aus Importen).
        let n = u32::try_from(next).map_err(|e| CoreError::Corrupt(e.to_string()))?;
        let sid = ShortId::new(prefix, n).map_err(|e| CoreError::Corrupt(e.to_string()))?;
        if reserve {
            let p = prefix.to_string();
            self.store.write(|tx| {
                tx.sql()
                    .execute(
                        "INSERT INTO short_id_seq(prefix, next) VALUES (?1, ?2)
                         ON CONFLICT(prefix) DO UPDATE SET next = ?2",
                        params![p, next + 1],
                    )
                    .map_err(StoreError::Sql)?;
                Ok(())
            })?;
        }
        Ok(sid)
    }

    /// Speichert einen Vorschlag (B-4.10 Schritt 10): Changeset im Zustand `pending`.
    pub fn store_proposal(&mut self, cs: &Changeset, short_id: &ShortId, at: &str) -> Result<()> {
        let row = ChangesetRow {
            id: b(&cs.changeset_id),
            short_id: Some(short_id.to_string()),
            variant: MAIN_VARIANT,
            kind: enum_str(&cs.kind),
            state: "pending".into(),
            base_rev: cs.base_revision,
            rev: None,
            author_kind: enum_str(&cs.author.kind),
            author: cs.author.id.clone(),
            session: cs.author.session.clone(),
            reason: cs.reason.clone(),
            commands: String::from_utf8(canon::to_canonical_bytes(&cs.commands)?)
                .unwrap_or_default(),
            ops: canon::to_canonical_bytes(&cs.ops)?,
            reads: if cs.reads.is_empty() {
                None
            } else {
                Some(canon::to_canonical_bytes(&cs.reads)?)
            },
            inverse: None,
            undo_of: None,
            created_at: at.to_string(),
        };
        self.store.write(|tx| tx.insert_changeset(&row))?;
        Ok(())
    }

    /// Legt Blobs inhaltsadressiert ab (Tabelle `blob`, A20); vorhandene bleiben unverändert.
    pub fn store_blobs(&mut self, blobs: &[crate::cmds::Blob]) -> Result<()> {
        if blobs.is_empty() {
            return Ok(());
        }
        self.store.write(|tx| {
            let mut st = tx.sql().prepare_cached(
                "INSERT INTO blob(hash, mime, size, data) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(hash) DO NOTHING",
            )?;
            for bl in blobs {
                st.execute(rusqlite::params![
                    &bl.hash.0[..],
                    bl.mime,
                    bl.data.len() as i64,
                    bl.data
                ])?;
            }
            Ok(())
        })?;
        Ok(())
    }

    /// Inhalt eines Blobs (A20) oder `None`.
    pub fn blob(&self, hash: &Hash) -> Result<Option<Vec<u8>>> {
        Ok(self
            .store
            .sql()
            .query_row(
                "SELECT data FROM blob WHERE hash = ?1",
                [&hash.0[..]],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Ersetzt Ops, Lesemenge und Befehle eines offenen Vorschlags (Folgebefehle mit `proposal_id`).
    pub fn update_proposal(&mut self, cs: &Changeset) -> Result<()> {
        let id = b(&cs.changeset_id);
        let ops = canon::to_canonical_bytes(&cs.ops)?;
        let reads = if cs.reads.is_empty() {
            None
        } else {
            Some(canon::to_canonical_bytes(&cs.reads)?)
        };
        let commands =
            String::from_utf8(canon::to_canonical_bytes(&cs.commands)?).unwrap_or_default();
        self.store.write(|tx| {
            tx.sql()
                .execute(
                    "UPDATE changeset SET ops = ?2, reads = ?3, commands = ?4 WHERE id = ?1 AND state = 'pending'",
                    params![&id[..], ops, reads, commands],
                )
                .map_err(StoreError::Sql)?;
            Ok(())
        })?;
        Ok(())
    }

    /// Lädt einen Vorschlag per Kurz-ID (`VS-…`).
    pub fn proposal(&self, short_id: &str) -> Result<Option<Proposal>> {
        let row = self
            .store
            .sql()
            .query_row(
                "SELECT id, kind, state, base_rev, rev, author_kind, author, session, reason, commands, ops, reads
                 FROM changeset WHERE short_id = ?1",
                [short_id],
                |r| {
                    Ok((
                        r.get::<_, Vec<u8>>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, Option<String>>(7)?,
                        r.get::<_, Option<String>>(8)?,
                        r.get::<_, String>(9)?,
                        r.get::<_, Vec<u8>>(10)?,
                        r.get::<_, Option<Vec<u8>>>(11)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, kind, state, base, rev, ak, author, session, reason, commands, ops, reads)) =
            row
        else {
            return Ok(None);
        };
        let de = |e: serde_json::Error| CoreError::Corrupt(e.to_string());
        let cs = Changeset {
            changeset_id: id_from(&id)?,
            kind: serde_json::from_value(json!(kind)).map_err(de)?,
            base_revision: base,
            author: Author {
                kind: serde_json::from_value(json!(ak)).map_err(de)?,
                id: author,
                session,
            },
            reason,
            commands: serde_json::from_str(&commands).map_err(de)?,
            ops: serde_json::from_slice(&ops).map_err(de)?,
            reads: reads
                .map(|r| serde_json::from_slice(&r))
                .transpose()
                .map_err(de)?
                .unwrap_or_default(),
            undo_of: None,
        };
        Ok(Some(Proposal {
            short_id: short_id.to_string(),
            state,
            revision: rev,
            changeset: cs,
        }))
    }

    /// Übernimmt einen offenen Vorschlag (B-4.10 Schritte 13–15). `decided_by` steht im Audit.
    pub fn accept_proposal(&mut self, short_id: &str, decided_by: &str, at: &str) -> Result<i64> {
        let p = self.proposal(short_id)?.ok_or(CoreError::NothingToUndo)?;
        self.commit(&p.changeset, at, None, Some(decided_by))
    }

    /// Setzt den Zustand eines offenen Vorschlags (`withdrawn`, `rejected`), mit Audit.
    pub fn close_proposal(
        &mut self,
        short_id: &str,
        state: &str,
        by: &str,
        at: &str,
    ) -> Result<()> {
        self.close_proposal_with(short_id, state, by, at, None)
    }

    /// Wie [`Self::close_proposal`], mit Begründung im Audit (`proposal.reject`, C §1.4).
    pub fn close_proposal_with(
        &mut self,
        short_id: &str,
        state: &str,
        by: &str,
        at: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        let (sid, st, by_s, at_s) = (
            short_id.to_string(),
            state.to_string(),
            by.to_string(),
            at.to_string(),
        );
        let audit = AuditEntry {
            at: at.to_string(),
            principal: by.to_string(),
            session: None,
            command: format!(
                "proposal.{}",
                if state == "withdrawn" {
                    "withdraw"
                } else {
                    "reject"
                }
            ),
            changeset: None,
            detail: Some(
                match reason {
                    Some(r) => serde_json::json!({"proposal": short_id, "reason": r}),
                    None => serde_json::json!({"proposal": short_id}),
                }
                .to_string(),
            ),
        };
        self.store.write(|tx| {
            tx.sql()
                .execute(
                    "UPDATE changeset SET state = ?2, decided_by = ?3, decided_at = ?4
                     WHERE short_id = ?1 AND state IN ('pending', 'awaiting_confirmation')",
                    params![sid, st, by_s, at_s],
                )
                .map_err(StoreError::Sql)?;
            tx.append_audit(&audit)
        })?;
        Ok(())
    }

    /// Anzahl gespeicherter Changesets (alle Zustände), für Tests und Statistik.
    pub fn changeset_count(&self) -> Result<i64> {
        Ok(self.store.changeset_count()?)
    }

    /// Lesezugriff auf die Datei (Idempotenz, Berührungen).
    /// Neue Bestätigungsanfrage speichern (Status `pending`) und im Audit vermerken.
    pub fn store_confirmation(
        &mut self,
        id: EntityId,
        c: &Confirmation,
        session: Option<&str>,
    ) -> Result<()> {
        let data = String::from_utf8(
            canon::to_canonical_bytes(&c.data).map_err(|e| CoreError::Corrupt(e.to_string()))?,
        )
        .map_err(|e| CoreError::Corrupt(e.to_string()))?;
        let audit = AuditEntry {
            at: c.created_at.clone(),
            principal: c.author.clone(),
            session: session.map(str::to_string),
            command: "confirmation.request".into(),
            changeset: None,
            detail: Some(json!({"confirmation": c.short_id, "target": c.target}).to_string()),
        };
        self.store.write(|tx| {
            tx.sql()
                .execute(
                    "INSERT INTO project_data(id, short_id, kind, target, data, author, session, created_at, status)
                     VALUES (?1, ?2, 'confirmation', ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        &id.0.as_bytes()[..],
                        c.short_id,
                        c.target,
                        data,
                        c.author,
                        session,
                        c.created_at,
                        c.status
                    ],
                )
                .map_err(StoreError::Sql)?;
            tx.append_audit(&audit)?;
            Ok(())
        })?;
        Ok(())
    }

    fn row_confirmation(r: &rusqlite::Row<'_>) -> rusqlite::Result<Confirmation> {
        let data: String = r.get(2)?;
        Ok(Confirmation {
            short_id: r.get(0)?,
            target: r.get(1)?,
            data: serde_json::from_str(&data).unwrap_or(serde_json::Value::Null),
            author: r.get(3)?,
            created_at: r.get(4)?,
            status: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
        })
    }

    /// Bestätigungsanfrage nach Kurz-ID.
    pub fn confirmation(&self, short_id: &str) -> Result<Option<Confirmation>> {
        Ok(self
            .store
            .sql()
            .query_row(
                "SELECT short_id, target, data, author, created_at, status FROM project_data
                 WHERE kind = 'confirmation' AND short_id = ?1",
                [short_id],
                Self::row_confirmation,
            )
            .optional()?)
    }

    /// Alle Bestätigungsanfragen, nach Kurz-ID sortiert.
    pub fn confirmations(&self) -> Result<Vec<Confirmation>> {
        let mut st = self.store.sql().prepare(
            "SELECT short_id, target, data, author, created_at, status FROM project_data
             WHERE kind = 'confirmation' ORDER BY short_id",
        )?;
        let rows = st
            .query_map([], Self::row_confirmation)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Entscheid bzw. Ergebnis einer Bestätigungsanfrage schreiben und im Audit vermerken.
    pub fn decide_confirmation(
        &mut self,
        c: &Confirmation,
        by: &str,
        at: &str,
        command: &str,
    ) -> Result<()> {
        let data = String::from_utf8(
            canon::to_canonical_bytes(&c.data).map_err(|e| CoreError::Corrupt(e.to_string()))?,
        )
        .map_err(|e| CoreError::Corrupt(e.to_string()))?;
        let audit = AuditEntry {
            at: at.to_string(),
            principal: by.to_string(),
            session: None,
            command: command.to_string(),
            changeset: None,
            detail: Some(
                json!({"confirmation": c.short_id, "status": c.status, "comment": c.data.get("comment")})
                    .to_string(),
            ),
        };
        self.store.write(|tx| {
            tx.sql()
                .execute(
                    "UPDATE project_data SET data = ?2, status = ?3
                     WHERE kind = 'confirmation' AND short_id = ?1",
                    params![c.short_id, data, c.status],
                )
                .map_err(StoreError::Sql)?;
            tx.append_audit(&audit)?;
            Ok(())
        })?;
        Ok(())
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Schreibzugriff für Sitzungsdaten ohne Stand (Idempotenz-Tabelle).
    pub fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }
}

fn sql_err(e: rusqlite::Error) -> StoreError {
    StoreError::Sql(e)
}

fn enum_str<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Neues eigenes Changeset: oben auf den Stapel, zurückgenommene Einträge (Redo-Zweig) verwerfen.
fn push_undo(tx: &WriteTx<'_>, principal: &str, cs: &[u8; 16]) -> rusqlite::Result<()> {
    let c = tx.sql();
    c.execute(
        "DELETE FROM undo_stack WHERE principal = ?1 AND variant = ?2 AND undone = 1",
        params![principal, &MAIN_VARIANT[..]],
    )?;
    let pos: i64 = c.query_row(
        "SELECT COALESCE(MAX(pos), 0) + 1 FROM undo_stack WHERE principal = ?1 AND variant = ?2",
        params![principal, &MAIN_VARIANT[..]],
        |r| r.get(0),
    )?;
    c.execute(
        "INSERT INTO undo_stack(principal, variant, pos, changeset, undone) VALUES (?1, ?2, ?3, ?4, 0)",
        params![principal, &MAIN_VARIANT[..], pos, &cs[..]],
    )?;
    Ok(())
}

/// Arbeitsstand-Zeilen der berührten Entitäten und Beziehungen nachführen.
fn persist(tx: &WriteTx<'_>, a: &Applied, rev: i64) -> rusqlite::Result<()> {
    let c = tx.sql();
    // Fremdschlüssel erst beim Commit prüfen: Referenzentitäten zeigen auf ihr Referenzmodell
    // (A20), die Zeilen werden aber nach ID sortiert geschrieben und gelöscht.
    c.pragma_update(None, "defer_foreign_keys", true)?;
    let ids: BTreeSet<EntityId> = a.touched.iter().map(|(e, _)| *e).collect();
    for id in ids.iter().filter(|id| !a.state.entities.contains_key(id)) {
        c.execute("DELETE FROM entity WHERE id = ?1", [&b(id)[..]])?;
    }
    for id in &ids {
        let Some(e) = a.state.entity(id) else {
            continue;
        };
        c.execute(
            "INSERT INTO entity(id, short_id, category, name, ref_model, hash, in_hash, created_rev, modified_rev)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
             ON CONFLICT(id) DO UPDATE SET short_id = ?2, category = ?3, name = ?4, ref_model = ?5,
               hash = ?6, in_hash = ?7, modified_rev = ?8",
            params![
                &b(id)[..],
                e.short_id.map(|s| s.to_string()),
                e.category,
                e.name,
                e.ref_model.as_ref().map(|r| b(r).to_vec()),
                &e.hash().0[..],
                &a.state.incoming_hash(id).0[..],
                rev
            ],
        )?;
        c.execute("DELETE FROM component WHERE entity = ?1", [&b(id)[..]])?;
        for (k, comp) in &e.components {
            let data = String::from_utf8(canon::to_canonical_bytes(&comp.data).unwrap_or_default())
                .unwrap_or_default();
            c.execute(
                "INSERT INTO component(entity, key, version, data, hash) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![&b(id)[..], k, comp.v, data, &comp.hash(k).0[..]],
            )?;
        }
    }
    for rid in &a.touched_relations {
        match a.state.relations.get(rid) {
            None => {
                c.execute("DELETE FROM relation WHERE id = ?1", [&b(rid)[..]])?;
            }
            Some(r) => {
                let attrs = r.attrs.as_ref().map(|v| {
                    String::from_utf8(canon::to_canonical_bytes(v).unwrap_or_default())
                        .unwrap_or_default()
                });
                c.execute(
                    "INSERT OR REPLACE INTO relation(id, rtype, src, src_part, dst, dst_part, attrs, ord, hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8)",
                    params![&b(rid)[..], r.rtype, &b(&r.from)[..], r.from_part, &b(&r.to)[..], r.to_part, attrs, &r.hash().0[..]],
                )?;
            }
        }
    }
    Ok(())
}

/// Lädt den Arbeitsstand der Hauptlinie aus den Tabellen.
pub fn load_snapshot(store: &Store) -> Result<Snapshot> {
    let c = store.sql();
    let rev = store.head_rev(&MAIN_VARIANT)?;
    let mut comps: BTreeMap<EntityId, BTreeMap<String, Component>> = BTreeMap::new();
    {
        let mut st = c.prepare("SELECT entity, key, version, data FROM component")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let id = id_from(&r.get::<_, Vec<u8>>(0)?)?;
            let data: String = r.get(3)?;
            let data =
                serde_json::from_str(&data).map_err(|e| CoreError::Corrupt(e.to_string()))?;
            comps
                .entry(id)
                .or_default()
                .insert(r.get(1)?, Component { v: r.get(2)?, data });
        }
    }
    let mut state = State::default();
    {
        let mut st = c.prepare("SELECT id, short_id, category, name, ref_model FROM entity")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let id = id_from(&r.get::<_, Vec<u8>>(0)?)?;
            let short_id = r
                .get::<_, Option<String>>(1)?
                .map(|s| {
                    s.parse::<ShortId>()
                        .map_err(|e| CoreError::Corrupt(e.to_string()))
                })
                .transpose()?;
            let ref_model = r
                .get::<_, Option<Vec<u8>>>(4)?
                .map(|v| id_from(&v))
                .transpose()?;
            let e = Entity {
                id,
                short_id,
                category: r.get(2)?,
                name: r.get(3)?,
                ref_model,
                components: comps.remove(&id).unwrap_or_default(),
            };
            state.entities.insert(id, Arc::new(e));
        }
    }
    {
        let mut st =
            c.prepare("SELECT id, rtype, src, src_part, dst, dst_part, attrs FROM relation")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let id = id_from(&r.get::<_, Vec<u8>>(0)?)?;
            let attrs = r
                .get::<_, Option<String>>(6)?
                .map(|s| serde_json::from_str(&s).map_err(|e| CoreError::Corrupt(e.to_string())))
                .transpose()?;
            let rel = Relation {
                id,
                rtype: r.get(1)?,
                from: id_from(&r.get::<_, Vec<u8>>(2)?)?,
                from_part: r.get(3)?,
                to: id_from(&r.get::<_, Vec<u8>>(4)?)?,
                to_part: r.get(5)?,
                attrs,
            };
            state.relations.insert(id, Arc::new(rel));
        }
    }
    Ok(Snapshot {
        rev,
        state: Arc::new(state),
    })
}

/// Ein gespeicherter Vorschlag.
#[derive(Debug, Clone)]
pub struct Proposal {
    pub short_id: String,
    pub state: String,
    pub revision: Option<i64>,
    pub changeset: Changeset,
}

/// Bestätigungsanfrage `BS-…` (C §1.8, Tabelle `project_data`, Art `confirmation`).
#[derive(Debug, Clone)]
pub struct Confirmation {
    pub short_id: String,
    /// Zielbefehl bzw. Vorschlag.
    pub target: String,
    pub data: serde_json::Value,
    pub author: String,
    pub created_at: String,
    pub status: String,
}

/// Ergebnis eines Replays (Ebene 1, B-4.15).
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayReport {
    pub revisions: i64,
    /// Zustands-Hash aus dem Op-Log, ab leerem Zustand neu angewandt.
    pub replayed: Hash,
    /// Zustands-Hash des gespeicherten Arbeitsstands.
    pub stored: Hash,
}

impl ReplayReport {
    pub fn identical(&self) -> bool {
        self.replayed == self.stored
    }
}

/// Spielt das Op-Log der Hauptlinie ab Stand 0 neu ab und vergleicht mit dem Arbeitsstand.
/// Öffnet nur lesend; ein laufender Schreiber stört nicht.
pub fn replay(path: &Path) -> Result<ReplayReport> {
    let store = Store::open(path, Mode::Read)?;
    let stored = load_snapshot(&store)?;
    let mut state = State::default();
    let mut n = 0;
    {
        let mut st = store.sql().prepare(
            "SELECT rev, ops FROM changeset WHERE variant = ?1 AND state = 'accepted' AND rev IS NOT NULL ORDER BY rev",
        )?;
        let mut rows = st.query([&MAIN_VARIANT[..]])?;
        while let Some(r) = rows.next()? {
            let rev: i64 = r.get(0)?;
            if rev != n + 1 {
                return Err(CoreError::Corrupt(format!(
                    "Lücke im Op-Log vor Stand {rev}"
                )));
            }
            let ops: Vec<Op> = serde_json::from_slice(&r.get::<_, Vec<u8>>(1)?)
                .map_err(|e| CoreError::Corrupt(e.to_string()))?;
            state = ops::apply(&state, &ops)?.state;
            n = rev;
        }
    }
    if n != stored.rev {
        return Err(CoreError::Corrupt(format!(
            "Op-Log endet bei {n}, Kopf ist {}",
            stored.rev
        )));
    }
    Ok(ReplayReport {
        revisions: n,
        replayed: state.state_hash(),
        stored: stored.state.state_hash(),
    })
}

/// Bequemer Autor für Tests und Systemvorgänge.
pub fn system_author() -> Author {
    Author {
        kind: AuthorKind::System,
        id: "system".into(),
        session: None,
    }
}
