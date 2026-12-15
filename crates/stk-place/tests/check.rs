//! Paket 46: `check.run` (topology, clash, clearance) und `check.list_findings` am Leitbeispiel
//! (Testkatalog, erfundene Testmasse).

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn leit(s: &mut S) {
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
}

fn run(s: &mut S, v: Value) -> Value {
    s.call("check.run", v).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn topology_reports_open_ends_and_lists_them() {
    let Some((d, mut s)) = session() else { return };
    leit(&mut s);
    let env = run(
        &mut s,
        json!({"checker": "topology", "system": "SY-0001", "apply": true}),
    );
    let r = &env["result"];
    assert_eq!(r["run"], json!("PF-0001"), "{r}");
    assert_eq!(r["elements"], json!(3), "{r}");
    assert_eq!(
        r["summary"],
        json!({"findings": 2, "errors": 0, "warnings": 2}),
        "{r}"
    );
    let refs: Vec<&Value> = r["findings"]
        .as_array()
        .expect("f")
        .iter()
        .map(|f| &f["refs"][0])
        .collect();
    assert_eq!(
        refs,
        vec![&json!("EL-0001.port[a]"), &json!("EL-0002.port[b]")],
        "{r}"
    );
    assert_eq!(r["findings"][0]["code"], json!("TOPO_OPEN_END"), "{r}");
    assert_eq!(r["findings"][0]["id"], json!("HW-0001"), "{r}");
    // seitenweise lesen
    let l = s
        .call("check.list_findings", json!({"limit": 1}))
        .unwrap_or_else(|e| panic!("{e}"));
    let l = &l["result"];
    assert_eq!(l["run"], json!("PF-0001"), "{l}");
    assert_eq!(l["checker"], json!("topology"), "{l}");
    assert_eq!(l["total"], json!(2), "{l}");
    assert_eq!(l["items"][0]["id"], json!("HW-0001"), "{l}");
    let cur = l["next_cursor"].as_str().expect("cursor").to_string();
    assert!(cur.ends_with("-1"), "{l}");
    let l2 = s
        .call(
            "check.list_findings",
            json!({"run": "PF-0001", "cursor": cur, "limit": 1}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(l2["result"]["items"][0]["id"], json!("HW-0002"), "{l2}");
    assert_eq!(l2["result"]["next_cursor"], Value::Null, "{l2}");
    let none = s
        .call("check.list_findings", json!({"severity": "error"}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(none["result"]["total"], json!(0), "{none}");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn clash_finds_beam_and_clearance_finds_tight_gap() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    let env = run(&mut s, json!({"checker": "clash", "apply": true}));
    let r = &env["result"];
    assert_eq!(r["summary"]["errors"], json!(1), "{r}");
    let f = &r["findings"][0];
    assert_eq!(f["code"], json!("CLASH_BODY"), "{r}");
    assert_eq!(f["refs"], json!(["EL-0001", "TR-0001"]), "{r}");
    assert!(
        env["notes"].as_array().is_some_and(|n| !n.is_empty()),
        "Bogen nicht geprüft: {env}"
    );
    // Kanal 10 mm unter UK Unterzug: nur Sollabstand
    s.call(
        "duct.create",
        json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
               "route": {"points": [{"xyz": ["9000 mm", "3000 mm", "0 mm"]}, {"xyz": ["9000 mm", "9000 mm", "0 mm"]}],
                         "height": {"edge": "top", "datum": "TR-0001.uk", "offset": "-10 mm"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = run(
        &mut s,
        json!({"checker": "clearance", "refs": ["EL-0004"], "apply": true}),
    );
    let r = &env["result"];
    assert_eq!(r["run"], json!("PF-0002"), "{r}");
    assert_eq!(r["findings"][0]["code"], json!("CLEARANCE"), "{r}");
    assert_eq!(r["findings"][0]["refs"][0], json!("EL-0004"), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = s
        .call("check.list_findings", json!({}))
        .expect_err("kein Lauf");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let e = s
        .call("check.run", json!({"checker": "fire"}))
        .expect_err("ab I2");
    assert_eq!(err_code(&e), "E_ENUM", "{e}");
    assert_eq!(e["error"]["field"], json!("/checker"), "{e}");
    let e = s
        .call(
            "check.run",
            json!({"checker": "topology", "system": "GE-0001"}),
        )
        .expect_err("kein System");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    s.call("check.run", json!({"checker": "topology", "apply": true}))
        .unwrap_or_else(|e| panic!("{e}"));
    let e = s
        .call("check.list_findings", json!({"cursor": "c1-0"}))
        .expect_err("cursor");
    assert_eq!(err_code(&e), "E_CURSOR_STALE", "{e}");
    let e = s
        .call("check.list_findings", json!({"run": "SY-0001"}))
        .expect_err("kein Lauf");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
}

#[test]
fn doc_examples_run() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    for name in ["check.run", "check.list_findings"] {
        let e = stk_catalog::Catalog::get(name).expect("registriert");
        for ex in stk_catalog::contract::doc_examples(e).expect("beispiele") {
            stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
            let env = s
                .call(name, ex.input.clone())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(env["ok"], json!(true), "{name}");
            if name == "check.run" {
                s.call(
                    "check.run",
                    json!({"checker": "topology", "system": "SY-0001", "apply": true}),
                )
                .unwrap_or_else(|e| panic!("{e}"));
            }
        }
    }
}
