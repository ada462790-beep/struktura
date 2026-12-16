//! Paket 56: `audit.verify` – Hash-Kette des Audits prüfen (K09).

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Actor, Principal, Session};
use stk_foundation::id::SteppingClock;

fn clock() -> SteppingClock {
    SteppingClock::new(1_797_206_400_000, 1000)
}

/// Zwei Geschosse übernommen: mindestens zwei Audit-Einträge.
fn fixture(dir: &tempfile::TempDir) -> Session<SteppingClock> {
    let path = dir.path().join("fx.stk");
    let mut s =
        Session::create(&path, "PR-0001", clock(), 7, Principal::human("u:mk")).expect("create");
    for (n, h) in [("EG", "0 mm"), ("1.OG", "3000 mm")] {
        s.call("level.create", json!({"name": n, "fbok": h, "apply": true}))
            .expect("level");
    }
    s
}

fn verify(s: &mut Session<SteppingClock>) -> Value {
    s.call("audit.verify", json!({})).expect("verify")["result"].clone()
}

#[test]
fn doc_examples_run() {
    let e = Catalog::get("audit.verify").expect("registriert");
    for ex in contract::doc_examples(e).expect("beispiele") {
        schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(&dir);
        let env = s.call("audit.verify", ex.input.clone()).expect("verify");
        assert_eq!(env["ok"], true);
        assert_eq!(env["result"]["intact"], true, "{env}");
    }
}

#[test]
fn intact_chain_counts_entries() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let r = verify(&mut s);
    assert_eq!(r["intact"], true, "{r}");
    assert!(r["entries"].as_i64().unwrap_or(0) >= 2, "{r}");
    assert_eq!(r["broken_at"], Value::Null);
    // Agent darf lesen (Stufe lesen)
    let path = s.actor().store().path().to_path_buf();
    drop(s);
    let mut a = Session::new(
        Actor::open(&path).expect("open"),
        clock(),
        11,
        Principal::agent("claude", "lesen"),
        None,
    );
    assert_eq!(verify(&mut a)["intact"], true);
}

#[test]
fn tampered_entry_is_reported() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = fixture(&dir);
    let path = s.actor().store().path().to_path_buf();
    drop(s);
    rusqlite::Connection::open(&path)
        .expect("db")
        .execute("UPDATE audit SET principal = 'boese' WHERE seq = 2", [])
        .expect("manipulieren");
    let mut s = Session::new(
        Actor::open(&path).expect("open"),
        clock(),
        11,
        Principal::human("u:mk"),
        None,
    );
    let r = verify(&mut s);
    assert_eq!(r["intact"], false, "{r}");
    assert_eq!(r["broken_at"], 2, "{r}");
    assert_eq!(r["checked"], 1, "{r}");
    assert!(
        r["hint"].as_str().unwrap_or("").contains("Sicherung"),
        "{r}"
    );
}
