//! Paket 13: `ifc.import` im Modus `reference` (C §6.6, A20) über die Sitzung.
//! Leitbeispiel (C §6.0, A V74): UK Rohdecke +2'900 und UK Unterzug +2'700 ab FBOK 3.OG.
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

fn get(s: &mut Session<SteppingClock>, r: &str) -> Value {
    let v = s
        .call("model.get", json!({"refs": [r]}))
        .unwrap_or_else(|e| panic!("{e}"));
    v["result"]["items"][0].clone()
}

#[test]
fn leitbeispiel_reference_layer() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(
        dir.path(),
        w,
        &[("leitbeispiel/leitbeispiel.ifc", "arch.ifc")],
    );
    s.call(
        "level.create",
        json!({"name": "3.OG", "fbok": "10500 mm", "apply": true}),
    )
    .expect("3.OG");
    let env = import(
        &mut s,
        json!({"path": "arch.ifc", "discipline": "architecture", "apply": true}),
    );
    assert_eq!(env["proposal"]["status"], json!("accepted"), "{env}");
    let r = &env["result"];
    assert_eq!(r["ref_model"], json!("arch"));
    assert_eq!(r["counts"]["IfcSlab"], json!(1));
    assert_eq!(
        r["levels"][3]["mapped_to"],
        json!("GE-0001"),
        "3.OG nach Name"
    );
    assert_eq!(r["levels"][0]["mapped_to"], Value::Null);
    assert!(
        env["untrusted"].as_array().is_some_and(|a| a
            .iter()
            .any(|u| u["path"] == json!("/result/header/application"))),
        "{env}"
    );
    // UK Rohdecke +2'900 und UK Unterzug +2'700 ab FBOK 3.OG (+10'500).
    let de = get(&mut s, "DE-0001");
    assert_eq!(de["category"], json!("slab"));
    assert_eq!(de["ref_geometry"]["bbox"]["min"][2], json!("13400 mm"));
    let tr = get(&mut s, "TR-0001");
    assert_eq!(tr["ref_geometry"]["bbox"]["min"][2], json!("13200 mm"));
    assert_eq!(tr["ref_geometry"]["bbox"]["min"][1], json!("5850 mm"));
    let wd = get(&mut s, "WD-0001");
    assert_eq!(wd["provenance"]["ifc_class"], json!("IfcWall"));
    // Mesh als Blob abgelegt und lesbar.
    let h: stk_model::Hash =
        serde_json::from_value(tr["ref_geometry"]["mesh"].clone()).expect("hash");
    let blob = s.actor().blob(&h).expect("blob").expect("vorhanden");
    let (v, t) = stk_ifc::import::mesh_from_blob(&blob).expect("Mesh");
    assert_eq!(t.len(), 12);
    assert!(v.iter().all(|p| (1_320_000..=1_340_000).contains(&p[2])));
    // Achsen des Rasters als Komponente (Fangziele, Paket 18): Achse C bei x = 12'000.
    let st = s.actor().snapshot().state.clone();
    let grid = st
        .entities
        .values()
        .find(|e| e.components.contains_key("grid_axes"))
        .expect("Raster");
    let axes = &grid.components["grid_axes"].data;
    let c = axes
        .as_array()
        .and_then(|a| a.iter().find(|x| x["tag"] == json!("C")))
        .expect("Achse C");
    assert_eq!(c["start"], json!(["12000 mm", "-1000 mm", "10500 mm"]));
}

#[test]
fn reference_is_read_only_and_undo_removes_it() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(
        dir.path(),
        w,
        &[("leitbeispiel/leitbeispiel.ifc", "arch.ifc")],
    );
    let before = s.state_hash();
    import(&mut s, json!({"path": "arch.ifc", "apply": true}));
    for (cmd, input) in [
        ("entity.set", json!({"refs": ["TR-0001"], "name": "x"})),
        (
            "entity.set",
            json!({"refs": ["DE-0001"], "set": {"provenance": {"ifc_class": "IfcWall"}}}),
        ),
        ("entity.delete", json!({"refs": ["WD-0001"]})),
    ] {
        let e = s.call(cmd, input).expect_err("schreibgeschützt");
        assert_eq!(
            e["error"]["code"],
            json!("E_READ_ONLY_REFERENCE"),
            "{cmd}: {e}"
        );
        // G4a-Befund (Paket 11): Kurz-ID statt UUID, Hinweis und Folgeaufruf für Agenten.
        let msg = e["error"]["message"].as_str().expect("message");
        assert!(msg.contains("-0001"), "{cmd}: Kurz-ID fehlt: {msg}");
        assert!(e["error"]["hint"].is_string(), "{cmd}: hint fehlt: {e}");
        assert_eq!(
            e["error"]["suggested_calls"][0]["command"],
            json!("model.get"),
            "{cmd}: {e}"
        );
    }
    s.call("history.undo", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.state_hash(), before, "Undo nimmt den Import ganz zurück");
}

#[test]
fn reimport_ids_are_stable_and_federation_has_no_duplicates() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let files = [
        ("leitbeispiel/leitbeispiel.ifc", "arch.ifc"),
        ("leitbeispiel/leitbeispiel.ifc", "arch_kopie.ifc"),
        ("bsi/ifc4-building-architecture.ifc", "haus.ifc"),
    ];
    let mut s = session(dir.path(), w.clone(), &files);
    for f in ["arch.ifc", "arch_kopie.ifc", "haus.ifc"] {
        let env = import(&mut s, json!({"path": f, "apply": true}));
        assert_eq!(env["proposal"]["status"], json!("accepted"), "{f}: {env}");
    }
    // Dieselbe Datei zweimal: gleiche GlobalIds, aber verschiedene Entitäten (je Referenzmodell).
    let st = s.actor().snapshot().state.clone();
    let mut ids = std::collections::BTreeSet::new();
    let mut keys = std::collections::BTreeSet::new();
    let mut n = 0;
    for e in st.entities.values().filter(|e| e.ref_model.is_some()) {
        n += 1;
        assert!(ids.insert(e.id), "doppelte UUID {}", e.id.0);
        let p = &e.components["provenance"].data;
        let key = (
            e.ref_model,
            p["global_id"].as_str().unwrap_or("").to_string(),
        );
        assert!(
            keys.insert(key),
            "GlobalId doppelt im selben Referenzmodell"
        );
    }
    assert!(n > 20, "{n}");
    // Zweites Projekt: gleiche Datei → gleiche abgeleitete IDs relativ zum Referenzmodell.
    let rm = st
        .entities
        .values()
        .find(|e| e.category == "ref_model" && e.name.as_deref() == Some("arch"))
        .expect("arch")
        .id;
    for e in st.entities.values().filter(|e| e.ref_model == Some(rm)) {
        let g = e.components["provenance"].data["global_id"]
            .as_str()
            .unwrap_or("");
        assert_eq!(e.id, stk_ifc::import::derived_id(&rm, g));
    }
    // Zweimal derselbe Name: Fehler mit Hinweis.
    let e = s
        .call("ifc.import", json!({"path": "arch.ifc"}))
        .expect_err("doppelt");
    assert_eq!(e["error"]["code"], json!("E_VALIDATION"));
    assert_eq!(e["error"]["field"], json!("/path"));
}

#[test]
fn errors() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("kaputt.ifc"), "kein IFC").expect("schreiben");
    let mut s = session(dir.path(), w, &[]);
    let e = s
        .call("ifc.import", json!({"path": "kaputt.ifc"}))
        .expect_err("kaputt");
    assert_eq!(e["error"]["code"], json!("E_IMPORT_FAILED"), "{e}");
    let e = s
        .call("ifc.import", json!({"path": "/etc/hostname"}))
        .expect_err("gesperrt");
    assert_eq!(e["error"]["field"], json!("/path"), "{e}");
    let e = s
        .call("ifc.import", json!({"path": "x.ifc", "mode": "native"}))
        .expect_err("native");
    assert_eq!(e["error"]["field"], json!("/mode"), "{e}");
    let e = s
        .call(
            "ifc.import",
            json!({"path": "x.ifc", "options": {"foo": 1}}),
        )
        .expect_err("Schema");
    assert_eq!(e["error"]["code"], json!("E_VALIDATION"), "{e}");
}

#[test]
fn without_worker_is_unavailable() {
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::copy(
        fixtures().join("leitbeispiel/leitbeispiel.ifc"),
        dir.path().join("a.ifc"),
    )
    .expect("copy");
    let mut s = Session::create(
        &dir.path().join("p.stk"),
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        13,
        Principal::human("u:test"),
    )
    .expect("create");
    s.planners
        .insert("ifc.import".into(), stk_ifc::import_planner());
    let e = s
        .call("ifc.import", json!({"path": "a.ifc"}))
        .expect_err("kein Worker");
    assert_eq!(e["error"]["code"], json!("E_WORKER_UNAVAILABLE"), "{e}");
}

#[test]
fn align_modes() {
    let Some(w) = worker() else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(
        dir.path(),
        w,
        &[("leitbeispiel/leitbeispiel.ifc", "arch.ifc")],
    );
    import(&mut s, json!({"path": "arch.ifc", "apply": true}));
    // by_offset: Versatz und Drehung direkt.
    let env = s
        .call(
            "ref_model.align",
            json!({"ref_model": "ref_model:arch", "mode": "by_offset",
            "offset": {"x": "1200 mm", "y": "-300 mm"}, "rotation": "90°", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let t = &env["result"]["transform"];
    assert_eq!(t["translation"], json!(["1200 mm", "-300 mm", "0 mm"]));
    assert_eq!(t["rotation"], json!("90°"));
    // by_points: Achsschnitte A/1 und C/4 der Datei auf Projektpunkte, 90° gedreht und verschoben.
    let env = s
        .call("ref_model.align", json!({"ref_model": "ref_model:arch", "mode": "by_points", "pairs": [
            {"from": {"xyz": ["0 mm", "0 mm", "0 mm"], "crs": "file"}, "to": {"xyz": ["5000 mm", "1000 mm", "0 mm"], "crs": "project"}},
            {"from": {"xyz": ["12000 mm", "18000 mm", "0 mm"]}, "to": {"xyz": ["-13000 mm", "13000 mm", "0 mm"]}},
            {"from": {"xyz": ["12000 mm", "0 mm", "0 mm"]}, "to": {"xyz": ["5000 mm", "13000.3 mm", "0 mm"]}}]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let t = &env["result"]["transform"];
    assert_eq!(
        t["rotation"].as_str().map(|r| r.starts_with("90")),
        Some(true),
        "{t}"
    );
    assert_eq!(t["residuals"].as_array().map(Vec::len), Some(3));
    assert!(
        env["result"]["max_residual"]
            .as_str()
            .is_some_and(|r| r.ends_with(" mm"))
    );
    // Fehlerpfade.
    for (input, field) in [
        (
            json!({"ref_model": "ref_model:arch", "mode": "by_georef"}),
            "/mode",
        ),
        (
            json!({"ref_model": "ref_model:arch", "mode": "by_origin", "rotation": 5}),
            "/rotation",
        ),
        (
            json!({"ref_model": "TR-0001", "mode": "by_origin"}),
            "/ref_model",
        ),
        (
            json!({"ref_model": "ref_model:arch", "mode": "by_points", "pairs": [
            {"from": {"intersect": ["grid:A", "grid:1"]}, "to": {"xyz": [0, 0, 0]}},
            {"from": {"xyz": [1, 0, 0]}, "to": {"xyz": [1, 0, 0]}}]}),
            "/pairs/0/from",
        ),
    ] {
        let e = s
            .call("ref_model.align", input.clone())
            .expect_err("Fehler");
        assert_eq!(e["error"]["field"], json!(field), "{input}: {e}");
    }
    let e = s
        .call(
            "ref_model.align",
            json!({"ref_model": "ref_model:arch", "mode": "by_offset", "rotation": "schief"}),
        )
        .expect_err("Winkel");
    assert_eq!(e["error"]["code"], json!("E_UNIT"));
}
