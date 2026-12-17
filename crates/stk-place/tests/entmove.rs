//! Paket 35: `entity.move` am Leitbeispiel mit den Testkatalogen (erfundene Testmasse).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn get(s: &mut S, el: &str) -> Value {
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0].clone()
}

fn port_pos(s: &mut S, el: &str, port: &str) -> Vec<f64> {
    get(s, el)["placement"]["ports"]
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

/// Leitbeispiel-Zug: EL-0001 → Bogen EL-0003 → EL-0002
fn leit(s: &mut S) {
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
}

fn mv(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("entity.move", v)
}

#[test]
fn move_whole_run_keeps_connections_and_replays() {
    let Some((d, mut s)) = session() else { return };
    leit(&mut s);
    let before: Vec<Vec<f64>> = [
        ("EL-0001", "port[a]"),
        ("EL-0003", "port[b]"),
        ("EL-0002", "port[b]"),
    ]
    .iter()
    .map(|(e, p)| port_pos(&mut s, e, p))
    .collect();
    let env = mv(
        &mut s,
        json!({"refs": ["EL-0001", "EL-0003", "EL-0002"], "offset": ["0 mm", "500 mm", "0 mm"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["moved"],
        json!(["EL-0001", "EL-0003", "EL-0002"]),
        "{env}"
    );
    assert_eq!(env["result"]["unbound"], json!([]));
    assert_eq!(env["diff"]["modified"], json!(3));
    for ((e, p), b) in [
        ("EL-0001", "port[a]"),
        ("EL-0003", "port[b]"),
        ("EL-0002", "port[b]"),
    ]
    .iter()
    .zip(&before)
    {
        same_pos(&port_pos(&mut s, e, p), &[b[0], b[1] + 500.0, b[2]]);
    }
    // Verbindungen innerhalb der Auswahl bleiben
    assert!(
        get(&mut s, "EL-0001")["relations"]
            .to_string()
            .contains("EL-0003")
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn part_by_points_and_vertical_duct_shift_unbind_height() {
    let Some((_d, mut s)) = session() else { return };
    s.call(
        "part.place",
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160", "system": "SY-0001",
               "placement": {"point": {"intersect": ["grid:B", "grid:2"]},
                             "height": {"edge": "bottom", "datum": "DE-0001.uk", "offset": "-600 mm"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = mv(
        &mut s,
        json!({"refs": ["DL-0001"], "from": {"intersect": ["grid:B", "grid:2"]},
               "to": {"intersect": ["grid:C", "grid:2"]}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["unbound"], json!(["DL-0001"]), "{env}");
    let off = env["result"]["offset"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let dx = off[0].as_f64().unwrap_or(0.0);
    assert!(dx.abs() > 1.0 && off[2].as_f64() == Some(0.0), "{env}");
    // Stutzen wie in part.place-Test bei (6000, 6000, 13050), jetzt um dx verschoben
    same_pos(
        &port_pos(&mut s, "DL-0001", "port[a]"),
        &[6000.0 + dx, 6000.0, 13050.0],
    );
    let part = get(&mut s, "DL-0001");
    assert!(part["placement"]["height"].is_null(), "{part}");
    assert!(part["placement"]["point"]["xyz"].is_array(), "{part}");
    // Leitzug senkrecht verschieben: gebundene Höhe wird gelöst
    leit(&mut s);
    let env = mv(
        &mut s,
        json!({"refs": ["EL-0001", "EL-0002", "EL-0003"], "offset": ["0 mm", "0 mm", "-100 mm"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["unbound"],
        json!(["EL-0001", "EL-0002"]),
        "{env}"
    );
}

#[test]
fn refuses_outside_connections_and_bad_input() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    let e = mv(
        &mut s,
        json!({"refs": ["EL-0001"], "offset": ["0 mm", "100 mm", "0 mm"], "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    let e = mv(
        &mut s,
        json!({"refs": ["EL-0001"], "offset": ["0 mm", "0 mm", "0 mm"],
               "from": {"xyz": ["0 mm", "0 mm", "0 mm"]}, "to": {"xyz": ["1 mm", "0 mm", "0 mm"]}, "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = mv(&mut s, json!({"refs": ["EL-0001", "EL-0002", "EL-0003"], "offset": ["0 mm", "0 mm", "0 mm"], "dry_run": true}))
        .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = mv(
        &mut s,
        json!({"refs": ["DE-0001"], "offset": ["0 mm", "100 mm", "0 mm"], "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = mv(
        &mut s,
        json!({"refs": ["EL-0999"], "offset": ["0 mm", "100 mm", "0 mm"], "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    let entry = stk_catalog::Catalog::get("entity.move").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("entity.move", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
