//! Hilfsprogramm für den Kill-Test (Paket 7). Schreibt fortlaufend Übernahmen in eine `.stk` und
//! meldet jede abgeschlossene Transaktion auf stdout mit `ok <rev>`. Nicht für Anwender.

use std::io::Write;
use std::path::PathBuf;

use stk_store::{AuditEntry, ChangesetRow, MAIN_VARIANT, Mode, Store};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::args().nth(1).ok_or("Pfad fehlt")?);
    let count: i64 = std::env::args()
        .nth(2)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(i64::MAX);
    let mut store = if path.exists() {
        Store::open(&path, Mode::Write)?
    } else {
        Store::create(&path, "PR-0001", "killtest")?
    };
    let mut out = std::io::stdout().lock();
    let start = store.head_rev(&MAIN_VARIANT)?;
    for rev in start + 1..=start.saturating_add(count) {
        let mut id = [0u8; 16];
        id[8..].copy_from_slice(&rev.to_be_bytes());
        let ops = vec![0xAB; 512];
        store.write(|tx| {
            tx.insert_changeset(&ChangesetRow {
                id,
                short_id: None,
                variant: MAIN_VARIANT,
                kind: "system".into(),
                state: "accepted".into(),
                base_rev: rev - 1,
                rev: Some(rev),
                author_kind: "system".into(),
                author: "killtest".into(),
                session: None,
                reason: None,
                commands: "[]".into(),
                ops,
                reads: None,
                inverse: None,
                undo_of: None,
                created_at: "2026-12-14T00:00:00Z".into(),
            })?;
            tx.set_head_rev(&MAIN_VARIANT, rev)?;
            tx.append_audit(&AuditEntry {
                at: "2026-12-14T00:00:00Z".into(),
                principal: "killtest".into(),
                session: None,
                command: "test.accept".into(),
                changeset: Some(id.to_vec()),
                detail: None,
            })
        })?;
        writeln!(out, "ok {rev}")?;
        out.flush()?;
    }
    Ok(())
}
