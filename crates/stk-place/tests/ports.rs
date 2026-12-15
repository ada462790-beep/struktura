//! Pakete 27–28: `connector.check` und `connector.disconnect` am Leitbeispiel
//! (Testkataloge rund, Bauteile, Formstücke; erfundene Masse).

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::Session;
use stk_foundation::id::SteppingClock;

type S = Session<SteppingClock>;

fn run(s: &mut S, size: &str, x: f64) -> String {
    let env = s
        .call(
            "duct.create_polyline",
            json!({"type": "lib:test.rund.rohr", "size": size, "system": "SY-0001",
                   "route": {"points": [{"xyz": [format!("{x} mm"), "1000 mm", "0 mm"]}, {"xyz": [format!("{x} mm"), "5000 mm", "0 mm"]}],
                             "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    env["result"]["elements"][0]
        .as_str()
        .expect("element")
        .to_string()
}

fn check(s: &mut S, a: &str, b: &str) -> Value {
    s.call("connector.check", json!({"a": a, "b": b}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone()
}

#[test]
fn check_joint_kinds() {
    let Some((_d, mut s)) = session() else { return };
    let e1 = run(&mut s, "250", 1000.0);
    let e2 = run(&mut s, "250", 3000.0);
    let e3 = run(&mut s, "160", 5000.0);
    // female/female → Nippel aus system.nipple
    let r = check(&mut s, &format!("{e1}.port[b]"), &format!("{e2}.port[b]"));
    assert_eq!(r["compatible"], json!(true), "{r}");
    assert_eq!(r["joint"], json!("nipple"));
    assert_eq!(r["parts"][0]["type"], json!("lib:test.rund.nippel"), "{r}");
    assert_eq!(r["checks"]["position"]["aligned"], json!(false));
    assert_eq!(r["next"], json!(["connector_connect"]));
    // Ø verschieden
    let r = check(&mut s, &format!("{e1}.port[b]"), &format!("{e3}.port[a]"));
    assert_eq!(r["compatible"], json!(false), "{r}");
    assert_eq!(r["reason"]["code"], json!("E_PORT_INCOMPATIBLE"));
    assert_eq!(r["checks"]["dimension"]["ok"], json!(false));
    assert!(r["next"].to_string().contains("fitting_insert"), "{r}");
    // male an female: Bogen am Ende, dann Bogen-Ausgang gegen ein Rohr
    s.call(
        "fitting.insert",
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"},
               "placement": {"connector": format!("{e1}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = check(&mut s, "EL-0004.port[b]", &format!("{e2}.port[a]"));
    assert_eq!(r["joint"], json!("direct"), "{r}");
    assert_eq!(r["parts"], json!([]));
    // schon verbunden: Paar selbst ist ok, mit drittem Port belegt
    let r = check(&mut s, &format!("{e1}.port[b]"), "EL-0004.port[a]");
    assert_eq!(r["connected"], json!(true), "{r}");
    assert_eq!(r["checks"]["position"]["aligned"], json!(true));
    assert_eq!(r["next"], json!([]));
    let r = check(&mut s, &format!("{e1}.port[b]"), &format!("{e2}.port[b]"));
    assert_eq!(r["compatible"], json!(false), "{r}");
    assert_eq!(r["checks"]["free"]["ok"], json!(false));
    // male an male → Muffe fehlt
    s.call(
        "fitting.insert",
        json!({"kind": "end_cap", "type": "lib:test.formstueck.endkappe", "size": "250",
               "placement": {"connector": format!("{e2}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let e4 = run(&mut s, "250", 7000.0);
    s.call(
        "fitting.insert",
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"},
               "placement": {"connector": format!("{e4}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let r = check(&mut s, "EL-0004.port[b]", "EL-0007.port[b]");
    assert_eq!(r["checks"]["gender"]["joint"], json!("muff"), "{r}");
    assert_eq!(r["compatible"], json!(false));
    assert_eq!(r["reason"]["code"], json!("E_NO_FITTING"));
}

#[test]
fn check_errors() {
    let Some((_d, mut s)) = session() else { return };
    let e1 = run(&mut s, "250", 1000.0);
    let call = |s: &mut S, v: Value| s.call("connector.check", v).expect_err("Fehler");
    let a = format!("{e1}.port[a]");
    let e = call(&mut s, json!({"a": a, "b": a}));
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], json!("/b"));
    let e = call(
        &mut s,
        json!({"a": format!("{e1}.achse.at[mm=100]"), "b": a}),
    );
    assert_eq!(e["error"]["field"], json!("/a"), "{e}");
    let e = call(&mut s, json!({"a": format!("{e1}.port[x]"), "b": a}));
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

#[test]
fn disconnect_direct_and_via_nipple_and_replays() {
    let Some((d, mut s)) = session() else { return };
    let e1 = run(&mut s, "250", 1000.0);
    s.call(
        "fitting.insert",
        json!({"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "90°"},
               "placement": {"connector": format!("{e1}.port[b]")}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let env = s
        .call(
            "connector.disconnect",
            json!({"a": format!("{e1}.port[b]"), "b": "EL-0002.port[a]", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["removed"], json!([]), "{env}");
    let open = s
        .call("network.open_ends", json!({}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(open["result"]["count"], json!(4), "{open}");
    // Leitbeispiel-Zug mit Schalldämpfer (zwei Nippel): Lösen über den Nippel
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "part.place",
        json!({"category": "silencer", "type": "lib:test.bauteil.schalldaempfer", "size": "250",
               "placement": {"connector": "EL-0003.port[a]"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let l = s
        .call("connector.list", json!({"refs": ["SD-0001"]}))
        .unwrap_or_else(|e| panic!("{e}"));
    let nip = l["result"]["items"][0]["connected_to"]
        .as_str()
        .expect("Nippel")
        .split('.')
        .next()
        .unwrap_or_default()
        .to_string();
    let e = s
        .call(
            "connector.disconnect",
            json!({"a": "SD-0001.port[a]", "b": "EL-0003.port[a]", "dry_run": true}),
        )
        .expect_err("Zwischenstück");
    assert_eq!(e["error"]["field"], json!("/remove_fittings"), "{e}");
    let env = s
        .call(
            "connector.disconnect",
            json!({"a": "SD-0001.port[a]", "b": "EL-0003.port[a]", "remove_fittings": true, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["removed"], json!([nip]), "{env}");
    let g = s.call("model.get", json!({"refs": [nip]}));
    assert!(
        g.is_err() || g.as_ref().is_ok_and(|v| v["result"]["items"][0].is_null()),
        "{g:?}"
    );
    // nicht verbunden
    let e = s
        .call(
            "connector.disconnect",
            json!({"a": "SD-0001.port[a]", "b": "EL-0003.port[a]", "dry_run": true}),
        )
        .expect_err("nicht verbunden");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    drop(s);
    let rep = stk_core::replay(&d.path().join("p.stk")).expect("replay");
    assert!(rep.identical());
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run(&mut s, "250", 1000.0);
    run(&mut s, "250", 3000.0);
    for name in ["connector.check", "connector.disconnect"] {
        let entry = stk_catalog::Catalog::get(name).expect("eintrag");
        let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
        assert!(!exs.is_empty(), "{name}");
        for ex in &exs {
            stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
                .unwrap_or_else(|v| panic!("{v:?}"));
            let want = ex.output.as_ref().expect("Ausgabe");
            match s.call(name, ex.input.clone()) {
                Ok(env) => assert_eq!(env["result"], want["result"], "{name}: {env}"),
                Err(e) => assert_eq!(e["error"]["code"], want["error"]["code"], "{name}: {e}"),
            }
        }
    }
}
