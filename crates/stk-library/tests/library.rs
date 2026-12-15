//! Paket 15: Katalogformat v0, Bürobibliothek, `library.search`/`get`/`list_sizes`.
//! Abnahme (D-7): Schema-Lint grün; alle Grössen abfragbar; Raster eckig liefert jedes Mass im
//! Raster. Die Daten hier sind Testdaten (`fixtures/catalogs`), keine Normwerte.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;
use stk_library::{Library, format, sizes};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(name: &str) -> Value {
    let p = root().join("fixtures/catalogs").join(name);
    serde_json::from_str(&std::fs::read_to_string(p).expect("read")).expect("json")
}

fn library(dir: &Path) -> PathBuf {
    let p = dir.join("library.stklib");
    let mut lib = Library::create_or_open(&p).expect("lib");
    for f in ["test-rund.json", "test-eckig.json"] {
        lib.import(&load(f), Some(&root().join("fixtures/catalogs").join(f)))
            .unwrap_or_else(|e| panic!("{f}: {e}"));
    }
    p
}

fn session(dir: &Path) -> Session<SteppingClock> {
    let lib = library(dir);
    let mut s = Session::create(
        &dir.join("p.stk"),
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        7,
        Principal::human("u:mk"),
    )
    .expect("create");
    s.profiles = vec!["platzieren".into()];
    s.services.library = Some(lib);
    s
}

fn code(e: &Value) -> &str {
    e["error"]["code"].as_str().unwrap_or("")
}

#[test]
fn schema_lint_green_for_all_catalog_files() {
    schema::compiles(&format::schema()).expect("Schema kompiliert");
    let mut files: Vec<PathBuf> = Vec::new();
    for d in ["fixtures/catalogs", "catalogs"] {
        if let Ok(rd) = std::fs::read_dir(root().join(d)) {
            files.extend(
                rd.filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "json")),
            );
        }
    }
    files.sort();
    assert!(files.len() >= 2);
    let mut known = BTreeSet::new();
    let docs: Vec<(PathBuf, Value)> = files
        .iter()
        .map(|p| {
            (
                p.clone(),
                serde_json::from_str(&std::fs::read_to_string(p).expect("read")).expect("json"),
            )
        })
        .collect();
    for (_, d) in &docs {
        for t in d["types"].as_array().into_iter().flatten() {
            known.insert(t["key"].as_str().unwrap_or("").to_string());
        }
    }
    for (p, d) in &docs {
        let f = format::lint(d, Some(p), &known);
        assert!(f.is_empty(), "{}: {f:#?}", p.display());
    }
}

#[test]
fn lint_finds_what_the_schema_cannot() {
    let known = BTreeSet::new();
    let mut d = load("test-rund.json");
    d["catalog"]["trust"] = json!("confirmed_by_review");
    d["types"][0]["ports"][0]["dimension"] = json!([{"column": "dd"}]);
    d["types"][0]["sizes"][1]["key"] = json!("100");
    d["types"][1]["angle_mode"] = Value::Null;
    d["types"][1]
        .as_object_mut()
        .map(|o| o.remove("angle_mode"));
    d["types"][0]["system"]["tee"] = json!("test.rund.t_stueck");
    d["types"][0]["preferred"] = json!(["999"]);
    let f = format::lint(
        &d,
        Some(&root().join("fixtures/catalogs/test-rund.json")),
        &known,
    );
    let msgs: Vec<String> = f
        .iter()
        .map(|x| format!("{} {}", x.pointer, x.message))
        .collect();
    for want in [
        "/catalog/trust confirmed_by_review nur",
        "/types/0/ports/0/dimension/0/column Spalte «dd» gibt es nicht",
        "/types/0/sizes/1/key Grösse «100» doppelt",
        "/types/1/angle_mode Bogen ohne Winkelangabe",
        "/types/0/system/tee Typ «test.rund.t_stueck» ist unbekannt",
        "/types/0/preferred/0 Vorzugsmass «999» nicht in der Reihe",
    ] {
        assert!(
            msgs.iter().any(|m| m.starts_with(want)),
            "fehlt: {want}\n{msgs:#?}"
        );
    }
    // Schemafehler: unbekanntes Feld, Raster ohne Pflichtangaben.
    let mut d = load("test-eckig.json");
    d["types"][0]["farbe"] = json!("rot");
    assert!(!format::lint(&d, None, &known).is_empty());
    let mut d = load("test-rund.json");
    d["types"][0]["size_mode"] =
        json!({"mode": "grid", "step": "50 mm", "min": "100 mm", "max": "500 mm"});
    let f = format::lint(&d, None, &known);
    assert!(
        f.iter()
            .any(|x| x.message.contains("Raster nur für eckige")),
        "{f:#?}"
    );
}

#[test]
fn import_replaces_catalog_and_refuses_lint_errors() {
    let dir = tempfile::tempdir().expect("tmp");
    let p = library(dir.path());
    let mut lib = Library::create_or_open(&p).expect("open");
    assert_eq!(lib.types().expect("types").len(), 4);
    let mut d = load("test-rund.json");
    d["catalog"]["version"] = json!("0.2");
    d["types"].as_array_mut().expect("types").truncate(2);
    d["types"][0]["system"]
        .as_object_mut()
        .expect("sys")
        .remove("nipple");
    let (_, n, _) = lib.import(&d, None).expect("reimport");
    assert_eq!(n, 2);
    assert_eq!(lib.types().expect("types").len(), 3);
    let mut bad = load("test-eckig.json");
    bad["types"][0]["columns"] = json!([{"name": "b", "dimension": "length"}]);
    let e = lib.import(&bad, None).expect_err("lint");
    assert!(
        e.to_string().contains("Raster braucht die Spalte «h»"),
        "{e}"
    );
    assert_eq!(
        lib.types().expect("types").len(),
        3,
        "nichts halb importiert"
    );
}

#[test]
fn all_sizes_are_queryable() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path());
    for f in ["test-rund.json", "test-eckig.json"] {
        for t in load(f)["types"].as_array().expect("types") {
            let r = format!("lib:{}", t["key"].as_str().expect("key"));
            let got = s.call("library.get", json!({"type": r})).expect("get");
            assert_eq!(got["result"]["type"], r.as_str());
            let list = s
                .call("library.list_sizes", json!({"type": r, "limit": 500}))
                .expect("list");
            for size in t["sizes"].as_array().expect("sizes") {
                let k = size["key"].as_str().expect("k");
                assert!(
                    list["result"]["sizes"]
                        .as_array()
                        .expect("sizes")
                        .iter()
                        .any(|x| x["key"] == k),
                    "{r} {k}"
                );
                sizes::resolve(t, &r, k).unwrap_or_else(|e| panic!("{r} {k}: {}", e.message));
            }
        }
    }
}

#[test]
fn grid_gives_every_size_in_the_raster() {
    let t = &load("test-eckig.json")["types"][0];
    let mode = &t["size_mode"];
    let mut n = 0;
    for b in (100..=1000).step_by(50) {
        for h in (100..=1000).step_by(50) {
            let key = format!("{b}x{h}");
            let ok = sizes::grid_size(mode, &key).is_ok();
            let aspect = f64::from(b.max(h)) / f64::from(b.min(h));
            assert_eq!(ok, aspect <= 4.0, "{key}");
            n += usize::from(ok);
        }
    }
    let all = sizes::grid_sizes(mode, 100.0, 1000.0);
    assert_eq!(all.len(), n);
    for bad in ["455x200", "50x50", "1050x300", "1000x200", "400"] {
        let e = sizes::resolve(t, "lib:test.eckig.kanal", bad).expect_err(bad);
        assert_eq!(e.code.code(), "E_SIZE_NOT_IN_SERIES", "{bad}");
    }
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path());
    let r = s
        .call(
            "library.list_sizes",
            json!({"type": "lib:test.eckig.kanal", "range": {"from": "400", "to": "500"}}),
        )
        .expect("grid list");
    let keys: Vec<&str> = r["result"]["sizes"]
        .as_array()
        .expect("s")
        .iter()
        .filter_map(|x| x["key"].as_str())
        .collect();
    assert_eq!(
        keys,
        [
            "400x400", "400x450", "400x500", "450x400", "450x450", "450x500", "500x400", "500x450",
            "500x500"
        ]
    );
}

#[test]
fn search_get_list_and_errors() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path());
    let r = s
        .call(
            "library.search",
            json!({"category": "duct", "shape": "round", "dimension": "Ø250"}),
        )
        .expect("search");
    assert_eq!(r["result"]["total"], 1);
    let hit = &r["result"]["hits"][0];
    assert_eq!(hit["type"], "lib:test.rund.rohr");
    assert_eq!(
        hit["fittings"],
        json!(["lib:test.rund.bogen", "lib:test.rund.nippel"])
    );
    assert!(
        r["untrusted"]
            .as_array()
            .expect("u")
            .contains(&json!("/result/hits/0/name"))
    );
    for (q, n) in [
        (json!({"query": "testbogen"}), 1),
        (json!({"manufacturer": "Test"}), 4),
        (json!({"medium": "luft", "shape": "rect"}), 1),
        (json!({"dimension": "450x200"}), 1),
        (json!({"article_number": "T-R-160"}), 1),
        (json!({"dimension": "Ø999"}), 0),
    ] {
        let r = s.call("library.search", q.clone()).expect("search");
        assert_eq!(r["result"]["total"], n, "{q}");
    }
    let r = s
        .call(
            "library.list_sizes",
            json!({"type": "lib:test.rund.rohr", "range": {"from": "160", "to": "250"}}),
        )
        .expect("range");
    let keys: Vec<&str> = r["result"]["sizes"]
        .as_array()
        .expect("s")
        .iter()
        .filter_map(|x| x["key"].as_str())
        .collect();
    assert_eq!(keys, ["160", "200", "250"]);
    let r = s
        .call(
            "library.list_sizes",
            json!({"type": "lib:test.rund.nippel", "connects_to": "Ø160"}),
        )
        .expect("connects");
    assert_eq!(r["result"]["sizes"][0]["key"], "160");
    assert_eq!(r["result"]["total"], 1);

    let e = s
        .call("library.get", json!({"type": "lib:test.rund.t_stueck"}))
        .expect_err("fehlt");
    assert_eq!(code(&e), "E_TYPE_NOT_FOUND");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"],
        "library.search"
    );
    let e = s
        .call("library.get", json!({"type": "test.rund.rohr"}))
        .expect_err("ohne lib:");
    assert_eq!(code(&e), "E_VALIDATION");
    let e = s
        .call(
            "library.list_sizes",
            json!({"type": "lib:test.rund.rohr", "range": {"from": "gross"}}),
        )
        .expect_err("range");
    assert_eq!(
        (code(&e), e["error"]["field"].as_str()),
        ("E_VALIDATION", Some("/range/from"))
    );
    let t = load("test-rund.json");
    let e = sizes::resolve(&t["types"][0], "lib:test.rund.rohr", "180").expect_err("180");
    assert_eq!(e.code.code(), "E_SIZE_NOT_IN_SERIES");
    assert_eq!(
        e.hint.as_deref(),
        Some("Nächstgelegene Grössen: 160, 200, 125")
    );

    // Ohne Bibliothek.
    s.services.library = None;
    let e = s.call("library.search", json!({})).expect_err("keine");
    assert_eq!(code(&e), "E_NOT_FOUND");
}

/// Kontrakttest (B-12.2.1): Beispiele der Doku laufen, Ausgabe hält das Schema.
#[test]
fn contract_examples() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path());
    s.principal.level = "lesen".into();
    for name in ["library.search", "library.get", "library.list_sizes"] {
        let e = Catalog::get(name).expect(name);
        let exs = contract::doc_examples(e).unwrap_or_else(|x| panic!("{name}: {x}"));
        for ex in exs {
            let env = s
                .call(name, ex.input.clone())
                .unwrap_or_else(|x| panic!("{name}: {x}"));
            schema::validate(&(e.output_schema)(), &env["result"]).expect("Ausgabe");
            if let Some(out) = &ex.output {
                assert_eq!(out["ok"], true);
            }
        }
    }
}
