//! Paket 24: `part.place` (C §6.0.5) am Leitbeispiel mit den Testkatalogen rund und Bauteile
//! (erfundene Testmasse). Kanäle mit Achse 400 mm unter UK Rohdecke DE-0001 (+13'000).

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
    assert_eq!(b.len(), 3, "{b:?}");
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= 0.01, "{a:?} {b:?}");
    }
}

fn place(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("part.place", v)
}

#[test]
fn insert_damper_splits_duct_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let el = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let env = place(
        &mut s,
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "system": "SY-0001",
               "placement": {"insert_into": {"element": el, "at": {"along": format!("{el}.achse"), "from": "start", "distance": "2000 mm"}}},
               "design": {"flow": "600 m3/h"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["id"], json!("AR-0001"), "{r}");
    assert_eq!(r["placement"], json!("insert_into"));
    assert_eq!(r["elements"], json!(["EL-0002"]));
    // male Klappe in female Rohr: direkt gesteckt, kein Nippel (A13)
    assert_eq!(r["connectors"], json!([]));
    assert_eq!(r["ports_open"], json!([]));
    assert_eq!(env["diff"]["created"], json!(2));
    assert_eq!(env["diff"]["modified"], json!(1));
    // Klappe mittig bei 2000 mm, Baulänge 300 → Ports bei y = 2850 und 3150
    same_pos(
        &port_pos(&mut s, "AR-0001.port[a]"),
        &[1000.0, 2850.0, 13000.0],
    );
    same_pos(
        &port_pos(&mut s, &format!("{el}.port[b]")),
        &[1000.0, 2850.0, 13000.0],
    );
    same_pos(
        &port_pos(&mut s, "EL-0002.port[a]"),
        &[1000.0, 3150.0, 13000.0],
    );
    same_pos(
        &port_pos(&mut s, "EL-0002.port[b]"),
        &[1000.0, 5000.0, 13000.0],
    );
    let part = get(&mut s, "AR-0001");
    assert_eq!(part["design"]["flow"], json!("600 m3/h"), "{part}");
    let rels = part["relations"].to_string();
    assert!(
        rels.contains("SY-0001") && rels.contains("EL-0002"),
        "{rels}"
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn insert_keeps_downstream_connection_and_adds_nipples() {
    let Some((_d, mut s)) = session() else { return };
    // Leitbeispiel-Zug: EL-0001 → Bogen EL-0003 → EL-0002
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    let env = place(
        &mut s,
        json!({"category": "silencer", "type": "lib:test.bauteil.schalldaempfer", "size": "250",
               "placement": {"insert_into": {"element": "EL-0001", "at": "EL-0001.achse.at[mm=3000]", "anchor": "port_a"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["id"], json!("SD-0001"), "{r}");
    // female an female → je ein Nippel
    assert_eq!(r["connectors"].as_array().map(Vec::len), Some(2), "{r}");
    // Die Verbindung zum Bogen hängt jetzt am Schwanzstück
    let tail = r["elements"][0].as_str().expect("tail").to_string();
    assert!(
        get(&mut s, &tail)["relations"]
            .to_string()
            .contains("EL-0003")
    );
    assert!(
        !get(&mut s, "EL-0001")["relations"]
            .to_string()
            .contains("EL-0003")
    );
    // port_a: Eintritt des Schalldämpfers bei 3000 mm, Kanal endet 80 mm (Nippel) davor
    same_pos(
        &port_pos(&mut s, "SD-0001.port[a]"),
        &[6300.0, 3000.0, 13350.0 - 125.0],
    );
    same_pos(
        &port_pos(&mut s, "EL-0001.port[b]"),
        &[6300.0, 2920.0, 13225.0],
    );
}

#[test]
fn terminal_on_port_and_on_point_with_host() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "160", [3000.0, 1000.0], [3000.0, 3000.0]);
    let env = place(
        &mut s,
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "placement": {"connector": format!("{el}.port[b]")}, "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["id"], json!("DL-0001"), "{r}");
    assert_eq!(r["connectors"], json!([]));
    assert_eq!(r["ports"][0]["position"], json!([3000.0, 3000.0, 13000.0]));
    assert_eq!(r["ports"][0]["normal"], json!([0.0, -1.0, 0.0]));
    // Frei an Achse B/2, UK Durchlass 600 mm unter UK Rohdecke, Host = Rohdecke (Referenz)
    let env = place(
        &mut s,
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160", "system": "SY-0001",
               "placement": {"point": {"intersect": ["grid:B", "grid:2"]}, "host": "DE-0001",
                             "height": {"edge": "bottom", "datum": "DE-0001.uk", "offset": "-600 mm"}},
               "design": {"flow": "125 m3/h"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["ports_open"], json!(["DL-0001.port[a]"]), "{r}");
    // Stutzen oben auf UK + Bauhöhe 250 mm
    assert_eq!(r["ports"][0]["position"], json!([6000.0, 6000.0, 13050.0]));
    assert_eq!(
        env["notes"][0],
        json!("UK = DE-0001 UK −600 mm → +2'300 (gebunden)")
    );
    // Host als EntityId-Feld (A20), weil Referenzobjekte schreibgeschützt sind
    let part = get(&mut s, "DL-0001");
    let host = part["placement"]["host"]
        .as_str()
        .expect("host")
        .to_string();
    assert_eq!(get(&mut s, &host)["id"], json!("DE-0001"), "{part}");
    // Mit edge top: OK Kasten = UK Decke −100 mm → Stutzen +13'300 − 0
    let env = place(
        &mut s,
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "placement": {"point": {"intersect": ["grid:C", "grid:2"]}, "rotation": "90°",
                             "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-100 mm"}},
               "dry_run": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["ports"][0]["position"],
        json!([12000.0, 6000.0, 13300.0])
    );
}

#[test]
fn errors_have_codes_and_fields() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let mut c = |v: Value| {
        let mut v = v;
        v["dry_run"] = json!(true);
        place(&mut s, v).expect_err("Fehler erwartet")
    };
    let ins =
        |at: &str| json!({"insert_into": {"element": el, "at": format!("{el}.achse.at[mm={at}]")}});
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.durchlass", "size": "400/160", "placement": ins("2000")}),
    );
    assert_eq!(e["error"]["field"], json!("/category"), "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "placement": ins("100")}),
    );
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT", "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "160", "placement": ins("2000")}),
    );
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
                     "placement": {"insert_into": {"element": el, "at": format!("{el}.achse.at[mm=2000]"), "anchor": "install_reference"}}}),
    );
    assert_eq!(
        e["error"]["field"],
        json!("/placement/insert_into/anchor"),
        "{e}"
    );
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "placement": ins("2000"),
                     "insulation": {"type": "lib:x.y", "thickness": "30 mm"}}),
    );
    assert_eq!(e["error"]["field"], json!("/insulation"), "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
                     "placement": {"insert_into": {"element": "DE-0001", "at": "DE-0001.achse.at[mm=10]"}}}),
    );
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = c(
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
                     "placement": {"point": {"intersect": ["grid:B", "grid:2"]}}}),
    );
    assert_eq!(e["error"]["field"], json!("/placement/height"), "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
                     "placement": {"point": {"intersect": ["grid:B", "grid:2"]}, "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "0 mm"}}}),
    );
    assert_eq!(e["error"]["field"], json!("/placement/height/edge"), "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "999", "placement": ins("2000")}),
    );
    assert_eq!(err_code(&e), "E_SIZE_NOT_IN_SERIES", "{e}");
    let e = c(
        json!({"category": "damper", "type": "lib:test.gibt.es_nicht", "size": "250", "placement": ins("2000")}),
    );
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
    let e = c(
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160", "system": "AN-0001",
                     "placement": {"connector": format!("{el}.port[b]")}}),
    );
    assert_eq!(e["error"]["field"], json!("/system"), "{e}");
    // Belegter Port: erst einen Durchlass stecken, dann noch einmal
    place(
        &mut s,
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
               "placement": {"connector": format!("{el}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let e = place(
        &mut s,
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
               "placement": {"connector": format!("{el}.port[b]")}, "dry_run": true}),
    )
    .expect_err("belegt");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    let entry = stk_catalog::Catalog::get("part.place").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
    }
    run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let ex = &exs[0];
    let env = place(&mut s, ex.input.clone()).unwrap_or_else(|e| panic!("{e}"));
    let want = ex.output.as_ref().expect("Ausgabe");
    for k in ["id", "placement", "elements", "connectors", "ports_open"] {
        assert_eq!(env["result"][k], want["result"][k], "{k}");
    }
}
