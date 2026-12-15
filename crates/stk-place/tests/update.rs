//! Paket 29: `duct.update` am Leitbeispiel (Testkatalog rund; UK Rohdecke DE-0001 = +13'400).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run(s: &mut S) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "5000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    env["result"]["elements"][0]
        .as_str()
        .expect("element")
        .to_string()
}

fn get(s: &mut S, el: &str) -> Value {
    s.call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["items"][0]
        .clone()
}

fn z_of(s: &mut S, el: &str) -> Vec<f64> {
    get(s, el)["placement"]["ports"]
        .as_array()
        .map(|a| a.iter().filter_map(|p| p["position"][2].as_f64()).collect())
        .unwrap_or_default()
}

fn upd(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("duct.update", v)
}

#[test]
fn height_and_insulation_rebind_and_replay() {
    let Some((d, mut s)) = session() else { return };
    let el = run(&mut s);
    assert_eq!(z_of(&mut s, &el), vec![13000.0, 13000.0]);
    // OK Kanal 50 mm unter UK Rohdecke → Achse 13'400 − 50 − 125 = 13'225
    let env = upd(
        &mut s,
        json!({"element": el, "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["changed"], json!(["height"]), "{env}");
    assert_eq!(z_of(&mut s, &el), vec![13225.0, 13225.0]);
    assert_eq!(get(&mut s, &el)["run"]["height"]["offset"], json!("-50 mm"));
    // Dämmung 30 mm mit Bezug auf die Dämmung: Achse sinkt um 30 mm
    let env = upd(
        &mut s,
        json!({"element": el, "insulation": {"type": "lib:test.daemmung", "thickness": "30 mm"},
               "height": {"edge": "top", "envelope": "insulation", "datum": "DE-0001.uk", "offset": "-50 mm"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["changed"],
        json!(["height", "insulation"]),
        "{env}"
    );
    assert_eq!(z_of(&mut s, &el), vec![13195.0, 13195.0]);
    // Dämmung entfernen: gebundene Höhe (Hülle Dämmung) geht nicht mehr
    let e = upd(
        &mut s,
        json!({"element": el, "insulation": null, "dry_run": true}),
    )
    .expect_err("Hülle ohne Dämmung");
    assert_eq!(e["error"]["field"], json!("/height/envelope"), "{e}");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn lateral_moves_axis() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s);
    let env = upd(
        &mut s,
        json!({"element": el, "lateral": {"edge": "axis", "datum": "WD-0001.achse", "distance": "300 mm"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["changed"], json!(["lateral"]), "{env}");
    let p = get(&mut s, &el)["placement"]["ports"].clone();
    let x0 = p[0]["position"][0].as_f64().unwrap_or(0.0);
    let x1 = p[1]["position"][0].as_f64().unwrap_or(0.0);
    assert!((x0 - x1).abs() < 0.01, "{p}");
    assert!((x0 - 1000.0).abs() > 1.0, "nicht verschoben: {p}");
    assert!(
        env["notes"]
            .to_string()
            .contains("300 mm vor WD-0001.achse"),
        "{env}"
    );
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    let h = json!({"edge": "axis", "datum": "DE-0001.uk", "offset": "-600 mm"});
    // verbundenes Ende würde verschoben
    let e = upd(
        &mut s,
        json!({"element": "EL-0001", "height": h, "dry_run": true}),
    )
    .expect_err("verbunden");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    assert_eq!(e["error"]["field"], json!("/height"));
    // kein Kanal
    let e = upd(
        &mut s,
        json!({"element": "EL-0003", "height": h, "dry_run": true}),
    )
    .expect_err("Bogen");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/element"));
    // nichts zu ändern, roll, fittings, Regel-Dämmung
    let e = upd(&mut s, json!({"element": "EL-0001", "dry_run": true})).expect_err("leer");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = upd(
        &mut s,
        json!({"element": "EL-0001", "roll": "90°", "dry_run": true}),
    )
    .expect_err("roll");
    assert_eq!(e["error"]["field"], json!("/roll"), "{e}");
    let e = upd(
        &mut s,
        json!({"element": "EL-0001", "fittings": {"mode": "auto"}, "dry_run": true}),
    )
    .expect_err("fittings");
    assert_eq!(e["error"]["field"], json!("/fittings"), "{e}");
    let e = upd(
        &mut s,
        json!({"element": "EL-0001", "insulation": "rule", "dry_run": true}),
    )
    .expect_err("rule");
    assert_eq!(e["error"]["field"], json!("/insulation"), "{e}");
    // Typ gibt es nicht
    let e = upd(
        &mut s,
        json!({"element": "EL-0001", "type": "lib:test.gibtsnicht", "dry_run": true}),
    )
    .expect_err("Typ");
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
    // Dämmung an verbundenem Kanal ohne gebundene Höhe über Dämmung: Lage bleibt, also erlaubt
    let env = upd(
        &mut s,
        json!({"element": "EL-0001", "insulation": {"type": "lib:test.daemmung", "thickness": "30 mm"}, "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["changed"], json!(["insulation"]), "{env}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run(&mut s);
    let entry = stk_catalog::Catalog::get("duct.update").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("duct.update", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}

#[test]
fn lateral_without_edge_measures_to_near_side() {
    // Entscheid Auftraggeber 15.12.2026: ohne `edge` gilt `side_near` (Schema-Default).
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s);
    let x_of = |s: &mut S, edge: Option<&str>| -> f64 {
        let mut lat = json!({"datum": "WD-0001.achse", "distance": "300 mm"});
        if let Some(e) = edge {
            lat["edge"] = json!(e);
        }
        let env = upd(s, json!({"element": el, "lateral": lat, "dry_run": true}))
            .unwrap_or_else(|e| panic!("{e}"));
        env["result"]["ports"][0]["position"][0]
            .as_f64()
            .unwrap_or(f64::NAN)
    };
    let axis = x_of(&mut s, Some("axis"));
    let near = x_of(&mut s, None);
    assert!(((near - axis).abs() - 125.0).abs() < 0.01, "{axis} {near}");
    assert!((x_of(&mut s, Some("side_near")) - near).abs() < 0.01);
}
