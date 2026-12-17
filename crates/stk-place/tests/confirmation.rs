//! Paket 55: Bestätigungsanfragen `BS-…` für Dateiexporte (`confirmation.*`, C §1.8, Z41) am
//! Beispiel `ifc.export` eines Agenten.

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::{Actor, Principal, Session};

type S = Session<stk_foundation::id::SteppingClock>;

const T0: u64 = 1_797_206_600_000;

fn open(path: &std::path::Path, services: &stk_catalog::Services, who: Principal, start: u64) -> S {
    let mut s = Session::new(
        Actor::open(path).expect("open"),
        stk_foundation::id::SteppingClock::new(start, 1000),
        23,
        who,
        None,
    );
    s.services = services.clone();
    for (n, p) in stk_place::planners() {
        s.planners.insert(n.into(), p);
    }
    for (n, r) in stk_place::readers() {
        s.readers.insert(n.into(), r);
    }
    s
}

/// Leitbeispiel, dann Agent fragt Export an. Liefert Ordner, Pfad, Dienste und die Anfrage.
fn requested() -> Option<(
    tempfile::TempDir,
    std::path::PathBuf,
    stk_catalog::Services,
    String,
)> {
    let (d, mut s) = session()?;
    s.services.extensions.insert("ifc".into(), worker()?);
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    let path = s.actor().store().path().to_path_buf();
    let services = s.services.clone();
    drop(s);
    let mut a = open(
        &path,
        &services,
        Principal::agent("claude", "vorschlagen"),
        T0,
    );
    let e = a
        .call("ifc.export", json!({"path": "bs.ifc", "apply": true}))
        .expect_err("bestätigung");
    assert_eq!(err_code(&e), "E_CONFIRMATION_REQUIRED", "{e}");
    let bs = e["confirmation_id"]
        .as_str()
        .expect("confirmation_id")
        .to_string();
    assert_eq!(bs, "BS-0001");
    assert_eq!(e["confirmation_reasons"], json!(["file_export"]));
    assert!(
        e["error"]["suggested_calls"]
            .to_string()
            .contains("confirmation.status")
    );
    assert!(!d.path().join("bs.ifc").exists());
    // Agent sieht den Status, darf aber nicht selbst bestätigen.
    let st = a
        .call(
            "confirmation.status",
            json!({"confirmation": bs, "wait_s": 30}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st["result"]["status"], json!("pending"), "{st}");
    assert_eq!(st["result"]["command"], json!("ifc.export"));
    let e = a
        .call("confirmation.grant", json!({"confirmation": bs}))
        .expect_err("ui only");
    assert!(matches!(err_code(&e), "E_UI_ONLY" | "E_PERMISSION"), "{e}");
    Some((d, path, services, bs))
}

#[test]
fn human_grants_and_core_writes_the_bound_export() {
    let Some((d, path, services, bs)) = requested() else {
        return;
    };
    // Auch ein Agent mit Stufe «uebernehmen» bestätigt nicht selbst (nur Mensch, X18).
    let mut a = open(
        &path,
        &services,
        Principal::agent("claude", "uebernehmen"),
        T0 + 30_000,
    );
    let e = a
        .call("confirmation.grant", json!({"confirmation": bs}))
        .expect_err("ui only");
    assert_eq!(err_code(&e), "E_UI_ONLY", "{e}");
    let e = a
        .call(
            "confirmation.deny",
            json!({"confirmation": bs, "comment": "nein"}),
        )
        .expect_err("ui only");
    assert_eq!(err_code(&e), "E_UI_ONLY", "{e}");
    drop(a);
    let mut h = open(&path, &services, Principal::human("u:test"), T0 + 60_000);
    let l = h
        .call("confirmation.list", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(l["result"]["count"], json!(1), "{l}");
    assert_eq!(l["result"]["items"][0]["input"]["path"], json!("bs.ifc"));
    let g = h
        .call(
            "confirmation.grant",
            json!({"confirmation": bs, "comment": "ok"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &g["result"];
    assert_eq!(r["status"], json!("granted"), "{r}");
    assert_eq!(r["decided_by"], json!("u:test"));
    assert_eq!(r["export"]["state"], json!("done"), "{r}");
    assert_eq!(
        r["export"]["result"]["validation"]["errors"],
        json!(0),
        "{r}"
    );
    assert!(d.path().join("bs.ifc").exists());
    // Zweimal geht nicht; offen ist nichts mehr; Status bleibt abrufbar.
    let e = h
        .call("confirmation.grant", json!({"confirmation": bs}))
        .expect_err("zweimal");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let l = h
        .call("confirmation.list", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(l["result"]["count"], json!(0), "{l}");
    let st = h
        .call("confirmation.status", json!({"confirmation": bs}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st["result"]["export"]["state"], json!("done"));
    // Audit: Anfrage und Entscheid stehen in der Kette.
    let audit: Vec<String> = {
        let conn = rusqlite::Connection::open(&path).expect("db");
        let mut q = conn
            .prepare("SELECT command FROM audit WHERE command LIKE 'confirmation.%' ORDER BY seq")
            .expect("q");
        q.query_map([], |r| r.get(0))
            .expect("m")
            .map(|x| x.expect("r"))
            .collect()
    };
    assert_eq!(audit, vec!["confirmation.request", "confirmation.grant"]);
}

#[test]
fn deny_needs_comment_and_expiry_after_24h() {
    let Some((d, path, services, bs)) = requested() else {
        return;
    };
    let mut h = open(&path, &services, Principal::human("u:test"), T0 + 60_000);
    let e = h
        .call(
            "confirmation.deny",
            json!({"confirmation": bs, "comment": "  "}),
        )
        .expect_err("kommentar");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let r = h
        .call(
            "confirmation.deny",
            json!({"confirmation": bs, "comment": "Pfad falsch"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r["result"]["status"], json!("denied"));
    assert_eq!(r["result"]["comment"], json!("Pfad falsch"));
    assert!(!d.path().join("bs.ifc").exists());
    let e = h
        .call("confirmation.status", json!({"confirmation": "BS-0099"}))
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    // Neue Anfrage, 25 h später bestätigt → abgelaufen.
    drop(h);
    let mut a = open(
        &path,
        &services,
        Principal::agent("claude", "vorschlagen"),
        T0 + 120_000,
    );
    let e = a
        .call("ifc.export", json!({"path": "bs2.ifc", "apply": true}))
        .expect_err("bestätigung");
    let bs2 = e["confirmation_id"].as_str().expect("id").to_string();
    assert_eq!(bs2, "BS-0002");
    drop(a);
    let mut h = open(
        &path,
        &services,
        Principal::human("u:test"),
        T0 + 25 * 3600 * 1000,
    );
    let l: Value = h
        .call("confirmation.list", json!({"status": "expired"}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(l["result"]["count"], json!(1), "{l}");
    let e = h
        .call("confirmation.grant", json!({"confirmation": bs2}))
        .expect_err("abgelaufen");
    assert_eq!(err_code(&e), "E_CONFIRMATION_EXPIRED", "{e}");
    assert!(!d.path().join("bs2.ifc").exists());
}

#[test]
fn doc_examples_validate() {
    for name in [
        "confirmation.list",
        "confirmation.status",
        "confirmation.grant",
        "confirmation.deny",
    ] {
        let entry = stk_catalog::Catalog::get(name).expect(name);
        let exs =
            stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{name}: {x}"));
        assert!(!exs.is_empty(), "{name}");
        for ex in &exs {
            stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{name}: {v:?}"));
        }
    }
}
