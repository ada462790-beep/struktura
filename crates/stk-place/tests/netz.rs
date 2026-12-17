//! Paket 26: `network.open_ends` und `connector.list` am Leitbeispiel-Zug
//! (EL-0001 → Bogen EL-0003 → EL-0002, Teilsystem SY-0001 in Anlage AN-0001).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn zug(s: &mut S) {
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
}

fn ports(v: &Value, key: &str) -> Vec<String> {
    v["result"][key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| r["port"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn open_ends_of_the_run() {
    let Some((_d, mut s)) = session() else { return };
    zug(&mut s);
    let env = s
        .call("network.open_ends", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        ports(&env, "open_ends"),
        vec!["EL-0001.port[a]", "EL-0002.port[b]"],
        "{env}"
    );
    let r = &env["result"]["open_ends"][0];
    assert_eq!(r["status"], json!("open"));
    assert_eq!(r["system"], json!("SY-0001"));
    assert_eq!(r["medium"], json!("air"));
    assert_eq!(r["level"], json!("3.OG"));
    assert_eq!(r["d"].as_f64(), Some(250.0));
    assert!(
        r["kote"].as_str().is_some_and(|k| k.starts_with('+')),
        "{r}"
    );
    // Filter Teilsystem, Anlage, Geschoss
    for f in [
        json!({"system": "SY-0001"}),
        json!({"system": "subsystem:ZUL-1"}),
        json!({"system": "AN-0001"}),
        json!({"level": "level:3.OG"}),
    ] {
        let env = s
            .call("network.open_ends", f.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"]["count"], json!(2), "{f} {env}");
    }
    // Klappe am Ende: deren freier Port ist jetzt das offene Ende
    s.call(
        "part.place",
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
               "placement": {"connector": "EL-0002.port[b]"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = s
        .call("network.open_ends", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        ports(&env, "open_ends"),
        vec!["AR-0001.port[b]", "EL-0001.port[a]"],
        "{env}"
    );
    assert_eq!(env["result"]["open_ends"][0]["system"], json!("SY-0001"));
}

#[test]
fn open_ends_errors() {
    let Some((_d, mut s)) = session() else { return };
    zug(&mut s);
    let e = s
        .call("network.open_ends", json!({"system": "EL-0001"}))
        .expect_err("kein System");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/system"));
    let e = s
        .call("network.open_ends", json!({"level": "EL-0001"}))
        .expect_err("kein Geschoss");
    assert_eq!(e["error"]["field"], json!("/level"), "{e}");
    let e = s
        .call("network.open_ends", json!({"system": "SY-0099"}))
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn connector_list_status_and_counterpart() {
    let Some((_d, mut s)) = session() else { return };
    zug(&mut s);
    let env = s
        .call("connector.list", json!({"refs": ["EL-0003"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let items = env["result"]["items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(items.len(), 2, "{env}");
    assert!(items.iter().all(|p| p["status"] == "connected"), "{env}");
    let to: Vec<&str> = items
        .iter()
        .filter_map(|p| p["connected_to"].as_str())
        .collect();
    assert_eq!(to, vec!["EL-0001.port[b]", "EL-0002.port[a]"], "{env}");
    let env = s
        .call(
            "connector.list",
            json!({"refs": ["EL-0001", "EL-0002"], "status": "open"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        ports(&env, "items"),
        vec!["EL-0001.port[a]", "EL-0002.port[b]"],
        "{env}"
    );
    let env = s
        .call(
            "connector.list",
            json!({"refs": ["EL-0001"], "status": "connected"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(ports(&env, "items"), vec!["EL-0001.port[b]"], "{env}");
    // Fehler
    let e = s
        .call("connector.list", json!({"refs": ["SY-0001"]}))
        .expect_err("ohne Ports");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    assert_eq!(e["error"]["field"], json!("/refs/0"));
    let e = s
        .call("connector.list", json!({"refs": []}))
        .expect_err("leer");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = s
        .call(
            "connector.list",
            json!({"refs": ["EL-0001"], "status": "halb"}),
        )
        .expect_err("enum");
    assert!(matches!(err_code(&e), "E_VALIDATION" | "E_ENUM"), "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    zug(&mut s);
    for name in ["network.open_ends", "connector.list"] {
        let entry = stk_catalog::Catalog::get(name).expect("eintrag");
        let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
        assert!(!exs.is_empty(), "{name}");
        for ex in &exs {
            stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{v:?}"));
            let env = s
                .call(name, ex.input.clone())
                .unwrap_or_else(|e| panic!("{e}"));
            let want = ex.output.as_ref().expect("Ausgabe");
            assert_eq!(env["result"], want["result"], "{name}: {env}");
        }
    }
}
