//! Paket 50: `pipe.create` und `pipe.create_polyline` mit Gefälle. Der Rohrtyp kommt aus dem
//! erfundenen Testkatalog `test-press.json` (Pressfitting, keine Normwerte).

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn with_vl() -> Option<(tempfile::TempDir, S)> {
    let (d, mut s) = session()?;
    let an = s
        .call(
            "system.create",
            json!({"name": "Heizung", "medium": "water", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(an["result"]["id"], json!("AN-0002"));
    let sy = s
        .call(
            "system.create_subsystem",
            json!({"system": "AN-0002", "kind": "VL", "name": "VL-1", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(sy["result"]["id"], json!("SY-0002"));
    Some((d, s))
}

fn pts(a: [&str; 3], b: [&str; 3]) -> Value {
    json!([{"xyz": a}, {"xyz": b}])
}

fn z_of(s: &mut S, el: &str, port: &str) -> f64 {
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0]["placement"]["ports"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"] == port))
        .and_then(|p| p["position"][2].as_f64())
        .unwrap_or(f64::NAN)
}

#[test]
fn subsystem_kinds_follow_medium() {
    let Some((_d, mut s)) = with_vl() else { return };
    // VL in einer Luftanlage, ZUL in einer Wasseranlage: beides abgewiesen.
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "AN-0001", "kind": "VL", "name": "x"}),
        )
        .expect_err("vl in luft");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/kind"));
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "AN-0002", "kind": "ZUL", "name": "x"}),
        )
        .expect_err("zul in wasser");
    assert_eq!(err_code(&e), "E_VALIDATION");
    s.call(
        "system.create_subsystem",
        json!({"system": "AN-0002", "kind": "RL", "name": "RL-1", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn polyline_with_slope_falls_to_end() {
    let Some((_d, mut s)) = with_vl() else { return };
    let env = s
        .call(
            "pipe.create_polyline",
            json!({"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002",
                   "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]},
                                        {"xyz": ["5000 mm", "1000 mm", "0 mm"]},
                                        {"xyz": ["5000 mm", "3000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-200 mm"}},
                   "slope": {"value": "1 %", "direction": "to_end"},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["slope"]["value"], json!("1 %"), "{r}");
    assert_eq!(r["slope"]["anchor"], json!("start"));
    // 4000 + 2000 mm waagrecht bei 1 % = 60 mm Fall.
    assert!((mmv(&r["slope"]["drop"]) - 60.0).abs() < 0.01, "{r}");
    assert_eq!(r["elements"].as_array().map(Vec::len), Some(2), "{r}");
    assert_eq!(r["fittings"].as_array().map(Vec::len), Some(1), "{r}");
    assert_eq!(r["fittings"][0]["type"], json!("lib:test.press.bogen"));
    let first = r["elements"][0].as_str().expect("el").to_string();
    let last = r["elements"][1].as_str().expect("el").to_string();
    // Achse am Start UK DE-0001 − 200 = 13'200 mm, am Ende 60 mm tiefer.
    let za = z_of(&mut s, &first, "port[a]");
    let zb = z_of(&mut s, &last, "port[b]");
    assert!((za - 13_200.0).abs() < 0.01, "{za}");
    assert!((za - zb - 60.0).abs() < 0.01, "{za} {zb}");
    // Kategorie Rohr, Hinweis spricht von Rohren.
    let g = s
        .call("model.get", json!({"refs": [first]}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(g["result"]["items"][0]["category"], json!("pipe"), "{g}");
    assert!(env["notes"].to_string().contains("+2 Rohre"), "{env}");
}

#[test]
fn two_point_pipe_and_rising_slope() {
    let Some((_d, mut s)) = with_vl() else { return };
    let env = s
        .call(
            "pipe.create",
            json!({"type": "lib:test.press.rohr", "size": "32", "system": "SY-0002",
                   "route": {"points": pts(["1000 mm", "5000 mm", "0 mm"], ["4000 mm", "5000 mm", "0 mm"]),
                             "height": {"edge": "bottom", "datum": "DE-0001.uk", "offset": "-300 mm"}},
                   "slope": {"value": "5 ‰", "direction": "to_start", "anchor": "end"},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["slope"]["anchor"], json!("end"), "{r}");
    assert!((mmv(&r["slope"]["drop"]) - 15.0).abs() < 0.01, "{r}");
    let el = r["elements"][0].as_str().expect("el").to_string();
    let (za, zb) = (z_of(&mut s, &el, "port[a]"), z_of(&mut s, &el, "port[b]"));
    // Steigend zum Ende, Ende gebunden: UK 13'100 + d/2 (35 mm) am Ende, Anfang 15 mm tiefer.
    assert!((zb - 13_117.5).abs() < 0.01, "{zb}");
    assert!((zb - za - 15.0).abs() < 0.01, "{za} {zb}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = with_vl() else { return };
    let base = json!({"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002",
                      "route": {"points": pts(["0 mm", "0 mm", "0 mm"], ["3000 mm", "0 mm", "0 mm"]),
                                "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-200 mm"}}});
    // Kanaltyp für ein Rohr.
    let mut x = base.clone();
    x["type"] = json!("lib:test.rund.rohr");
    x["size"] = json!("250");
    let e = s.call("pipe.create_polyline", x).expect_err("kanaltyp");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/type"));
    // Gefälle beim Kanal: das Kanalschema kennt `slope` nicht.
    let mut x = leit_input();
    x["slope"] = json!({"value": "1 %"});
    let e = s
        .call("duct.create_polyline", x)
        .expect_err("kanal mit gefälle");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("slope"),
        "{e}"
    );
    // Drei Punkte bei pipe.create.
    let mut x = base.clone();
    x["route"]["points"] = json!([{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["3000 mm", "0 mm", "0 mm"]}, {"xyz": ["3000 mm", "2000 mm", "0 mm"]}]);
    let e = s.call("pipe.create", x).expect_err("drei");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/route/points"));
    // Unlesbares und zu grosses Gefälle.
    let mut x = base.clone();
    x["slope"] = json!({"value": "steil"});
    let e = s.call("pipe.create_polyline", x.clone()).expect_err("unit");
    assert_eq!(err_code(&e), "E_UNIT");
    x["slope"] = json!({"value": "60 %"});
    let e = s
        .call("pipe.create_polyline", x.clone())
        .expect_err("zu steil");
    assert_eq!(err_code(&e), "E_VALIDATION");
    // to_drain_point folgt mit pipe.set_slope.
    x["slope"] = json!({"value": "1 %", "direction": "to_drain_point"});
    let e = s.call("pipe.create_polyline", x).expect_err("drain");
    assert_eq!(err_code(&e), "E_ENUM");
    assert_eq!(e["error"]["field"], json!("/slope/direction"));
    // Rohr in einem Luft-Teilsystem.
    let mut x = base.clone();
    x["system"] = json!("SY-0001");
    let e = s.call("pipe.create_polyline", x).expect_err("luft");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/system"));
    // Kanal in einem Rohrnetz-Teilsystem.
    let mut x = leit_input();
    x["system"] = json!("SY-0002");
    let e = s.call("duct.create_polyline", x).expect_err("vl");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/system"));
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = with_vl() else { return };
    for name in ["pipe.create", "pipe.create_polyline"] {
        let entry = stk_catalog::Catalog::get(name).expect(name);
        let exs =
            stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{name}: {x}"));
        assert!(!exs.is_empty(), "{name}");
        for ex in &exs {
            stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{name}: {v:?}"));
            let mut inp = ex.input.clone();
            inp["dry_run"] = json!(true);
            let env = s.call(name, inp).unwrap_or_else(|e| panic!("{name}: {e}"));
            if let Some(want) = &ex.output {
                assert_eq!(env["result"]["slope"], want["result"]["slope"], "{name}");
                assert_eq!(
                    env["result"]["elements"].as_array().map(Vec::len),
                    want["result"]["elements"].as_array().map(Vec::len),
                    "{name}"
                );
            }
        }
    }
}
