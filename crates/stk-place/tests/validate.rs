//! Paket 45: `model.validate` am Leitbeispiel (Testkatalog, erfundene Testmasse).

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn validate(s: &mut S, v: Value) -> Value {
    s.call("model.validate", v)
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone()
}

fn leit(s: &mut S) {
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn leitbeispiel_is_valid() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    let r = validate(&mut s, json!({}));
    assert_eq!(r["valid"], json!(true), "{r}");
    assert_eq!(r["findings"], json!([]), "{r}");
    assert_eq!(r["checks"].as_array().map(Vec::len), Some(5), "{r}");
    assert!(r["summary"]["entities"].as_u64().unwrap_or(0) > 3, "{r}");
}

#[test]
fn shifted_port_is_a_connection_error() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    // Port b von EL-0001 (am Bogen EL-0003) um 5 mm verschieben, ohne den Bogen nachzuführen
    let g = s
        .call("model.get", json!({"refs": ["EL-0001"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ports = g["result"]["items"][0]["placement"]["ports"].clone();
    let arr = ports.as_array_mut().expect("ports");
    let b = arr
        .iter_mut()
        .find(|p| p["name"] == "port[b]")
        .expect("port b");
    let z = b["position"][2].as_f64().expect("z");
    b["position"][2] = json!(z + 5.0);
    s.call(
        "entity.set",
        json!({"refs": ["EL-0001"], "set": {"placement": {"ports": ports}}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = validate(&mut s, json!({"checks": ["connections"]}));
    assert_eq!(r["valid"], json!(false), "{r}");
    let f = &r["findings"][0];
    assert_eq!(f["check"], "connections", "{r}");
    assert_eq!(f["severity"], "error", "{r}");
    assert_eq!(f["refs"][0], "EL-0001.port[b]", "{r}");
    assert!(
        f["message"].as_str().unwrap_or("").contains("5.0 mm"),
        "{r}"
    );
    // andere Prüfungen sehen nichts
    let r = validate(
        &mut s,
        json!({"checks": ["systems", "geometry", "short_ids", "relations"]}),
    );
    assert_eq!(r["valid"], json!(true), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = s
        .call("model.validate", json!({"checks": []}))
        .expect_err("leer");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = s
        .call("model.validate", json!({"checks": ["gibtsnicht"]}))
        .expect_err("unbekannt");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
}
