//! Paket 43: `library.load` mit den Testkatalogen (erfundene Testdaten, keine Normwerte).

mod common;
use common::*;
use serde_json::{Value, json};

fn load(
    s: &mut stk_core::Session<stk_foundation::id::SteppingClock>,
    v: Value,
) -> Result<Value, Value> {
    s.call("library.load", v)
}

#[test]
fn load_once_then_unchanged_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let env = load(
        &mut s,
        json!({"types": ["lib:test.rund.rohr", "lib:test.bauteil.klappe"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["loaded"].as_array().map(Vec::len), Some(2), "{r}");
    assert_eq!(r["loaded"][0]["type"], json!("lib:test.rund.rohr"), "{r}");
    assert_eq!(r["loaded"][0]["version"], json!("0.1"), "{r}");
    assert!(
        !env["untrusted"].as_array().expect("untrusted").is_empty(),
        "{env}"
    );
    // gleicher Stand: nichts zu tun
    let env = load(
        &mut s,
        json!({"types": ["lib:test.rund.rohr"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["loaded"], json!([]), "{r}");
    assert_eq!(
        r["unchanged"][0]["type"],
        json!("lib:test.rund.rohr"),
        "{r}"
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn newer_library_is_reported_then_updated_on_request() {
    let Some((d, mut s)) = session() else { return };
    // eigene Kopie der Bibliothek, damit andere Tests unberührt bleiben
    let lib = d.path().join("library.stklib");
    std::fs::copy(s.services.library.as_ref().expect("lib"), &lib).expect("copy");
    s.services.library = Some(lib.clone());
    load(
        &mut s,
        json!({"types": ["lib:test.rund.rohr"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "duct.create",
        json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
               "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "3000 mm", "0 mm"]}],
                         "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // Katalog-Update in der Bibliothek: Version 0.2, geänderter Typname
    let mut doc: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("fixtures/catalogs/test-rund.json")).expect("katalog"),
    )
    .expect("json");
    doc["catalog"]["version"] = json!("0.2");
    doc["types"][0]["name"] = json!("Testrohr rund (neu)");
    stk_library::Library::create_or_open(&lib)
        .expect("lib")
        .import(&doc, None)
        .expect("import");
    // ohne update: nur melden, nichts ändern
    let env = load(
        &mut s,
        json!({"types": ["lib:test.rund.rohr"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["outdated"][0]["project_version"], json!("0.1"), "{r}");
    assert_eq!(r["outdated"][0]["library_version"], json!("0.2"), "{r}");
    assert_eq!(r["outdated"][0]["used_by"], json!(1), "{r}");
    assert_eq!(r["updated"], json!([]), "{r}");
    // mit update: übernommen
    let env = load(
        &mut s,
        json!({"types": ["lib:test.rund.rohr"], "update": true, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["updated"][0]["library_version"],
        json!("0.2"),
        "{env}"
    );
    let env = load(
        &mut s,
        json!({"types": ["lib:test.rund.rohr"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        env["result"]["unchanged"][0]["version"],
        json!("0.2"),
        "{env}"
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = load(&mut s, json!({"types": ["lib:gibt.es.nicht"]})).expect_err("E_TYPE_NOT_FOUND");
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND", "{e}");
    assert_eq!(e["error"]["field"], json!("/types/0"), "{e}");
    let e = load(&mut s, json!({"types": []})).expect_err("E_VALIDATION");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
}
