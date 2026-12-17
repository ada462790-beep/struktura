//! Paket 25: `fitting.insert` (C §6.0.7) am Leitbeispiel mit den Testkatalogen rund und
//! Formstücke (erfundene Testmasse). Kanal mit Achse 400 mm unter UK Rohdecke DE-0001 (+13'000).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run(s: &mut S, size: &str) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": size, "system": "SY-0001",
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
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0].clone()
}

fn port(s: &mut S, r: &str) -> Value {
    let (el, port) = r.split_once('.').expect("ref");
    get(s, el)["placement"]["ports"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"] == port).cloned())
        .unwrap_or(Value::Null)
}

fn same(a: &Value, b: [f64; 3], tol: f64) {
    let a: Vec<f64> = a
        .as_array()
        .map(|x| x.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    assert_eq!(a.len(), 3, "{a:?}");
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= tol, "{a:?} {b:?}");
    }
}

fn ins(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("fitting.insert", v)
}

#[test]
fn bend_45_with_rotation_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let el = run(&mut s, "250");
    let env = ins(
        &mut s,
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "45°"},
               "placement": {"connector": format!("{el}.port[b]")}, "orientation": {"rotation": "90°"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["fittings"][0]["id"], json!("EL-0002"), "{r}");
    assert_eq!(r["fittings"][0]["angle"], json!("45°"));
    assert_eq!(r["fittings"][0]["auto"], json!(false));
    assert_eq!(r["ports_open"], json!(["EL-0002.port[b]"]));
    // t = r·tan(22,5°) + Einstecktiefe = 250·0,41421 + 40 = 143,553 mm; Drehung 90° → nach +x
    let t = 250.0 * (22.5f64).to_radians().tan() + 40.0;
    let h = t * std::f64::consts::FRAC_1_SQRT_2;
    same(
        &port(&mut s, "EL-0002.port[a]")["position"],
        [1000.0, 5000.0, 13000.0],
        0.01,
    );
    let pb = port(&mut s, "EL-0002.port[b]");
    same(&pb["position"], [1000.0 + h, 5000.0 + t + h, 13000.0], 0.01);
    same(&pb["normal"], [h / t, h / t, 0.0], 1e-6);
    let f = get(&mut s, "EL-0002");
    assert_eq!(f["fitting"]["kind"], json!("bend"), "{f}");
    let rels = f["relations"].to_string();
    assert!(rels.contains("SY-0001"), "{rels}");
    let duct = get(&mut s, &el)["relations"].to_string();
    assert!(duct.contains("EL-0002"), "{duct}");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn bend_outlet_towards_point() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "250");
    // Ziel unter dem Kanal: der Bogen zeigt nach unten (−z)
    let env = ins(
        &mut s,
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": 90},
               "placement": {"connector": format!("{el}.port[b]")},
               "orientation": {"outlet_towards": {"xyz": ["1000 mm", "9000 mm", "0 mm"]}}, "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let pb = &env["result"]["ports"][1];
    assert_eq!(pb["name"], json!("EL-0002.port[b]"), "{env}");
    same(&pb["normal"], [0.0, 0.0, -1.0], 1e-6);
    // 90°: t = 250 + 40
    same(&pb["position"], [1000.0, 5290.0, 12710.0], 0.01);
}

#[test]
fn bend_angle_not_in_series_gives_alternatives() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "250");
    let e = ins(
        &mut s,
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "37°"},
               "placement": {"connector": format!("{el}.port[b]")}, "dry_run": true}),
    )
    .expect_err("37°");
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    assert_eq!(e["error"]["field"], json!("/params/angle"));
    let txt = e.to_string();
    assert!(txt.contains("30°") && txt.contains("45°"), "{txt}");
    // Winkel fehlt
    let e = ins(
        &mut s,
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250",
               "placement": {"connector": format!("{el}.port[b]")}, "dry_run": true}),
    )
    .expect_err("ohne Winkel");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    // anderer Radius
    let e = ins(
        &mut s,
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "45°", "radius": "375 mm"},
               "placement": {"connector": format!("{el}.port[b]")}, "dry_run": true}),
    )
    .expect_err("Radius");
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
}

#[test]
fn reduction_and_end_cap() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "250");
    let env = ins(
        &mut s,
        json!({"kind": "reduction", "type": "lib:test.formstueck.reduktion", "size": "250/160",
               "placement": {"connector": format!("{el}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["ports_open"],
        json!(["EL-0002.port[b]"]),
        "{env}"
    );
    let pb = port(&mut s, "EL-0002.port[b]");
    same(&pb["position"], [1000.0, 5200.0, 13000.0], 0.01);
    assert_eq!(pb["d"].as_f64(), Some(160.0));
    // Endkappe am Anfang des Kanals
    let env = ins(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.formstueck.endkappe", "size": "250",
               "placement": {"connector": format!("{el}.port[a]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["ports_open"], json!([]), "{env}");
    same(
        &port(&mut s, "EL-0003.port[a]")["normal"],
        [0.0, 1.0, 0.0],
        1e-6,
    );
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "250");
    let c = format!("{el}.port[b]");
    let call = |s: &mut S, v: Value| ins(s, v).expect_err("Fehler");
    // Art nicht umgesetzt
    let e = call(
        &mut s,
        json!({"kind": "tee", "type": "lib:test.rund.bogen", "size": "250", "placement": {"connector": c}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/kind"));
    // Typ passt nicht zur Art
    let e = call(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.rund.bogen", "size": "250", "placement": {"connector": c}, "dry_run": true}),
    );
    assert_eq!(e["error"]["field"], json!("/type"), "{e}");
    // anderer Durchmesser
    let e = call(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.formstueck.endkappe", "size": "160", "placement": {"connector": c}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    // Punkt-Platzierung folgt
    let e = call(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.formstueck.endkappe", "size": "250", "placement": {"point": {"xyz": ["0 mm", "0 mm", "0 mm"]}}, "dry_run": true}),
    );
    assert_eq!(e["error"]["field"], json!("/placement"), "{e}");
    // male an male: Endkappe an den Bogen-Ausgang
    ins(&mut s, json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"}, "placement": {"connector": c}, "apply": true}))
        .unwrap_or_else(|e| panic!("{e}"));
    let e = call(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.formstueck.endkappe", "size": "250", "placement": {"connector": "EL-0002.port[b]"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    // Port belegt
    let e = call(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.formstueck.endkappe", "size": "250", "placement": {"connector": c}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    // unbekannter Typ
    let e = call(
        &mut s,
        json!({"kind": "end_cap", "type": "lib:test.gibtsnicht", "size": "250", "placement": {"connector": c}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    let entry = stk_catalog::Catalog::get("fitting.insert").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
    }
    run(&mut s, "250");
    for ex in &exs {
        let want = ex.output.as_ref().expect("Ausgabe");
        match ins(&mut s, ex.input.clone()) {
            Ok(env) => {
                for k in ["fittings", "ports_open"] {
                    assert_eq!(env["result"][k], want["result"][k], "{k}");
                }
            }
            Err(e) => assert_eq!(e["error"]["code"], want["error"]["code"], "{e}"),
        }
    }
}
