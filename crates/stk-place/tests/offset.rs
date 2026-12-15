//! Paket 22: `duct.offset` am Leitbeispiel (Testkatalog rund, keine Normwerte). Der erste Kanal
//! des Leitbeispiels (EL-0001, x = 6300, y = 0 … 11'710) kreuzt den Unterzug TR-0001 (UK +13'200,
//! y = 5850 … 6150) mit OK +13'350; `duct.offset` führt ihn darunter durch.

mod common;
use common::*;
use serde_json::{Value, json};

fn with_run() -> Option<(
    tempfile::TempDir,
    stk_core::Session<stk_foundation::id::SteppingClock>,
)> {
    let (d, mut s) = session()?;
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    Some((d, s))
}

fn under_beam() -> Value {
    json!({
        "element": "EL-0001",
        "from": "EL-0001.achse.at[mm=5750]",
        "to": "EL-0001.achse.at[mm=6250]",
        "height": {"edge": "top", "envelope": "mounting", "datum": "TR-0001.uk", "offset": "-50 mm"},
        "fittings": {"offset": "flattest"}
    })
}

fn port_pos(s: &mut stk_core::Session<stk_foundation::id::SteppingClock>, r: &str) -> Vec<f64> {
    let (el, port) = r.split_once('.').expect("ref");
    let g = s
        .call("model.get", json!({"refs": [el]}))
        .unwrap_or_else(|e| panic!("{e}"));
    g["result"]["items"][0]["placement"]["ports"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"] == port))
        .and_then(|p| p["position"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_f64)
        .collect()
}

fn same_pos(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), 3, "{a:?}");
    assert_eq!(b.len(), 3, "{b:?}");
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= 0.01, "{a:?} {b:?}");
    }
}

#[test]
fn under_beam_dry_run_removes_clash() {
    let Some((_d, mut s)) = with_run() else {
        return;
    };
    let mut inp = under_beam();
    inp["dry_run"] = json!(true);
    let env = s.call("duct.offset", inp).unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    // OK +13'350 → OK Montagehülle = UK Unterzug +13'200 − 50 = +13'150: Versatz 200 mm.
    assert_eq!(mmv(&r["offset"]["delta"]), 200.0, "{r}");
    assert_eq!(r["offset"]["angle"], json!("15°"));
    assert_eq!(r["offset"]["etagen"], json!(2));
    assert_eq!(
        r["elements"],
        json!(["EL-0001", "EL-0004", "EL-0005", "EL-0006", "EL-0007"])
    );
    assert_eq!(r["fittings"].as_array().map(Vec::len), Some(4));
    assert_eq!(r["heights"][0]["element"], json!("EL-0005"));
    assert_eq!(mmv(&r["heights"][0]["z"]), 2650.0);
    // Das verschobene Stück liegt genau zwischen from und to.
    assert_eq!(mmv(&r["lengths"][2]["axis"]), 500.0);
    // EL-0001 wird gekürzt, nicht ersetzt.
    assert_eq!(env["diff"]["created"], json!(8));
    assert_eq!(env["diff"]["modified"], json!(1));
    assert_eq!(env["diff"]["deleted"], json!(0));
    assert!(
        env["warnings"].as_array().is_some_and(Vec::is_empty),
        "{}",
        env["warnings"]
    );
    assert_eq!(
        env["notes"][0],
        json!("OK (Montagehülle) = UK TR-0001 −50 mm → +2'650 (gebunden)")
    );
    // Katalogtexte sind auch im Probelauf als Fremddaten markiert (K09).
    assert_eq!(env["untrusted"][0]["path"], json!("/result/fittings"));
    // Länge je Etage: 200 / sin 15° · cos 15° + 2 · (250 · tan 7,5° + 40).
    let t = 250.0 * (7.5f64).to_radians().tan();
    let want = 200.0 / (15f64).to_radians().tan() + 2.0 * (t + 40.0);
    assert!(
        (mmv(&r["offset"]["length_per_etage"]) - want).abs() < 0.01,
        "{r}"
    );
}

#[test]
fn accepted_offset_keeps_connections_and_replays() {
    let Some((d, mut s)) = with_run() else { return };
    let mut inp = under_beam();
    inp["apply"] = json!(true);
    let env = s.call("duct.offset", inp).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["proposal"]["status"], json!("accepted"));
    // Kette: EL-0001 → Bogen → EL-0004 → Bogen → EL-0005 → Bogen → EL-0006 → Bogen → EL-0007 → EL-0003 (90°).
    let bends: Vec<String> = env["result"]["fittings"]
        .as_array()
        .expect("fittings")
        .iter()
        .map(|f| f["id"].as_str().unwrap_or("?").to_string())
        .collect();
    let straights = ["EL-0001", "EL-0004", "EL-0005", "EL-0006", "EL-0007"];
    for (k, b) in bends.iter().enumerate() {
        let pb = port_pos(&mut s, &format!("{}.port[b]", straights[k]));
        let fa = port_pos(&mut s, &format!("{b}.port[a]"));
        same_pos(&pb, &fa);
        let fb = port_pos(&mut s, &format!("{b}.port[b]"));
        let pa = port_pos(&mut s, &format!("{}.port[a]", straights[k + 1]));
        same_pos(&fb, &pa);
    }
    // Der alte Anschluss am 90°-Bogen hängt jetzt am Endstück.
    same_pos(
        &port_pos(&mut s, "EL-0007.port[b]"),
        &port_pos(&mut s, "EL-0003.port[a]"),
    );
    let g = s
        .call("model.get", json!({"refs": ["EL-0007", "EL-0001"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let rel = |k: usize| g["result"]["items"][k]["relations"].to_string();
    assert!(rel(0).contains("EL-0003"), "{}", rel(0));
    assert!(!rel(1).contains("EL-0003"), "{}", rel(1));
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn lateral_and_fixed_angles() {
    let Some((_d, mut s)) = with_run() else {
        return;
    };
    // Seitlich 300 mm weiter weg von der Wandachse (Achse 600 mm statt 300 mm), 45°.
    let env = s
        .call(
            "duct.offset",
            json!({"element": "EL-0001", "from": "EL-0001.achse.at[mm=3000]", "to": "EL-0001.achse.at[mm=4000]",
                   "lateral": {"edge": "axis", "datum": "WD-0001.achse", "distance": "600 mm"},
                   "fittings": {"offset": "45°"}, "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(mmv(&env["result"]["offset"]["delta"]), 300.0);
    assert_eq!(env["result"]["offset"]["angle"], json!("45°"));
    // 90°: Etage senkrecht, ohne `to` bis zum Ende ist nicht erlaubt (port[b] verbunden).
    let env = s
        .call(
            "duct.offset",
            json!({"element": "EL-0001", "from": "EL-0001.achse.at[mm=6500]", "to": "EL-0001.achse.at[mm=7000]",
                   "height": {"edge": "top", "datum": "TR-0001.uk", "offset": "-500 mm"},
                   "fittings": {"offset": "90°"}, "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["offset"]["angle"], json!("90°"));
    assert_eq!(mmv(&env["result"]["offset"]["delta"]), 650.0);
}

#[test]
fn errors_have_codes_and_fields() {
    let Some((_d, mut s)) = with_run() else {
        return;
    };
    let mut call = |patch: Value| -> Value {
        let mut inp = under_beam();
        for (k, v) in patch.as_object().expect("obj") {
            if v.is_null() {
                inp.as_object_mut().expect("o").remove(k);
            } else {
                inp[k] = v.clone();
            }
        }
        inp["dry_run"] = json!(true);
        s.call("duct.offset", inp).expect_err("Fehler erwartet")
    };
    let e = call(json!({"to": null}));
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE", "{e}");
    assert_eq!(e["error"]["field"], json!("/to"));
    let e = call(json!({"from": "EL-0001.achse.at[mm=300]", "to": "EL-0001.achse.at[mm=900]"}));
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT", "{e}");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("mindestens"),
        "{e}"
    );
    // Winkel ausserhalb des Schemas (C §6.0.1) weist schon die Schemaprüfung ab.
    let e = call(json!({"fittings": {"offset": "75°"}}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/fittings/offset"));
    let e = call(json!({"fittings": {"offset": "offset_piece"}}));
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    let e = call(json!({"from": "EL-0001.achse.at[mm=20000]", "to": null}));
    assert_eq!(err_code(&e), "E_OUT_OF_RANGE", "{e}");
    let e = call(json!({"from": "EL-0001.achse[4000]"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(json!({"from": "EL-0002.achse.at[mm=4000]"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    let e = call(json!({"to": "EL-0001.achse.at[mm=5000]"}));
    assert_eq!(e["error"]["field"], json!("/to"), "{e}");
    let e = call(json!({"element": "EL-0003", "from": "EL-0003.achse.at[mm=10]"}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/element"));
    // Gleiche Lage: OK bleibt +13'350.
    let e = call(json!({"height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"}}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/height"));
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = with_run() else {
        return;
    };
    let entry = stk_catalog::Catalog::get("duct.offset").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
    }
    let ex = &exs[0];
    let env = s
        .call("duct.offset", ex.input.clone())
        .unwrap_or_else(|e| panic!("{e}"));
    let want = ex.output.as_ref().expect("Ausgabe");
    for k in ["element", "elements", "ports_open"] {
        assert_eq!(env["result"][k], want["result"][k], "{k}");
    }
    let (h, hw) = (&env["result"]["heights"][0], &want["result"]["heights"][0]);
    assert_eq!(h["element"], hw["element"]);
    assert_eq!(h["binding"], hw["binding"]);
    assert_eq!(mmv(&h["z"]), mmv(&hw["z"]));
    assert_eq!(
        mmv(&env["result"]["offset"]["length_per_etage"]),
        mmv(&want["result"]["offset"]["length_per_etage"])
    );
    assert_eq!(
        env["result"]["offset"]["rule"],
        want["result"]["offset"]["rule"]
    );
    assert_eq!(env["notes"][0], want["notes"][0]);
}
