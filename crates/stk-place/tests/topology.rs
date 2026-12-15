//! Paket 41: `network.rebuild_topology` – Verbindungen aus der Lage der Ports.

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run(s: &mut S, p0: [f64; 2], p1: [f64; 2]) -> String {
    let env = s
        .call(
            "duct.create",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"xyz": [format!("{} mm", p0[0]), format!("{} mm", p0[1]), "0 mm"]},
                                        {"xyz": [format!("{} mm", p1[0]), format!("{} mm", p1[1]), "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    env["result"]["elements"][0]
        .as_str()
        .expect("element")
        .to_string()
}

fn rebuild(s: &mut S, v: Value) -> Value {
    s.call("network.rebuild_topology", v)
        .unwrap_or_else(|e| panic!("{e}"))
}

/// Kanal y 1000 → 3000 und frei gesetzte Klappe, deren port[a] genau am Kanalende liegt.
fn fixture(s: &mut S) -> String {
    let el = run(s, [1000.0, 1000.0], [1000.0, 3000.0]);
    s.call(
        "part.place",
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "system": "SY-0001",
               "placement": {"point": {"xyz": ["1000 mm", "3000 mm", "13000 mm"]}, "rotation": "90°"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    el
}

#[test]
fn connects_coincident_ports_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let el = fixture(&mut s);
    let env = rebuild(&mut s, json!({"system": "SY-0001", "apply": true}));
    let r = &env["result"];
    assert_eq!(
        r["added"],
        json!([{"a": format!("{el}.port[b]"), "b": "AR-0001.port[a]"}]),
        "{r}"
    );
    assert_eq!(r["skipped"], json!([]), "{r}");
    let c = s
        .call(
            "connector.list",
            json!({"refs": ["AR-0001"], "status": "connected"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(c["result"].to_string().contains(&el), "{c}");
    // Zweiter Lauf: nichts mehr zu tun
    let r = rebuild(&mut s, json!({"dry_run": true}))["result"].clone();
    assert_eq!(r["added"], json!([]), "{r}");
    assert_eq!(r["kept"], json!(1), "{r}");
    drop(s);
    assert!(
        stk_core::replay(&d.path().join("p.stk"))
            .expect("replay")
            .identical()
    );
}

#[test]
fn reports_and_removes_stale_and_skips_female_pairs() {
    let Some((_d, mut s)) = session() else { return };
    let el = fixture(&mut s);
    rebuild(&mut s, json!({"apply": true}));
    // Kanalende von Hand um 100 mm zurücksetzen (entity.set): Verbindung veraltet
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut pl = g["result"]["items"][0]["placement"].clone();
    pl["axis"][1] = json!([1000.0, 2900.0, 13000.0]);
    for p in pl["ports"].as_array_mut().expect("ports") {
        if p["name"] == "port[b]" {
            p["position"] = json!([1000.0, 2900.0, 13000.0]);
        }
    }
    s.call(
        "entity.set",
        json!({"refs": [el], "set": {"placement": pl}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = rebuild(&mut s, json!({"dry_run": true}))["result"].clone();
    assert_eq!(r["stale"][0]["gap"], json!(100.0), "{r}");
    assert_eq!(r["removed"], json!([]));
    let r = rebuild(&mut s, json!({"remove_stale": true, "apply": true}))["result"].clone();
    assert_eq!(r["removed"].as_array().map(Vec::len), Some(1), "{r}");
    // Zwei Kanäle Ende an Ende: female an female → nur mit Nippel, also skipped
    let a = run(&mut s, [3000.0, 1000.0], [3000.0, 2000.0]);
    let b = run(&mut s, [3000.0, 2000.0], [3000.0, 3000.0]);
    let r = rebuild(&mut s, json!({"dry_run": true}))["result"].clone();
    let sk = r["skipped"].to_string();
    assert!(
        sk.contains(&a) && sk.contains(&b) && sk.contains("Nippel"),
        "{r}"
    );
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, [1000.0, 1000.0], [1000.0, 3000.0]);
    let e = s
        .call(
            "network.rebuild_topology",
            json!({"system": el, "dry_run": true}),
        )
        .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = s
        .call(
            "network.rebuild_topology",
            json!({"system": "SY-0999", "dry_run": true}),
        )
        .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    fixture(&mut s);
    let entry = stk_catalog::Catalog::get("network.rebuild_topology").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("network.rebuild_topology", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
