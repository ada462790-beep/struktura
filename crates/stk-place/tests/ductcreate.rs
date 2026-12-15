//! Paket 36: `duct.create` (C §6.0.4, genau zwei Punkte) am Leitbeispiel; Testkatalog rund.

mod common;
use common::*;
use serde_json::{Value, json};

fn input(points: Value) -> Value {
    json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
           "route": {"points": points, "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}}})
}

#[test]
fn one_straight_piece_and_replay() {
    let Some((d, mut s)) = session() else { return };
    let mut inp = input(
        json!([{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "4000 mm", "0 mm"]}]),
    );
    inp["apply"] = json!(true);
    let env = s.call("duct.create", inp).unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["elements"], json!(["EL-0001"]), "{r}");
    assert_eq!(r["fittings"], json!([]), "{r}");
    assert_eq!(
        r["lengths"][0]["axis"]["value"].as_f64(),
        Some(3000.0),
        "{r}"
    );
    let g = s
        .call("model.get", json!({"refs": ["EL-0001"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let ax = &g["result"]["items"][0]["placement"]["axis"];
    let z: Vec<f64> = ax
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p[2].as_f64())
        .collect();
    assert_eq!(z, vec![13000.0, 13000.0], "{ax}");
    drop(s);
    assert!(
        stk_core::replay(&d.path().join("p.stk"))
            .expect("replay")
            .identical()
    );
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let mut inp = input(
        json!([{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["0 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "1000 mm", "0 mm"]}]),
    );
    inp["dry_run"] = json!(true);
    let e = s.call("duct.create", inp.clone()).expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/route/points"), "{e}");
    let mut two =
        input(json!([{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["0 mm", "1000 mm", "0 mm"]}]));
    two["dry_run"] = json!(true);
    two["type"] = json!("lib:test.rund.gibtsnicht");
    let e = s.call("duct.create", two.clone()).expect_err("Fehler");
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
    two["type"] = json!("lib:test.rund.rohr");
    two["size"] = json!("999");
    let e = s.call("duct.create", two).expect_err("Fehler");
    assert_eq!(err_code(&e), "E_SIZE_NOT_IN_SERIES", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    let entry = stk_catalog::Catalog::get("duct.create").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("duct.create", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        let _: &Value = &env;
        assert_eq!(
            env["result"]["elements"], want["result"]["elements"],
            "{env}"
        );
        assert_eq!(env["result"]["lengths"], want["result"]["lengths"], "{env}");
    }
}
