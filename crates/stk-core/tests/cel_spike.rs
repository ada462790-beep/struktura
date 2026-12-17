//! Paket 14: CEL-Spike (G4b). 30 Fälle aus Abfrage (10), Prüfregel (10) und Port-Schablone (10)
//! nach B-4.5, dazu Prüfungen beim Kompilieren, Kostenmodell und Leistung (10'000 Entitäten).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use stk_core::cel::{self, COST_LIMIT, CelEnv, FORMULA_VARS, QUERY_VARS};
use stk_foundation::id::{EntityId, ShortId};
use stk_model::{Component, Entity, Relation, State};

fn uid(n: u128) -> EntityId {
    EntityId(uuid::Uuid::from_u128(n))
}

struct Fx {
    st: State,
    next: u128,
}

impl Fx {
    fn ent(&mut self, sid: &str, cat: &str, name: Option<&str>, comps: Value) -> EntityId {
        self.next += 1;
        let id = uid(self.next);
        let components: BTreeMap<String, Component> = comps
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), Component::new(1, v.clone())))
                    .collect()
            })
            .unwrap_or_default();
        let e = Entity {
            id,
            short_id: Some(sid.parse::<ShortId>().expect("sid")),
            category: cat.into(),
            name: name.map(str::to_string),
            ref_model: None,
            components,
        };
        self.st.entities.insert(id, Arc::new(e));
        id
    }

    fn rel(&mut self, from: EntityId, rtype: &str, to: EntityId) {
        self.next += 1;
        let id = uid(self.next);
        self.st.relations.insert(
            id,
            Arc::new(Relation {
                id,
                rtype: rtype.into(),
                from,
                from_part: None,
                to,
                to_part: None,
                attrs: None,
            }),
        );
    }
}

/// Kleines Lüftungsmodell: zwei Geschosse, Zuluftsystem mit drei Teilstrecken, zwei Räume, eine
/// Referenzwand mit Brandschutz-Pset.
fn fixture() -> (State, BTreeMap<&'static str, EntityId>) {
    let mut f = Fx {
        st: State::default(),
        next: 0,
    };
    let mut ids = BTreeMap::new();
    let eg = f.ent(
        "GE-0001",
        "level",
        Some("EG"),
        json!({"level": {"fbok": "0 mm", "order": 0}}),
    );
    let og = f.ent(
        "GE-0002",
        "level",
        Some("1.OG"),
        json!({"level": {"fbok": "3000 mm", "order": 1}}),
    );
    let zul = f.ent(
        "SY-0001",
        "system",
        Some("ZUL-1"),
        json!({"system": {"kind": "ZUL", "medium": "Luft"}}),
    );
    let abl = f.ent(
        "SY-0002",
        "system",
        Some("ABL-1"),
        json!({"system": {"kind": "ABL", "medium": "Luft"}}),
    );
    let ts1 = f.ent("TS-0001", "segment", None, json!({
        "segment": {"section": "Ø250 mm", "flow": "620 m3/h", "length": "4200 mm", "shape": "round"},
        "insulation": {"thickness": "30 mm", "kind": "Mineralwolle"}}));
    let ts2 = f.ent("TS-0002", "segment", None, json!({
        "segment": {"section": "Ø200 mm", "flow": "350 m3/h", "length": "2400 mm", "shape": "round"}}));
    let ts3 = f.ent("TS-0003", "segment", None, json!({
        "segment": {"section": "400x200 mm", "flow": {"value": 900, "unit": "m3/h"}, "length": "1800 mm", "shape": "rect"}}));
    let ts4 = f.ent("TS-0004", "segment", None, json!({
        "segment": {"section": "Ø160 mm", "flow": "180 m3/h", "length": "900 mm", "shape": "round"}}));
    let r1 = f.ent(
        "RM-0001",
        "space",
        Some("Büro 1.01"),
        json!({
        "space": {"usage": "Büro", "area": "24.5 m2", "airflow_target": "120 m3/h", "persons": 2}}),
    );
    let r2 = f.ent("RM-0002", "space", Some("Sitzung 1.02"), json!({
        "space": {"usage": "Sitzung", "area": "36 m2", "airflow_target": "360 m3/h", "persons": 10}}));
    let wall = f.ent("EL-0100", "wall", Some("Wand Achse B"), json!({
        "provenance": {"mode": "reference", "ifc_class": "IfcWall",
                       "psets": {"Pset_WallCommon": {"FireRating": "EI 60", "IsExternal": false}}}}));
    for (s, l) in [
        (ts1, eg),
        (ts2, eg),
        (ts3, og),
        (ts4, og),
        (r1, og),
        (r2, og),
        (wall, og),
    ] {
        f.rel(s, "contained_in", l);
    }
    for t in [ts1, ts2, ts3] {
        f.rel(t, "part_of", zul);
    }
    f.rel(ts4, "part_of", abl);
    f.rel(ts2, "serves", r1);
    f.rel(ts3, "serves", r1);
    f.rel(ts3, "serves", r2);
    // Referenzschicht (A20)
    if let Some(w) = f.st.entities.get(&wall).cloned() {
        let mut w = (*w).clone();
        w.ref_model = Some(uid(9999));
        f.st.entities.insert(wall, Arc::new(w));
    }
    for (k, v) in [
        ("eg", eg),
        ("og", og),
        ("zul", zul),
        ("ts1", ts1),
        ("ts2", ts2),
        ("ts3", ts3),
        ("ts4", ts4),
        ("r1", r1),
        ("r2", r2),
        ("wall", wall),
    ] {
        ids.insert(k, v);
    }
    (f.st, ids)
}

fn env() -> CelEnv {
    CelEnv::new(Arc::new(fixture().0), cel::resolve_ref)
}

/// Kurz-IDs aller Entitäten, für die der Ausdruck wahr ist.
fn query(env: &CelEnv, src: &str) -> Vec<String> {
    let c = env
        .compile(src, QUERY_VARS, "/where")
        .unwrap_or_else(|e| panic!("{src}: {}", e.message));
    assert!(c.cost <= COST_LIMIT);
    let mut out: Vec<String> = env
        .state()
        .entities
        .values()
        .filter(|e| env.eval_entity(&c, e).unwrap_or(false))
        .filter_map(|e| e.short_id.map(|s| s.to_string()))
        .collect();
    out.sort();
    out
}

// --------------------------------------------------------------------------------------------
// Abfrage (10)

#[test]
fn abfrage_10_faelle() {
    let env = env();
    let cases: [(&str, &[&str]); 10] = [
        (
            "e.category == 'segment'",
            &["TS-0001", "TS-0002", "TS-0003", "TS-0004"],
        ),
        (
            "e.category == 'segment' && system_of(e) == ref('system:ZUL-1')",
            &["TS-0001", "TS-0002", "TS-0003"],
        ),
        (
            "has(e.segment) && level_of(e) == ref('level:1.OG')",
            &["TS-0003", "TS-0004"],
        ),
        (
            "has(e.segment) && e.segment.flow > q('500 m3/h')",
            &["TS-0001", "TS-0003"],
        ),
        (
            "has(e.segment) && e.segment.flow >= q('0.1 m3/s')",
            &["TS-0001", "TS-0003"],
        ),
        ("has(e.space) && e.space.usage == 'Büro'", &["RM-0001"]),
        (
            "has(e.space) && e.space.airflow_target / q('1 m3/h') > e.space.area / q('1 m2') && e.space.persons >= 5",
            &["RM-0002"],
        ),
        ("is_reference(e)", &["EL-0100"]),
        (
            "has(e.segment) && related(e, 'serves').exists(r, r.space.usage == 'Sitzung')",
            &["TS-0003"],
        ),
        (
            "has(e.segment) && !has(e.insulation) && e.segment.shape == 'round' && system_of(e).system.kind == 'ABL'",
            &["TS-0004"],
        ),
    ];
    for (src, want) in cases {
        assert_eq!(query(&env, src), want, "{src}");
    }
}

// --------------------------------------------------------------------------------------------
// Prüfregel (10): applies + check, Meldungsschablone

struct Rule {
    applies: &'static str,
    check: &'static str,
    /// Kurz-IDs, die gelten und die Prüfung NICHT bestehen.
    fails: &'static [&'static str],
}

#[test]
fn pruefregel_10_faelle() {
    let env = env();
    let rules = [
        // 1 Büroregel aus B-4.5: ohne gültigen CalcRun ist calc(…) null → bestanden.
        Rule {
            applies: "e.category == 'segment' && system_of(e).system.kind == 'ZUL'",
            check: "calc(e, 'pressure_drop') == null || calc(e, 'pressure_drop').velocity <= q('6 m/s')",
            fails: &[],
        },
        // 2 Mindestdämmung Zuluft rund
        Rule {
            applies: "has(e.segment) && system_of(e).system.kind == 'ZUL' && e.segment.shape == 'round'",
            check: "has(e.insulation) && e.insulation.thickness >= q('30 mm')",
            fails: &["TS-0002"],
        },
        // 3 Luftmenge je Fläche Büro ≤ 6 m3/h·m2 (als Verhältnis mit Zahlen)
        Rule {
            applies: "has(e.space)",
            check: "(e.space.airflow_target / q('1 m3/h')) / (e.space.area / q('1 m2')) <= 6.0",
            fails: &["RM-0002"],
        },
        // 4 Personen-Luftmenge ≥ 36 m3/h je Person
        Rule {
            applies: "has(e.space) && e.space.persons > 0",
            check: "e.space.airflow_target >= q('36 m3/h') * e.space.persons",
            fails: &[],
        },
        // 5 Teilstrecken müssen einem System angehören
        Rule {
            applies: "e.category == 'segment'",
            check: "system_of(e) != null",
            fails: &[],
        },
        // 6 Maximale Länge einer Teilstrecke 4 m
        Rule {
            applies: "has(e.segment)",
            check: "e.segment.length <= q('4 m')",
            fails: &["TS-0001"],
        },
        // 7 Referenzwand: Feuerwiderstand gesetzt
        Rule {
            applies: "is_reference(e) && e.category == 'wall'",
            check: "has(e.provenance.psets.Pset_WallCommon.FireRating) && e.provenance.psets.Pset_WallCommon.FireRating.startsWith('EI')",
            fails: &[],
        },
        // 8 Jede Zuluft-Teilstrecke im 1.OG versorgt mindestens einen Raum
        Rule {
            applies: "has(e.segment) && level_of(e) == ref('level:1.OG') && system_of(e).system.kind == 'ZUL'",
            check: "size(related(e, 'serves')) >= 1",
            fails: &[],
        },
        // 9 Summe der Soll-Luftmengen versorgter Räume ≤ Luftmenge der Teilstrecke
        Rule {
            applies: "has(e.segment) && size(related(e, 'serves')) > 0",
            check: "related(e, 'serves').all(r, r.space.airflow_target <= e.segment.flow)",
            fails: &[],
        },
        // 10 Runde Querschnitte nur in Reihe (Kreis-Literal-Vergleich, Grössen mit Einheit)
        Rule {
            applies: "has(e.segment) && e.segment.shape == 'round'",
            check: "e.segment.section in [q('Ø160 mm'), q('Ø200 mm'), q('Ø250 mm'), q('Ø315 mm')]",
            fails: &[],
        },
    ];
    for (i, r) in rules.iter().enumerate() {
        let a = env
            .compile(r.applies, QUERY_VARS, "/applies")
            .unwrap_or_else(|e| panic!("{i}: {}", e.message));
        let c = env
            .compile(r.check, QUERY_VARS, "/check")
            .unwrap_or_else(|e| panic!("{i}: {}", e.message));
        let mut fails: Vec<String> = Vec::new();
        for e in env.state().entities.values() {
            if env
                .eval_entity(&a, e)
                .unwrap_or_else(|m| panic!("Regel {}: applies {m}", i + 1))
            {
                let ok = env
                    .eval_entity(&c, e)
                    .unwrap_or_else(|m| panic!("Regel {}: check {m}", i + 1));
                if !ok {
                    fails.push(e.short_id.map(|s| s.to_string()).unwrap_or_default());
                }
            }
        }
        fails.sort();
        assert_eq!(fails, r.fails, "Regel {}", i + 1);
    }
    // Meldungsschablone (B-4.5): {{cel}}, einfache Klammern sind Text.
    let (st, ids) = fixture();
    let ts1 = st.entities.get(&ids["ts1"]).cloned().expect("ts1");
    let msg = cel::render_message(
        &env,
        "Teilstrecke {{e.short_id}} {Länge} {{e.segment.length}} über 4 m, Luftmenge {{e.segment.flow}}",
        &ts1,
    )
    .expect("render");
    assert_eq!(
        msg,
        "Teilstrecke TS-0001 {Länge} 4200 mm über 4 m, Luftmenge 620 m3/h"
    );
}

// --------------------------------------------------------------------------------------------
// Port-Schablone (10): Formeln mit `size`, `type`, `host`, `level` (B-4.5, B-4.6)

#[test]
fn port_schablone_10_faelle() {
    let env = env();
    let (st, ids) = fixture();
    let host = st.entities.get(&ids["ts2"]).cloned().expect("host");
    let level = st.entities.get(&ids["eg"]).cloned().expect("level");
    let size = json!({"d": "250 mm", "l": "500 mm", "insertion_depth": "60 mm", "flange": "20 mm",
                      "r": "250 mm", "angle": 90, "d2": "200 mm"});
    let typ = json!({"connection": "steckmuffe", "socket_depth": "60 mm", "wall": "0.6 mm"});
    let cases: [(&str, Value); 10] = [
        ("size.d / 2", json!("125 mm")),
        ("-size.l / 2", json!("-250 mm")),
        ("size.l / 2 - size.insertion_depth", json!("190 mm")),
        ("size.d + size.flange * 2", json!("290 mm")),
        ("round_up(size.d * 1.1, q('10 mm'))", json!("280 mm")),
        ("max(size.d2, q('100 mm'))", json!("200 mm")),
        ("size.r * (size.angle == 90 ? 1.0 : 0.5)", json!("250 mm")),
        (
            "type.connection == 'steckmuffe' ? type.socket_depth : q('0 mm')",
            json!("60 mm"),
        ),
        (
            "[size.l / 2, q('0 mm'), q('0 mm')]",
            json!(["250 mm", "0 mm", "0 mm"]),
        ),
        (
            "host.segment.section == q('Ø200 mm') && level.level.fbok == q('0 mm')",
            json!(true),
        ),
    ];
    for (src, want) in cases {
        let c = env
            .compile(src, FORMULA_VARS, "/frame")
            .unwrap_or_else(|e| panic!("{src}: {}", e.message));
        let got = env
            .eval_json(
                &c,
                &[
                    ("host", host.clone()),
                    ("level", level.clone()),
                    ("e", host.clone()),
                ],
                &[("size", size.clone()), ("type", typ.clone())],
            )
            .unwrap_or_else(|m| panic!("{src}: {m}"));
        assert_eq!(got, want, "{src}");
    }
}

// --------------------------------------------------------------------------------------------
// Prüfung beim Kompilieren, Laufzeitfehler, Kostenmodell

#[test]
fn compile_checks() {
    let env = env();
    let bad: [(&str, &str); 10] = [
        ("e.category ==", "Syntax"),
        ("q('6 m/s') > q('350 m3/h')", "Einheiten passen nicht"),
        ("q('350 m3/h') > 350", "reiner Zahl"),
        ("q('6 Meilen')", "unbekannt"),
        ("q(e.name)", "Text-Literal"),
        ("ref('level:99.OG') == level_of(e)", "unbekannt"),
        ("self.category == 'segment'", "«self» ist unbekannt"),
        (
            "within(e, ref('level:EG'), q('500 mm'))",
            "noch nicht verfügbar",
        ),
        ("frobnicate(e)", "gibt es in stk-cel v1 nicht"),
        ("2 * q('5 mm') > q('1 mm')", "Grösse vorn"),
    ];
    for (src, want) in bad {
        let e = env.compile(src, QUERY_VARS, "/where").expect_err(src);
        assert_eq!(e.code.code(), "E_VALIDATION", "{src}");
        assert_eq!(e.field.as_deref(), Some("/where"), "{src}");
        assert!(e.message.contains(want), "{src}: {}", e.message);
        assert!(e.message.starts_with("Spalte "), "{src}: {}", e.message);
    }
    // Spalte zeigt auf das fehlerhafte Literal (1-basiert).
    let e = env
        .compile("q('350 m3/h') > 350", QUERY_VARS, "/where")
        .expect_err("col");
    assert!(e.message.starts_with("Spalte 17:"), "{}", e.message);

    // Laufzeit: Dimension nicht literal erkennbar → Fehler beim Auswerten, nicht still falsch.
    let c = env
        .compile(
            "has(e.segment) && e.segment.flow > q('6 m/s')",
            QUERY_VARS,
            "/where",
        )
        .expect("compiles");
    let (st, ids) = fixture();
    let ts1 = st.entities.get(&ids["ts1"]).cloned().expect("ts1");
    let m = env.eval_entity(&c, &ts1).expect_err("dim");
    assert!(
        m.contains("Einheiten passen nicht: Volumenstrom und Geschwindigkeit"),
        "{m}"
    );
    // Grösse gegen Zahl, nicht literal erkennbar: Laufzeitfehler mit Hinweis auf q().
    let c = env
        .compile("e.segment.flow > 350", QUERY_VARS, "/where")
        .expect("compiles");
    let m = env.eval_entity(&c, &ts1).expect_err("zahl");
    assert!(m.contains("q("), "{m}");
    // Fehlende Komponente: Hinweis auf has().
    let c = env
        .compile("e.space.usage == 'Büro'", QUERY_VARS, "/where")
        .expect("compiles");
    let m = env.eval_entity(&c, &ts1).expect_err("missing");
    assert!(m.contains("has("), "{m}");
    // Nicht-boolesches Ergebnis.
    let c = env
        .compile("e.category", QUERY_VARS, "/where")
        .expect("compiles");
    assert!(
        env.eval_entity(&c, &ts1)
            .expect_err("bool")
            .contains("Wahrheitswert")
    );
}

#[test]
fn cost_model() {
    let env = env();
    let cheap = env
        .compile("e.category == 'segment'", QUERY_VARS, "/where")
        .expect("cheap");
    assert!(cheap.cost < 10, "{}", cheap.cost);
    assert!(cheap.reads.is_empty());
    let mid = env
        .compile(
            "related(e, 'serves').all(r, r.space.persons > 1)",
            QUERY_VARS,
            "/where",
        )
        .expect("mid");
    assert!(mid.cost > 100 && mid.cost <= COST_LIMIT, "{}", mid.cost);
    assert_eq!(
        mid.reads.iter().map(String::as_str).collect::<Vec<_>>(),
        ["related"]
    );
    // Zwei verschachtelte Comprehensions über je eine Liste: 100 × 100 Rumpfkosten > 10'000.
    let e = env
        .compile(
            "related(e, 'serves').all(r, related(r, 'serves').all(s, s.category == 'space'))",
            QUERY_VARS,
            "/where",
        )
        .expect_err("teuer");
    assert!(e.message.contains("zu teuer"), "{}", e.message);
    // Laufzeitbudget: grosse Liste wird abgebrochen (Iterationsbudget), nicht ausgewertet.
    let big: Vec<String> = (0..2000).map(|i| i.to_string()).collect();
    let src = format!("[{}].all(x, x >= 0)", big.join(","));
    let c = env
        .compile(&src, QUERY_VARS, "/where")
        .expect("statisch günstig, Liste literal");
    let (st, ids) = fixture();
    let ts1 = st.entities.get(&ids["ts1"]).cloned().expect("ts1");
    let m = env.eval_entity(&c, &ts1).expect_err("budget");
    assert!(m.contains("Iterationsbudget"), "{m}");
}

// --------------------------------------------------------------------------------------------
// Leistung: 10'000 Entitäten Nachfilter (B-4.5 offener Punkt 1, Z04 < 50 ms p95)

fn big_state(n: usize) -> State {
    let (mut st, ids) = fixture();
    let zul = ids["zul"];
    let og = ids["og"];
    for i in 0..n {
        let id = uid(100_000 + i as u128);
        let flow = 100 + (i % 900);
        let comps: BTreeMap<String, Component> = [(
            "segment".to_string(),
            Component::new(1, json!({"section": "Ø200 mm", "flow": format!("{flow} m3/h"), "length": "1500 mm", "shape": "round"})),
        )]
        .into_iter()
        .collect();
        st.entities.insert(
            id,
            Arc::new(Entity {
                id,
                short_id: None,
                category: "segment".into(),
                name: None,
                ref_model: None,
                components: comps,
            }),
        );
        for (k, (rt, to)) in [("contained_in", og), ("part_of", zul)]
            .into_iter()
            .enumerate()
        {
            let rid = uid(500_000 + (i * 2 + k) as u128);
            st.relations.insert(
                rid,
                Arc::new(Relation {
                    id: rid,
                    rtype: rt.into(),
                    from: id,
                    from_part: None,
                    to,
                    to_part: None,
                    attrs: None,
                }),
            );
        }
    }
    st
}

/// Messung für ADR-0004. Läuft im Release-Build: `cargo test --release -p stk-core --test
/// cel_spike -- --ignored --nocapture`.
#[test]
#[ignore = "Messung, nur im Release-Build aussagekräftig"]
fn perf_10k() {
    let st = Arc::new(big_state(10_000));
    let cases = [
        (
            "einfach",
            "e.category == 'segment' && e.segment.flow > q('500 m3/h')",
            11 * 499 + 2,
        ),
        (
            "mit Beziehungen",
            "e.category == 'segment' && system_of(e) == ref('system:ZUL-1') && level_of(e) == ref('level:1.OG') && e.segment.flow > q('500 m3/h')",
            11 * 499 + 1,
        ),
    ];
    let mut hits = 0;
    for (label, src, want) in cases {
        let mut times = Vec::new();
        for _ in 0..21 {
            let t = std::time::Instant::now();
            let env = CelEnv::new(st.clone(), cel::resolve_ref);
            let c = env.compile(src, QUERY_VARS, "/where").expect("compile");
            hits = st
                .entities
                .values()
                .filter(|e| env.eval_entity(&c, e).unwrap_or(false))
                .count();
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "perf_10k {label}: {} Entitäten, {hits} Treffer, Median {:.1} ms, p95 {:.1} ms, max {:.1} ms",
            st.entities.len(),
            times[10],
            times[19],
            times[20]
        );
        assert_eq!(hits, want, "{label}");
    }
    let _ = hits;
}
