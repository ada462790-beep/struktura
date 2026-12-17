//! Paket 63: Host – `project.create`, `project.open`, `session.open` (K09, Z40).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use stk_catalog::{Catalog, contract, schema};
use stk_core::{Host, Principal};
use stk_foundation::id::Clock;

/// Uhr, die der Test vorstellt (Z40).
#[derive(Debug, Clone)]
struct TestClock(Arc<AtomicU64>);

impl Clock for TestClock {
    fn now_ms(&mut self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

const T0: u64 = 1_797_206_400_000;

fn host(dir: &tempfile::TempDir, p: Principal) -> (Host<TestClock>, Arc<AtomicU64>) {
    let t = Arc::new(AtomicU64::new(T0));
    let h = Host::new(
        TestClock(t.clone()),
        7,
        p,
        None,
        vec![dir.path().to_path_buf()],
    );
    (h, t)
}

fn code(e: &Value) -> &str {
    e["error"]["code"].as_str().unwrap_or("")
}

#[test]
fn create_reports_then_creates_and_opens() {
    let d = tempfile::tempdir().expect("tmp");
    let (mut h, _) = host(&d, Principal::human("u:mk"));
    let e = h.call("level.list", json!({})).expect_err("kein Projekt");
    assert_eq!(code(&e), "E_NOT_FOUND", "{e}");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"], "project.open",
        "{e}"
    );
    let r = h
        .call(
            "project.create",
            json!({"path": "mfh.stk", "name": "MFH Muster", "number": "24-017"}),
        )
        .expect("bericht");
    assert_eq!(r["result"]["opened"], false, "{r}");
    assert!(!d.path().join("mfh.stk").exists());
    let r = h
        .call(
            "project_create",
            json!({"path": "mfh.stk", "name": "MFH Muster", "number": "24-017", "apply": true}),
        )
        .expect("anlegen");
    assert_eq!(r["result"]["project"], "PR-0001", "{r}");
    assert_eq!(r["result"]["template"], "leer");
    assert!(d.path().join("mfh.stk").exists());
    // gleich offen: Befehle laufen
    let r = h
        .call(
            "level.create",
            json!({"name": "EG", "fbok": "0 mm", "order": 0, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r["ok"], true);
    let e = h
        .call(
            "project.create",
            json!({"path": "mfh.stk", "name": "x", "apply": true}),
        )
        .expect_err("doppelt");
    assert_eq!(code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], "/path");
    assert_eq!(e["error"]["suggested_calls"][0]["command"], "project.open");
    let e = h
        .call("project.create", json!({"path": "mfh.ifc", "name": "x"}))
        .expect_err("endung");
    assert_eq!(e["error"]["field"], "/path", "{e}");
    let e = h
        .call(
            "project.create",
            json!({"path": "fehlt/mfh2.stk", "name": "x"}),
        )
        .expect_err("ordner");
    assert_eq!(code(&e), "E_NOT_FOUND", "{e}");
    let other = tempfile::tempdir().expect("tmp2");
    let outside = other.path().join("x.stk").display().to_string();
    let e = h
        .call("project.create", json!({"path": outside, "name": "x"}))
        .expect_err("ausserhalb");
    assert_eq!(code(&e), "E_PERMISSION", "{e}");
    let e = h
        .call(
            "project.create",
            json!({"path": "b.stk", "name": "x", "template": "lueftung"}),
        )
        .expect_err("vorlage");
    assert_eq!(code(&e), "E_VALIDATION", "{e}");
}

#[test]
fn open_switches_project_and_reports() {
    let d = tempfile::tempdir().expect("tmp");
    let (mut h, _) = host(&d, Principal::human("u:mk"));
    h.call(
        "project.create",
        json!({"path": "a.stk", "name": "A", "apply": true}),
    )
    .expect("a");
    h.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "order": 0, "apply": true}),
    )
    .expect("eg");
    h.call(
        "project.create",
        json!({"path": "b.stk", "name": "B", "apply": true}),
    )
    .expect("b");
    let r = h
        .call("project.open", json!({"path": "a.stk"}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r["result"]["name"], "A", "{r}");
    assert_eq!(r["result"]["levels"], 1, "{r}");
    assert_eq!(r["result"]["revision"], 1, "{r}");
    let r = h
        .call("project.open", json!({"path": "a.stk"}))
        .expect("nochmals");
    assert_eq!(r["notes"][0], "Projekt war schon offen.");
    // a.stk ist gesperrt: ein zweiter Zugang bekommt E_LOCKED
    let (mut h2, _) = host(&d, Principal::human("u:zw"));
    let e = h2
        .call("project.open", json!({"path": "a.stk"}))
        .expect_err("gesperrt");
    assert_eq!(code(&e), "E_LOCKED", "{e}");
    let e = h2
        .call("project.open", json!({"path": "c.stk"}))
        .expect_err("fehlt");
    assert_eq!(code(&e), "E_NOT_FOUND", "{e}");
    h2.may_open = false;
    let e = h2
        .call("project.open", json!({"path": "b.stk"}))
        .expect_err("http");
    assert_eq!(code(&e), "E_PERMISSION", "{e}");
}

#[test]
fn sessions_carry_id_and_expire_after_z40() {
    let d = tempfile::tempdir().expect("tmp");
    let (mut h, t) = host(&d, Principal::agent("claude", "vorschlagen"));
    h.call(
        "project.create",
        json!({"path": "a.stk", "name": "A", "apply": true}),
    )
    .expect("a");
    let def = h.default_session().to_string();
    // session.open steht in keinem Profil: über command.execute
    let r = h
        .call(
            "command.execute",
            json!({"command": "session.open", "input": {"label": "Abschnitt 1"}}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let sid = r["result"]["session_id"].as_str().expect("sid").to_string();
    assert!(sid.starts_with("ses_") && sid != def, "{r}");
    let info = h
        .call("session.info", json!({"session_id": sid}))
        .expect("info");
    assert_eq!(info["result"]["session_id"], sid.as_str());
    assert_eq!(info["result"]["label"], "Abschnitt 1");
    assert!(info["result"]["expires_ms"].as_u64().is_some());
    let info = h.call("session.info", json!({})).expect("standard");
    assert_eq!(info["result"]["session_id"], def.as_str());
    assert_eq!(info["result"]["expires_ms"], Value::Null);
    let e = h
        .call("session.info", json!({"session_id": "ses_unbekannt"}))
        .expect_err("unbekannt");
    assert_eq!(code(&e), "E_SESSION_EXPIRED", "{e}");
    // 7 h ohne Aufruf: lebt noch; dann 8 h: abgelaufen
    t.fetch_add(7 * 3_600_000, Ordering::SeqCst);
    h.call("session.info", json!({"session_id": sid}))
        .expect("noch da");
    t.fetch_add(8 * 3_600_000 + 1, Ordering::SeqCst);
    let e = h
        .call("session.info", json!({"session_id": sid}))
        .expect_err("abgelaufen");
    assert_eq!(code(&e), "E_SESSION_EXPIRED", "{e}");
    h.call("session.info", json!({}))
        .expect("Standardsitzung läuft nicht ab");
    // spätestens 24 h nach session.open, auch bei laufenden Aufrufen
    let r = h
        .call(
            "command.execute",
            json!({"command": "session.open", "input": {}}),
        )
        .expect("neu");
    let s2 = r["result"]["session_id"].as_str().expect("sid").to_string();
    for _ in 0..4 {
        t.fetch_add(6 * 3_600_000, Ordering::SeqCst);
        let _ = h.call("session.info", json!({"session_id": s2}));
    }
    let e = h
        .call("session.info", json!({"session_id": s2}))
        .expect_err("24 h");
    assert_eq!(code(&e), "E_SESSION_EXPIRED", "{e}");
}

#[test]
fn level_lesen_may_not_create() {
    let d = tempfile::tempdir().expect("tmp");
    let (mut h, _) = host(&d, Principal::agent("claude", "lesen"));
    let e = h
        .call(
            "project.create",
            json!({"path": "a.stk", "name": "A", "apply": true}),
        )
        .expect_err("stufe");
    assert_eq!(code(&e), "E_PERMISSION", "{e}");
    assert!(!d.path().join("a.stk").exists());
}

#[test]
fn doc_examples_run() {
    let d = tempfile::tempdir().expect("tmp");
    let (mut h, _) = host(&d, Principal::human("u:mk"));
    for cmd in ["project.create", "session.open", "project.open"] {
        let e = Catalog::get(cmd).expect("registriert");
        for ex in contract::doc_examples(e).expect("beispiele") {
            schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
            let mut input = ex.input.clone();
            if cmd == "project.create" {
                input["apply"] = json!(true); // project.open öffnet die Datei danach
            }
            let env = if cmd == "session.open" {
                h.call("command.execute", json!({"command": cmd, "input": input}))
            } else {
                h.call(cmd, input)
            };
            let env = env.unwrap_or_else(|e| panic!("{cmd}: {e}"));
            assert_eq!(env["ok"], true);
        }
    }
}
