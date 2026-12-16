//! Gemeinsame Testhilfen: Leitbeispiel mit Testkatalog rund, Anlage AN-0001, Teilsystem SY-0001 (ZUL-1).
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use serde_json::{Value, json};
use stk_catalog::Extension;
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;
use stk_ifc::{EXTENSION, IfcWorker, WorkerConfig};

pub fn worker() -> Option<Arc<dyn Extension>> {
    let mut c = WorkerConfig::from_env();
    c.script = WorkerConfig::source_script();
    let w = IfcWorker::new(c);
    match w.call("ping", json!({})) {
        Ok(_) => Some(Arc::new(w)),
        Err(e) if std::env::var("STK_REQUIRE_IFCD").as_deref() == Ok("1") => {
            panic!("IFC-Worker verlangt, aber nicht verfügbar: {}", e.message)
        }
        Err(e) => {
            eprintln!("übersprungen, kein IFC-Worker: {}", e.message);
            None
        }
    }
}

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Leitbeispiel einmal importieren, Anlage und Teilsystem anlegen.
pub fn template() -> Option<&'static (tempfile::TempDir, PathBuf, PathBuf)> {
    static T: OnceLock<Option<(tempfile::TempDir, PathBuf, PathBuf)>> = OnceLock::new();
    T.get_or_init(|| {
        let w = worker()?;
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::copy(
            root().join("fixtures/ifc/leitbeispiel/leitbeispiel.ifc"),
            dir.path().join("leitbeispiel.ifc"),
        )
        .expect("copy");
        let lib = dir.path().join("library.stklib");
        let mut lib_db = stk_library::Library::create_or_open(&lib).expect("lib");
        for f in [
            "test-rund.json",
            "test-abzweig.json",
            "test-bauteile.json",
            "test-formstuecke.json",
            "test-press.json",
            "test-geraete.json",
        ] {
            let doc: Value = serde_json::from_str(
                &std::fs::read_to_string(root().join("fixtures/catalogs").join(f))
                    .expect("katalog"),
            )
            .expect("json");
            lib_db.import(&doc, None).expect("import");
        }
        drop(lib_db);
        let path = dir.path().join("t.stk");
        let mut s = Session::create(
            &path,
            "PR-0001",
            SteppingClock::new(1_797_206_400_000, 1000),
            21,
            Principal::human("u:test"),
        )
        .expect("create");
        s.services.extensions.insert(EXTENSION.into(), w);
        s.planners.insert("ifc.import".into(), stk_ifc::import_planner());
        for (n, p) in stk_place::planners() {
            s.planners.insert(n.into(), p);
        }
        s.call("level.create", json!({"name": "3.OG", "fbok": "10500 mm", "apply": true}))
            .expect("3.OG");
        s.call("ifc.import", json!({"path": "leitbeispiel.ifc", "apply": true}))
            .expect("import");
        let an = s
            .call("system.create", json!({"name": "Lüftung", "medium": "air", "apply": true}))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(an["result"]["id"], json!("AN-0001"));
        let sy = s
            .call(
                "system.create_subsystem",
                json!({"system": "AN-0001", "kind": "ZUL", "name": "ZUL-1", "tightness": "C", "design_temp": "18 °C", "apply": true}),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(sy["result"]["id"], json!("SY-0001"));
        drop(s);
        Some((dir, path, lib))
    })
    .as_ref()
}

pub fn session() -> Option<(tempfile::TempDir, Session<SteppingClock>)> {
    let (_, t, lib) = template()?;
    let dir = tempfile::tempdir().expect("tmp");
    let p = dir.path().join("p.stk");
    std::fs::copy(t, &p).expect("copy");
    let actor = stk_core::Actor::open(&p).expect("open");
    let mut s = Session::new(
        actor,
        SteppingClock::new(1_797_206_500_000, 1000),
        21,
        Principal::human("u:test"),
        None,
    );
    for (n, p) in stk_place::planners() {
        s.planners.insert(n.into(), p);
    }
    for (n, r) in stk_place::readers() {
        s.readers.insert(n.into(), r);
    }
    s.services.library = Some(lib.clone());
    Some((dir, s))
}

pub fn leit_input() -> Value {
    json!({
        "type": "lib:test.rund.rohr", "size": "250", "system": "subsystem:ZUL-1",
        "route": {
            "points": [{"intersect": ["grid:C", "grid:1"]},
                       {"intersect": ["grid:C", "grid:3"]},
                       {"intersect": ["grid:D", "grid:3"]}],
            "height":  {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"},
            "lateral": {"edge": "axis", "datum": "WD-0001.achse", "distance": "300 mm"}},
        "insulation": null,
        "fittings": {"mode": "auto", "connectors": "auto"}
    })
}

pub fn mmv(v: &Value) -> f64 {
    v["value"].as_f64().unwrap_or(f64::NAN)
}

pub fn err_code(e: &Value) -> &str {
    e["error"]["code"].as_str().unwrap_or("?")
}
