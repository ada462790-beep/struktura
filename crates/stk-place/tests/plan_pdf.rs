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
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "schema"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(text.contains(r#"<polygon class="space""#), "Raum");
    assert!(text.contains("3.001 Technik 12.00 m²"), "Raumtext");
    assert!(text.contains(r#"<polygon class="wall""#), "eigene Wand");
    assert_eq!(svg["result"]["counts"]["spaces"], 1);
    // Ohne Angabe zeichnet view.render_svg den Plan, nicht die Prüfansicht (Paket 100:
    // Claude Desktop zeigte dem Auftraggeber sonst die einlinige Ansicht als «Plan»)
    let std = s
        .call("view.render_svg", json!({"level": "level:3.OG"}))
        .unwrap_or_else(|e| panic!("{e}"));
    let text = std["result"]["svg"].as_str().unwrap_or("");
    assert!(text.contains(r#"class="fill-zul""#), "Standard ist Plan");
    assert!(
        !text.contains(r#"<polygon class="space""#),
        "keine grüne Raumfläche"
    );
    assert!(std["result"]["positions"].is_array(), "{}", std["result"]);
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
    assert!(text.contains("ZUL-1  Ø 250  UK +2.60"), "Beschriftung");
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
        k.contains("(ZUL-1  \\330 250  UK +2.60)"),
        "Kanalbeschriftung"
    );
    assert!(k.contains("0.961 0.639 0.639 rg"), "Zuluft-Fläche rot");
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
    assert_eq!(pos[0]["art"], "Drosselklappe", "{pos}");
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
        text.matches(">ZUL-1  Ø 250  UK +2.60</text>").count(),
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
    // Paket 83: je Position ein Kasten wie im Montageplan (Art:, Fabrikat:, Typ:, Menge:)
    for t in [
        "(Art:)",
        "(Fabrikat:)",
        "(Typ:)",
        "(Menge:)",
        "(2 Stk.)",
        "(Drosselklappe)",
        "(Test)",
    ] {
        assert!(k.contains(t), "Positionskasten: {t}");
    }
    assert!(k.contains("(Testklappe rund"), "Typ");
}

/// Paket 69: Luftdurchlass als schwarz gefülltes Quadrat in Frontplattengrösse mit «Ø 160» und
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
        text.contains(r#"class="contour-white" data-ref="DL-0001""#),
        "Anschlusskreis hell im schwarzen Gehäuse"
    );
    // Schrifthöhe als Inline-Stil: das Stylesheet `text{font:…}` darf sie nicht überschreiben
    assert!(
        text.contains(r#"<text class="label" style="font-size:"#),
        "Planstil-Schrifthöhe wirkt im Browser"
    );
    assert!(
        text.contains(">Ø 160  125 m³/h</text>"),
        "Ø und Volumenstrom"
    );
    assert_eq!(svg["result"]["positions"][0]["art"], "Luftdurchlass");
    // Zuluft: rosa Luftpfeil mit Zickzack neben dem Durchlass (Montagepläne)
    assert!(
        text.contains(r#"class="air-zul" data-ref="DL-0001.luftpfeil""#),
        "Luftpfeil Zuluft"
    );
    // ausserhalb der Decke der Referenz: keine Höhenangabe
    assert!(!text.contains("DL-0001.hoehe"), "ohne Decke keine Höhe");
}

/// Paket 78: Durchlass unter der Decke bekommt «OK= … UKD» im Kasten mit Hinweisstrich.
#[test]
fn terminal_height_below_ceiling() {
    let Some((_d, mut s)) = setup() else { return };
    s.call(
        "library.load",
        json!({"types": ["lib:test.bauteil.durchlass"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // Decke der Referenz: x/y 0…18 m, UK 13'400; Durchlass Oberkante 12'900 + 250 = 13'150
    s.call(
        "part.place",
        json!({"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160",
               "system": "subsystem:ZUL-1",
               "placement": {"point": {"xyz": ["9000 mm", "6000 mm", "12900 mm"]}},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    let els: Vec<&str> = text
        .split('<')
        .filter(|l| l.contains(r#"data-ref="DL-0001.hoehe""#))
        .collect();
    assert!(
        els.iter()
            .any(|l| l.starts_with("rect") && l.contains("box")),
        "Kasten: {els:?}"
    );
    assert!(
        els.iter().any(|l| l.starts_with("polyline")),
        "Hinweisstrich: {els:?}"
    );
    assert!(text.contains(">OK= -250mm UKD<"), "{els:?}");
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

/// Kleine Architekten-DXF in m: Aussenwand (LWPOLYLINE), Tür als Block, Raumtext, Möbel-Layer.
fn arch_dxf(units: bool) -> String {
    let header = if units {
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n"
    } else {
        ""
    };
    format!(
        "{header}0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nTUER90\n10\n0\n20\n0\n0\nARC\n8\n0\n10\n0\n20\n0\n40\n0.9\n50\n0\n51\n90\n0\nENDBLK\n0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n\
         0\nLWPOLYLINE\n8\nA-WAND\n70\n1\n10\n0\n20\n0\n10\n6\n20\n0\n10\n6\n20\n4\n10\n0\n20\n4\n\
         0\nINSERT\n8\nA-TUER\n2\nTUER90\n10\n1\n20\n0\n\
         0\nTEXT\n8\nA-RAUM\n10\n3\n20\n2\n40\n0.25\n1\nBüro 3.12\n\
         0\nCIRCLE\n8\nA-MOEBEL\n10\n2\n20\n2\n40\n0.4\n\
         0\nENDSEC\n0\nEOF\n"
    )
}

/// Paket 71: `dxf.import` – Architekten-DXF als hellgraue Unterlage im Plan.
#[test]
fn dxf_underlay_in_plan() {
    let Some((d, mut s)) = setup() else { return };
    std::fs::write(d.path().join("arch.dxf"), arch_dxf(true)).expect("dxf");
    let env = s
        .call(
            "dxf.import",
            json!({"path": "arch.dxf", "level": "level:3.OG", "layers": ["A-WAND", "A-TUER", "A-RAUM"],
                   "origin": xyz(20_000.0, 10_000.0), "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let r = &env["result"];
    assert_eq!(r["id"], "UL-0001", "{r}");
    assert_eq!(r["unit"], "m", "{r}");
    assert_eq!(r["items"], 3, "{r}");
    assert_eq!(r["bbox"]["min"], json!([20000.0, 10000.0]), "{r}");
    assert_eq!(r["bbox"]["max"], json!([26000.0, 14000.0]), "{r}");
    let moebel = r["layers"]
        .as_array()
        .and_then(|a| a.iter().find(|l| l["name"] == "A-MOEBEL"))
        .cloned()
        .unwrap_or_default();
    assert_eq!(moebel["shown"], false, "{r}");
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(
        text.contains(r#"<polyline class="underlay" data-ref="UL-0001.layer[A-WAND]""#)
            && text.contains(
                r#"points="20000,-10000 26000,-10000 26000,-14000 20000,-14000 20000,-10000""#
            ),
        "Wand der Unterlage in mm"
    );
    assert!(text.contains(">Büro 3.12</text>"), "Raumtext");
    assert!(!text.contains("A-MOEBEL"), "Layer ausgeblendet");
    // Tür-Bogen (Block) mit Radius 900 mm um (21000, 10000)
    assert!(
        text.contains(r#"points="21900,-10000 21886,-10156"#),
        "Block aufgelöst"
    );
}

/// Paket 71: Fehlerpfade von `dxf.import`.
#[test]
fn dxf_import_errors() {
    let Some((d, mut s)) = setup() else { return };
    std::fs::write(d.path().join("ohne.dxf"), arch_dxf(false)).expect("dxf");
    std::fs::write(d.path().join("bin.dxf"), b"AutoCAD Binary DXF\r\n\x1a\0").expect("bin");
    std::fs::write(d.path().join("plan.dwg"), b"AC1032").expect("dwg");
    let mut c = |v: Value| s.call("dxf.import", v).expect_err("Fehler erwartet");
    let e = c(json!({"path": "ohne.dxf", "level": "level:3.OG"}));
    assert_eq!(e["error"]["field"], "/unit", "{e}");
    let e = c(json!({"path": "ohne.dxf", "level": "level:3.OG", "unit": "m", "layers": ["X"]}));
    assert_eq!(e["error"]["field"], "/layers/0", "{e}");
    assert!(
        e["error"]["hint"].as_str().unwrap_or("").contains("A-WAND"),
        "{e}"
    );
    let e = c(json!({"path": "ohne.dxf", "level": "level:3.OG", "unit": "m", "cut": "1 m"}));
    assert_eq!(e["error"]["field"], "/cut", "{e}");
    let e = c(json!({"path": "bin.dxf", "level": "level:3.OG"}));
    assert_eq!(e["error"]["field"], "/path", "{e}");
    let e = c(json!({"path": "plan.dwg", "level": "level:3.OG"}));
    assert_eq!(e["error"]["field"], "/path", "{e}");
    let e = c(json!({"path": "fehlt.dxf", "level": "level:3.OG"}));
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
    let e = c(json!({"path": "ohne.dxf", "level": "PL-0099", "unit": "m"}));
    assert_eq!(err_code(&e), "E_NOT_FOUND", "{e}");
}

/// Paket 73: Gerät aus einem Hersteller-IFC (`library from-ifc`) im Plan als Grundriss Breite ×
/// Tiefe in Lage und Drehung, mit den vier Luftanschlüssen oben als Kreise; Kondensat bleibt weg.
#[test]
fn device_from_ifc_drawn_with_footprint_and_ports() {
    let Some((_d, mut s)) = setup() else { return };
    s.call(
        "library.load",
        json!({"types": ["lib:test.hersteller.tg_350_r"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let placed = s
        .call(
            "ahu.place",
            json!({"type": "lib:test.hersteller.tg_350_r", "size": "160",
                   "placement": {"point": {"xyz": ["22000 mm", "1500 mm", "12900 mm"]}, "rotation": 90},
                   "systems": {"port[b]": "subsystem:ZUL-1"},
                   "apply": true}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(placed["result"]["id"], "GR-0001", "{placed}");
    let ports = &placed["result"]["ports"];
    assert_eq!(ports.as_array().map(Vec::len), Some(6), "{placed}");
    assert!(
        placed["notes"].to_string().contains("1 von 6 Anschlüssen"),
        "{placed}"
    );
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    // 700 × 600, um 90° gedreht: x 21700…22300, y 1150…1850 (SVG-y negativ)
    let els: Vec<&str> = text
        .split('<')
        .filter(|l| l.contains(r#"data-ref="GR-0001""#))
        .collect();
    let poly = els
        .iter()
        .find(|l| l.starts_with("polygon"))
        .unwrap_or_else(|| panic!("kein Geräteumriss: {els:?}"));
    for p in ["22300,-1150", "22300,-1850", "21700,-1850", "21700,-1150"] {
        assert!(poly.contains(p), "Ecke {p} in {poly}");
    }
    // Paket 74: vier Stutzen Ø160 als Doppelkreis (je 37 Punkte), keine Kondensatanschlüsse;
    // der Zuluftstutzen (port[b] → ZUL-1) ist rot
    let circles: Vec<&&str> = els
        .iter()
        .filter(|l| l.starts_with("polyline") && l.matches(',').count() == 37)
        .collect();
    assert_eq!(circles.len(), 8, "vier Luftanschlüsse: {els:?}");
    assert_eq!(
        circles.iter().filter(|l| l.contains("sys-zul")).count(),
        2,
        "{circles:?}"
    );
    assert!(poly.contains("fill-device"), "Gerät grau: {poly}");
    // Beschriftungskasten statt Positionskreis
    assert!(text.contains(r#"data-ref="GR-0001.pos""#));
    for t in [
        ">Lüftungsgerät<",
        ">Fabrikat Musterlüftung<",
        ">Typ TG-350 R<",
    ] {
        assert!(text.contains(t), "{t}");
    }
    let pos = &svg["result"]["positions"][0];
    assert_eq!(pos["art"], "Gerät", "{pos}");
    assert_eq!(pos["manufacturer"], "Musterlüftung", "{pos}");
    assert_eq!(pos["type"], "TG-350 R", "{pos}");
}

/// Paket 73: Fehlerpfade von `ahu.place`.
#[test]
fn ahu_place_errors() {
    let Some((_d, mut s)) = setup() else { return };
    let base = json!({"type": "lib:test.hersteller.tg_350_r", "size": "160",
                      "placement": {"point": {"xyz": ["22000 mm", "1500 mm", "12900 mm"]}}});
    let call = |s: &mut S, patch: Value| {
        let mut inp = base.clone();
        for (k, v) in patch.as_object().expect("objekt") {
            inp[k] = v.clone();
        }
        s.call("ahu.place", inp).expect_err("Fehler erwartet")
    };
    let e = call(&mut s, json!({"systems": {"port[x]": "subsystem:ZUL-1"}}));
    assert_eq!(e["error"]["field"], "/systems/port[x]", "{e}");
    assert!(
        e["error"]["hint"]
            .as_str()
            .unwrap_or("")
            .contains("port[a]"),
        "{e}"
    );
    let e = call(&mut s, json!({"systems": {"port[a]": "level:3.OG"}}));
    assert_eq!(e["error"]["field"], "/systems/port[a]", "{e}");
    let e = call(
        &mut s,
        json!({"systems": {"port[a]": "subsystem:GIBTS-NICHT"}}),
    );
    assert_eq!(e["error"]["code"], "E_NOT_FOUND", "{e}");
    let e = call(
        &mut s,
        json!({"placement": {"insert_into": {"element": "EL-0001", "at": "EL-0001.achse.at[mm=1000]"}}}),
    );
    assert_eq!(e["error"]["field"], "/placement", "{e}");
    // Klappe ist kein Gerät
    let e = call(
        &mut s,
        json!({"type": "lib:test.bauteil.klappe", "size": "250"}),
    );
    assert_eq!(e["error"]["field"], "/category", "{e}");
}

#[test]
fn ahu_place_doc_examples_are_contracts() {
    let Some((_d, mut s)) = setup() else { return };
    let entry = stk_catalog::Catalog::get("ahu.place").expect("eintrag");
    let exs = stk_catalog::contract::doc_examples(entry).unwrap_or_else(|x| panic!("{x}"));
    for ex in &exs {
        stk_catalog::schema::validate(&(entry.input_schema)(), &ex.input)
            .unwrap_or_else(|v| panic!("{v:?}"));
    }
    let mut inp = exs[0].input.clone();
    inp["apply"] = json!(true);
    let env = s.call("ahu.place", inp).unwrap_or_else(|e| panic!("{e}"));
    let want = exs[0].output.as_ref().expect("Ausgabe");
    for k in ["id", "placement", "elements", "connectors", "ports_open"] {
        assert_eq!(env["result"][k], want["result"][k], "{k}");
    }
}

/// Paket 79/81: Steigleitung, die das Geschoss nach oben verlässt: Doppelkreis und Kasten
/// «ZUL (n.o.)» wie in den Lüftungsplänen des Auftraggebers; der Bogen bekommt dann keinen
/// eigenen Hinweis.
#[test]
fn riser_gets_note() {
    let Some((d, mut s)) = setup() else { return };
    s.call(
        "duct.create_polyline",
        json!({"type": "lib:test.rund.rohr", "size": "160", "system": "subsystem:ZUL-1",
               "route": {"points": [{"xyz": ["20500 mm", "600 mm", "12800 mm"]},
                                    {"xyz": ["22500 mm", "600 mm", "12800 mm"]},
                                    {"xyz": ["22500 mm", "600 mm", "14500 mm"]}]},
               "fittings": {"mode": "auto", "connectors": "auto"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    let els: Vec<&str> = text.split('<').filter(|l| l.contains(".steig\"")).collect();
    assert!(
        els.iter()
            .any(|l| l.starts_with("rect") && l.contains("box")),
        "{els:?}"
    );
    assert!(text.contains(">ZUL (n.o.)<"), "{els:?}");
    assert!(!text.contains("Bogen nach"), "kein doppelter Hinweis");
    // Paket 80: geschnittene Wände schraffiert
    assert!(
        text.contains(r#"<polyline class="hatch" data-ref="WD-0002""#),
        "Wandschraffur"
    );
    // im PDF ebenso
    let pl = plan(
        &mut s,
        json!({"area": {"from": xyz(19_000.0, -1_000.0), "to": xyz(25_000.0, 4_000.0)}}),
    )
    .unwrap_or_else(|e| panic!("{e}"))["result"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    s.call(
        "pdf.export",
        json!({"view": pl, "path": "steig.pdf", "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let bytes = std::fs::read(d.path().join("steig.pdf")).expect("pdf");
    // Klammern stehen im PDF-String maskiert
    assert!(String::from_utf8_lossy(&bytes).contains(r"ZUL \(n.o.\)"));
}

/// Paket 79/81: Senkrechter Schenkel, der im Geschoss bleibt (z. B. hinunter auf ein Gerät
/// ohne Port darunter): «Bogen nach unten» im Kasten, kein Steigzonen-Kasten.
#[test]
fn vertical_bend_inside_level_gets_note() {
    let Some((_d, mut s)) = setup() else { return };
    s.call(
        "duct.create_polyline",
        json!({"type": "lib:test.rund.rohr", "size": "160", "system": "subsystem:ZUL-1",
               "route": {"points": [{"xyz": ["20500 mm", "600 mm", "12800 mm"]},
                                    {"xyz": ["22500 mm", "600 mm", "12800 mm"]},
                                    {"xyz": ["22500 mm", "600 mm", "11800 mm"]}]},
               "fittings": {"mode": "auto", "connectors": "auto"}, "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(text.contains(">Bogen nach unten<"), "Bogen-Hinweis");
    assert!(!text.contains(".steig\""), "bleibt im Geschoss");
}

/// Paket 82: Gedämmter Strang bekommt den Kasten «Thermisch 50mm» (Schreibweise aus den
/// Montageplänen des Auftraggebers); «Ø 160» mit Leerzeichen.
#[test]
fn insulated_run_gets_note() {
    let Some((_d, mut s)) = setup() else { return };
    s.call(
        "duct.create",
        json!({"type": "lib:test.rund.rohr", "size": "160", "system": "subsystem:ZUL-1",
               "route": {"points": [{"xyz": ["20600 mm", "1500 mm", "0 mm"]},
                                    {"xyz": ["23600 mm", "1500 mm", "0 mm"]}],
                         "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-300 mm"}},
               "insulation": {"type": "lib:test.waermedaemmung", "thickness": "50 mm"},
               "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    let els: Vec<&str> = text
        .split('<')
        .filter(|l| l.contains(".daemmung\""))
        .collect();
    assert!(
        els.iter()
            .any(|l| l.starts_with("rect") && l.contains("box")),
        "{els:?}"
    );
    assert!(text.contains(">Thermisch 50mm<"), "{els:?}");
    assert!(text.contains("Ø 160  UK"), "Ø mit Leerzeichen");
}

#[test]
fn dampers_drawn_like_legend() {
    let Some((_d, mut s)) = setup() else { return };
    s.call(
        "library.load",
        json!({"types": ["lib:test.bauteil.klappe", "lib:test.bauteil.regler"], "apply": true}),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mut el = "EL-0001".to_string();
    for (cat, ty) in [
        ("fire_damper", "klappe"),
        ("vav", "regler"),
        ("damper", "klappe"),
    ] {
        let r = s
            .call(
                "part.place",
                json!({"category": cat, "type": format!("lib:test.bauteil.{ty}"), "size": "250",
                       "placement": {"insert_into": {"element": el, "at": format!("{el}.achse.at[mm=1000]")}},
                       "apply": true}),
            )
            .unwrap_or_else(|e| panic!("{ty}: {e}"));
        el = r["result"]["elements"][0]
            .as_str()
            .expect("Restkanal")
            .to_string();
    }
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    // Brandschutzklappe rot wie in der Legende der Montagepläne
    assert!(text.contains("class=\"bsk\""), "BSK rot");
    // Variante B (Entscheid 17.12.): grau gefüllt, Kasten «Hersteller / Typ» statt Positionskreis
    assert!(
        text.contains(r#"<polygon class="fill-device" data-ref="BK-0001""#),
        "Klappe grau gefüllt"
    );
    assert!(text.contains(">Testklappe rund Ø 250<"), "Kasten Typ");
    assert!(text.contains(">Test<"), "Kasten Hersteller");
    let arts: Vec<&str> = svg["result"]["positions"]
        .as_array()
        .map(|a| a.iter().filter_map(|p| p["art"].as_str()).collect())
        .unwrap_or_default();
    for want in [
        "Brandschutzklappe",
        "Volumenstromregler variabel",
        "Drosselklappe",
    ] {
        assert!(arts.contains(&want), "{want}: {arts:?}");
    }
}

#[test]
fn exhaust_air_brown_like_legend() {
    // Farblegende der Montagepläne: FOL braun (#993300), Füllung hell
    let Some((_d, mut s)) = setup() else { return };
    let svg = s
        .call(
            "view.render_svg",
            json!({"level": "level:3.OG", "style": "plan"}),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let text = svg["result"]["svg"].as_str().unwrap_or("");
    assert!(text.contains(".sys-fol{stroke:#993300}"), "FOL braun");
    assert!(text.contains(".fill-fol{fill:#cc9980}"), "FOL hell gefüllt");
}
