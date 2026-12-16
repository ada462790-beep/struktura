//! Paket 73: `struktura library from-ifc` – Hersteller-IFC mit Ports → Katalog (Format v0) →
//! Bürobibliothek. Braucht den IFC-Worker (`STK_IFCD_PYTHON`); fehlt er, wird lokal übersprungen,
//! in CI (`STK_REQUIRE_IFCD=1`) scheitert der Test.

use std::path::PathBuf;

use serde_json::Value;
use stk_adapters::IfcCatalogOptions;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ifc/hersteller/geraet-synthetisch.ifc")
}

fn opt() -> IfcCatalogOptions {
    IfcCatalogOptions {
        key: "test.hersteller".into(),
        title: "Synthetische Geräte".into(),
        date: "2026-12-16".into(),
        manufacturer: None,
        source: "fixtures/ifc/hersteller (synthetisch)".into(),
    }
}

#[test]
fn synthetic_device_ifc_becomes_importable_catalog() {
    let dir = tempfile::tempdir().expect("tmp");
    let out = dir.path().join("geraete.json");
    let f = fixture();
    let report = match stk_adapters::library_from_ifc(&out, &opt(), &[f.as_path()]) {
        Ok(r) => r,
        Err(e) if std::env::var("STK_REQUIRE_IFCD").as_deref() != Ok("1") => {
            eprintln!("übersprungen, kein IFC-Worker: {e}");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(report.contains("1 Typen geschrieben"), "{report}");
    assert!(report.contains("4 Luft- / 2 Rohranschlüsse"), "{report}");
    assert!(report.contains("Stromanschluss weggelassen"), "{report}");

    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("read")).expect("json");
    assert_eq!(doc["catalog"]["trust"], "untrusted");
    assert_eq!(doc["catalog"]["manufacturer"], "Musterlüftung");
    let t = &doc["types"][0];
    assert_eq!(t["key"], "test.hersteller.tg_350_r");
    assert_eq!(t["category"], "equipment");
    let v = &t["sizes"][0]["values"];
    assert_eq!(
        (&v["d"], &v["b"], &v["t"], &v["h"], &v["dk"]),
        (
            &Value::from("160 mm"),
            &Value::from("700 mm"),
            &Value::from("600 mm"),
            &Value::from("800 mm"),
            &Value::from("32 mm")
        )
    );
    // Ursprung Mitte/Unterkante: das Gerät reicht im IFC von y −600 bis 0 → Ports bei y ±150
    let ports = t["ports"].as_array().expect("ports");
    assert_eq!(ports.len(), 6);
    for p in &ports[..4] {
        assert_eq!(p["frame"]["direction"], serde_json::json!([0.0, 0.0, 1.0]));
        let y = p["frame"]["position"][1].as_str().expect("y");
        assert!(y == "150 mm" || y == "-150 mm", "{y}");
    }
    assert_eq!(ports[4]["medium"], "Kondensat");
    assert_eq!(
        ports[4]["frame"]["direction"],
        serde_json::json!([0.0, 0.0, -1.0])
    );

    let lib = dir.path().join("lib.stklib");
    let imported = stk_adapters::library_import(Some(&lib), &[out.as_path()]).expect("import");
    assert!(
        imported.contains("1 Typen (1 Artikel) importiert, 0 Typen"),
        "{imported}"
    );
}

#[test]
fn from_ifc_needs_files_and_reports_unreadable() {
    let dir = tempfile::tempdir().expect("tmp");
    let out = dir.path().join("x.json");
    assert!(stk_adapters::library_from_ifc(&out, &opt(), &[]).is_err());
    let bad = dir.path().join("kaputt.ifc");
    std::fs::write(&bad, "kein IFC").expect("write");
    match stk_adapters::library_from_ifc(&out, &opt(), &[bad.as_path()]) {
        Err(e) => assert!(e.contains("kaputt.ifc"), "{e}"),
        Ok(r) => panic!("{r}"),
    }
    assert!(!out.exists());
}
