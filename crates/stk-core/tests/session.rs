//! Abnahme Paket 9: Vorschlagszyklus über die Sitzung. Kontrakttests nach B-12.2.1
//! (1) Beispiele laufen, (2) dry_run ändert nichts, (3) Idempotenz, (4) accept + undo = Ausgangs-Hash,
//! (5) zu niedrige Stufe = E_PERMISSION — für level.create, entity.set, entity.delete,
//! proposal.accept, proposal.withdraw, history.undo.

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::approver::{ApproverPolicy, Trust};
use stk_core::{Actor, Principal, Session};
use stk_foundation::id::SteppingClock;

const SIX: [&str; 6] = [
    "level.create",
    "entity.set",
    "entity.delete",
    "proposal.accept",
    "proposal.withdraw",
    "history.undo",
];

fn clock() -> SteppingClock {
    SteppingClock::new(1_797_206_400_000, 1000)
}

/// Fixture: EG (GE-0001) übernommen, offener Vorschlag VS-0002 «1.OG» (GE-0002) des Menschen.
fn fixture(dir: &tempfile::TempDir) -> Session<SteppingClock> {
    let path = dir.path().join("fx.stk");
    let mut s =
        Session::create(&path, "PR-0001", clock(), 7, Principal::human("u:mk")).expect("create");
    let a = s
        .call(
            "level.create",
            json!({"name": "EG", "fbok": "0 mm", "apply": true}),
        )
        .expect("EG");
    assert_eq!(a["proposal"]["status"], "accepted", "{a}");
    let p = s
        .call(
            "level.create",
            json!({"name": "1.OG", "storey_height": "3000 mm"}),
        )
        .expect("1.OG");
    assert_eq!(p["proposal"]["id"], "VS-0002", "{p}");
    s
}

fn reopen(s: Session<SteppingClock>, p: Principal) -> Session<SteppingClock> {
    let path = s.actor().store().path().to_path_buf();
    drop(s);
    Session::new(Actor::open(&path).expect("open"), clock(), 11, p, None)
}

fn count(s: &Session<SteppingClock>) -> i64 {
    s.actor().changeset_count().expect("n")
}

#[test]
fn contract_1_examples_run_on_fixture() {
    for name in SIX {
        let e = Catalog::get(name).unwrap_or_else(|| panic!("{name} nicht registriert"));
        let exs = contract::doc_examples(e).unwrap_or_else(|err| panic!("{name}: {err}"));
        for (i, ex) in exs.iter().enumerate() {
            assert_eq!(ex.tool, name.replace('.', "_"), "{name} Beispiel {i}");
            schema::validate(&(e.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{name} Beispiel {i}: {v:?}"));
            let dir = tempfile::tempdir().expect("tmp");
            let mut s = fixture(&dir);
            let env = s
                .call(name, ex.input.clone())
                .unwrap_or_else(|e| panic!("{name} Beispiel {i}: {e}"));
            assert_eq!(env["ok"], true);
        }
    }
}

#[test]
fn contract_2_dry_run_changes_nothing() {
    for (name, input) in [
        (
            "level.create",
            json!({"name": "2.OG", "fbok": "6200 mm", "dry_run": true}),
        ),
        (
            "entity.set",
            json!({"refs": ["GE-0001"], "set": {"level": {"long_name": "Erdgeschoss"}}, "dry_run": true}),
        ),
        (
            "entity.delete",
            json!({"refs": ["GE-0001"], "dry_run": true}),
        ),
    ] {
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(&dir);
        let (h, n) = (s.state_hash(), count(&s));
        let env = s.call(name, input).expect("dry");
        assert_eq!(env["dry_run"], true);
        assert_eq!((s.state_hash(), count(&s)), (h, n), "{name}");
        // Auch keine Kurz-ID reserviert: der nächste echte Vorschlag ist VS-0003.
        let p = s
            .call("level.create", json!({"name": "5.OG", "fbok": "15000 mm"}))
            .expect("p");
        assert_eq!(p["proposal"]["id"], "VS-0003");
    }
}

#[test]
fn contract_3_idempotency() {
    let cases: [(&str, Value); 6] = [
        ("level.create", json!({"name": "2.OG", "fbok": "6200 mm"})),
        (
            "entity.set",
            json!({"refs": ["GE-0001"], "set": {"level": {"long_name": "Erdgeschoss"}}}),
        ),
        ("entity.delete", json!({"refs": ["GE-0001"]})),
        ("proposal.accept", json!({"proposal": "VS-0002"})),
        ("proposal.withdraw", json!({"proposal": "VS-0002"})),
        ("history.undo", json!({})),
    ];
    for (name, input) in cases {
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(&dir);
        let mut with_key = input.clone();
        with_key["idempotency_key"] = json!(format!("k-{name}"));
        let first = s
            .call(name, with_key.clone())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let (h, n) = (s.state_hash(), count(&s));
        let second = s
            .call(name, with_key.clone())
            .unwrap_or_else(|e| panic!("{name} 2: {e}"));
        assert_eq!(second["replayed"], true, "{name}");
        assert_eq!(second["proposal"], first["proposal"], "{name}");
        assert_eq!(
            (s.state_hash(), count(&s)),
            (h, n),
            "{name}: genau ein Changeset"
        );
        // Gleicher Schlüssel, andere Eingabe.
        let mut other = with_key.clone();
        other["reason"] = json!("anders");
        let err = s.call(name, other).expect_err("reused");
        assert_eq!(err["error"]["code"], "E_IDEMPOTENCY_REUSED", "{name}");
    }
}

#[test]
fn contract_4_accept_then_undo_restores_hash() {
    for (name, input) in [
        ("level.create", json!({"name": "2.OG", "fbok": "6200 mm"})),
        (
            "entity.set",
            json!({"refs": ["GE-0001"], "name": "Erdgeschoss", "set": {"level": {"uk_abh": 2.6, "named": null}}}),
        ),
        ("entity.delete", json!({"refs": ["GE-0001"]})),
    ] {
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(&dir);
        let start = s.state_hash();
        let p = s.call(name, input).expect("vorschlag");
        let id = p["proposal"]["id"].as_str().expect("id").to_string();
        let acc = s
            .call("proposal.accept", json!({"proposal": id}))
            .expect("accept");
        assert_ne!(s.state_hash(), start, "{name}");
        let undo = acc["result"]["undo"]["input"].clone();
        s.call("history.undo", undo).expect("undo");
        assert_eq!(s.state_hash(), start, "{name}");
    }
}

#[test]
fn contract_5_too_low_level_is_permission_error() {
    for name in SIX {
        let dir = tempfile::tempdir().expect("tmp");
        let s = fixture(&dir);
        let mut s = reopen(s, Principal::agent("claude", "lesen"));
        let err = s
            .call(name, json!({"proposal": "VS-0002"}))
            .expect_err("stufe");
        assert_eq!(err["error"]["code"], "E_PERMISSION", "{name}");
    }
}

#[test]
fn agent_needs_confirmation_and_test_policy_confirms() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = fixture(&dir);
    let mut s = reopen(s, Principal::agent("claude", "uebernehmen"));
    let p = s
        .call("level.create", json!({"name": "2.OG", "fbok": "6200 mm"}))
        .expect("vorschlag");
    let id = p["proposal"]["id"].clone();
    let err = s
        .call("proposal.accept", json!({"proposal": id}))
        .expect_err("bestätigung");
    assert_eq!(err["error"]["code"], "E_CONFIRMATION_REQUIRED");
    assert_eq!(
        err["error"]["suggested_calls"][0]["command"],
        "proposal.status"
    );

    let policy = r#"{"policy_id": "eval-levels", "valid_until": "2027-12-31T23:59:59Z", "scope": {"variants": ["main"]},
        "confirm": {"reasons": ["accept_in_mode_vorschlagen"], "only_entity_kinds": ["level"], "max_deletions": 0}}"#;
    let path = s.actor().store().path().to_path_buf();
    drop(s);
    let pol = ApproverPolicy::load(policy, Trust::TestBuild).expect("test-build");
    let mut s = Session::new(
        Actor::open(&path).expect("open"),
        clock(),
        12,
        Principal::agent("claude", "uebernehmen"),
        Some(pol),
    );
    let acc = s
        .call("proposal.accept", json!({"proposal": id}))
        .expect("bestätigt durch Policy");
    assert_eq!(acc["result"]["decided_by"], "policy:eval-levels");
    // Release-Builds akzeptieren dieselbe Policy nicht.
    assert!(ApproverPolicy::load(policy, Trust::Release).is_err());
    // Agent nimmt nur eigene Changesets zurück, und nur mit Angabe.
    assert_eq!(
        s.call("history.undo", json!({})).expect_err("ohne")["error"]["code"],
        "E_VALIDATION"
    );
    s.call("history.undo", acc["result"]["undo"]["input"].clone())
        .expect("eigenes undo");
}

#[test]
fn error_paths() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let code = |r: Result<Value, Value>| {
        r.expect_err("fehler")["error"]["code"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };
    assert_eq!(
        code(s.call("entity.set", json!({"refs": ["GE-0999"], "name": "x"}))),
        "E_NOT_FOUND"
    );
    assert_eq!(
        code(s.call("level.create", json!({"name": "EG", "fbok": "0 mm"}))),
        "E_VALIDATION"
    );
    assert_eq!(
        code(s.call("level.create", json!({"name": "2.OG", "fbok": "6200 Pa"}))),
        "E_UNIT"
    );
    assert_eq!(
        code(s.call("level.create", json!({"name": "2.OG", "hoehe": 1}))),
        "E_VALIDATION"
    );
    assert_eq!(
        code(s.call("proposal.accept", json!({"proposal": "VS-0999"}))),
        "E_NOT_FOUND"
    );
    s.call("proposal.withdraw", json!({"proposal": "VS-0002"}))
        .expect("withdraw");
    assert_eq!(
        code(s.call("proposal.accept", json!({"proposal": "VS-0002"}))),
        "E_PROPOSAL_CLOSED"
    );
    // Fremder Vorschlag: zurückziehen verboten.
    s.call("level.create", json!({"name": "2.OG", "fbok": "6200 mm"}))
        .expect("VS-0003");
    let mut agent = reopen(s, Principal::agent("claude", "vorschlagen"));
    assert_eq!(
        code(agent.call("proposal.withdraw", json!({"proposal": "VS-0003"}))),
        "E_PERMISSION"
    );
    // Veralteter Stand: der Mensch ändert EG, der Agent arbeitet auf Stand 1.
    let mut human = reopen(agent, Principal::human("u:mk"));
    human
        .call(
            "entity.set",
            json!({"refs": ["GE-0001"], "set": {"level": {"long_name": "EG"}}, "apply": true}),
        )
        .expect("rev 2");
    let mut agent = reopen(human, Principal::agent("claude", "vorschlagen"));
    let err = code(agent.call("entity.set", json!({"refs": ["GE-0001"], "set": {"level": {"long_name": "Erdgeschoss"}}, "base_revision": 1})));
    assert_eq!(err, "E_STALE_REVISION");
    // Agent darf das Changeset des Menschen nicht zurücknehmen.
    let mut human = reopen(agent, Principal::human("u:mk"));
    let acc = human
        .call(
            "level.create",
            json!({"name": "3.OG", "fbok": "9400 mm", "apply": true}),
        )
        .expect("rev");
    let cs = acc["proposal"]["id"].clone();
    assert!(cs.is_string());
    let mut agent = reopen(human, Principal::agent("claude", "uebernehmen"));
    assert_eq!(
        code(agent.call(
            "history.undo",
            json!({"changeset": "01940f3a-7c21-7d4e-9a10-3be2c0d1f001"})
        )),
        "E_PERMISSION"
    );
}

#[test]
fn replay_stays_identical_after_proposal_cycle() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    s.call("proposal.accept", json!({"proposal": "VS-0002"}))
        .expect("accept");
    s.call("entity.set", json!({"refs": ["GE-0002"], "set": {"level": {"long_name": "1. Obergeschoss"}}, "apply": true})).expect("set");
    s.call("history.undo", json!({})).expect("undo");
    let path = s.actor().store().path().to_path_buf();
    drop(s);
    assert!(stk_core::replay(&path).expect("replay").identical());
}
