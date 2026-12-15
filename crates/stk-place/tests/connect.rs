//! Paket 23: `connector.connect` (C §6.0.6) am Leitbeispiel mit den Testkatalogen rund und
//! Abzweig (erfundene Testmasse, keine Normwerte). Alle Kanäle liegen mit der Achse 400 mm unter
//! UK Rohdecke DE-0001 (+13'000), also frei unter dem Unterzug TR-0001.

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

/// Gerader Kanal von (x0, y0) nach (x1, y1) in mm; gibt die Kurz-ID zurück.
fn run(s: &mut S, size: &str, p0: [f64; 2], p1: [f64; 2]) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": size, "system": "SY-0001",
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

fn port_pos(s: &mut S, r: &str) -> Vec<f64> {
    let (el, port) = r.split_once('.').expect("ref");
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0]["placement"]["ports"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"] == port))
        .and_then(|p| p["position"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_f64)
        .collect()
}

fn same_pos(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), 3, "{a:?}");
    assert_eq!(b.len(), 3, "{b:?}");
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= 0.01, "{a:?} {b:?}");
    }
}

fn connect(s: &mut S, input: Value) -> Result<Value, Value> {
    s.call("connector.connect", input)
}

#[test]
fn straight_with_nipples_and_replay() {
    let Some((d, mut s)) = session() else { return };
    let a = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let b = run(&mut s, "250", [1000.0, 5000.0], [1000.0, 7000.0]);
    let env = connect(
        &mut s,
        json!({"a": format!("{a}.port[b]"), "b": format!("{b}.port[a]"), "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["connection"], json!("gerade"), "{r}");
    assert_eq!(r["elements"], json!(["EL-0003"]));
    // female an female → je ein Nippel (A13); Rohr dazwischen 2000 − 2 · 80 mm.
    assert_eq!(r["connectors"].as_array().map(Vec::len), Some(2), "{r}");
    assert_eq!(mmv(&r["lengths"][0]["axis"]), 1840.0);
    assert_eq!(r["ports_open"], json!([]));
    let n1 = r["connectors"][0]["id"].as_str().expect("n").to_string();
    same_pos(
        &port_pos(&mut s, &format!("{a}.port[b]")),
        &port_pos(&mut s, &format!("{n1}.port[a]")),
    );
    // Beide Ports sind jetzt belegt: ein zweiter Aufruf scheitert.
    let e = connect(
        &mut s,
        json!({"a": format!("{a}.port[b]"), "b": format!("{b}.port[a]"), "dry_run": true}),
    )
    .expect_err("belegt");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn l_and_z_connections() {
    let Some((_d, mut s)) = session() else { return };
    let a = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let l = run(&mut s, "250", [3000.0, 5000.0], [5000.0, 5000.0]);
    let z = run(&mut s, "250", [1500.0, 6000.0], [1500.0, 8000.0]);
    let env = connect(
        &mut s,
        json!({"a": format!("{a}.port[b]"), "b": format!("{l}.port[a]"), "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["connection"], json!("L"), "{env}");
    assert_eq!(env["result"]["fittings"][0]["angle"], json!("90°"));
    assert_eq!(env["result"]["elements"].as_array().map(Vec::len), Some(2));
    let env = connect(
        &mut s,
        json!({"a": format!("{a}.port[b]"), "b": format!("{z}.port[a]"), "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["connection"], json!("Z"), "{env}");
    // 500 mm Versatz auf 3000 mm: flachster Winkel 15°.
    assert_eq!(env["result"]["fittings"][0]["angle"], json!("15°"));
    assert_eq!(env["result"]["fittings"][1]["angle"], json!("15°"));
    let env = connect(
        &mut s,
        json!({"a": format!("{a}.port[b]"), "b": format!("{z}.port[a]"), "fittings": {"offset": "45°"}, "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["fittings"][0]["angle"], json!("45°"));
}

#[test]
fn saddle_does_not_split_the_duct() {
    let Some((_d, mut s)) = session() else { return };
    let main = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let br = run(&mut s, "160", [3000.0, 2000.0], [5000.0, 2000.0]);
    let env = connect(
        &mut s,
        json!({"a": format!("{main}.achse.at[mm=1000]"), "b": format!("{br}.port[a]"),
               "fittings": {"branch": "saddle"},
               "fitting": {"type": "lib:test.abzweig.sattel", "size": "250/160"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["fittings"][0]["kind"], json!("saddle"), "{r}");
    assert_eq!(
        r["fittings"][0]["rule"],
        json!("Abzweig Ø 160 auf Ø 250 → Sattel (ausdrücklich gewählt); Hauptkanal nicht geteilt")
    );
    assert_eq!(r["connection"], json!("gerade"));
    // Rohr vom Sattelstutzen (x = 1000 + 125 + 60) bis zum Nippel vor dem Abzweigkanal.
    assert_eq!(mmv(&r["lengths"][0]["axis"]), 3000.0 - 1185.0 - 80.0);
    assert_eq!(env["diff"]["modified"], json!(1));
    // Hauptkanal bleibt ein Stück und hat einen neuen Port.
    let seat = port_pos(&mut s, &format!("{main}.port[abzweig_1]"));
    same_pos(&seat, &[1125.0, 2000.0, 13000.0]);
    let sid = r["fittings"][0]["id"].as_str().expect("sattel").to_string();
    same_pos(&seat, &port_pos(&mut s, &format!("{sid}.port[a]")));
    same_pos(
        &port_pos(&mut s, &format!("{sid}.port[b]")),
        &[1185.0, 2000.0, 13000.0],
    );
    assert!(
        env["notes"][0]
            .as_str()
            .is_some_and(|n| n.contains("nicht geteilt"))
    );
    // Ohne ausdrücklichen Sattel: Typ des Kanals hat kein system.saddle.
    let br2 = run(&mut s, "160", [3000.0, 2600.0], [5000.0, 2600.0]);
    let e = connect(
        &mut s,
        json!({"a": format!("{main}.achse.at[mm=1600]"), "b": format!("{br2}.port[a]"), "dry_run": true}),
    )
    .expect_err("kein sattel");
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    // Vorzugstyp findet den Sattel; zweiter Abzweig bekommt port[abzweig_2].
    let env = connect(
        &mut s,
        json!({"a": format!("{main}.achse.at[mm=1600]"), "b": format!("{br2}.port[a]"),
               "fittings": {"prefer_types": ["lib:test.abzweig.sattel"]}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        env["notes"][0]
            .as_str()
            .is_some_and(|n| n.contains("port[abzweig_2]")),
        "{env}"
    );
}

#[test]
fn errors_have_codes_and_fields() {
    let Some((_d, mut s)) = session() else { return };
    let a = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let small = run(&mut s, "160", [1000.0, 5000.0], [1000.0, 7000.0]);
    let skew = run(&mut s, "250", [3000.0, 4000.0], [3000.0, 6000.0]);
    let near = run(&mut s, "250", [1300.0, 3300.0], [1300.0, 5000.0]);
    let mut c = |v: Value| {
        let mut v = v;
        v["dry_run"] = json!(true);
        connect(&mut s, v).expect_err("Fehler erwartet")
    };
    // Reduktion fehlt
    let e = c(json!({"a": format!("{a}.port[b]"), "b": format!("{small}.port[a]")}));
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    // b liegt hinter a (Achsen parallel, gleiche Richtung)
    let e = c(json!({"a": format!("{a}.port[b]"), "b": format!("{skew}.port[b]")}));
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT", "{e}");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"],
        json!("duct.create_polyline")
    );
    // Z zu kurz: 300 mm seitlich auf 300 mm
    let e = c(json!({"a": format!("{a}.port[b]"), "b": format!("{near}.port[a]")}));
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT", "{e}");
    // Flexschlauch, T-Stück, b als Abzweigstelle, selbes Element
    let e = c(
        json!({"a": format!("{a}.port[b]"), "b": format!("{skew}.port[a]"), "fittings": {"terminal_link": "flex"}}),
    );
    assert_eq!(e["error"]["field"], json!("/fittings/terminal_link"));
    let e = c(
        json!({"a": format!("{a}.achse.at[mm=500]"), "b": format!("{skew}.port[a]"), "fittings": {"branch": "tee"}}),
    );
    assert_eq!(e["error"]["field"], json!("/fittings/branch"));
    let e = c(json!({"a": format!("{a}.port[b]"), "b": format!("{a}.achse.at[mm=500]")}));
    assert_eq!(e["error"]["field"], json!("/b"));
    let e = c(json!({"a": format!("{a}.port[a]"), "b": format!("{a}.port[b]")}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    // Abzweig ausserhalb des Kanals, offset_piece, unbekannter Port
    let e = c(
        json!({"a": format!("{a}.achse.at[mm=1990]"), "b": format!("{small}.port[a]"),
                     "fitting": {"type": "lib:test.abzweig.sattel", "size": "250/160"}}),
    );
    assert_eq!(err_code(&e), "E_OUT_OF_RANGE", "{e}");
    let e = c(
        json!({"a": format!("{a}.port[b]"), "b": format!("{near}.port[a]"), "fittings": {"offset": "offset_piece"}}),
    );
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    let e = c(json!({"a": format!("{a}.port[x]"), "b": format!("{near}.port[a]")}));
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    let entry = stk_catalog::Catalog::get("connector.connect").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
    }
    run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    run(&mut s, "250", [3000.0, 5000.0], [5000.0, 5000.0]);
    let ex = &exs[0];
    let env = connect(&mut s, ex.input.clone()).unwrap_or_else(|e| panic!("{e}"));
    let want = ex.output.as_ref().expect("Ausgabe");
    for k in ["elements", "connection", "ports_open", "connectors"] {
        assert_eq!(env["result"][k], want["result"][k], "{k}");
    }
    assert_eq!(
        env["result"]["fittings"][0]["rule"],
        want["result"]["fittings"][0]["rule"]
    );
}
