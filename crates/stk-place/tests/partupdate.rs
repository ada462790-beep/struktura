//! Paket 34: `part.update` am Leitbeispiel mit den Testkatalogen rund und Bauteile (erfundene
//! Testmasse). Kanäle mit Achse 400 mm unter UK Rohdecke DE-0001 (+13'000).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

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

fn get(s: &mut S, el: &str) -> Value {
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0].clone()
}

fn port_pos(s: &mut S, r: &str) -> Vec<f64> {
    let (el, port) = r.split_once('.').expect("ref");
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
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= 0.01, "{a:?} {b:?}");
    }
}

/// Klappe 250 mittig bei 2000 mm in einen Kanal y 1000 → 5000 (Ports bei y 2850 / 3150).
fn damper_in_duct(s: &mut S, distance: &str) -> String {
    let el = run(s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    s.call(
        "part.place",
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "system": "SY-0001",
               "placement": {"insert_into": {"element": el, "at": {"along": format!("{el}.achse"), "from": "start", "distance": distance}}},
               "design": {"flow": "600 m3/h"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    el
}

fn upd(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("part.update", v)
}

#[test]
fn longer_type_moves_duct_ends_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let el = damper_in_duct(&mut s, "2000 mm");
    let env = upd(
        &mut s,
        json!({"element": "AR-0001", "type": "lib:test.bauteil.regler",
               "design": {"flow": "650 m3/h", "dp": "40 Pa"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["changed"], json!(["type", "design"]), "{r}");
    assert_eq!(r["adjusted"], json!([el, "EL-0002"]), "{r}");
    assert_eq!(r["ports_open"], json!([]), "{r}");
    // Mitte bleibt bei 3000; Baulänge 400 → Ports bei 2800 / 3200, Kanalenden folgen.
    same_pos(
        &port_pos(&mut s, "AR-0001.port[a]"),
        &[1000.0, 2800.0, 13000.0],
    );
    same_pos(
        &port_pos(&mut s, "AR-0001.port[b]"),
        &[1000.0, 3200.0, 13000.0],
    );
    same_pos(
        &port_pos(&mut s, &format!("{el}.port[b]")),
        &[1000.0, 2800.0, 13000.0],
    );
    same_pos(
        &port_pos(&mut s, "EL-0002.port[a]"),
        &[1000.0, 3200.0, 13000.0],
    );
    let part = get(&mut s, "AR-0001");
    assert_eq!(
        part["catalog_item"]["type"],
        json!("lib:test.bauteil.regler"),
        "{part}"
    );
    assert_eq!(
        part["design"],
        json!({"flow": "650 m3/h", "dp": "40 Pa"}),
        "{part}"
    );
    // null entfernt einen Auslegungswert
    upd(
        &mut s,
        json!({"element": "AR-0001", "design": {"dp": null}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        get(&mut s, "AR-0001")["design"],
        json!({"flow": "650 m3/h"})
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn rotate_terminal_free_and_on_port() {
    let Some((_d, mut s)) = session() else { return };
    // Frei gesetzter Durchlass: Drehung um die Senkrechte durch den Ursprung, ohne design-Komponente
    s.call(
        "part.place",
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "placement": {"point": {"xyz": ["2000 mm", "2000 mm", "12000 mm"]}}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = upd(
        &mut s,
        json!({"element": "DL-0001", "rotation": "90°", "design": {"flow": "125 m3/h"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["changed"],
        json!(["rotation", "design"]),
        "{env}"
    );
    assert_eq!(env["result"]["ports_open"], json!(["DL-0001.port[a]"]));
    let part = get(&mut s, "DL-0001");
    let x: Vec<f64> = part["placement"]["axes"]["x"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    same_pos(&x, &[0.0, 1.0, 0.0]);
    assert_eq!(part["design"], json!({"flow": "125 m3/h"}));
    // Am Port gesteckt: Drehung um die Portachse, der Port bleibt
    let el = run(&mut s, "160", [3000.0, 1000.0], [3000.0, 3000.0]);
    s.call(
        "part.place",
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "placement": {"connector": format!("{el}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let before = port_pos(&mut s, "DL-0002.port[a]");
    let env = upd(
        &mut s,
        json!({"element": "DL-0002", "rotation": "45°", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["adjusted"], json!([]), "{env}");
    same_pos(&port_pos(&mut s, "DL-0002.port[a]"), &before);
}

#[test]
fn refuses_what_does_not_fit() {
    let Some((_d, mut s)) = session() else { return };
    let el = damper_in_duct(&mut s, "2000 mm");
    // Andere Grösse an verbundenen Ports: Ø passt nicht mehr
    let e = upd(
        &mut s,
        json!({"element": "AR-0001", "size": "160", "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    // Kein Bauteil
    let e = upd(
        &mut s,
        json!({"element": el, "rotation": "90°", "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    // Nichts zu ändern
    let e = upd(&mut s, json!({"element": "AR-0001", "dry_run": true})).expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    // Typ fehlt
    let e = upd(
        &mut s,
        json!({"element": "AR-0001", "type": "lib:test.bauteil.gibtsnicht", "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
    // Grösse nicht in der Reihe
    let e = upd(
        &mut s,
        json!({"element": "AR-0001", "size": "999", "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_SIZE_NOT_IN_SERIES", "{e}");
}

#[test]
fn longer_type_near_duct_start_does_not_fit() {
    let Some((_d, mut s)) = session() else { return };
    // Klappe mittig bei 200 mm: Kanalkopf nur 50 mm lang; 400 mm Baulänge frisst ihn auf
    damper_in_duct(&mut s, "200 mm");
    let e = upd(
        &mut s,
        json!({"element": "AR-0001", "type": "lib:test.bauteil.regler", "dry_run": true}),
    )
    .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    damper_in_duct(&mut s, "2000 mm");
    let entry = stk_catalog::Catalog::get("part.update").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("part.update", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
