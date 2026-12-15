//! Paket 31: `fitting.select` am Leitbeispiel (Testkataloge rund, Abzweig, Bauteile, Formstücke).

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

fn sel(s: &mut S, v: Value) -> Value {
    s.call("fitting.select", v)
        .unwrap_or_else(|e| panic!("{e}"))["result"]
        .clone()
}

fn kinds(r: &Value) -> Vec<String> {
    r["candidates"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    format!(
                        "{} {}",
                        c["type"].as_str().unwrap_or(""),
                        c["size"].as_str().unwrap_or("")
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn single_port_lists_matching_fittings() {
    let Some((_d, mut s)) = session() else { return };
    let e1 = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let r = sel(&mut s, json!({"a": format!("{e1}.port[b]")}));
    let k = kinds(&r);
    for want in [
        "lib:test.formstueck.endkappe 250",
        "lib:test.formstueck.reduktion 250/160",
        "lib:test.formstueck.reduktion 250/200",
        "lib:test.rund.bogen 250",
        "lib:test.rund.nippel 250",
    ] {
        assert!(k.iter().any(|x| x == want), "{want} fehlt: {k:?}");
    }
    // Reduktion mit Muffe hat an der grossen Seite female → passt nicht an ein female Rohr
    assert!(!k.iter().any(|x| x.contains("reduktion_muffe")), "{k:?}");
    // Filter Art und bevorzugte Typen
    let r = sel(
        &mut s,
        json!({"a": format!("{e1}.port[b]"), "kind": "bend"}),
    );
    assert_eq!(kinds(&r), vec!["lib:test.rund.bogen 250"], "{r}");
    assert_eq!(
        r["candidates"][0]["angles"],
        json!([15.0, 30.0, 45.0, 60.0, 90.0])
    );
    let r = sel(
        &mut s,
        json!({"a": format!("{e1}.port[b]"), "fittings": {"prefer_types": ["lib:test.formstueck.endkappe"]}}),
    );
    assert_eq!(kinds(&r), vec!["lib:test.formstueck.endkappe 250"], "{r}");
}

#[test]
fn two_ports_turn_and_reduction() {
    let Some((_d, mut s)) = session() else { return };
    let e1 = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let e2 = run(&mut s, "250", [3000.0, 6000.0], [6000.0, 6000.0]);
    let e3 = run(&mut s, "160", [1000.0, 7000.0], [1000.0, 9000.0]);
    let r = sel(
        &mut s,
        json!({"a": format!("{e1}.port[b]"), "b": format!("{e2}.port[a]")}),
    );
    let k = kinds(&r);
    assert_eq!(
        k,
        vec!["lib:test.rund.bogen 250", "lib:test.rund.nippel 250"],
        "{r}"
    );
    assert_eq!(r["candidates"][0]["angle_needed"], json!("90°"));
    assert_eq!(r["candidates"][0]["exact"], json!(true));
    assert!(
        r["notes"].to_string().contains("Richtungsänderung 90°"),
        "{r}"
    );
    let r = sel(
        &mut s,
        json!({"a": format!("{e1}.port[b]"), "b": format!("{e3}.port[a]")}),
    );
    assert_eq!(
        kinds(&r),
        vec!["lib:test.formstueck.reduktion 250/160"],
        "{r}"
    );
    assert_eq!(r["candidates"][0]["port_to_b"], json!("port[b]"));
    // nichts passend: Kind tee gibt es nicht im Katalog
    let r = sel(&mut s, json!({"a": format!("{e1}.port[b]"), "kind": "tee"}));
    assert_eq!(r["count"], json!(0));
    assert_eq!(r["next"], json!(["library_search"]));
}

#[test]
fn errors() {
    let Some((_d, mut s)) = session() else { return };
    let e1 = run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    let a = format!("{e1}.port[b]");
    let e = s
        .call("fitting.select", json!({"a": a, "b": a}))
        .expect_err("gleich");
    assert_eq!(e["error"]["field"], json!("/b"), "{e}");
    let e = s
        .call(
            "fitting.select",
            json!({"a": format!("{e1}.achse.at[mm=100]")}),
        )
        .expect_err("Achse");
    assert_eq!(e["error"]["field"], json!("/a"), "{e}");
    let e = s
        .call("fitting.select", json!({"a": format!("{e1}.port[z]")}))
        .expect_err("fehlt");
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let e = s
        .call("fitting.select", json!({"a": a, "kind": "schraube"}))
        .expect_err("enum");
    assert!(matches!(err_code(&e), "E_VALIDATION" | "E_ENUM"), "{e}");
}

#[test]
fn doc_examples_are_contracts() {
    let Some((_d, mut s)) = session() else { return };
    run(&mut s, "250", [1000.0, 1000.0], [1000.0, 5000.0]);
    run(&mut s, "250", [3000.0, 6000.0], [6000.0, 6000.0]);
    let entry = stk_catalog::Catalog::get("fitting.select").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    assert!(!exs.is_empty());
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
        let want = ex.output.as_ref().expect("Ausgabe");
        let env = s
            .call("fitting.select", ex.input.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(env["result"], want["result"], "{env}");
    }
}
