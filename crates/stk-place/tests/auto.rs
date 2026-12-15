//! Paket 33: `fitting.auto_insert` am Leitbeispiel: Kanalenden am selben Punkt werden verbunden,
//! fehlende Bögen, Nippel und Reduktionen gesetzt (Testkataloge; erfundene Masse).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run(s: &mut S, size: &str, p0: [f64; 2], p1: [f64; 2]) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": size, "system": "SY-0001",
                   "route": {"points": [{"xyz": [format!("{} mm", p0[0]), format!("{} mm", p0[1]), "0 mm"]},
                                        {"xyz": [format!("{} mm", p1[0]), format!("{} mm", p1[1]), "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    env["result"]["elements"][0]
        .as_str()
        .expect("element")
        .to_string()
}

fn axis(s: &mut S, el: &str) -> Value {
    s.call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["items"][0]["placement"]["axis"]
        .clone()
}

fn same(a: &Value, b: [f64; 3]) {
    for k in 0..3 {
        assert!(
            (a[k].as_f64().unwrap_or(f64::NAN) - b[k]).abs() < 0.01,
            "{a} {b:?}"
        );
    }
}

fn by_kind<'a>(r: &'a Value, kind: &str) -> Vec<&'a Value> {
    r["fittings"]
        .as_array()
        .map(|a| a.iter().filter(|f| f["kind"] == kind).collect())
        .unwrap_or_default()
}

#[test]
fn bend_nipple_reduction_and_direct_then_replay() {
    let Some((d, mut s)) = session() else { return };
    let d1 = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let d2 = run(&mut s, "250", [1000.0, 5000.0], [4000.0, 5000.0]);
    let d3 = run(&mut s, "250", [1000.0, 7000.0], [1000.0, 9000.0]);
    let d4 = run(&mut s, "250", [1000.0, 9000.0], [1000.0, 11000.0]);
    let d5 = run(&mut s, "250", [5000.0, 1000.0], [5000.0, 3000.0]);
    let d6 = run(&mut s, "200", [5000.0, 3000.0], [5000.0, 5000.0]);
    let d7 = run(&mut s, "250", [8000.0, 1000.0], [8000.0, 3000.0]);
    s.call(
        "fitting.insert",
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"},
               "placement": {"connector": format!("{d7}.port[b]")}, "orientation": {"rotation": "90°"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let d8 = run(&mut s, "250", [8290.0, 3290.0], [10000.0, 3290.0]);
    let before = s
        .call("network.open_ends", json!({"system": "SY-0001"}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["count"]
        .as_u64()
        .unwrap_or(0);
    let env = s
        .call(
            "fitting.auto_insert",
            json!({"system": "SY-0001", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["skipped"], json!([]), "{r}");
    assert_eq!(
        r["connected"],
        json!([["EL-0008.port[b]", format!("{d8}.port[a]")]]),
        "{r}"
    );
    let bends = by_kind(r, "bend");
    assert_eq!(bends.len(), 1, "{r}");
    assert_eq!(bends[0]["angle"], json!("90°"));
    assert_eq!(by_kind(r, "nipple").len(), 1, "{r}");
    let red = by_kind(r, "reduction");
    assert_eq!(red.len(), 1, "{r}");
    assert_eq!(red[0]["type"], json!("lib:test.formstueck.reduktion"));
    // Kanäle gekürzt: Bogen t = 250 + 40, Nippel 80, Reduktion 150 (am 200er Kanal)
    same(&axis(&mut s, &d1)[1], [1000.0, 4710.0, 13000.0]);
    same(&axis(&mut s, &d2)[0], [1290.0, 5000.0, 13000.0]);
    same(&axis(&mut s, &d3)[1], [1000.0, 9000.0, 13000.0]);
    same(&axis(&mut s, &d4)[0], [1000.0, 9080.0, 13000.0]);
    same(&axis(&mut s, &d5)[1], [5000.0, 3000.0, 13000.0]);
    same(&axis(&mut s, &d6)[0], [5000.0, 3150.0, 13000.0]);
    let after = s
        .call("network.open_ends", json!({"system": "SY-0001"}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["count"]
        .as_u64()
        .unwrap_or(0);
    assert_eq!(before - after, 8, "{before} → {after}");
    // zweiter Lauf: nichts mehr zu tun
    let env = s
        .call(
            "fitting.auto_insert",
            json!({"system": "SY-0001", "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["fittings"], json!([]), "{env}");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn skipped_and_mode_none() {
    let Some((_d, mut s)) = session() else { return };
    // 37°-Knick: kein Bogen in der Reihe
    let a = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let x = 1000.0 + 3000.0 * 37f64.to_radians().sin();
    let y = 5000.0 + 3000.0 * 37f64.to_radians().cos();
    run(&mut s, "250", [1000.0, 5000.0], [x, y]);
    let c = run(&mut s, "250", [3000.0, 1000.0], [3000.0, 3000.0]);
    let dd = run(&mut s, "250", [3000.0, 3000.0], [3000.0, 5000.0]);
    let env = s
        .call(
            "fitting.auto_insert",
            json!({"elements": [a, "EL-0002"], "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["fittings"], json!([]), "{env}");
    assert!(
        env["result"]["skipped"][0]["reason"]
            .to_string()
            .contains("37°"),
        "{env}"
    );
    let env = s
        .call(
            "fitting.auto_insert",
            json!({"elements": [c, dd], "fittings": {"mode": "none"}, "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        env["result"]["skipped"][0]["reason"]
            .to_string()
            .contains("mode none"),
        "{env}"
    );
    // Fehler
    let e = s
        .call(
            "fitting.auto_insert",
            json!({"system": "EL-0001", "dry_run": true}),
        )
        .expect_err("kein System");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/system"));
    let e = s
        .call(
            "fitting.auto_insert",
            json!({"elements": ["EL-0999"], "dry_run": true}),
        )
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    run(&mut s, "250", [1000.0, 5000.0], [4000.0, 5000.0]);
    let entry = stk_catalog::Catalog::get("fitting.auto_insert").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("fitting.auto_insert", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
