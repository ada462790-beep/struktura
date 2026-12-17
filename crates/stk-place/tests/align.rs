//! Paket 42: `entity.align` am Leitbeispiel (UK DE-0001 +13'400, FBOK 3.OG +10'500).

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

fn get(s: &mut S, el: &str) -> Value {
    s.call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["items"][0]
        .clone()
}

fn axis(s: &mut S, el: &str) -> Vec<Vec<f64>> {
    get(s, el)["placement"]["axis"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            p.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .collect()
        })
        .collect()
}

#[test]
fn whole_run_to_new_height_and_replay() {
    let Some((d, mut s)) = session() else { return };
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    // OK Kanal 150 statt 50 mm unter UK Rohdecke: Achse 13225 → 13125
    let env = s
        .call(
            "entity.align",
            json!({"refs": ["EL-0001", "EL-0003", "EL-0002"],
                   "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-150 mm"}, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["offset"], json!([0.0, 0.0, -100.0]), "{r}");
    assert_eq!(r["axis_z"], json!(13125.0));
    assert_eq!(
        r["bound"],
        json!([{"element": "EL-0001", "height": true, "lateral": false}, {"element": "EL-0002", "height": true, "lateral": false}]),
        "{r}"
    );
    assert_eq!(axis(&mut s, "EL-0002")[0][2], 13125.0);
    assert_eq!(
        get(&mut s, "EL-0001")["run"]["height"]["offset"],
        json!("-150 mm")
    );
    drop(s);
    assert!(
        stk_core::replay(&d.path().join("p.stk"))
            .expect("replay")
            .identical()
    );
}

#[test]
fn lateral_to_grid_axis() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, [1000.0, 1000.0], [1000.0, 4000.0]);
    let env = s
        .call(
            "entity.align",
            json!({"refs": [el], "lateral": {"edge": "side_near", "datum": "grid:B", "distance": "375 mm"}, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["bound"][0]["lateral"], json!(true), "{env}");
    // Seite nahe 375 mm vor Achse B (x = 6000): Achse bei 6000 − 375 − 125 = 5500
    let ax = axis(&mut s, &el);
    assert_eq!(ax[0][0], 5500.0, "{ax:?}");
    assert_eq!(ax[1][1], 4000.0);
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    let on_b = run(&mut s, [6000.0, 7000.0], [6000.0, 9000.0]);
    let call = |s: &mut S, v: Value| s.call("entity.align", v).expect_err("Fehler");
    let h = json!({"edge": "top", "datum": "DE-0001.uk", "offset": "-150 mm"});
    let e = call(&mut s, json!({"refs": ["EL-0001"], "dry_run": true}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(
        &mut s,
        json!({"refs": ["EL-0003", "EL-0001", "EL-0002"], "height": h, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(
        &mut s,
        json!({"refs": ["EL-0001"], "height": h, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    let e = call(
        &mut s,
        json!({"refs": [on_b], "lateral": {"edge": "axis", "datum": "grid:2", "distance": "0 mm"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(
        &mut s,
        json!({"refs": [on_b], "lateral": {"edge": "axis", "datum": "grid:B", "distance": "500 mm"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_AMBIGUOUS_REF", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run(&mut s, [1000.0, 1000.0], [1000.0, 4000.0]);
    let entry = stk_catalog::Catalog::get("entity.align").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("entity.align", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
