//! Paket 44: `proposal.reject` – Vorschlag verwerfen (Mensch, mit Begründung im Audit).

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Actor, Principal, Session};
use stk_foundation::id::SteppingClock;

fn clock() -> SteppingClock {
    SteppingClock::new(1_797_206_400_000, 1000)
}

/// EG übernommen, offener Vorschlag VS-0002 «1.OG» eines Agenten.
fn fixture(dir: &tempfile::TempDir) -> Session<SteppingClock> {
    let path = dir.path().join("fx.stk");
    let mut s =
        Session::create(&path, "PR-0001", clock(), 7, Principal::human("u:mk")).expect("create");
    s.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "apply": true}),
    )
    .expect("EG");
    let mut a = reopen(s, Principal::agent("claude", "vorschlagen"));
    let p = a
        .call(
            "level.create",
            json!({"name": "1.OG", "storey_height": "3000 mm"}),
        )
        .expect("1.OG");
    assert_eq!(p["proposal"]["id"], "VS-0002", "{p}");
    reopen(a, Principal::human("u:mk"))
}

fn reopen(s: Session<SteppingClock>, p: Principal) -> Session<SteppingClock> {
    let path = s.actor().store().path().to_path_buf();
    drop(s);
    Session::new(Actor::open(&path).expect("open"), clock(), 11, p, None)
}

fn code(r: Result<Value, Value>) -> String {
    r.expect_err("fehler")["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

#[test]
fn doc_examples_run() {
    let e = Catalog::get("proposal.reject").expect("registriert");
    for ex in contract::doc_examples(e).expect("beispiele") {
        schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(&dir);
        let env = s.call("proposal.reject", ex.input.clone()).expect("reject");
        assert_eq!(env["ok"], true);
    }
}

#[test]
fn human_rejects_agent_proposal_with_reason() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let head = s.actor().head();
    let env = s
        .call(
            "proposal.reject",
            json!({"proposal": "VS-0002", "reason": "Geschosshöhe laut Schnitt 3200 mm"}),
        )
        .expect("reject");
    assert_eq!(env["result"]["status"], "rejected", "{env}");
    assert_eq!(env["result"]["author"], "claude", "{env}");
    assert_eq!(s.actor().head(), head, "Modell unverändert");
    // Begründung im Audit, Kette intakt
    let path = s.actor().store().path().to_path_buf();
    let detail: String = rusqlite::Connection::open(&path)
        .expect("db")
        .query_row(
            "SELECT detail FROM audit WHERE command = 'proposal.reject' ORDER BY seq DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .expect("audit");
    let detail: Value = serde_json::from_str(&detail).expect("json");
    assert_eq!(
        detail["reason"], "Geschosshöhe laut Schnitt 3200 mm",
        "{detail}"
    );
    s.actor().store().verify_audit().expect("kette");
    // geschlossen: weder übernehmen noch nochmals verwerfen
    assert_eq!(
        code(s.call("proposal.accept", json!({"proposal": "VS-0002"}))),
        "E_PROPOSAL_CLOSED"
    );
    assert_eq!(
        code(s.call(
            "proposal.reject",
            json!({"proposal": "VS-0002", "reason": "x"})
        )),
        "E_PROPOSAL_CLOSED"
    );
}

#[test]
fn error_paths() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    assert_eq!(
        code(s.call(
            "proposal.reject",
            json!({"proposal": "VS-0999", "reason": "x"})
        )),
        "E_NOT_FOUND"
    );
    assert_eq!(
        code(s.call(
            "proposal.reject",
            json!({"proposal": "VS-0002", "reason": "  "})
        )),
        "E_VALIDATION"
    );
    assert_eq!(
        code(s.call("proposal.reject", json!({"proposal": "VS-0002"}))),
        "E_VALIDATION"
    );
    // Agent verwirft nicht, auch nicht mit Stufe uebernehmen (X18)
    let mut a = reopen(s, Principal::agent("claude", "uebernehmen"));
    let e = a
        .call(
            "proposal.reject",
            json!({"proposal": "VS-0002", "reason": "x"}),
        )
        .expect_err("agent");
    assert_eq!(e["error"]["code"], "E_PERMISSION", "{e}");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"], "proposal.withdraw",
        "{e}"
    );
}
