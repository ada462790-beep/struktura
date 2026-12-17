//! Paket 32: `fitting.update` (Bögen) am Leitbeispiel; Testkatalog rund (erfundene Masse).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run_with_bend(s: &mut S) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "5000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let el = env["result"]["elements"][0]
        .as_str()
        .expect("el")
        .to_string();
    s.call(
        "fitting.insert",
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"},
               "placement": {"connector": format!("{el}.port[b]")}, "orientation": {"rotation": "90°"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    "EL-0002".into()
}

fn port(s: &mut S, el: &str, name: &str) -> Value {
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0]["placement"]["ports"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"] == name).cloned())
        .unwrap_or(Value::Null)
}

fn close(a: &Value, b: [f64; 3], tol: f64) {
    for k in 0..3 {
        let x = a[k].as_f64().unwrap_or(f64::NAN);
        assert!((x - b[k]).abs() <= tol, "{a} {b:?}");
    }
}

#[test]
fn change_angle_keeps_plane_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let bend = run_with_bend(&mut s);
    // 90° nach +x: Ausgang bei (1000 + 290, 5000 + 290)
    close(
        &port(&mut s, &bend, "port[b]")["position"],
        [1290.0, 5290.0, 13000.0],
        0.01,
    );
    let env = s
        .call(
            "fitting.update",
            json!({"element": bend, "params": {"angle": "45°"}, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["changed"], json!(["angle"]), "{env}");
    let t = 250.0 * 22.5f64.to_radians().tan() + 40.0;
    let h = t * std::f64::consts::FRAC_1_SQRT_2;
    let pb = port(&mut s, &bend, "port[b]");
    close(&pb["position"], [1000.0 + h, 5000.0 + t + h, 13000.0], 0.01);
    close(&pb["normal"], [h / t, h / t, 0.0], 1e-6);
    close(
        &port(&mut s, &bend, "port[a]")["position"],
        [1000.0, 5000.0, 13000.0],
        0.01,
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let bend = run_with_bend(&mut s);
    let call = |s: &mut S, v: Value| s.call("fitting.update", v).expect_err("Fehler");
    let e = call(
        &mut s,
        json!({"element": bend, "params": {"angle": "37°"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    assert_eq!(e["error"]["field"], json!("/params/angle"));
    let e = call(
        &mut s,
        json!({"element": bend, "params": {"radius": "375 mm"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    assert_eq!(e["error"]["field"], json!("/params/radius"));
    let e = call(&mut s, json!({"element": bend, "dry_run": true}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(
        &mut s,
        json!({"element": "EL-0001", "params": {"angle": "45°"}, "dry_run": true}),
    );
    assert_eq!(e["error"]["field"], json!("/element"), "{e}");
    let e = call(
        &mut s,
        json!({"element": bend, "type": "lib:test.gibtsnicht", "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
    // beide Enden verbunden (Leitbeispiel-Zug, Bogen EL-0005)
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    let env = s
        .call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    let b2 = env["result"]["fittings"][0]["id"]
        .as_str()
        .expect("Bogen")
        .to_string();
    let e = call(
        &mut s,
        json!({"element": b2, "params": {"angle": "45°"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run_with_bend(&mut s);
    let entry = stk_catalog::Catalog::get("fitting.update").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("fitting.update", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
