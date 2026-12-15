//! Paket 16: Import mit Abweisung je Typ, TROX-Spike-Katalog, Z51.

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Value, json};
use stk_library::Library;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn trox() -> Value {
    let p = root().join("fixtures/catalogs/hersteller/trox-vfr.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("trox-vfr.json")).expect("json")
}

#[test]
fn trox_vfr_imports_completely() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut lib = Library::create_or_open(&dir.path().join("l.stklib")).expect("lib");
    let r = lib.import_partial(&trox(), None).expect("import");
    assert_eq!((r.imported.len(), r.articles), (12, 120));
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let t = lib.get("trox.vfr.a2.e01").expect("get").expect("Typ da");
    let doc = &t.doc;
    let row = doc["sizes"]
        .as_array()
        .expect("sizes")
        .iter()
        .find(|s| s["key"] == "160")
        .expect("160");
    assert_eq!(row["article_number"], json!("VFR-A2/160/E01"));
    assert_eq!(row["values"]["d"], json!("159 mm"));
    assert_eq!(row["values"]["m"], json!("1.1 kg"));
}

#[test]
fn broken_types_are_rejected_with_reason_rest_imported() {
    let mut doc = trox();
    let types = doc["types"].as_array_mut().expect("types");
    // 0: Länge ohne Einheit (Regel-Lint)
    types[0]["sizes"][0]["values"]["d"] = json!("79");
    // 1: Schemafehler (unbekannte Kategorie)
    types[1]["category"] = json!("raumschiff");
    // 2: doppelter Schlüssel zu 3 → der zweite fällt
    types[3]["key"] = types[2]["key"].clone();
    // 4: verweist auf den abgewiesenen Typ 0
    types[4]["system"] = json!({"bend": types[0]["key"].clone()});
    let total = types.len();
    let dir = tempfile::tempdir().expect("tmp");
    let mut lib = Library::create_or_open(&dir.path().join("l.stklib")).expect("lib");
    let r = lib.import_partial(&doc, None).expect("import");
    let idx: Vec<usize> = r.rejected.iter().map(|x| x.index).collect();
    assert_eq!(idx, vec![0, 1, 3, 4], "{:#?}", r.rejected);
    assert_eq!(r.imported.len() + r.rejected.len(), total, "100 % erfasst");
    assert_eq!(r.articles + r.articles_rejected, 120);
    for x in &r.rejected {
        assert!(!x.reasons.is_empty());
        for g in &x.reasons {
            assert!(
                g.pointer.starts_with(&format!("/types/{}", x.index)),
                "Pointer im Original: {g:?}"
            );
        }
    }
    assert!(lib.get("trox.vfr.verzinkt.hand").expect("get").is_none());
    assert!(lib.get("trox.vfr.verzinkt.m02").expect("get").is_some());
}

#[test]
fn broken_header_rejects_whole_catalog() {
    let mut doc = trox();
    doc["catalog"]["trust"] = json!("vertrauenswürdig");
    let dir = tempfile::tempdir().expect("tmp");
    let mut lib = Library::create_or_open(&dir.path().join("l.stklib")).expect("lib");
    let e = lib.import_partial(&doc, None).expect_err("Kopf kaputt");
    assert!(e.to_string().contains("/catalog/trust"), "{e}");
    assert!(lib.types().expect("types").is_empty());
}

/// Katalog mit `n_types` × 10 Artikeln aus den TROX-Typen (Schlüssel neu nummeriert).
pub fn scaled(n_types: usize) -> Value {
    let base = trox();
    let src = base["types"].as_array().expect("types").clone();
    let types: Vec<Value> = (0..n_types)
        .map(|i| {
            let mut t = src[i % src.len()].clone();
            t["key"] = json!(format!("spike.z51.t{i:04}"));
            for s in t["sizes"].as_array_mut().expect("sizes") {
                let a = s["article_number"].as_str().unwrap_or("").to_string();
                s["article_number"] = json!(format!("{a}#{i:04}"));
            }
            t
        })
        .collect();
    let mut doc = base;
    doc["catalog"]["key"] = json!("spike.z51");
    doc["types"] = Value::Array(types);
    doc
}

/// Z51: 2'000 Artikel < 30 s. Misst auch im Debug-Build; das Ergebnis steht in docs/tasks/16.
#[test]
fn z51_import_2000_articles() {
    let doc = scaled(200);
    let dir = tempfile::tempdir().expect("tmp");
    let mut lib = Library::create_or_open(&dir.path().join("l.stklib")).expect("lib");
    let t = Instant::now();
    let r = lib.import_partial(&doc, None).expect("import");
    let s = t.elapsed().as_secs_f64();
    eprintln!("Z51: {} Artikel in {s:.2} s", r.articles);
    assert_eq!(r.articles, 2000);
    assert!(s < 30.0, "Z51 verletzt: {s:.1} s");
}
