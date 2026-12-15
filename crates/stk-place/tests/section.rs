//! Paket 39: `view.section_text` am Leitbeispiel (UK DE-0001 +13'400, FBOK 3.OG +10'500).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn duct(s: &mut S) {
    s.call(
        "duct.create",
        json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
               "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "4000 mm", "0 mm"]}],
                         "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

fn item<'a>(r: &'a Value, id: &str) -> Option<&'a Value> {
    r["items"]
        .as_array()
        .and_then(|a| a.iter().find(|i| i["ref"] == id))
}

#[test]
fn cuts_duct_and_slab() {
    let Some((_d, mut s)) = session() else { return };
    duct(&mut s);
    let env = s
        .call(
            "view.section_text",
            json!({"from": {"xyz": ["0 mm", "2000 mm", "0 mm"]}, "to": {"xyz": ["12000 mm", "2000 mm", "0 mm"]}}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["length"], json!(12000.0), "{r}");
    let el = item(r, "EL-0001").expect("Kanal geschnitten");
    assert_eq!(el["s"], json!([875.0, 1125.0]), "{el}");
    assert_eq!(el["z"], json!([12875.0, 13125.0]), "{el}");
    assert_eq!(el["layer"], json!("model"));
    assert_eq!(el["kote"], json!(["+2'375", "+2'625"]), "{el}");
    let de = item(r, "DE-0001").expect("Decke geschnitten");
    assert_eq!(de["z"][0], json!(13400.0), "{de}");
    assert_eq!(de["layer"], json!("reference"));
    assert!(
        r["text"].as_array().is_some_and(|t| t
            .iter()
            .any(|l| l.as_str().is_some_and(|l| l.starts_with("EL-0001 duct")))),
        "{r}"
    );
    // Schnitt neben dem Kanal: ohne Tiefe nicht, mit 1000 mm Tiefe schon
    let off = json!({"from": {"xyz": ["0 mm", "500 mm", "0 mm"]}, "to": {"xyz": ["3000 mm", "500 mm", "0 mm"]}});
    let r = s
        .call("view.section_text", off.clone())
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone();
    assert!(item(&r, "EL-0001").is_none(), "{r}");
    let mut deep = off;
    deep["depth"] = json!("1000 mm");
    let r = s
        .call("view.section_text", deep)
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone();
    assert!(item(&r, "EL-0001").is_some(), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = s
        .call("view.section_text", json!({"from": {"xyz": ["0 mm", "0 mm", "0 mm"]}, "to": {"xyz": ["0 mm", "0 mm", "100 mm"]}}))
        .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = s
        .call("view.section_text", json!({"from": {"intersect": ["grid:Q", "grid:2"]}, "to": {"xyz": ["0 mm", "0 mm", "0 mm"]}}))
        .expect_err("Fehler");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    duct(&mut s);
    let entry = stk_catalog::Catalog::get("view.section_text").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("view.section_text", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
