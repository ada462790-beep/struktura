//! Paket 59: `space.create` – Raum aus Umriss oder Punkt zwischen Wänden.

mod common;
use common::*;
use serde_json::{Value, json};

type S = stk_core::Session<stk_foundation::id::SteppingClock>;

fn xyz(x: f64, y: f64) -> Value {
    json!({"xyz": [format!("{x} mm"), format!("{y} mm"), "0 mm"]})
}

/// Vier Wände (Achsen) um ein Rechteck ab (50 m, 0), Dicke 200: lichte Fläche 4000 × 3000.
fn room(s: &mut S, skip: Option<usize>) {
    let (x0, y0, x1, y1): (f64, f64, f64, f64) = (50_000.0, 0.0, 54_200.0, 3_200.0);
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    for k in 0..4 {
        if Some(k) == skip {
            continue;
        }
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        // Wände um die halbe Dicke verlängert, damit die Ecken dicht sind
        let sg = |v: f64| if v.abs() < 1e-9 { 0.0 } else { v.signum() };
        let d = (sg(b.0 - a.0) * 100.0, sg(b.1 - a.1) * 100.0);
        s.call(
            "wall.create",
            json!({"level": "level:3.OG", "start": xyz(a.0 - d.0, a.1 - d.1), "end": xyz(b.0 + d.0, b.1 + d.1),
                   "thickness": "200 mm", "height": "2600 mm", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
}

fn space(s: &mut S, extra: Value) -> Result<Value, Value> {
    let mut inp =
        json!({"level": "level:3.OG", "name": "Büro", "height": "2600 mm", "apply": true});
    for (k, v) in extra.as_object().into_iter().flatten() {
        inp[k] = v.clone();
    }
    s.call("space.create", inp)
}

#[test]
fn doc_examples_run() {
    let Some((_d, mut s)) = session() else { return };
    let e = stk_catalog::Catalog::get("space.create").expect("registriert");
    for ex in stk_catalog::contract::doc_examples(e).expect("beispiele") {
        stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let env = s
            .call("space.create", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["ok"], true);
    }
}

#[test]
fn point_finds_room_between_walls_exactly() {
    let Some((_d, mut s)) = session() else { return };
    room(&mut s, None);
    let env = space(
        &mut s,
        json!({"point": xyz(51_000.0, 1_000.0), "number": "3.012"}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert!(r["id"].as_str().unwrap_or("").starts_with("RM-"), "{r}");
    assert_eq!(r["area"]["value"], 12.0, "{r}");
    assert_eq!(r["perimeter"], "14000 mm", "{r}");
    assert_eq!(r["corners"], 4, "{r}");
    assert_eq!(r["volume"]["value"], 31.2, "{r}");
    assert_eq!(r["boundary"][0], json!(["50100 mm", "100 mm"]), "{r}");
    // Raumnummer eindeutig
    let e = space(
        &mut s,
        json!({"point": xyz(51_000.0, 1_000.0), "number": "3.012"}),
    )
    .expect_err("doppelt");
    assert_eq!(e["error"]["field"], "/number", "{e}");
}

#[test]
fn open_room_reports_gap() {
    let Some((_d, mut s)) = session() else { return };
    room(&mut s, Some(1));
    let e = space(&mut s, json!({"point": xyz(51_000.0, 1_000.0)})).expect_err("offen");
    assert_eq!(err_code(&e), "E_SPACE_NOT_CLOSED", "{e}");
    assert_eq!(e["error"]["field"], "/point", "{e}");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("Lücke"),
        "{e}"
    );
}

#[test]
fn boundary_polygon_and_errors() {
    let Some((_d, mut s)) = session() else { return };
    let env = space(
        &mut s,
        json!({"boundary": [xyz(0.0, 0.0), xyz(0.0, 2000.0), xyz(3000.0, 2000.0), xyz(3000.0, 0.0)]}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["area"]["value"], 6.0, "{env}");
    assert_eq!(env["result"]["source"], "boundary");
    let e = space(
        &mut s,
        json!({"boundary": [xyz(0.0, 0.0), xyz(3000.0, 2000.0), xyz(3000.0, 0.0), xyz(0.0, 2000.0)]}),
    )
    .expect_err("überschneidet");
    assert_eq!(e["error"]["field"], "/boundary", "{e}");
    let e = space(&mut s, json!({})).expect_err("weder noch");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    room(&mut s, None);
    let e = space(&mut s, json!({"point": xyz(50_000.0, 1_000.0)})).expect_err("in Wand");
    assert_eq!(e["error"]["field"], "/point", "{e}");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = space(
        &mut s,
        json!({"height": null, "point": xyz(51_000.0, 1_000.0)}),
    )
    .expect_err("oberstes");
    assert_eq!(e["error"]["field"], "/height", "{e}");
}
