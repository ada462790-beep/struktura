//! Paket 38: `model.measure` am Leitbeispiel (UK DE-0001 +13'400, FBOK 3.OG +10'500).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn m(s: &mut S, v: Value) -> Value {
    s.call("model.measure", v).unwrap_or_else(|e| panic!("{e}"))["result"].clone()
}

fn duct(s: &mut S) {
    s.call(
        "duct.create",
        json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
               "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "4000 mm", "0 mm"]}],
                         "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn distances_and_length() {
    let Some((_d, mut s)) = session() else { return };
    duct(&mut s);
    // Port zu Port: 3000 mm räumlich
    let r = m(
        &mut s,
        json!({"a": "EL-0001.port[a]", "b": "EL-0001.port[b]"}),
    );
    assert_eq!(r["distance"], json!(3000.0), "{r}");
    assert_eq!(r["mode"], json!("räumlich"));
    assert_eq!(r["dy"], json!(3000.0));
    // Höhenbezüge: FBOK 3.OG bis UK Decke = 2900 mm senkrecht
    let r = m(
        &mut s,
        json!({"a": "level:\"3.OG\".ffb", "b": "DE-0001.uk"}),
    );
    assert_eq!(r["distance"], json!(2900.0), "{r}");
    assert_eq!(r["mode"], json!("senkrecht"));
    // Achse zu Port in der Ebene: Achsen ohne z
    let r = m(
        &mut s,
        json!({"a": {"intersect": ["grid:B", "grid:2"]}, "b": {"intersect": ["grid:C", "grid:2"]}}),
    );
    assert_eq!(r["mode"], json!("in der Ebene"), "{r}");
    assert!(r["dz"].is_null());
    // Achslänge
    let r = m(&mut s, json!({"a": "EL-0001", "kind": "length"}));
    assert_eq!(r["length"], json!(3000.0), "{r}");
}

#[test]
fn clear_height_under_slab() {
    let Some((_d, mut s)) = session() else { return };
    let r = m(
        &mut s,
        json!({"a": {"xyz": ["9000 mm", "2000 mm", "11000 mm"]}, "kind": "clear_height"}),
    );
    assert_eq!(r["above"]["ref"], json!("DE-0001.uk"), "{r}");
    assert_eq!(r["above"]["z"], json!(13400.0), "{r}");
    let below = r["below"]["z"].as_f64().unwrap_or(f64::NAN);
    assert!(below <= 11000.0, "{r}");
    assert_eq!(r["clear_height"].as_f64(), Some(13400.0 - below), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    duct(&mut s);
    let call = |s: &mut S, v: Value| s.call("model.measure", v).expect_err("Fehler");
    let e = call(&mut s, json!({"a": "EL-0001.port[a]"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(&mut s, json!({"a": "SY-0001", "kind": "length"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(
        &mut s,
        json!({"a": {"intersect": ["grid:B", "grid:2"]}, "kind": "clear_height"}),
    );
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(
        &mut s,
        json!({"a": {"xyz": ["-90000 mm", "-90000 mm", "11000 mm"]}, "kind": "clear_height"}),
    );
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let e = call(
        &mut s,
        json!({"a": "EL-0001.port[z]", "b": "EL-0001.port[a]"}),
    );
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let e = call(&mut s, json!({"a": "EL-0001", "kind": "area"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    duct(&mut s);
    let entry = stk_catalog::Catalog::get("model.measure").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("model.measure", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
