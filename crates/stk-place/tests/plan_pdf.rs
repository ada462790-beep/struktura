//! Pakete 61–62: `view.create_plan` und `pdf.export` – Grundriss mit Wänden, Raum und Kanälen als
//! massstäbliches PDF.

mod common;
use common::*;
use serde_json::{Value, json};
use stk_core::{Actor, Principal, Session};

type S = Session<stk_foundation::id::SteppingClock>;

fn xyz(x: f64, y: f64) -> Value {
    json!({"xyz": [format!("{x} mm"), format!("{y} mm"), "0 mm"]})
}

/// Leitbeispiel-Kanal, dazu ein Raum 4000 × 3000 aus vier eigenen Wänden.
fn setup() -> Option<(tempfile::TempDir, S)> {
    let (d, mut s) = session()?;
    let mut inp = leit_input();
    inp["apply"] = json!(true);
    s.call("duct.create_polyline", inp)
        .unwrap_or_else(|e| panic!("{e}"));
    let c: [(f64, f64); 4] = [
        (20_000.0, 0.0),
        (24_200.0, 0.0),
        (24_200.0, 3_200.0),
        (20_000.0, 3_200.0),
    ];
    for k in 0..4 {
        let (a, b) = (c[k], c[(k + 1) % 4]);
        let sg = |v: f64| {
            if v.abs() < 1e-9 {
                0.0
            } else {
                v.signum() * 100.0
            }
        };
        let (dx, dy) = (sg(b.0 - a.0), sg(b.1 - a.1));
        s.call(
            "wall.create",
            json!({"level": "level:3.OG", "start": xyz(a.0 - dx, a.1 - dy), "end": xyz(b.0 + dx, b.1 + dy),
                   "thickness": "200 mm", "height": "2600 mm", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
    s.call(
        "space.create",
        json!({"level": "level:3.OG", "name": "Technik", "number": "3.001", "height": "2600 mm",
               "point": xyz(21_000.0, 1_000.0), "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    Some((d, s))
}

fn plan(s: &mut S, extra: Value) -> Result<Value, Value> {
    let mut inp = json!({"level": "level:3.OG", "kind": "floor_plan", "apply": true});
    for (k, v) in extra.as_object().into_iter().flatten() {
        inp[k] = v.clone();
    }
    s.call("view.create_plan", inp)
}

#[test]
fn doc_examples_run() {
    let Some((_d, mut s)) = setup() else { return };
    for cmd in ["view.create_plan", "pdf.export"] {
        let e = stk_catalog::Catalog::get(cmd).expect("registriert");
        for ex in stk_catalog::contract::doc_examples(e).expect("beispiele") {
            stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
            let mut input = ex.input.clone();
            if cmd == "view.create_plan" {
                input["apply"] = json!(true); // pdf.export braucht die Ansicht
            }
            let env = s.call(cmd, input).unwrap_or_else(|e| panic!("{cmd}: {e}"));
            assert_eq!(env["ok"], true);
        }
    }
}

#[test]
fn plan_counts_and_svg_show_space_and_walls() {
    let Some((_d, mut s)) = setup() else { return };
    let env = plan(&mut s, json!({})).unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert!(r["id"].as_str().unwrap_or("").starts_with("PL-"), "{r}");
    assert_eq!(r["name"], "3.OG Grundriss", "{r}");
    assert_eq!(r["scale"], "1:50");
    assert_eq!(r["counts"]["spaces"], 1, "{r}");
    assert!(r["counts"]["walls"].as_u64().unwrap_or(0) >= 4, "{r}");
    assert_eq!(r["counts"]["ducts"], 2, "{r}");
    assert!(r["paper"].as_str().is_some(), "{r}");
    // gleicher Name nochmals → Fehler
    let e = plan(&mut s, json!({})).expect_err("doppelt");
    assert_eq!(e["error"]["field"], "/name", "{e}");
    let ds =
        plan(&mut s, json!({"kind": "ceiling_plan", "scale": "1:100"})).expect("deckenspiegel");
    assert_eq!(ds["result"]["name"], "3.OG Deckenspiegel");
    let svg = s
        .call("view.render_svg", json!({"level": "level:3.OG"}))
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(text.contains(r#"<polygon class="space""#), "Raum");
    assert!(text.contains("3.001 Technik 12.00 m²"), "Raumtext");
    assert!(text.contains(r#"<polygon class="wall""#), "eigene Wand");
    assert_eq!(svg["result"]["counts"]["spaces"], 1);
    // Planstil: zweilinig in Zuluft-Rot, Achse strichpunktiert, Beschriftung mit Ø und UK ab FBOK
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(
        text.contains(r#"<polygon class="fill-zul" data-ref="EL-0001""#),
        "Kanal ZUL-Fläche"
    );
    assert!(
        text.contains(r#"<polyline class="contour" data-ref="EL-0001""#),
        "Kontur"
    );
    assert!(text.contains("stroke-dasharray"), "Achse");
    assert!(text.contains("ZUL-1  Ø250  UK +2.60"), "Beschriftung");
    assert!(
        text.contains(r#"transform="rotate(-90.0"#),
        "Text entlang des senkrechten Kanals"
    );
    assert!(
        !text.contains(">WD-0001<"),
        "keine Kurz-IDs der Referenz im Plan"
    );
    // Masskette: Wandfläche WD-0001 (Achse 6000, Dicke 150 → Fläche 6075) bis Kanalachse 6300
    assert!(
        text.contains(r#"<polyline class="dim" data-ref="EL-0001.mass""#),
        "Masslinie"
    );
    assert!(text.contains(">225</text>"), "Mass 225");
}

#[test]
fn pdf_export_writes_deterministic_scaled_pdf() {
    let Some((d, mut s)) = setup() else { return };
    let pl = plan(
        &mut s,
        json!({"area": {"from": xyz(19_000.0, -1_000.0), "to": xyz(25_000.0, 4_000.0)}}),
    )
    .unwrap_or_else(|e| panic!("{e}"))["result"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    // ohne apply: Bericht, keine Datei
    let env = s
        .call("pdf.export", json!({"view": pl, "path": "eg.pdf"}))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["paper"], "A4", "{env}"); // 6 × 5 m bei 1:50 = 120 × 100 mm
    assert!(!d.path().join("eg.pdf").exists());
    let env = s
        .call(
            "pdf.export",
            json!({"view": pl, "path": "eg.pdf", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let bytes = std::fs::read(d.path().join("eg.pdf")).unwrap_or_else(|e| panic!("{e}: {env}"));
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/MediaBox [0 0 841.89 595.28]"), "A4 quer");
    assert!(
        text.contains("(Massstab)") && text.contains("(1:50)"),
        "Schriftfeld"
    );
    assert!(
        text.contains(" re W n") && text.contains("\nQ\n"),
        "auf Ausschnitt beschnitten"
    );
    assert!(
        text.contains("3.001 Technik 12.00 m\\262"),
        "Raumtext mit ²"
    );
    s.call(
        "pdf.export",
        json!({"view": pl, "path": "eg2.pdf", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        bytes,
        std::fs::read(d.path().join("eg2.pdf")).expect("zweite"),
        "deterministisch"
    );
    // Kanal im Planstil: Beschriftung mit Ø (WinAnsi \330) und UK
    let pk = plan(&mut s, json!({"name": "Kanal", "plan_type": "MON", "revision": "B", "area": {"from": xyz(4_000.0, -1_000.0), "to": xyz(19_000.0, 13_000.0)}}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["id"].as_str().expect("id").to_string();
    s.call(
        "pdf.export",
        json!({"view": pk, "path": "k.pdf", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let k = String::from_utf8_lossy(&std::fs::read(d.path().join("k.pdf")).expect("k")).to_string();
    assert!(
        k.contains("(ZUL-1  \\330250  UK +2.60)"),
        "Kanalbeschriftung"
    );
    assert!(k.contains("0.957 0.651 0.651 rg"), "Zuluft-Fläche rot");
    assert!(k.contains(" Tm "), "gedrehter Text");
    assert!(
        k.contains("0.85 0 0 rg") && k.contains("(MON)"),
        "Planart rot im Plankopf"
    );
    assert!(k.contains("(Index)") && k.contains("(B)"), "Index");
    assert!(k.contains("(BKP 244 L\\374ftungsanlage)"), "Gewerk");
}

#[test]
fn pdf_errors_and_agent_needs_confirmation() {
    let Some((d, mut s)) = setup() else { return };
    let pl = plan(&mut s, json!({})).expect("plan")["result"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    let e = s
        .call("pdf.export", json!({"view": "RM-0001", "path": "x.pdf"}))
        .expect_err("keine Ansicht");
    assert_eq!(err_code(&e), "E_VALIDATION", "{e}");
    assert_eq!(e["error"]["field"], "/view", "{e}");
    let e = s
        .call(
            "pdf.export",
            json!({"view": pl, "path": "x.pdf", "paper": "A4"}),
        )
        .expect_err("zu klein");
    assert_eq!(e["error"]["field"], "/paper", "{e}");
    let e = s
        .call("pdf.export", json!({"view": pl, "path": "x.ifc"}))
        .expect_err("endung");
    assert_eq!(e["error"]["field"], "/path", "{e}");
    let path = s.actor().store().path().to_path_buf();
    let services = s.services.clone();
    drop(s);
    let mut a = Session::new(
        Actor::open(&path).expect("open"),
        stk_foundation::id::SteppingClock::new(1_797_206_600_000, 1000),
        23,
        Principal::agent("claude", "vorschlagen"),
        None,
    );
    a.services = services;
    for (n, p) in stk_place::planners() {
        a.planners.insert(n.into(), p);
    }
    let e = a
        .call(
            "pdf.export",
            json!({"view": pl, "path": "a.pdf", "apply": true}),
        )
        .expect_err("bestätigung");
    assert_eq!(err_code(&e), "E_CONFIRMATION_REQUIRED", "{e}");
    assert!(!d.path().join("a.pdf").exists());
}

/// Paket 67: Positionsnummern an Bauteilen und Positionstabelle (Art, Fabrikat, Typ, Grösse,
/// Menge) im Plan; gleicher Typ und gleiche Grösse ergeben eine Position.
#[test]
fn parts_get_position_numbers_and_table() {
    let Some((d, mut s)) = setup() else { return };
    // Katalogtyp ins Projekt laden → Name und Hersteller aus dem Katalog
    s.call(
        "library.load",
        json!({"types": ["lib:test.bauteil.klappe"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let first = s
        .call(
            "part.place",
            json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
                   "placement": {"insert_into": {"element": "EL-0001", "at": "EL-0001.achse.at[mm=1000]"}},
                   "design": {"flow": "600 m3/h"}, "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let rest = first["result"]["elements"][0]
        .as_str()
        .expect("Restkanal")
        .to_string();
    s.call(
        "part.place",
        json!({"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250",
               "placement": {"insert_into": {"element": rest, "at": format!("{rest}.achse.at[mm=1500]")}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let pos = &svg["result"]["positions"];
    assert_eq!(pos.as_array().map(Vec::len), Some(1), "{pos}");
    assert_eq!(pos[0]["pos"], 1, "{pos}");
    assert_eq!(pos[0]["art"], "Klappe", "{pos}");
    assert_eq!(pos[0]["manufacturer"], "Test", "{pos}");
    assert_eq!(pos[0]["type"], "Testklappe rund", "{pos}");
    assert_eq!(pos[0]["size"], "250", "{pos}");
    assert_eq!(pos[0]["count"], 2, "{pos}");
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    for r in pos[0]["refs"].as_array().into_iter().flatten() {
        let r = r.as_str().unwrap_or("");
        assert!(
            text.contains(&format!(r#"data-ref="{r}.pos""#)),
            "Positionskreis an {r}"
        );
    }
    assert!(text.contains(">600 m³/h</text>"), "Volumenstrom am Symbol");
    // Paket 68: Der senkrechte Strang ist durch die Klappen in drei Stücke geteilt; beschriftet
    // und vermasst wird nur das längste (dazu der waagrechte Kanal).
    assert_eq!(
        text.matches(">ZUL-1  Ø250  UK +2.60</text>").count(),
        2,
        "eine Beschriftung je Strang"
    );
    let masses: Vec<&str> = svg["result"]["refs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|r| r.ends_with(".mass"))
        .collect();
    assert_eq!(masses.len(), 1, "ein Mass je Strang: {masses:?}");
    let pl = plan(&mut s, json!({"name": "Positionen"}))
        .unwrap_or_else(|e| panic!("{e}"))["result"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    let env = s
        .call(
            "pdf.export",
            json!({"view": pl, "path": "pos.pdf", "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(env["result"]["positions"][0]["count"], 2, "{env}");
    let k =
        String::from_utf8_lossy(&std::fs::read(d.path().join("pos.pdf")).expect("pdf")).to_string();
    for t in [
        "(Pos)",
        "(Fabrikat)",
        "(Menge)",
        "(Klappe)",
        "(Testklappe rund)",
        "(Test)",
    ] {
        assert!(k.contains(t), "Positionstabelle: {t}");
    }
}

/// Paket 69: Luftdurchlass als schwarz gefülltes Quadrat in Frontplattengrösse mit «Ø160» und
/// Volumenstrom daneben.
#[test]
fn terminal_drawn_black_with_diameter() {
    let Some((_d, mut s)) = setup() else { return };
    s.call(
        "library.load",
        json!({"types": ["lib:test.bauteil.durchlass"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    s.call(
        "part.place",
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "system": "subsystem:ZUL-1",
               "placement": {"point": {"xyz": ["22000 mm", "1500 mm", "12900 mm"]}},
               "design": {"flow": "125 m3/h"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(
        text.contains(r#"<polygon class="fill-black" data-ref="DL-0001" points="21800,-1300 22200,-1300 22200,-1700 21800,-1700""#),
        "Durchlass schwarz, 400 × 400 (Frontplatte)"
    );
    assert!(
        text.contains(">Ø160  125 m³/h</text>"),
        "Ø und Volumenstrom"
    );
    assert_eq!(svg["result"]["positions"][0]["art"], "Luftdurchlass");
}

/// Paket 70: `annotation.place` – Hinweis-Box und Etappenlinie in der Planansicht, im PDF rot.
#[test]
fn annotations_note_and_stage_line_in_pdf() {
    let Some((d, mut s)) = setup() else { return };
    let pl = plan(
        &mut s,
        json!({"name": "Anmerkungen", "area": {"from": xyz(4_000.0, -1_000.0), "to": xyz(25_000.0, 13_000.0)}}),
    )
    .unwrap_or_else(|e| panic!("{e}"))["result"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    assert_eq!(pl, "PL-0001");
    // Beispiele aus der Doku laufen als Kontrakttest
    let e = stk_catalog::Catalog::get("annotation.place").expect("registriert");
    let exs = stk_catalog::contract::doc_examples(e).expect("beispiele");
    assert_eq!(exs.len(), 2);
    for (k, ex) in exs.iter().enumerate() {
        stk_catalog::schema::validate(&(e.input_schema)(), &ex.input).expect("schema");
        let mut input = ex.input.clone();
        input["apply"] = json!(true);
        let env = s
            .call("annotation.place", input)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            env["result"]["id"],
            json!(format!("PL-0001.annotation[{}]", k + 1)),
            "{env}"
        );
    }
    s.call(
        "pdf.export",
        json!({"view": pl, "path": "an.pdf", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let k =
        String::from_utf8_lossy(&std::fs::read(d.path().join("an.pdf")).expect("pdf")).to_string();
    assert!(k.contains("(WICHTIG)"), "Box-Titel");
    assert!(
        k.contains("(Kan\\344le vor Montage mit Bauleitung abstimmen)"),
        "Box-Zeile"
    );
    assert!(k.contains("(Etappe 1 | Etappe 2)"), "Etappe");
    assert!(k.contains("0.85 0 0 RG"), "rot");
}

/// Paket 70: Fehlerpfade von `annotation.place`.
#[test]
fn annotation_errors() {
    let Some((_d, mut s)) = setup() else { return };
    let pl = plan(&mut s, json!({})).unwrap_or_else(|e| panic!("{e}"))["result"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    let at = xyz(1_000.0, 1_000.0);
    let mut c = |v: Value| s.call("annotation.place", v).expect_err("Fehler erwartet");
    let e = c(json!({"view": "level:3.OG", "kind": "text", "at": at, "text": "x"}));
    assert_eq!(e["error"]["field"], "/view", "{e}");
    assert_eq!(err_code(&e), "E_VALIDATION");
    let e = c(json!({"view": pl, "kind": "note", "at": at}));
    assert_eq!(e["error"]["field"], "/text", "{e}");
    let e = c(json!({"view": pl, "kind": "stage_line", "at": at}));
    assert_eq!(e["error"]["field"], "/to", "{e}");
    let e = c(json!({"view": pl, "kind": "text", "at": at, "to": at, "text": "x"}));
    assert_eq!(e["error"]["field"], "/to", "{e}");
    let e = c(json!({"view": pl, "kind": "stage_line", "at": at, "to": at}));
    assert_eq!(e["error"]["field"], "/to", "{e}");
    let e = c(json!({"view": "PL-0099", "kind": "text", "at": at, "text": "x"}));
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}
