//! Paket 30: `duct.resize` am Leitbeispiel (Testkataloge rund und Formstücke; erfundene Masse).
//! Leitbeispiel-Zug: EL-0001 → Bogen EL-0003 (male) → EL-0002.

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn zug(s: &mut S) {
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
}

fn short_run(s: &mut S, y1: f64) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", format!("{y1} mm"), "0 mm"]}],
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

fn rs(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("duct.resize", v)
}

#[test]
fn shrink_next_to_bend_inserts_reducer_and_replays() {
    let Some((d, mut s)) = session() else { return };
    zug(&mut s);
    let before = get(&mut s, "EL-0001")["placement"]["ports"][1]["position"].clone();
    let env = rs(
        &mut s,
        json!({"element": "EL-0001", "size": "200", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["size"], json!("200"), "{r}");
    assert_eq!(
        r["fittings"][0]["type"],
        json!("lib:test.formstueck.reduktion_muffe"),
        "{r}"
    );
    assert_eq!(r["fittings"][0]["at"], json!("EL-0003.port[a]"));
    let red = r["fittings"][0]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    // Kanal endet 180 mm früher, Reduktion sitzt dazwischen
    let el = get(&mut s, "EL-0001");
    assert_eq!(el["catalog_item"]["size"], json!("200"));
    let pb = &el["placement"]["ports"][1];
    assert_eq!(pb["d"].as_f64(), Some(200.0));
    let dy = before[1].as_f64().unwrap_or(0.0) - pb["position"][1].as_f64().unwrap_or(0.0);
    assert!((dy - 180.0).abs() < 0.01, "{before} {pb}");
    let l = s
        .call("connector.list", json!({"refs": [red]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let to: Vec<&str> = l["result"]["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| p["connected_to"].as_str())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(to, vec!["EL-0003.port[a]", "EL-0001.port[b]"], "{l}");
    let open = s
        .call("network.open_ends", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(open["result"]["count"], json!(2), "{open}");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn free_duct_just_changes_size() {
    let Some((_d, mut s)) = session() else { return };
    let el = short_run(&mut s, 5000.0);
    let env = rs(&mut s, json!({"element": el, "size": "315", "apply": true}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["fittings"], json!([]), "{env}");
    assert_eq!(
        get(&mut s, &el)["placement"]["ports"][0]["d"].as_f64(),
        Some(315.0)
    );
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    zug(&mut s);
    let call = |s: &mut S, v: Value| rs(s, v).expect_err("Fehler");
    let e = call(
        &mut s,
        json!({"element": "EL-0001", "size": "250", "dry_run": true}),
    );
    assert_eq!(e["error"]["field"], json!("/size"), "{e}");
    let e = call(
        &mut s,
        json!({"element": "EL-0001", "size": "200", "scope": "run", "dry_run": true}),
    );
    assert_eq!(e["error"]["field"], json!("/scope"), "{e}");
    let e = call(
        &mut s,
        json!({"element": "EL-0001", "size": "999", "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_SIZE_NOT_IN_SERIES", "{e}");
    let e = call(
        &mut s,
        json!({"element": "EL-0003", "size": "200", "dry_run": true}),
    );
    assert_eq!(e["error"]["field"], json!("/element"), "{e}");
    let e = call(
        &mut s,
        json!({"element": "EL-0001", "size": "200", "fittings": {"mode": "none"}, "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    assert_eq!(e["error"]["field"], json!("/fittings/mode"));
    // grösser: 315/250 gibt es nur male/male → am male Bogen bräuchte es eine Muffe
    let e = call(
        &mut s,
        json!({"element": "EL-0001", "size": "315", "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    assert!(e.to_string().contains("Muffe"), "{e}");
    // zu kurz für die Reduktion
    let el = short_run(&mut s, 1150.0);
    s.call(
        "fitting.insert",
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"},
               "placement": {"connector": format!("{el}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let e = call(
        &mut s,
        json!({"element": el, "size": "200", "dry_run": true}),
    );
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    zug(&mut s);
    let entry = stk_catalog::Catalog::get("duct.resize").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("duct.resize", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
