//! Paket 60: `wall.create` – eigene Wand mit Dicke und Höhenbezug; Fang und Achse wie bei
//! Referenzwänden.

mod common;
use common::*;
use serde_json::{Value, json};

fn wall(
    s: &mut stk_core::Session<stk_foundation::id::SteppingClock>,
    extra: Value,
) -> Result<Value, Value> {
    let mut inp = json!({
        "level": "level:3.OG",
        "start": {"intersect": ["grid:C", "grid:1"]},
        "end": {"intersect": ["grid:D", "grid:1"]},
        "thickness": "200 mm",
        "height": "2600 mm",
        "apply": true
    });
    for (k, v) in extra.as_object().into_iter().flatten() {
        inp[k] = v.clone();
    }
    s.call("wall.create", inp)
}

#[test]
fn doc_examples_run() {
    let Some((_d, mut s)) = session() else { return };
    let e = stk_catalog::Catalog::get("wall.create").expect("registriert");
    for ex in stk_catalog::contract::doc_examples(e).expect("beispiele") {
        stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let env = s
            .call("wall.create", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["ok"], true);
    }
}

#[test]
fn creates_wall_with_snap_faces_and_axis() {
    let Some((_d, mut s)) = session() else { return };
    let env = wall(
        &mut s,
        json!({"alignment": "side_a", "type": "Beton 200", "name": "Schachtwand"}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    let id = r["id"].as_str().expect("id").to_string();
    assert!(id.starts_with("WD-"), "{r}");
    assert_eq!(r["thickness"], "200 mm");
    assert_eq!(r["height"], "2600 mm");
    assert_eq!(r["bottom"], "+0", "{r}");
    assert_eq!(r["top"], "+2'600", "{r}");
    // Punkte auf Seite a: Fangfläche seite.a liegt auf der Linie C1–D1.
    let sp = s
        .call(
            "model.snap_points",
            json!({"near": {"xyz": r["axis"]["start"].clone()}, "radius": "1000 mm", "kinds": ["wall_face"], "level": "level:3.OG"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let faces: Vec<String> = sp["result"]["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["ref"].as_str().map(str::to_string))
        .collect();
    assert!(faces.contains(&format!("{id}.seite.a")), "{sp}");
    // Punkt auf der Wandachse
    let env2 = wall(
        &mut s,
        json!({"start": {"along": format!("{id}.achse"), "distance": "1000 mm"},
               "end": {"intersect": ["grid:C", "grid:3"]}}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(env2["result"]["id"].as_str().is_some(), "{env2}");
    // gespeichert mit Geometrie-Blob
    let g = s.call("model.get", json!({"refs": [id]})).expect("get");
    let item = &g["result"]["items"][0];
    assert_eq!(item["category"], "wall", "{item}");
    assert_eq!(item["name"], "Schachtwand", "{item}");
}

#[test]
fn side_alignment_shifts_axis_by_half_thickness() {
    let Some((_d, mut s)) = session() else { return };
    let ax = wall(&mut s, json!({})).expect("axis")["result"]["axis"].clone();
    let sa = wall(&mut s, json!({"alignment": "side_a"})).expect("a")["result"]["axis"].clone();
    let sb = wall(&mut s, json!({"alignment": "side_b"})).expect("b")["result"]["axis"].clone();
    let y = |a: &Value| -> f64 {
        a["start"][1]
            .as_str()
            .and_then(|s| s.strip_suffix(" mm"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(f64::NAN)
    };
    let (y0, ya, yb) = (y(&ax), y(&sa), y(&sb));
    assert!(((ya - y0).abs() - 100.0).abs() < 0.01, "{y0} {ya}");
    assert!(((yb - y0).abs() - 100.0).abs() < 0.01, "{y0} {yb}");
    assert!((ya - yb).abs() > 199.9, "gegenüber");
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = wall(&mut s, json!({"height": null})).expect_err("oberstes Geschoss");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], "/height", "{e}");
    let e = wall(&mut s, json!({"end": {"intersect": ["grid:C", "grid:1"]}})).expect_err("gleich");
    assert_eq!(e["error"]["field"], "/end", "{e}");
    let e = wall(&mut s, json!({"level": "SY-0001"})).expect_err("kein Geschoss");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], "/level", "{e}");
    let e = wall(&mut s, json!({"thickness": "5 mm"})).expect_err("dünn");
    assert_eq!(e["error"]["field"], "/thickness", "{e}");
    let e = wall(&mut s, json!({"thickness": "200 kg"})).expect_err("einheit");
    assert_eq!(err_code(&e), "E_UNIT", "{e}");
}
