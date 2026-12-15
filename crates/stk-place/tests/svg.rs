//! Paket 48: `view.render_svg` am Leitbeispiel (Testkatalog, erfundene Testmasse).

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn leit(s: &mut S) {
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
}

fn render(s: &mut S, v: Value) -> Value {
    s.call("view.render_svg", v)
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone()
}

#[test]
fn plan_shows_ducts_bend_and_reference() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    let r = render(&mut s, json!({"level": "level:\"3.OG\""}));
    assert_eq!(r["level"], json!("3.OG"), "{r}");
    assert_eq!(r["counts"]["ducts"], json!(2), "{r}");
    assert_eq!(r["counts"]["fittings"], json!(1), "{r}");
    assert!(r["counts"]["walls"].as_u64().unwrap_or(0) >= 1, "{r}");
    assert!(r["counts"]["beams"].as_u64().unwrap_or(0) >= 1, "{r}");
    let svg = r["svg"].as_str().expect("svg");
    assert!(
        svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""),
        "{svg}"
    );
    assert!(
        svg.contains(r#"class="duct" data-ref="EL-0001" stroke-width="250""#),
        "{svg}"
    );
    assert!(svg.contains(">EL-0002</text>"), "{svg}");
    assert!(svg.contains(r#"data-ref="TR-0001""#), "{svg}");
    assert!(svg.ends_with("</svg>"));
    // deterministisch
    let r2 = render(&mut s, json!({"level": "level:\"3.OG\""}));
    assert_eq!(r, r2);
    if let Ok(dir) = std::env::var("STK_SVG_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("leit-3og.svg"), svg).expect("write");
    }
}

#[test]
fn area_labels_and_reference_switches() {
    let Some((_d, mut s)) = session() else { return };
    leit(&mut s);
    let r = render(
        &mut s,
        json!({"level": "level:\"3.OG\"", "reference": false, "labels": false,
               "area": {"from": {"xyz": ["0 mm", "0 mm", "0 mm"]}, "to": {"xyz": ["8000 mm", "6000 mm", "0 mm"]}}}),
    );
    assert_eq!(r["counts"]["walls"], json!(0), "{r}");
    assert_eq!(r["counts"]["beams"], json!(0), "{r}");
    assert_eq!(r["refs"], json!(["EL-0001"]), "{r}");
    assert_eq!(r["view_box"], json!([0, 0, 8000, 6000]), "{r}");
    assert!(!r["svg"].as_str().unwrap_or("").contains("<text"), "{r}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = s
        .call("view.render_svg", json!({"level": "SY-0001"}))
        .expect_err("kein Geschoss");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = s
        .call("view.render_svg", json!({"level": "level:\"3.OG\"",
              "area": {"from": {"xyz": ["0 mm", "0 mm", "0 mm"]}, "to": {"xyz": ["0 mm", "5000 mm", "0 mm"]}}}))
        .expect_err("ohne Fläche");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = s
        .call("view.render_svg", json!({"level": "GE-0999"}))
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_run() {
    let Some((_d, mut s)) = session() else { return };
    let e = stk_catalog::Catalog::get("view.render_svg").expect("registriert");
    for ex in stk_catalog::contract::doc_examples(e).expect("beispiele") {
        stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let env = s
            .call("view.render_svg", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["ok"], json!(true));
    }
}
