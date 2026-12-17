//! Paket 57: `permission.describe` – eigene Stufe, Modus, Policy und Bestätigungsregeln.

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;

fn session(dir: &tempfile::TempDir, p: Principal) -> Session<SteppingClock> {
    let path = dir.path().join("fx.stk");
    let s = Session::create(
        &path,
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        7,
        Principal::human("u:mk"),
    )
    .expect("create");
    drop(s);
    Session::new(
        stk_core::Actor::open(&path).expect("open"),
        SteppingClock::new(1_797_206_400_000, 1000),
        11,
        p,
        None,
    )
}

fn describe(s: &mut Session<SteppingClock>) -> Value {
    s.call("permission.describe", json!({})).expect("describe")["result"].clone()
}

fn rule<'a>(r: &'a Value, reason: &str) -> &'a Value {
    r["confirmation_rules"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["reason"] == reason))
        .unwrap_or_else(|| panic!("Regel {reason} fehlt: {r}"))
}

#[test]
fn doc_examples_run() {
    let e = Catalog::get("permission.describe").expect("registriert");
    for ex in contract::doc_examples(e).expect("beispiele") {
        schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = session(&dir, Principal::agent("claude", "vorschlagen"));
        let env = s.call("permission.describe", ex.input.clone()).expect("ok");
        assert_eq!(env["ok"], true);
    }
}

#[test]
fn agent_in_mode_vorschlagen_needs_confirmation() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(&dir, Principal::agent("claude", "vorschlagen"));
    let r = describe(&mut s);
    assert_eq!(r["kind"], "agent", "{r}");
    assert_eq!(r["level"], "vorschlagen");
    assert_eq!(r["allowed_levels"], json!(["lesen", "vorschlagen"]));
    assert_eq!(r["mode"], "vorschlagen");
    assert_eq!(r["apply_needs_confirmation"], true);
    assert_eq!(r["approver_policy"], Value::Null);
    assert_eq!(rule(&r, "accept_in_mode_vorschlagen")["applies"], true);
    assert_eq!(rule(&r, "file_export")["applies"], true);
    assert_eq!(rule(&r, "file_export")["policy_confirms"], false);
    assert_eq!(r["decides_confirmations"], false);
}

#[test]
fn human_has_no_confirmation_rules() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(&dir, Principal::human("u:mk"));
    let r = describe(&mut s);
    assert_eq!(r["kind"], "human", "{r}");
    assert_eq!(r["allowed_levels"].as_array().map(Vec::len), Some(4));
    assert_eq!(r["apply_needs_confirmation"], false);
    for x in r["confirmation_rules"].as_array().expect("regeln") {
        assert_eq!(x["applies"], false, "{x}");
    }
    assert_eq!(r["decides_confirmations"], true);
}
