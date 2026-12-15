//! Paket 16: Befehl `library.import` in der Sitzung. Ohne `apply` nur der Bericht, mit `apply`
//! schreibt er (Entscheid 15.12.2026); kein Changeset, kein Vorschlag.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;
use stk_library::Library;

fn trox() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/catalogs/hersteller/trox-vfr.json")
}

fn session(dir: &Path, who: Principal) -> Session<SteppingClock> {
    std::fs::copy(trox(), dir.join("trox-vfr.json")).expect("copy");
    let mut s = Session::create(
        &dir.join("p.stk"),
        "PR-0001",
        SteppingClock::new(1_797_206_400_000, 1000),
        16,
        who,
    )
    .expect("create");
    s.services.library = Some(dir.join("l.stklib"));
    s.planners
        .insert("library.import".into(), stk_library::import_planner());
    s
}

fn call(s: &mut Session<SteppingClock>, input: Value) -> Value {
    let mut env = s
        .call("library.import", input)
        .unwrap_or_else(|e| panic!("{e}"));
    while env["status"] == json!("running") {
        let id = env["job_id"].clone();
        s.call("job.status", json!({"job_id": id, "wait_s": 30}))
            .expect("status");
        env = s
            .call("job.result", json!({"job_id": id}))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    env
}

#[test]
fn report_without_apply_writes_nothing() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path(), Principal::human("u:test"));
    let before = s.state_hash();
    let env = call(&mut s, json!({"path": "trox-vfr.json"}));
    assert_eq!(
        env["result"]["imported"].as_array().map(Vec::len),
        Some(12),
        "{env}"
    );
    assert_eq!(env["result"]["articles"], json!(120));
    assert_eq!(env["proposal"], Value::Null, "kein Vorschlag");
    assert_eq!(env["next"], json!(["library_import"]));
    assert!(
        !dir.path().join("l.stklib").exists(),
        "ohne apply nichts geschrieben"
    );
    assert_eq!(s.state_hash(), before, "Modell unverändert");
}

#[test]
fn apply_writes_library_not_model() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path(), Principal::human("u:test"));
    let before = s.state_hash();
    let env = call(&mut s, json!({"path": "trox-vfr.json", "apply": true}));
    assert_eq!(env["result"]["applied"]["types"], json!(12), "{env}");
    assert_eq!(s.state_hash(), before, "Modell unverändert");
    let lib = Library::open_read(&dir.path().join("l.stklib")).expect("lib");
    assert_eq!(lib.types().expect("types").len(), 12);
    let u: Vec<&str> = env["untrusted"]
        .as_array()
        .expect("untrusted")
        .iter()
        .filter_map(|x| x["path"].as_str())
        .collect();
    assert!(u.contains(&"/result/rejected"), "{u:?}");
}

#[test]
fn rejected_types_reported_with_reason() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path(), Principal::human("u:test"));
    let mut doc: Value =
        serde_json::from_str(&std::fs::read_to_string(trox()).expect("read")).expect("json");
    doc["types"][5]["sizes"][2]["values"]["d"] = json!("124");
    std::fs::write(dir.path().join("kaputt.json"), doc.to_string()).expect("write");
    let env = call(&mut s, json!({"path": "kaputt.json"}));
    let r = &env["result"]["rejected"][0];
    assert_eq!(r["index"], json!(5), "{env}");
    assert_eq!(
        r["reasons"][0]["pointer"],
        json!("/types/5/sizes/2/values/d")
    );
    assert_eq!(
        env["result"]["articles"].as_u64().map(|a| a + 10),
        Some(120)
    );
}

#[test]
fn errors() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut s = session(dir.path(), Principal::human("u:test"));
    // Datei ausserhalb der freigegebenen Ordner
    let e = s
        .call("library.import", json!({"path": "/etc/passwd"}))
        .and_then(|env| {
            let id = env["job_id"].clone();
            if id.is_null() {
                Ok(env)
            } else {
                s.call("job.result", json!({"job_id": id}))
            }
        })
        .expect_err("ausserhalb");
    assert_eq!(e["error"]["field"], json!("/path"), "{e}");
    // kein JSON
    std::fs::write(dir.path().join("x.json"), "nicht json").expect("write");
    let e = s
        .call("library.import", json!({"path": "x.json"}))
        .expect_err("kein JSON");
    assert_eq!(e["error"]["code"], json!("E_IMPORT_FAILED"), "{e}");
    // Kopf kaputt: ganzer Katalog abgewiesen
    let mut doc: Value =
        serde_json::from_str(&std::fs::read_to_string(trox()).expect("read")).expect("json");
    doc["format_version"] = json!(7);
    std::fs::write(dir.path().join("kopf.json"), doc.to_string()).expect("write");
    let e = s
        .call("library.import", json!({"path": "kopf.json"}))
        .expect_err("Kopf");
    assert_eq!(e["error"]["code"], json!("E_IMPORT_FAILED"), "{e}");
    // Agent unter Stufe verwalten
    let dir2 = tempfile::tempdir().expect("tmp");
    let mut a = session(dir2.path(), Principal::agent("a:test", "vorschlagen"));
    let e = a
        .call("library.import", json!({"path": "trox-vfr.json"}))
        .expect_err("Stufe");
    assert_eq!(e["error"]["code"], json!("E_PERMISSION"), "{e}");
}
