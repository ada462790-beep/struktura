//! Paket 21: `duct.create_polyline` (C §6.0.4) am Leitbeispiel mit dem Testkatalog rund
//! (keine Normwerte). Braucht den IFC-Worker für den Import (lokal übersprungen, in CI Pflicht).
//!
//! Leitbeispiel (fixtures/ifc/leitbeispiel): 3.OG FBOK +10'500, UK Rohdecke DE-0001 +13'400,
//! UK Unterzug TR-0001 +13'200 entlang Achse 2 (y = 6000), Korridorwand WD-0001 entlang Achse B
//! (x = 5925 … 6075, Achse auf x = 6000), Achsen A–D (x = 0, 6000, 12000, 18000) und 1–4 (y = 0, 6000, 12000, 18000).

mod common;
use common::*;
use serde_json::{Value, json};

#[test]
fn leitbeispiel_dry_run_bend_heights_lengths_clash() {
    let Some((_d, mut s)) = session() else { return };
    let mut inp = leit_input();
    inp["dry_run"] = json!(true);
    let env = s
        .call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["dry_run"], json!(true));
    let r = &env["result"];
    assert_eq!(r["elements"], json!(["EL-0001", "EL-0002"]), "{env}");
    let f = r["fittings"].as_array().expect("fittings");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["kind"], json!("bend"));
    assert_eq!(f[0]["angle"], json!("90°"));
    assert_eq!(mmv(&f[0]["radius"]), 250.0);
    assert_eq!(
        f[0]["rule"],
        json!("Richtungswechsel 90° → Bogen R = 1,0·d (Typregel)")
    );
    assert_eq!(f[0]["auto"], json!(true));
    assert_eq!(r["connectors"], json!([]));
    assert_eq!(
        r["ports_open"],
        json!(["EL-0001.port[a]", "EL-0002.port[b]"])
    );
    // OK = UK DE-0001 −50 mm → +2'850 ab FBOK 3.OG (Projektnull +13'350)
    let h = &r["heights"][0];
    assert_eq!(h["edge"], json!("top"));
    assert_eq!(h["envelope"], json!("body"));
    assert_eq!(mmv(&h["z"]), 2850.0);
    assert_eq!(h["binding"], json!("OK = UK DE-0001 −50 mm"));
    // Achse 300 mm vor der Wandachse (x = 6000) → x = 6300. Strecke 1: y 0 → 12000, am Bogen
    // gekürzt um R·tan 45° + Einstecktiefe = 250 + 40; Zuschnitt + 40 (Stutzen im Rohr).
    let l = r["lengths"].as_array().expect("lengths");
    assert_eq!(mmv(&l[0]["axis"]), 12000.0 - 290.0);
    assert_eq!(mmv(&l[0]["cut"]), 12000.0 - 290.0 + 40.0);
    assert_eq!(l[0]["joints_estimated"], json!(3)); // Lieferlänge 3000 mm
    assert_eq!(mmv(&l[1]["axis"]), 18000.0 - 6300.0 - 290.0);
    // Unterzug TR-0001: OK Kanal +2'850, UK Unterzug +2'700 → 150 mm Überdeckung.
    assert!(clash_msg_ok(&env), "{}", env["warnings"]);
    let w = env["warnings"].as_array().expect("warnings");
    let clash: Vec<&Value> = w.iter().filter(|x| x["code"] == "W_CLASH").collect();
    assert_eq!(clash.len(), 1, "{w:?}");
    assert_eq!(clash[0]["entities"], json!(["EL-0001", "TR-0001"]));
    assert_eq!(clash[0]["envelope"], json!("body"));
    assert_eq!(mmv(&clash[0]["overlap"]), 150.0);
    // 50 mm unter der Decke erfüllt den Sollabstand 30 mm: keine W_CLEARANCE zur Decke.
    assert!(!w.iter().any(|x| x["code"] == "W_CLEARANCE"), "{w:?}");
    let notes = env["notes"].as_array().expect("notes");
    assert_eq!(
        notes[0],
        json!("OK = UK DE-0001 −50 mm → +2'850 (gebunden)")
    );
    assert!(
        notes
            .iter()
            .any(|n| n == "Achse 300 mm vor WD-0001.achse (gebunden)"),
        "{notes:?}"
    );
    assert_eq!(
        env["next"],
        json!(["duct_offset", "connector_connect", "part_place"])
    );
    assert_eq!(env["diff"]["created"], json!(3));
}

#[test]
fn accepted_run_is_connected_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    let env = s
        .call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["proposal"]["status"], json!("accepted"));
    let g = s
        .call("model.get", json!({"refs": ["EL-0001", "EL-0003"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let txt = g.to_string();
    assert!(
        txt.contains("gen:kanal_rund") && txt.contains("gen:bogen_rund"),
        "{g}"
    );
    // Bogenport a liegt auf Rohrport b (Z42: 0,01 mm).
    let ports = |e: &Value, n: &str| -> Vec<f64> {
        e["placement"]["ports"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["name"] == n))
            .and_then(|p| p["position"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_f64)
            .collect()
    };
    let ents = g["result"]["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(ents.len(), 2, "{g}");
    let a = ports(&ents[0], "port[b]");
    let b = ports(&ents[1], "port[a]");
    assert_eq!(a.len(), 3);
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= 0.01, "{a:?} {b:?}");
    }
    let rels = ents[0]["relations"].to_string();
    assert!(
        rels.contains("part_of") && rels.contains("connects"),
        "{rels}"
    );
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn collinear_point_gives_nipple_and_connector_start_nipple() {
    let Some((_d, mut s)) = session() else { return };
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"xyz": ["9000 mm", "1000 mm", "0 mm"]},
                                        {"xyz": ["9000 mm", "3000 mm", "0 mm"]},
                                        {"xyz": ["9000 mm", "5000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "level:\"3.OG\".ffb", "offset": "2400 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["fittings"], json!([]));
    assert_eq!(r["connectors"][0]["kind"], json!("nipple"));
    assert_eq!(r["connectors"][0]["between"], json!(["EL-0001", "EL-0002"]));
    // Achse je 2000 − 40 (halbe Nippellänge), Zuschnitt + 40 Einstecktiefe.
    assert_eq!(mmv(&r["lengths"][0]["axis"]), 1960.0);
    assert_eq!(mmv(&r["lengths"][0]["cut"]), 2000.0);
    assert_eq!(r["heights"][0]["edge"], json!("axis"));
    assert_eq!(mmv(&r["heights"][0]["z"]), 2400.0);
    // Weiter am offenen Ende: Rohr an Rohr → Nippel am Anschluss (A13).
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"connector": "EL-0002.port[b]"},
                                        {"xyz": ["9000 mm", "5500 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "EL-0002.port[b]", "offset": "0 mm"}},
                   "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(
        r["connectors"][0]["between"],
        json!(["EL-0002", "EL-0004"]),
        "{env}"
    );
    assert_eq!(mmv(&r["lengths"][0]["axis"]), 500.0 - 80.0);
    assert_eq!(r["ports_open"], json!(["EL-0004.port[b]"]));
    // Belegter Port wird abgewiesen.
    let e = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"connector": "EL-0001.port[b]"}, {"xyz": ["8000 mm", "3000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "EL-0001.port[b]", "offset": "0 mm"}}}),
        )
        .expect_err("belegt");
    assert_eq!(err_code(&e), "E_PORT_INCOMPATIBLE");
}

#[test]
fn errors_have_codes_fields_and_suggestions() {
    let Some((_d, mut s)) = session() else { return };
    let base = |route: Value| json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001", "route": route});
    let h = json!({"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"});
    // 75° gibt es in der Winkelreihe nicht.
    let e = s
        .call("duct.create_polyline", base(json!({"points": [{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["3000 mm", "0 mm", "0 mm"]}, {"xyz": ["3776.457 mm", "2898.111 mm", "0 mm"]}], "height": h})))
        .expect_err("75°");
    assert_eq!(err_code(&e), "E_NO_FITTING", "{e}");
    assert_eq!(e["error"]["field"], json!("/route/points/1"));
    assert!(
        e["error"]["suggested_calls"]
            .to_string()
            .contains("library.get")
    );
    // Zu kurz für zwei Bögen.
    let e = s
        .call("duct.create_polyline", base(json!({"points": [{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["3000 mm", "0 mm", "0 mm"]}, {"xyz": ["3000 mm", "400 mm", "0 mm"]}, {"xyz": ["6000 mm", "400 mm", "0 mm"]}], "height": h})))
        .expect_err("kurz");
    assert_eq!(err_code(&e), "E_DOES_NOT_FIT");
    // Ohne Höhe und ohne Punkthöhen.
    let e = s
        .call("duct.create_polyline", base(json!({"points": [{"intersect": ["grid:A", "grid:1"]}, {"intersect": ["grid:B", "grid:1"]}]})))
        .expect_err("höhe");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/route/height"));
    // Kein Teilsystem.
    let mut x = base(
        json!({"points": [{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["3000 mm", "0 mm", "0 mm"]}], "height": h}),
    );
    x["system"] = json!("AN-0001");
    let e = s
        .call("duct.create_polyline", x.clone())
        .expect_err("system");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert!(
        e["error"]["suggested_calls"]
            .to_string()
            .contains("system.create_subsystem")
    );
    // Grösse nicht in der Reihe, Typ unbekannt.
    x["system"] = json!("SY-0001");
    x["size"] = json!("260");
    let e = s
        .call("duct.create_polyline", x.clone())
        .expect_err("grösse");
    assert_eq!(err_code(&e), "E_SIZE_NOT_IN_SERIES");
    x["size"] = json!("250");
    x["type"] = json!("lib:test.rund.gibtsnicht");
    let e = s.call("duct.create_polyline", x.clone()).expect_err("typ");
    assert_eq!(err_code(&e), "E_TYPE_NOT_FOUND");
    // Unbekannte Achse.
    x["type"] = json!("lib:test.rund.rohr");
    x["route"]["points"][0] = json!({"intersect": ["grid:Q", "grid:1"]});
    let e = s.call("duct.create_polyline", x).expect_err("achse");
    assert_eq!(err_code(&e), "E_NOT_FOUND");
}

#[test]
fn mounting_envelope_and_clearance() {
    let Some((_d, mut s)) = session() else { return };
    // UK Montagehülle 20 mm über OK Unterzug? Nein: Kanal unter dem Unterzug, UK Unterzug +13'200.
    // Achse so, dass OK Körper 10 mm unter UK Unterzug liegt → Körper frei, Abstand 10 < 30.
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"xyz": ["9000 mm", "3000 mm", "0 mm"]}, {"xyz": ["9000 mm", "9000 mm", "0 mm"]}],
                             "height": {"edge": "top", "datum": "TR-0001.uk", "offset": "-10 mm"}},
                   "dry_run": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let w = env["warnings"].as_array().expect("w");
    let c: Vec<&Value> = w.iter().filter(|x| x["entities"][1] == "TR-0001").collect();
    assert_eq!(c.len(), 1, "{w:?}");
    assert_eq!(c[0]["code"], json!("W_CLEARANCE"));
    assert_eq!(mmv(&c[0]["gap"]), 10.0);
}

#[test]
fn ambiguous_side_and_doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    // Zug liegt auf der Bezugslinie des Seitenbezugs → Seite unklar.
    let e = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001",
                   "route": {"points": [{"intersect": ["grid:C", "grid:1"]}, {"intersect": ["grid:C", "grid:2"]}],
                             "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"},
                             "lateral": {"edge": "axis", "datum": "grid:C", "distance": "300 mm"}}}),
        )
        .expect_err("seite");
    assert_eq!(err_code(&e), "E_AMBIGUOUS_REF");
    // Kontrakt (1): alle Beispiele validieren gegen das Eingabeschema; das erste läuft wie gezeigt.
    for name in [
        "duct.create_polyline",
        "system.create",
        "system.create_subsystem",
    ] {
        let entry = stk_catalog::Catalog::get(name).expect(name);
        let exs =
            stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{name}: {x}"));
        assert!(!exs.is_empty(), "{name}");
        for ex in &exs {
            stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{name}: {v:?}"));
        }
    }
    let entry = stk_catalog::Catalog::get("duct.create_polyline").expect("e");
    let ex = &stk_catalog::contract::doc_examples(entry).expect("ex")[0];
    let env = s
        .call("duct.create_polyline", ex.input.clone())
        .unwrap_or_else(|e| panic!("{e}"));
    let want = ex.output.as_ref().expect("Ausgabe");
    for k in ["elements", "connectors", "ports_open"] {
        assert_eq!(env["result"][k], want["result"][k], "{k}");
    }
    assert_eq!(
        env["result"]["fittings"][0]["rule"],
        want["result"]["fittings"][0]["rule"]
    );
    assert_eq!(env["notes"][0], want["notes"][0]);
}

#[test]
fn system_errors() {
    let Some((_d, mut s)) = session() else { return };
    let e = s
        .call("system.create", json!({"name": "Lüftung", "medium": "air"}))
        .expect_err("doppelt");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/name"));
    let e = s
        .call("system.create", json!({"name": "X", "medium": "luft"}))
        .expect_err("medium");
    assert_eq!(err_code(&e), "E_VALIDATION");
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "AN-0099", "kind": "ZUL", "name": "Z"}),
        )
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND");
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "SY-0001", "kind": "ZUL", "name": "Z"}),
        )
        .expect_err("keine Anlage");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/system"));
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "AN-0001", "kind": "ABL", "name": "ZUL-1"}),
        )
        .expect_err("name");
    assert_eq!(err_code(&e), "E_VALIDATION");
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "AN-0001", "kind": "ABL", "name": "ABL-1", "design_temp": "warm"}),
        )
        .expect_err("temp");
    assert_eq!(err_code(&e), "E_UNIT");
    s.call(
        "system.create",
        json!({"name": "Heizung", "medium": "water", "apply": true}),
    )
    .expect("an2");
    let e = s
        .call(
            "system.create_subsystem",
            json!({"system": "system:Heizung", "kind": "ZUL", "name": "H"}),
        )
        .expect_err("wasser");
    assert_eq!(err_code(&e), "E_VALIDATION");
    assert_eq!(e["error"]["field"], json!("/kind"));
}

fn clash_msg_ok(env: &Value) -> bool {
    env["warnings"].as_array().is_some_and(|w| {
        w.iter().any(|x| {
            x["message"]
                .as_str()
                .is_some_and(|m| m.contains("OK +2'850, UK +2'600") && m.contains("UK +2'700"))
        })
    })
}
