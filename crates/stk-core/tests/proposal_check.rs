//! Paket 47: `proposal.check` im Kern (ohne Fachprüfung): Beispiel aus der Doku, Löschen.

use serde_json::json;
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;

fn fixture(dir: &tempfile::TempDir) -> Session<SteppingClock> {
    let path = dir.path().join("fx.stk");
    let mut s = Session::create(
        &path,
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        7,
        Principal::human("u:mk"),
    )
    .expect("create");
    s.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "apply": true}),
    )
    .expect("EG");
    let p = s
        .call(
            "level.create",
            json!({"name": "1.OG", "storey_height": "3000 mm"}),
        )
        .expect("1.OG");
    assert_eq!(p["proposal"]["id"], "VS-0002", "{p}");
    s
}

#[test]
fn doc_example_runs_and_is_clean() {
    let e = Catalog::get("proposal.check").expect("registriert");
    for ex in contract::doc_examples(e).expect("beispiele") {
        schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(&dir);
        let env = s.call("proposal.check", ex.input.clone()).expect("check");
        assert_eq!(env["result"]["risk"], "none", "{env}");
        assert_eq!(env["result"]["anomalies"], json!([]), "{env}");
    }
}

#[test]
fn deleting_existing_level_is_medium() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let p = s
        .call("entity.delete", json!({"refs": ["GE-0001"]}))
        .expect("vorschlag");
    let env = s
        .call("proposal.check", json!({"proposal": p["proposal"]["id"]}))
        .expect("check");
    assert_eq!(env["result"]["risk"], "medium", "{env}");
    assert_eq!(env["result"]["anomalies"][0]["kind"], "deletion", "{env}");
    assert_eq!(
        env["result"]["anomalies"][0]["refs"],
        json!(["GE-0001"]),
        "{env}"
    );
}
