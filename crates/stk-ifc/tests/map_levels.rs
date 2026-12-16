//! Paket 58: `ref_model.map_levels` am Leitbeispiel (IFC-Geschosse EG, 1.OG, 2.OG, 3.OG).
//!
//! Braucht den IFC-Worker wie `tests/worker.rs` (lokal übersprungen, in CI Pflicht).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use stk_catalog::Extension;
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;
use stk_ifc::{EXTENSION, IfcWorker, WorkerConfig};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ifc")
}

fn worker() -> Option<Arc<dyn Extension>> {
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

fn session(dir: &Path, w: Arc<dyn Extension>, files: &[(&str, &str)]) -> Session<SteppingClock> {
    for (src, dst) in files {
        std::fs::copy(fixtures().join(src), dir.join(dst)).expect("copy");
    }
    let mut s = Session::create(
        &dir.join("p.stk"),
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        13,
        Principal::human("u:test"),
    )
    .expect("create");
    s.services.extensions.insert(EXTENSION.into(), w);
    s.planners
        .insert("ifc.import".into(), stk_ifc::import_planner());
    s
}

fn import(s: &mut Session<SteppingClock>, input: Value) -> Value {
    let mut env = s
        .call("ifc.import", input)
        .unwrap_or_else(|e| panic!("{e}"));
    // Job-Muster: läuft der Import länger als 5 s, kommt ein Handle.
    while env["status"] == json!("running") {
        let id = env["job_id"].clone();
        s.call("job.status", json!({"job_id": id, "wait_s": 30}))
            .expect("status");
        env = s
            .call("job.result", json!({"job_id": id}))
            .unwrap_or_else(|e| {
                if e["error"]["code"] == json!("E_JOB_RUNNING") {
                    json!({"status": "running", "job_id": id})
                } else {
                    panic!("{e}")
                }
            });
    }
    env
}

#[allow(dead_code)]
fn get(s: &mut Session<SteppingClock>, r: &str) -> Value {
    let v = s
        .call("model.get", json!({"refs": [r]}))
        .unwrap_or_else(|e| panic!("{e}"));
    v["result"]["items"][0].clone()
}

/// Eigene Geschosse «Erdgeschoss» (FBOK 0) und «3.OG» (FBOK 10'500), Import ohne Zuordnung.
fn fixture(dir: &Path, w: Arc<dyn Extension>) -> Session<SteppingClock> {
    let mut s = session(dir, w, &[("leitbeispiel/leitbeispiel.ifc", "arch.ifc")]);
    s.call(
        "level.create",
        json!({"name": "Erdgeschoss", "order": 0, "fbok": "0 mm", "apply": true}),
    )
    .expect("EG");
    s.call(
        "level.create",
        json!({"name": "3.OG", "order": 3, "fbok": "10500 mm", "apply": true}),
    )
    .expect("3.OG");
    let env = import(
        &mut s,
        json!({"path": "arch.ifc", "options": {"level_mapping": "none"}, "apply": true}),
    );
    assert_eq!(env["proposal"]["status"], json!("accepted"), "{env}");
    s
}

fn map(s: &mut Session<SteppingClock>, input: Value) -> Result<Value, Value> {
    let mut i = input;
    i["ref_model"] = json!("ref_model:arch");
    s.call("ref_model.map_levels", i)
}

fn mapped(r: &Value, ifc: &str) -> Value {
    r["levels"]
        .as_array()
        .and_then(|a| a.iter().find(|l| l["ifc_name"] == json!(ifc)))
        .map(|l| l["mapped_to"].clone())
        .unwrap_or_else(|| panic!("{ifc} fehlt: {r}"))
}

#[test]
fn auto_maps_by_name_then_elevation() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(dir.path(), w);
    let env = map(&mut s, json!({"apply": true})).unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["mode"], "auto", "{r}");
    assert_eq!(mapped(r, "3.OG"), json!("GE-0002"), "nach Name");
    assert_eq!(mapped(r, "EG"), json!("GE-0001"), "nach Höhe 0");
    assert_eq!(mapped(r, "1.OG"), Value::Null);
    assert_eq!(r["changed"], 2, "{r}");
    assert_eq!(r["unmapped"], 2, "{r}");
    assert!(
        env["untrusted"].as_array().is_some_and(|a| !a.is_empty()),
        "{env}"
    );
    // gespeichert: zweiter Lauf ohne Änderung
    let again = map(&mut s, json!({"mode": "auto"})).expect("again");
    assert_eq!(again["result"]["changed"], 0, "{again}");
}

#[test]
fn pairs_override_and_clear() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(dir.path(), w);
    let env = map(
        &mut s,
        json!({"pairs": [
            {"ifc_level": "2.OG", "level": "level:3.OG"},
            {"ifc_level": "0000000000000000000006", "level": "GE-0001"}
        ], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["mode"], "keep");
    assert_eq!(mapped(r, "2.OG"), json!("GE-0002"));
    assert_eq!(mapped(r, "EG"), json!("GE-0001"));
    assert_eq!(mapped(r, "3.OG"), Value::Null);
    let env = map(
        &mut s,
        json!({"pairs": [{"ifc_level": "2.OG", "level": null}], "apply": true}),
    )
    .expect("clear");
    assert_eq!(mapped(&env["result"], "2.OG"), Value::Null);
    assert_eq!(mapped(&env["result"], "EG"), json!("GE-0001"), "keep");
}

#[test]
fn errors_unknown_storey_and_wrong_target() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = fixture(dir.path(), w);
    let e = map(
        &mut s,
        json!({"pairs": [{"ifc_level": "4.OG", "level": "GE-0001"}]}),
    )
    .expect_err("unbekannt");
    assert_eq!(e["error"]["code"], "E_NOT_FOUND", "{e}");
    assert_eq!(e["error"]["field"], "/pairs/0/ifc_level", "{e}");
    let e = map(
        &mut s,
        json!({"pairs": [{"ifc_level": "EG", "level": "DE-0001"}]}),
    )
    .expect_err("kein Geschoss");
    assert_eq!(e["error"]["code"], "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], "/pairs/0/level", "{e}");
    let e = s
        .call("ref_model.map_levels", json!({"ref_model": "GE-0001"}))
        .expect_err("kein Referenzmodell");
    assert_eq!(e["error"]["code"], "E_VALIDATION", "{e}");
}

#[test]
fn duplicate_ifc_names_need_global_id() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    // Kopie des Leitbeispiels, in der 1.OG ebenfalls «EG» heisst (Befund B5).
    let text = std::fs::read_to_string(fixtures().join("leitbeispiel/leitbeispiel.ifc"))
        .expect("ifc")
        .replace("'1.OG'", "'EG'");
    std::fs::write(dir.path().join("dup.ifc"), text).expect("write");
    let mut s = session(dir.path(), w, &[]);
    s.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "apply": true}),
    )
    .expect("EG");
    import(&mut s, json!({"path": "dup.ifc", "apply": true}));
    let e = s
        .call(
            "ref_model.map_levels",
            json!({"ref_model": "ref_model:dup", "pairs": [{"ifc_level": "EG", "level": "GE-0001"}]}),
        )
        .expect_err("mehrdeutig");
    assert_eq!(e["error"]["code"], "E_AMBIGUOUS_REF", "{e}");
    assert!(
        e["error"]["hint"]
            .as_str()
            .unwrap_or("")
            .contains("0000000000000000000007"),
        "{e}"
    );
}

#[test]
fn doc_examples_run() {
    let Some(w) = worker() else { return };
    let e = stk_catalog::Catalog::get("ref_model.map_levels").expect("registriert");
    for ex in stk_catalog::contract::doc_examples(e).expect("beispiele") {
        stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let dir = tempfile::tempdir().expect("tmp");
        let mut s = fixture(dir.path(), w.clone());
        let env = s
            .call("ref_model.map_levels", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["ok"], true);
    }
}
