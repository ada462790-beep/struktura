//! Paket 52: `pipe.update` (Höhe, Seite, Dämmung, Typ, Nennweite) mit dem Testkatalog
//! `test-press.json`.

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn with_pipe() -> Option<(tempfile::TempDir, S)> {
    let (d, mut s) = session()?;
    s.call(
        "system.create",
        json!({"name": "Heizung", "medium": "water", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "system.create_subsystem",
        json!({"system": "AN-0002", "kind": "VL", "name": "VL-1", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = s
        .call(
            "pipe.create",
            json!({"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002",
                   "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["4000 mm", "1000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-200 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["elements"], json!(["EL-0001"]));
    Some((d, s))
}

fn ports(s: &mut S, el: &str) -> Vec<Vec<f64>> {
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0]["placement"]["ports"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|p| {
            p["position"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_f64)
                .collect()
        })
        .collect()
}

#[test]
fn height_and_size() {
    let Some((_d, mut s)) = with_pipe() else {
        return;
    };
    s.call(
        "pipe.update",
        json!({"element": "EL-0001", "height": {"edge": "bottom", "datum": "DE-0001.uk", "offset": "-400 mm"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let p = ports(&mut s, "EL-0001");
    // UK Rohr 13'000, Ø 22 mm → Achse 13'011.
    assert!((p[0][2] - 13_011.0).abs() < 0.01, "{p:?}");
    let env = s
        .call(
            "pipe.update",
            json!({"element": "EL-0001", "size": "32", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["diff"]["created"], json!(0), "{env}");
    let g = s
        .call("model.get", json!({"refs": ["EL-0001"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let it = &g["result"]["items"][0];
    assert_eq!(it["catalog_item"]["size"], json!("32"), "{it}");
    assert_eq!(it["category"], json!("pipe"));
    assert_eq!(it["placement"]["ports"][0]["joint"], json!("press"), "{it}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = with_pipe() else {
        return;
    };
    // Nennweite zusammen mit Höhe.
    let e = s
        .call(
            "pipe.update",
            json!({"element": "EL-0001", "size": "32", "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-300 mm"}}),
        )
        .expect_err("size+height");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/size"));
    // Grösse nicht in der Reihe.
    let e = s
        .call("pipe.update", json!({"element": "EL-0001", "size": "21"}))
        .expect_err("reihe");
    assert_eq!(err_code(&e), "E_SIZE_NOT_IN_SERIES");
    // Kanal ist kein Rohr.
    let mut x = leit_input();
    x["apply"] = json!(true);
    s.call("duct.create_polyline", x)
        .unwrap_or_else(|e| panic!("{e}"));
    let e = s
        .call("pipe.update", json!({"element": "EL-0002", "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-300 mm"}}))
        .expect_err("kanal");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/element"));
    // Geneigtes Rohr: Höhe über pipe.set_slope.
    s.call(
        "pipe.set_slope",
        json!({"element": "EL-0001", "slope": {"value": "1 %"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let e = s
        .call("pipe.update", json!({"element": "EL-0001", "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-300 mm"}}))
        .expect_err("geneigt");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("pipe.set_slope"),
        "{e}"
    );
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = with_pipe() else {
        return;
    };
    let entry = stk_catalog::Catalog::get("pipe.update").expect("e");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let env = s
            .call("pipe.update", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        if let Some(want) = &ex.output {
            assert_eq!(env["result"]["heights"], want["result"]["heights"], "{env}");
        }
    }
}
