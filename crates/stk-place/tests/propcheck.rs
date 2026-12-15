//! Paket 47: `proposal.check` am Leitbeispiel (Testkatalog, erfundene Testmasse).

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn check(s: &mut S, vs: &Value) -> Value {
    s.call("proposal.check", json!({"proposal": vs}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone()
}

#[test]
fn clash_in_proposal_is_high_risk_and_nothing_changes() {
    let Some((_d, mut s)) = session() else { return };
    let env = s
        .call("duct.create_polyline", leit_input())
        .unwrap_or_else(|e| panic!("{e}"));
    let vs = env["proposal"]["id"].clone();
    assert!(vs.as_str().is_some_and(|v| v.starts_with("VS-")), "{env}");
    let head = s.actor().head();
    let r = check(&mut s, &vs);
    assert_eq!(r["risk"], json!("high"), "{r}");
    let a = &r["anomalies"][0];
    assert_eq!(a["kind"], json!("clash_body"), "{r}");
    assert_eq!(a["refs"], json!(["EL-0001", "TR-0001"]), "{r}");
    assert_eq!(r["checked_against"], json!(head), "{r}");
    assert!(
        r["checks"]
            .as_array()
            .is_some_and(|c| c.contains(&json!("clash"))),
        "{r}"
    );
    assert_eq!(s.actor().head(), head, "Modell unverändert");
    let st = s
        .call("proposal.status", json!({"proposal": vs}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st["result"]["status"], json!("pending"), "{st}");
}

#[test]
fn deletion_and_stale_base_are_reported() {
    let Some((_d, mut s)) = session() else { return };
    let mut leit = leit_input();
    leit["apply"] = json!(true);
    s.call("duct.create_polyline", leit)
        .unwrap_or_else(|e| panic!("{e}"));
    let env = s
        .call("entity.delete", json!({"refs": ["EL-0002"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let vs = env["proposal"]["id"].clone();
    // Stand weiterschalten: anderer Vorschlag wird übernommen
    s.call(
        "level.create",
        json!({"name": "4.OG", "storey_height": "3000 mm", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = check(&mut s, &vs);
    let kinds: Vec<&str> = r["anomalies"]
        .as_array()
        .expect("a")
        .iter()
        .filter_map(|a| a["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"deletion"), "{r}");
    assert!(kinds.contains(&"stale_base"), "{r}");
    let del = r["anomalies"]
        .as_array()
        .expect("a")
        .iter()
        .find(|a| a["kind"] == "deletion")
        .expect("del");
    assert_eq!(del["risk"], json!("medium"), "{r}");
    assert_eq!(del["refs"], json!(["EL-0002"]), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = s
        .call("proposal.check", json!({"proposal": "VS-0999"}))
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let env = s
        .call("duct.create_polyline", leit_input())
        .unwrap_or_else(|e| panic!("{e}"));
    let vs = env["proposal"]["id"].clone();
    s.call("proposal.withdraw", json!({"proposal": vs}))
        .unwrap_or_else(|e| panic!("{e}"));
    let e = s
        .call("proposal.check", json!({"proposal": vs}))
        .expect_err("zu");
    assert_eq!(err_code(&e), "E_PROPOSAL_CLOSED", "{e}");
    let e = s
        .call("proposal.check", json!({"proposal": "X-1"}))
        .expect_err("muster");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
}
