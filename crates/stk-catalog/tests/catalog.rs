//! Abnahme Paket 6: Katalog, Envelope, Kontrakttests (1) und (2), Platzier-Schema aus C §6.0,
//! `catalog.json`.

use std::path::PathBuf;

use serde_json::{Value, json};
use stk_catalog::{Catalog, Context, contract, examples, register, run, schema};
use stk_model::Snapshot;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ctx() -> Context {
    Context::new(Snapshot::default())
}

#[test]
fn contract_cases_one_and_two_pass_for_every_command() {
    let cases = contract::run_all(&ctx());
    assert!(cases.len() >= 8, "zu wenige Fälle: {}", cases.len());
    let failed: Vec<_> = cases.iter().filter(|c| c.outcome.is_err()).collect();
    assert!(failed.is_empty(), "{failed:#?}");
    for name in ["catalog.search", "catalog.describe"] {
        assert!(
            cases
                .iter()
                .any(|c| c.command == name && c.label.starts_with("(1)"))
        );
        assert!(
            cases
                .iter()
                .any(|c| c.command == name && c.label.starts_with("(2)"))
        );
    }
}

#[test]
fn search_finds_by_purpose_and_marks_profile() {
    let e = Catalog::get("catalog.search").expect("registriert");
    let env = run(
        e,
        &ctx(),
        json!({"query": "Kanalzug Polylinie", "top_k": 5}),
    )
    .expect("ok");
    let hits = env["result"]["hits"].as_array().expect("hits");
    assert!(
        hits.iter().any(|h| h["command"] == "duct.create_polyline"),
        "{hits:#?}"
    );
    let h = hits
        .iter()
        .find(|h| h["command"] == "duct.create_polyline")
        .expect("hit");
    assert_eq!(h["implemented"], false);
    // duct.create_polyline liegt im Profil platzieren, nicht in core.
    assert_eq!(h["mcp_name"], Value::Null);
    let mut c = ctx();
    c.profile = "platzieren".into();
    let env = run(e, &c, json!({"query": "Kanalzug Polylinie"})).expect("ok");
    let h = env["result"]["hits"]
        .as_array()
        .expect("hits")
        .iter()
        .find(|h| h["command"] == "duct.create_polyline")
        .cloned()
        .expect("hit");
    assert_eq!(h["mcp_name"], "duct_create_polyline");
}

#[test]
fn validation_error_has_field_and_suggested_call() {
    let e = Catalog::get("catalog.search").expect("registriert");
    let err = run(e, &ctx(), json!({"query": "x", "top_k": 99})).expect_err("zu gross");
    assert_eq!(err["ok"], false);
    assert_eq!(err["error"]["code"], "E_VALIDATION");
    assert_eq!(err["error"]["field"], "/top_k");
    assert_eq!(
        err["error"]["suggested_calls"][0]["command"],
        "catalog.describe"
    );
    let err = run(e, &ctx(), json!({"query": "x", "unbekannt": 1})).expect_err("fremdes Feld");
    assert_eq!(err["error"]["code"], "E_VALIDATION");
    // Common-Parameter (C §1.4) sind erlaubt.
    run(
        e,
        &ctx(),
        json!({"query": "Kanal", "session_id": "ses_1", "format": "concise"}),
    )
    .expect("common ok");
}

#[test]
fn describe_unknown_is_not_found_with_alternatives() {
    let e = Catalog::get("catalog.describe").expect("registriert");
    let err = run(e, &ctx(), json!({"command": "duct.create_polylin"})).expect_err("unbekannt");
    assert_eq!(err["error"]["code"], "E_NOT_FOUND");
    assert_eq!(err["error"]["field"], "/command");
    let calls = err["error"]["suggested_calls"].as_array().expect("calls");
    assert!(calls.iter().any(|c| c["command"] == "catalog.search"));
    let ok = run(e, &ctx(), json!({"command": "duct_create_polyline"})).expect("mcp-name");
    assert_eq!(ok["result"]["command"], "duct.create_polyline");
    assert_eq!(ok["result"]["level"], "vorschlagen");
}

/// Abschnitt aus C zwischen zwei Überschriften.
fn c_section(from: &str, to: &str) -> String {
    let c = std::fs::read_to_string(root().join("docs/konzept/C-befehlsregister.md")).expect("C");
    let a = c.find(from).expect("Anfang");
    let b = a + c[a..].find(to).expect("Ende");
    c[a..b].to_string()
}

fn json_blocks(s: &str) -> Vec<String> {
    s.split("```json\n")
        .skip(1)
        .filter_map(|b| b.split("```").next())
        .map(str::to_string)
        .collect()
}

#[test]
fn place_schema_matches_c_6_0_2() {
    let block = json_blocks(&c_section("#### 6.0.2", "#### 6.0.3"))
        .into_iter()
        .next()
        .expect("Block");
    let in_c: Value = serde_json::from_str(&block).expect("JSON in C");
    let file: Value = serde_json::from_str(schema::PLACE_V1).expect("Datei");
    assert_eq!(in_c, file, "schemas/place/v1.json weicht von C §6.0.2 ab");
    // Gemeinsame Parameter und Entitätsreferenz (Entscheid Auftraggeber 14.12.2026).
    let blocks = json_blocks(&c_section("#### 6.0.2", "#### 6.0.3"));
    for (file, text) in [
        ("common/write/v1", schema::COMMON_WRITE_V1),
        ("common/read/v1", schema::COMMON_READ_V1),
        ("ref/entity", schema::REF_ENTITY),
    ] {
        let id = format!("struktura://schema/{file}");
        let in_c: Value = blocks
            .iter()
            .filter_map(|b| serde_json::from_str::<Value>(b).ok())
            .find(|v| v["$id"] == id.as_str())
            .unwrap_or_else(|| panic!("{id} fehlt in C §6.0.2"));
        let on_disk: Value = serde_json::from_str(text).expect("Datei");
        assert_eq!(in_c, on_disk, "schemas/{file}.json weicht von C §6.0.2 ab");
    }
}

#[test]
fn c_6_0_examples_validate_against_place_schema() {
    let sec = c_section("### 6.0 ", "#### 6.0.8");
    let mut schemas: Vec<(String, Value)> = Vec::new();
    for b in json_blocks(&sec) {
        if b.contains("\"$id\": \"struktura://command/") {
            let v: Value = serde_json::from_str(&b).expect("Schema-JSON");
            let id = v["$id"].as_str().expect("id").to_string();
            let name = id
                .trim_start_matches("struktura://command/")
                .split('/')
                .next()
                .expect("name")
                .to_string();
            schema::compiles(&v).unwrap_or_else(|e| panic!("{name}: {e}"));
            schemas.push((name, v));
        }
    }
    assert_eq!(schemas.len(), 4, "Eingabeschemas in C §6.0");
    let exs = examples::parse(&sec).expect("Beispiele");
    assert!(exs.len() >= 6, "Beispiele: {}", exs.len());
    for ex in &exs {
        let cmd = register::from_mcp_name(&ex.tool)
            .unwrap_or_else(|| panic!("{} nicht im Register", ex.tool));
        // C §6.0.4: Rohr verwendet das Schema von duct.create_polyline (mit `slope`).
        let target = if cmd.name == "pipe.create_polyline" {
            "duct.create_polyline"
        } else {
            cmd.name.as_str()
        };
        let (_, s) = schemas
            .iter()
            .find(|(n, _)| n == target)
            .unwrap_or_else(|| panic!("kein Schema für {target}"));
        if let Err(v) = schema::validate(s, &ex.input) {
            panic!("Beispiel {} verletzt das Schema: {v:#?}", ex.tool);
        }
    }
    // Gegenprobe: ein v2.1-Dialekt wird abgewiesen.
    let (_, s) = schemas
        .iter()
        .find(|(n, _)| n == "duct.create_polyline")
        .expect("duct");
    let bad = json!({"type": "lib:x", "size": "250", "system": "system:ZUL-1",
                     "route": {"points": ["grid:A", "grid:B"], "height": {"ref": "DE-0031", "face": "uk", "offset": -50}}});
    assert!(schema::validate(s, &bad).is_err());
}

#[test]
fn catalog_json_is_valid_and_current() {
    let export = Catalog::export();
    assert_eq!(
        export["count"].as_u64(),
        Some(register::entries().len() as u64)
    );
    for c in export["commands"].as_array().expect("commands") {
        for k in ["input_schema", "output_schema"] {
            if !c[k].is_null() {
                schema::compiles(&c[k]).unwrap_or_else(|e| panic!("{} {k}: {e}", c["command"]));
            }
        }
        for ex in c["examples"].as_array().expect("examples") {
            schema::validate(&c["input_schema"], &ex["input"])
                .unwrap_or_else(|v| panic!("{}: {v:?}", c["command"]));
        }
    }
    let path = root().join("generated/catalog.json");
    let text = serde_json::to_string_pretty(&export).expect("json") + "\n";
    if std::env::var_os("STK_REGEN").is_some() {
        std::fs::write(&path, &text).expect("schreiben");
    }
    let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        on_disk == text,
        "generated/catalog.json ist veraltet: `cargo xtask regen` ausführen"
    );
}
