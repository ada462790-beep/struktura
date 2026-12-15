//! Paket 37: `level.list` – Geschosse mit Höhen und Bezügen.

use serde_json::json;
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;

fn fixture(dir: &tempfile::TempDir) -> Session<SteppingClock> {
    let mut s = Session::create(
        &dir.path().join("l.stk"),
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        7,
        Principal::human("u:test"),
    )
    .expect("create");
    s.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "floor_build_up": "120 mm",
               "named": [{"name": "UK abgehängte Decke", "rel_fbok": "2600 mm"}], "apply": true}),
    )
    .expect("EG");
    s.call(
        "level.create",
        json!({"name": "1.OG", "storey_height": "3200 mm", "uk_abh": "2700 mm", "apply": true}),
    )
    .expect("1.OG");
    s.call(
        "level.create",
        json!({"name": "UG1", "fbok": "-3000 mm", "long_name": "Untergeschoss", "apply": true}),
    )
    .expect("UG1");
    s
}

#[test]
fn lists_levels_in_order_with_heights() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let env = s
        .call("level.list", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    let lv = env["result"]["levels"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let names: Vec<_> = lv.iter().map(|l| l["name"].clone()).collect();
    assert_eq!(
        names,
        vec![json!("UG1"), json!("EG"), json!("1.OG")],
        "{env}"
    );
    assert_eq!(lv[0]["fbok"], json!(-3000.0));
    assert_eq!(lv[0]["storey_height"], json!(3000.0));
    assert_eq!(lv[0]["long_name"], json!("Untergeschoss"));
    assert_eq!(lv[0]["kote"], json!("−3.00"));
    assert_eq!(lv[1]["rbok"], json!(-120.0));
    assert_eq!(lv[1]["binding"], json!("fix"));
    assert_eq!(lv[1]["named"][0]["z"], json!(2600.0));
    assert_eq!(lv[2]["fbok"], json!(3200.0));
    assert_eq!(lv[2]["binding"], json!("chained"));
    assert_eq!(lv[2]["uk_abh"], json!(2700.0));
    assert!(lv[2]["storey_height"].is_null());
}

#[test]
fn rejects_unknown_fields() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let e = s
        .call("level.list", json!({"filter": "x"}))
        .expect_err("Fehler");
    assert_eq!(e["error"]["code"], json!("E_VALIDATION"), "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(&dir);
    let entry = Catalog::get("level.list").expect("eintrag");
    let exs = contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        schema::validate(&(entry.input_schema)(), &ex.input).unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("level.list", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
