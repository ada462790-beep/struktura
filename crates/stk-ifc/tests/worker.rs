//! Paket 12: IFC-Worker-Protokoll. Abnahme (D-7): Absturz-Injektion ergibt `E_WORKER_UNAVAILABLE`
//! und Neustart; `ifc.inspect` auf drei buildingSMART-Beispielen (`fixtures/ifc/bsi`).
//!
//! Die Tests brauchen Python mit `workers/stk-ifcd/requirements.lock` (`STK_IFCD_PYTHON`). Fehlt es,
//! werden sie lokal übersprungen; in CI ist `STK_REQUIRE_IFCD=1` gesetzt, dann scheitern sie.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use stk_catalog::{Catalog, Extension, contract, schema};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;
use stk_ifc::{EXTENSION, IfcWorker, WorkerConfig};

const SAMPLES: [&str; 3] = [
    "ifc2x3-building-hvac.ifc",
    "ifc4-building-architecture.ifc",
    "ifc4-wall-with-opening-and-window.ifc",
];

fn samples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ifc/bsi")
}

fn config(test_mode: bool) -> WorkerConfig {
    let mut c = WorkerConfig::from_env();
    c.script = WorkerConfig::source_script();
    if test_mode {
        c.env.push(("STK_IFCD_TEST".into(), "1".into()));
    }
    c
}

/// Worker, falls Python mit IfcOpenShell da ist; sonst `None` (lokal) bzw. Abbruch (CI).
fn worker(test_mode: bool) -> Option<IfcWorker> {
    let w = IfcWorker::new(config(test_mode));
    match w.call("ping", json!({})) {
        Ok(_) => Some(w),
        Err(e) if std::env::var("STK_REQUIRE_IFCD").as_deref() == Ok("1") => {
            panic!("IFC-Worker verlangt, aber nicht verfügbar: {}", e.message)
        }
        Err(e) => {
            eprintln!("übersprungen, kein IFC-Worker: {}", e.message);
            None
        }
    }
}

fn clock() -> SteppingClock {
    SteppingClock::new(1_797_206_400_000, 1000)
}

/// Projekt in `dir` mit den drei Beispielen unter `ifc/`.
fn project(dir: &Path, worker: Option<Arc<dyn Extension>>) -> Session<SteppingClock> {
    let ifc = dir.join("ifc");
    std::fs::create_dir_all(&ifc).expect("mkdir");
    for f in SAMPLES {
        std::fs::copy(samples_dir().join(f), ifc.join(f)).expect("copy");
    }
    let mut s = Session::create(
        &dir.join("p.stk"),
        "PR-0001",
        clock(),
        7,
        Principal::human("u:mk"),
    )
    .expect("create");
    s.profiles = vec!["interop".into()];
    if let Some(w) = worker {
        s.services.extensions.insert(EXTENSION.into(), w);
    }
    s
}

fn code(e: &Value) -> &str {
    e["error"]["code"].as_str().unwrap_or("")
}

#[test]
fn inspect_three_buildingsmart_samples() {
    let Some(w) = worker(false) else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = project(dir.path(), Some(Arc::new(w)));
    let before = s.state_hash();

    let hvac = s
        .call(
            "ifc.inspect",
            json!({"path": "ifc/ifc2x3-building-hvac.ifc"}),
        )
        .expect("hvac");
    let r = &hvac["result"];
    assert_eq!(r["header"]["schema"], "IFC2X3");
    assert_eq!(r["header"]["file_size"], 69893);
    assert_eq!(r["unit_scale"], 0.001);
    assert_eq!(r["counts"]["IfcFlowSegment"], 1);
    assert_eq!(r["counts"]["IfcFlowTerminal"], 2);
    assert_eq!(r["levels"][0]["ifc_name"], "00 groundfloor");
    assert_eq!(r["levels"][0]["elevation"], "0 mm");
    let untrusted: Vec<&str> = hvac["untrusted"]
        .as_array()
        .expect("untrusted")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        untrusted.contains(&"/result/levels/0/ifc_name"),
        "{untrusted:?}"
    );
    assert!(
        untrusted.contains(&"/result/header/application"),
        "{untrusted:?}"
    );

    let arch = s
        .call(
            "ifc.inspect",
            json!({"path": "ifc/ifc4-building-architecture.ifc"}),
        )
        .expect("arch");
    let r = &arch["result"];
    assert_eq!(r["header"]["schema"], "IFC4");
    assert_eq!(r["georef"]["kind"], "map_conversion");
    assert_eq!(r["levels"].as_array().map(Vec::len), Some(1));
    assert_eq!(r["psets"], json!([{"name": "Pset_SlabCommon", "count": 2}]));

    let abs = dir.path().join("ifc/ifc4-wall-with-opening-and-window.ifc");
    let wall = s
        .call("ifc.inspect", json!({"path": abs.to_string_lossy()}))
        .expect("wall, absoluter Pfad");
    let r = &wall["result"];
    assert_eq!(r["header"]["schema"], "IFC4");
    assert_eq!(r["levels"][0]["ifc_name"], "Default Building Storey");
    assert_eq!(r["georef"]["kind"], "site_reference");
    assert_eq!(r["counts"]["IfcWall"], 1);
    assert_eq!(r["counts"]["IfcWindow"], 1);

    // Ausgabeschema hält, Modell unverändert, ein Workerstart für drei Dateien.
    let entry = Catalog::get("ifc.inspect").expect("entry");
    for env in [&hvac, &arch, &wall] {
        schema::validate(&(entry.output_schema)(), &env["result"]).expect("Ausgabeschema");
    }
    assert_eq!(s.state_hash(), before);
}

#[test]
fn crash_injection_gives_worker_unavailable_and_restart() {
    let Some(w) = worker(true) else { return };
    let first = w.pid().expect("läuft");
    assert_eq!(w.starts(), 1);
    let e = w.call("__crash", json!({})).expect_err("Absturz");
    assert_eq!(e.code.code(), "E_WORKER_UNAVAILABLE");
    assert!(e.message.contains("abgestürzt"), "{}", e.message);
    assert_eq!(e.envelope()["error"]["retryable"], json!(true));
    assert!(
        w.pid().is_none(),
        "abgestürzter Worker darf nicht hängen bleiben"
    );
    w.call("ping", json!({})).expect("Neustart");
    assert_eq!(w.starts(), 2);
    assert_ne!(w.pid(), Some(first));
}

#[test]
fn hang_injection_hits_deadline_and_restarts() {
    if worker(false).is_none() {
        return;
    }
    let mut c = config(true);
    c.deadline = Duration::from_secs(2);
    let w = IfcWorker::new(c);
    let t = Instant::now();
    let e = w.call("__hang", json!({})).expect_err("Frist");
    assert_eq!(e.code.code(), "E_WORKER_UNAVAILABLE");
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    assert!(w.pid().is_none());
    w.call("ping", json!({})).expect("Neustart");
    assert_eq!(w.starts(), 2);
}

/// Absturz mitten in der Sitzung: Der Prozess wird von aussen beendet. Der nächste `ifc.inspect`
/// meldet `E_WORKER_UNAVAILABLE` mit dem Wiederholungsaufruf, der übernächste läuft wieder.
#[cfg(unix)]
#[test]
fn killed_worker_during_session_recovers() {
    let Some(w) = worker(false) else { return };
    let w = Arc::new(w);
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = project(dir.path(), Some(w.clone()));
    let input = json!({"path": "ifc/ifc4-wall-with-opening-and-window.ifc"});
    s.call("ifc.inspect", input.clone()).expect("erster Aufruf");
    let pid = w.pid().expect("läuft");
    let status = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .expect("kill");
    assert!(status.success());
    std::thread::sleep(Duration::from_millis(200));
    let e = s
        .call("ifc.inspect", input.clone())
        .expect_err("abgestürzt");
    assert_eq!(code(&e), "E_WORKER_UNAVAILABLE", "{e}");
    assert_eq!(e["error"]["retryable"], json!(true));
    assert_eq!(e["error"]["suggested_calls"][0]["command"], "ifc.inspect");
    assert_eq!(e["error"]["suggested_calls"][0]["input"], input);
    s.call("ifc.inspect", input).expect("nach Neustart");
    assert_eq!(w.starts(), 2);
}

#[test]
fn error_paths() {
    let w: Option<Arc<dyn Extension>> = worker(false).map(|w| Arc::new(w) as _);
    let have_worker = w.is_some();
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = project(&dir.path().join("projekt"), w);

    let e = s
        .call("ifc.inspect", json!({"path": "ifc/fehlt.ifc"}))
        .expect_err("fehlt");
    assert_eq!(code(&e), "E_NOT_FOUND");
    assert_eq!(e["error"]["field"], "/path");

    let outside = dir.path().join("draussen.ifc");
    std::fs::copy(samples_dir().join(SAMPLES[2]), &outside).expect("copy");
    for p in [
        outside.to_string_lossy().to_string(),
        "../draussen.ifc".into(),
    ] {
        let e = s
            .call("ifc.inspect", json!({ "path": p }))
            .expect_err("ausserhalb");
        assert_eq!(code(&e), "E_PERMISSION", "{p}");
        assert_eq!(e["error"]["field"], "/path");
    }

    let e = s
        .call("ifc.inspect", json!({"path": ""}))
        .expect_err("leer");
    assert_eq!(code(&e), "E_VALIDATION");

    if have_worker {
        std::fs::write(dir.path().join("projekt/kein.ifc"), "das ist kein IFC").expect("write");
        let e = s
            .call("ifc.inspect", json!({"path": "kein.ifc"}))
            .expect_err("unlesbar");
        assert_eq!(code(&e), "E_IMPORT_FAILED", "{e}");
        assert_eq!(e["error"]["field"], "/path");
    }

    // Sitzung ohne Worker.
    let dir2 = tempfile::tempdir().expect("tmp");
    let mut s2 = project(dir2.path(), None);
    let e = s2
        .call(
            "ifc.inspect",
            json!({"path": "ifc/ifc2x3-building-hvac.ifc"}),
        )
        .expect_err("ohne Worker");
    assert_eq!(code(&e), "E_WORKER_UNAVAILABLE");
}

#[test]
fn missing_python_gives_worker_unavailable() {
    let mut c = config(false);
    c.python = "/gibt/es/nicht/python3".into();
    let w = IfcWorker::new(c);
    let e = w.call("ping", json!({})).expect_err("kein Python");
    assert_eq!(e.code.code(), "E_WORKER_UNAVAILABLE");
    let mut c = config(false);
    c.script = PathBuf::from("/gibt/es/nicht.py");
    let e = IfcWorker::new(c)
        .call("ping", json!({}))
        .expect_err("kein Skript");
    assert_eq!(e.code.code(), "E_WORKER_UNAVAILABLE");
}

/// Kontrakttest (B-12.2.1): Beispiele der Doku laufen über die Sitzung, Ausgabe hält das Schema,
/// Stufe `lesen` genügt.
#[test]
fn contract_examples() {
    let Some(w) = worker(false) else { return };
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = project(dir.path(), Some(Arc::new(w)));
    s.principal.level = "lesen".into();
    let entry = Catalog::get("ifc.inspect").expect("entry");
    assert_eq!(entry.profiles, ["interop"]);
    let exs = contract::doc_examples(entry).expect("Beispiele");
    assert!(exs.len() >= 2);
    for ex in exs {
        assert_eq!(ex.tool, "ifc_inspect");
        let env = s
            .call("ifc.inspect", ex.input.clone())
            .expect("Beispiel läuft");
        schema::validate(&(entry.output_schema)(), &env["result"]).expect("Ausgabe");
        if let Some(out) = &ex.output {
            for k in ["schema", "file_size"] {
                assert_eq!(
                    env["result"]["header"][k], out["result"]["header"][k],
                    "{k}"
                );
            }
            assert_eq!(
                env["result"]["levels"][0]["ifc_name"],
                out["result"]["levels"][0]["ifc_name"]
            );
            assert_eq!(env["result"]["unit_scale"], out["result"]["unit_scale"]);
        }
    }
}
