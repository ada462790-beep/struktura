//! Paket 49: `ifc.export` (Profil ch-koordination-ifc4-rv) am Leitbeispiel (Testkatalog,
//! erfundene Testmasse).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::{Actor, Principal, Session};

type S = Session<stk_foundation::id::SteppingClock>;

fn setup() -> Option<(tempfile::TempDir, S)> {
    let (d, mut s) = session()?;
    s.services.extensions.insert("ifc".into(), worker()?);
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "part.place",
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "system": "SY-0001",
               "placement": {"insert_into": {"element": "EL-0002", "at": {"along": "EL-0002.achse", "from": "start", "distance": "2000 mm"}}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    Some((d, s))
}

fn export(s: &mut S, v: Value) -> Result<Value, Value> {
    s.call("ifc.export", v)
}

#[test]
fn export_writes_ifc4_with_ports_systems_and_is_deterministic() {
    let Some((d, mut s)) = setup() else { return };
    // ohne apply: nur Bericht, keine Datei
    let env = export(&mut s, json!({"path": "out.ifc"})).unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["schema"], json!("IFC4"), "{r}");
    assert_eq!(r["profile"], json!("ch-koordination-ifc4-rv"), "{r}");
    assert_eq!(r["elements"], json!(5), "{r}"); // 2 Kanäle + Bogen + Kanalrest + Klappe
    assert_eq!(r["systems"], json!(1), "{r}");
    assert!(r["connections"].as_u64().unwrap_or(0) >= 3, "{r}");
    assert!(!d.path().join("out.ifc").exists());
    // mit apply: Datei
    let env =
        export(&mut s, json!({"path": "out.ifc", "apply": true})).unwrap_or_else(|e| panic!("{e}"));
    let a = &env["result"]["applied"];
    assert_eq!(a["validation"]["errors"], json!(0), "{a}");
    let txt = std::fs::read_to_string(d.path().join("out.ifc")).expect("ifc");
    for needle in [
        "FILE_SCHEMA(('IFC4'))",
        "ViewDefinition [ReferenceView_V1.2]",
        "IFCDUCTSEGMENT(",
        "IFCDUCTFITTING(",
        ".BEND.",
        "IFCDAMPER(",
        "IFCDISTRIBUTIONPORT(",
        "IFCRELCONNECTSPORTS(",
        "IFCDISTRIBUTIONSYSTEM(",
        "'ZUL-1'",
        "IFCRELNESTS(",
        "IFCTRIANGULATEDFACESET(",
        "STK_Herkunft",
    ] {
        assert!(txt.contains(needle), "fehlt {needle}");
    }
    if let Ok(dir) = std::env::var("STK_IFC_OUT") {
        std::fs::copy(
            d.path().join("out.ifc"),
            std::path::Path::new(&dir).join("leit-export.ifc"),
        )
        .expect("copy");
    }
    // Referenzschicht nie exportiert (A07)
    assert!(!txt.contains("IFCWALL") && !txt.contains("IFCBEAM") && !txt.contains("IFCSLAB"));
    // zweimal derselbe Stand: byte-identisch (EXP-02)
    export(&mut s, json!({"path": "out2.ifc", "apply": true})).unwrap_or_else(|e| panic!("{e}"));
    let a1 = std::fs::read_to_string(d.path().join("out.ifc")).expect("1");
    let a2 = std::fs::read_to_string(d.path().join("out2.ifc")).expect("2");
    let body = |t: &str| {
        t.split_once("ENDSEC;")
            .map(|x| x.1.to_string())
            .unwrap_or_default()
    };
    assert_eq!(body(&a1), body(&a2));
    // nur Teilsystem
    let env = export(&mut s, json!({"path": "sy.ifc", "system": "SY-0001"}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["elements"], json!(5), "{env}");
}

#[test]
fn agent_needs_confirmation_and_errors() {
    let Some((d, s)) = setup() else { return };
    let path = s.actor().store().path().to_path_buf();
    let services = s.services.clone();
    drop(s);
    let mut a = Session::new(
        Actor::open(&path).expect("open"),
        stk_foundation::id::SteppingClock::new(1_797_206_600_000, 1000),
        22,
        Principal::agent("claude", "vorschlagen"),
        None,
    );
    a.services = services;
    for (n, p) in stk_place::planners() {
        a.planners.insert(n.into(), p);
    }
    // Bericht ja, Schreiben nur mit Bestätigung (Z14 d)
    export(&mut a, json!({"path": "x.ifc"})).unwrap_or_else(|e| panic!("{e}"));
    let e = export(&mut a, json!({"path": "x.ifc", "apply": true})).expect_err("bestätigung");
    assert_eq!(err_code(&e), "E_CONFIRMATION_REQUIRED", "{e}");
    assert!(!d.path().join("x.ifc").exists());
    let e = export(&mut a, json!({"path": "x.txt"})).expect_err("endung");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = export(&mut a, json!({"path": "/tmp/../etc/x.ifc"})).expect_err("ausserhalb");
    assert_eq!(err_code(&e), "E_PERMISSION", "{e}");
    let e = export(&mut a, json!({"path": "fehlt/x.ifc"})).expect_err("ordner");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let e = export(
        &mut a,
        json!({"path": "x.ifc", "profile": "ch-koordination-ifc43"}),
    )
    .expect_err("profil");
    assert_eq!(err_code(&e), "E_ENUM", "{e}");
    let e = export(&mut a, json!({"path": "x.ifc", "system": "GE-0001"})).expect_err("system");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
}

#[test]
fn pipes_export_as_pipe_segments_with_pipe_ports() {
    let Some((d, mut s)) = setup() else { return };
    s.call(
        "system.create",
        json!({"name": "Kondensat", "medium": "wastewater", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "system.create_subsystem",
        json!({"system": "AN-0002", "kind": "KON", "name": "KON-1", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "pipe.create_polyline",
        json!({"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002",
               "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]},
                                    {"xyz": ["5000 mm", "1000 mm", "0 mm"]},
                                    {"xyz": ["5000 mm", "3000 mm", "0 mm"]}],
                         "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-600 mm"}},
               "slope": {"value": "1 %", "direction": "flow"},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = export(
        &mut s,
        json!({"path": "kon.ifc", "system": "SY-0002", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["elements"], json!(3), "{r}"); // 2 Rohre + Bogen
    assert_eq!(r["applied"]["validation"]["errors"], json!(0), "{r}");
    let txt = std::fs::read_to_string(d.path().join("kon.ifc")).expect("ifc");
    for needle in [
        "IFCPIPESEGMENT(",
        "IFCPIPEFITTING(",
        ".BEND.",
        ".PIPE.,.DRAINAGE.",
        "'KON-1'",
    ] {
        assert!(txt.contains(needle), "fehlt {needle}");
    }
    assert!(
        !txt.contains("IFCDUCT"),
        "Kanal im Rohr-Teilsystem exportiert"
    );
    // Lüftung bleibt Lüftung.
    export(
        &mut s,
        json!({"path": "zul.ifc", "system": "SY-0001", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let zul = std::fs::read_to_string(d.path().join("zul.ifc")).expect("ifc");
    assert!(zul.contains(".DUCT.,.VENTILATION.") && !zul.contains("IFCPIPE"));
}

/// Gleiches Modell zweimal geplant: jede Planung hat ihre eigene Ablage, damit parallele
/// Sitzungen sich die Datei nicht gegenseitig löschen (CI-Befund PR #60).
#[test]
fn same_model_gets_separate_tmp_files() {
    let Some((d, mut s)) = setup() else { return };
    let a = export(&mut s, json!({"path": "a.ifc"})).unwrap_or_else(|e| panic!("{e}"));
    let b = export(&mut s, json!({"path": "a.ifc"})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(a["result"]["model_hash"], b["result"]["model_hash"]);
    let (ta, tb) = (
        a["result"]["tmp"].as_str().expect("tmp a"),
        b["result"]["tmp"].as_str().expect("tmp b"),
    );
    assert_ne!(ta, tb);
    assert!(std::path::Path::new(ta).exists() && std::path::Path::new(tb).exists());
    let w =
        export(&mut s, json!({"path": "a.ifc", "apply": true})).unwrap_or_else(|e| panic!("{e}"));
    assert!(d.path().join("a.ifc").exists(), "{w}");
    assert!(
        !std::path::Path::new(w["result"]["tmp"].as_str().expect("tmp")).exists(),
        "Ablage nach dem Schreiben gelöscht"
    );
}
