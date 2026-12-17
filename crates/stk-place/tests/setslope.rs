//! Paket 51: `pipe.set_slope` an einem Rohrzug aus dem Testkatalog `test-press.json`.

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn with_run(slope: Option<Value>) -> Option<(tempfile::TempDir, S)> {
    let (d, mut s) = session()?;
    s.call(
        "system.create",
        json!({"name": "Heizung", "medium": "water", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "system.create_subsystem",
        json!({"system": "AN-0002", "kind": "VL", "name": "VL-1", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mut inp = json!({"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002",
        "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]},
                             {"xyz": ["5000 mm", "1000 mm", "0 mm"]},
                             {"xyz": ["5000 mm", "3000 mm", "0 mm"]}],
                  "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-200 mm"}},
        "apply": true});
    if let Some(sl) = slope {
        inp["slope"] = sl;
    }
    let env = s
        .call("pipe.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["elements"], json!(["EL-0001", "EL-0002"]));
    Some((d, s))
}

fn ports(s: &mut S, el: &str) -> Vec<Vec<f64>> {
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0]["placement"]["ports"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|p| {
            p["position"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_f64)
                .collect()
        })
        .collect()
}

fn same(a: &[f64], b: &[f64]) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= 0.01, "{a:?} {b:?}");
    }
}

#[test]
fn sets_slope_and_keeps_ids_and_connections() {
    let Some((_d, mut s)) = with_run(None) else {
        return;
    };
    let env = s
        .call(
            "pipe.set_slope",
            json!({"element": "EL-0002", "slope": {"value": "2 %", "direction": "to_end"}, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(
        r["elements"],
        json!(["EL-0001", "EL-0003", "EL-0002"]),
        "{r}"
    );
    assert!((mmv(&r["slope"]["drop"]) - 120.0).abs() < 0.01, "{r}");
    assert_eq!(env["diff"]["created"], json!(0), "{env}");
    assert_eq!(env["diff"]["deleted"], json!(0));
    assert_eq!(env["diff"]["modified"], json!(3));
    let p1 = ports(&mut s, "EL-0001");
    let pb = ports(&mut s, "EL-0003");
    let p2 = ports(&mut s, "EL-0002");
    // Anfang bleibt, Ende 120 mm tiefer, Bogen schliesst an beiden Rohren an.
    assert!((p1[0][2] - 13_200.0).abs() < 0.01, "{p1:?}");
    assert!((p1[0][2] - p2[1][2] - 120.0).abs() < 0.01, "{p1:?} {p2:?}");
    same(&p1[1], &pb[0]);
    same(&pb[1], &p2[0]);
    // Verbindungen bestehen weiter und schliessen ohne Spalt.
    let v = s
        .call("model.validate", json!({"checks": ["connections"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["result"]["valid"], json!(true), "{}", v["result"]);
    assert_eq!(v["result"]["findings"], json!([]), "{}", v["result"]);
}

#[test]
fn anchor_end_and_rising() {
    let Some((_d, mut s)) = with_run(Some(json!({"value": "1 %"}))) else {
        return;
    };
    let before = ports(&mut s, "EL-0002")[1].clone();
    s.call(
        "pipe.set_slope",
        json!({"element": "EL-0001", "slope": {"value": "5 ‰", "anchor": "EL-0002.port[b]", "direction": "to_start"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let a = ports(&mut s, "EL-0001")[0].clone();
    let b = ports(&mut s, "EL-0002")[1].clone();
    // Ende bleibt; 6 m bei 5 ‰ steigend zum Ende → Anfang 30 mm tiefer als das Ende.
    same(&b, &before);
    assert!((b[2] - a[2] - 30.0).abs() < 0.01, "{a:?} {b:?}");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = with_run(None) else {
        return;
    };
    let e = s
        .call(
            "pipe.set_slope",
            json!({"element": "DE-0001", "slope": {"value": "1 %"}}),
        )
        .expect_err("decke");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/element"));
    let e = s
        .call(
            "pipe.set_slope",
            json!({"element": "EL-0001", "slope": {"value": "flach"}}),
        )
        .expect_err("unit");
    assert_eq!(err_code(&e), "E_UNIT");
    let e = s
        .call(
            "pipe.set_slope",
            json!({"element": "EL-0001", "slope": {"value": "1 %", "direction": "to_drain_point"}}),
        )
        .expect_err("drain");
    assert_eq!(err_code(&e), "E_ENUM");
    let e = s
        .call(
            "pipe.set_slope",
            json!({"element": "EL-0001", "slope": {"value": "1 %", "anchor": "EL-0003.port[a]"}}),
        )
        .expect_err("anker");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/slope/anchor"));
    // Klappe … Kugelhahn am Ende angeschlossen → das Ende würde sich verschieben.
    s.call(
        "part.place",
        json!({"category": "valve", "type": "lib:test.press.kugelhahn", "size": "20", "system": "SY-0002",
               "placement": {"connector": "EL-0002.port[b]"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let e = s
        .call(
            "pipe.set_slope",
            json!({"element": "EL-0001", "slope": {"value": "1 %"}}),
        )
        .expect_err("verbunden");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    assert!(
        e["error"]["suggested_calls"]
            .to_string()
            .contains("connector.disconnect")
    );
    // Am Bezugspunkt darf der Anschluss bleiben.
    let env = s
        .call("pipe.set_slope", json!({"element": "EL-0001", "slope": {"value": "1 %", "anchor": "end", "direction": "to_end"}, "dry_run": true}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(env["notes"].to_string().contains("bleibt in Lage"), "{env}");
}

#[test]
fn extended_run_follows_nipple() {
    let Some((_d, mut s)) = with_run(None) else {
        return;
    };
    // Ein Rohr am Ende angeschlossen: Nippel + Rohr gehören zum Zug.
    s.call(
        "pipe.create",
        json!({"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002",
               "route": {"points": [{"connector": "EL-0002.port[b]"}, {"xyz": ["5000 mm", "6000 mm", "0 mm"]}],
                         "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-200 mm"}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = s
        .call(
            "pipe.set_slope",
            json!({"element": "EL-0001", "slope": {"value": "1 %"}, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(
        r["elements"],
        json!(["EL-0001", "EL-0003", "EL-0002", "EL-0005", "EL-0004"]),
        "{r}"
    );
    // 4000 + 2000 + 3000 mm (bis 6000) = 9 m → 90 mm.
    assert!((mmv(&r["slope"]["drop"]) - 90.0).abs() < 0.01, "{r}");
    let a = ports(&mut s, "EL-0002")[1].clone();
    let n = ports(&mut s, "EL-0005");
    let b = ports(&mut s, "EL-0004")[0].clone();
    same(&a, &n[0]);
    same(&n[1], &b);
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = with_run(None) else {
        return;
    };
    let entry = stk_catalog::Catalog::get("pipe.set_slope").expect("e");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let env = s
            .call("pipe.set_slope", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        if let Some(want) = &ex.output {
            assert_eq!(env["result"]["elements"], want["result"]["elements"]);
            assert_eq!(env["result"]["slope"], want["result"]["slope"]);
        }
    }
}
