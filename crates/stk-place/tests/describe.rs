//! Paket 40: `network.describe` – Teilstrecken vom Anfang bis zu den Endpunkten.

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run(s: &mut S, size: &str, p0: [f64; 2], p1: [f64; 2]) -> String {
    let env = s
        .call(
            "duct.create",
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

fn describe(s: &mut S, v: Value) -> Value {
    s.call("network.describe", v)
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone()
}

#[test]
fn branch_with_terminal_and_open_end() {
    let Some((_d, mut s)) = session() else { return };
    let main = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let br = run(&mut s, "160", [3000.0, 2000.0], [5000.0, 2000.0]);
    s.call(
        "connector.connect",
        json!({"a": format!("{main}.achse.at[mm=1000]"), "b": format!("{br}.port[a]"),
               "fittings": {"branch": "saddle"},
               "fitting": {"type": "lib:test.abzweig.sattel", "size": "250/160"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let tail = run(&mut s, "250", [1000.0, 3500.0], [1000.0, 5000.0]);
    s.call(
        "connector.connect",
        json!({"a": format!("{main}.port[b]"), "b": format!("{tail}.port[a]"), "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "part.place",
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "placement": {"connector": format!("{br}.port[b]")}, "design": {"flow": "125 m3/h"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // Ohne from: erstes Element mit offenem Ende und höchstens einem Nachbarn (Ende des Hauptzugs)
    let r = describe(&mut s, json!({"system": "SY-0001"}));
    assert_eq!(r["root"], json!(tail), "{r}");
    assert_eq!(r["total_flow"], json!(125.0), "{r}");
    // Ab dem Hauptkanal: verzweigt in Sattelabgang und Weiterführung
    let r = describe(&mut s, json!({"system": "SY-0001", "from": main}));
    assert_eq!(r["root"], json!(main), "{r}");
    let segs = r["segments"].as_array().cloned().unwrap_or_default();
    assert_eq!(segs[0]["end"], json!("branch"), "{r}");
    assert_eq!(segs[0]["children"].as_array().map(Vec::len), Some(2), "{r}");
    assert_eq!(r["total_flow"], json!(125.0), "{r}");
    let term = segs
        .iter()
        .find(|s| s["end"] == "terminal")
        .expect("Endpunkt");
    assert_eq!(term["parts"], json!(["DL-0001"]), "{term}");
    assert_eq!(term["flow"], json!(125.0));
    assert!(
        segs.iter()
            .any(|s| s["end"] == "open" && s["elements"].to_string().contains(&tail)),
        "{r}"
    );
    assert_eq!(r["cycle"], json!(false));
    assert_eq!(r["unreached"], json!([]));
    assert!(
        r["lines"][1]
            .as_str()
            .is_some_and(|l| l.starts_with("TS-1 ")),
        "{r}"
    );
    // Ab dem Durchlass gelesen: Wurzel ist DL-0001
    let r = describe(&mut s, json!({"system": "SY-0001", "from": "DL-0001"}));
    assert_eq!(r["root"], json!("DL-0001"), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let el = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let call = |s: &mut S, v: Value| s.call("network.describe", v).expect_err("Fehler");
    let e = call(&mut s, json!({"system": el}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(&mut s, json!({"system": "SY-0001", "from": "DE-0001"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(&mut s, json!({"system": "SY-0999"}));
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run(&mut s, "250", [1000.0, 1000.0], [1000.0, 3000.0]);
    let entry = stk_catalog::Catalog::get("network.describe").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("network.describe", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
