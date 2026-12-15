//! Paket 17: Property-Tests B-12.6 für die Generatoren Kanal rund mit Verbindern.
//! Geschlossen und mannigfaltig (eigene Prüfung und Manifold), Port-Lage nach Z42 (0,01 mm),
//! verbundene Ports mit entgegengesetzter Normale, Transformation und LV95-Verschiebung.

use proptest::prelude::*;
use stk_geom::port::{Transform, dist, dot, norm};
use stk_geom::{
    ConnectorKind, Gender, Joint, PORT_TOLERANCE, Part, Port, Shape, bend_round, connector_for,
    connector_round, duct_round, generators, mate, port_table, reducer_round,
};

type Case = (Port, Port, Result<Option<ConnectorKind>, &'static str>);

const D: [f64; 8] = [0.1, 0.125, 0.16, 0.2, 0.25, 0.315, 0.4, 0.63];
const ANGLES: [f64; 5] = [15.0, 30.0, 45.0, 60.0, 90.0];

fn check_body(p: &Part) {
    let b = &p.body;
    assert!(b.is_closed_manifold(), "{}: nicht geschlossen", p.generator);
    assert!(!b.has_degenerate(), "{}: entartete Dreiecke", p.generator);
    assert!(b.volume() > 0.0, "{}: Orientierung", p.generator);
    let m = b
        .to_manifold()
        .unwrap_or_else(|| panic!("{}: Manifold lehnt ab", p.generator));
    let rel = (m.volume() - b.volume()).abs() / b.volume();
    assert!(rel < 1e-9, "{}: Manifold-Volumen {rel}", p.generator);
    for port in &p.ports {
        assert!((norm(port.normal) - 1.0).abs() < 1e-12);
    }
}

/// Fläche des Tessellierungs-Polygons (exakt für das Netz).
fn poly_area(d: f64) -> f64 {
    let n = generators::segments(d) as f64;
    let r = d / 2.0;
    0.5 * n * r * r * libm_sin(2.0 * std::f64::consts::PI / n)
}

fn libm_sin(x: f64) -> f64 {
    x.sin()
}

proptest! {
    #[test]
    fn duct_closed_ports_volume(di in 0usize..8, l in 0.05f64..6.0) {
        let d = D[di];
        let p = duct_round(d, l);
        check_body(&p);
        prop_assert!(((p.body.volume() - poly_area(d) * l) / (poly_area(d) * l)).abs() < 1e-9);
        let (a, b) = (p.port("port[a]").expect("port[a]"), p.port("port[b]").expect("port[b]"));
        prop_assert!(dist(b.position, [l, 0.0, 0.0]) < PORT_TOLERANCE);
        prop_assert!((dot(a.normal, b.normal) + 1.0).abs() < 1e-12);
        prop_assert_eq!(a.gender, Gender::Female);
    }

    #[test]
    fn bend_closed_and_port_b_on_arc(di in 0usize..8, ai in 0usize..5, rk in 1.0f64..2.0, ins in 0.0f64..0.08) {
        let d = D[di];
        let r = d * rk;
        let a = ANGLES[ai];
        let p = bend_round(d, r, a, ins);
        check_body(&p);
        let t = a.to_radians();
        let want = [r * t.sin() + ins * t.cos(), r - r * t.cos() + ins * t.sin(), 0.0];
        let b = p.port("port[b]").expect("port[b]");
        prop_assert!(dist(b.position, want) < PORT_TOLERANCE, "{:?} {:?}", b.position, want);
        prop_assert!((dot(b.normal, [t.cos(), t.sin(), 0.0]) - 1.0).abs() < 1e-12);
        let pa = p.port("port[a]").expect("port[a]");
        prop_assert!((dot(pa.normal, b.normal) - (-(t.cos()))).abs() < 1e-12);
        // Volumen nahe Pappus (Polygonquerschnitt × Achslänge).
        let v = poly_area(d) * (r * t + 2.0 * ins);
        prop_assert!(((p.body.volume() - v) / v).abs() < 0.02);
    }

    #[test]
    fn reducer_and_connectors_closed(di in 0usize..7, l in 0.08f64..0.4) {
        let (d1, d2) = (D[di + 1], D[di]);
        check_body(&reducer_round(d1, d2, l, 0.03));
        for k in [ConnectorKind::Nipple, ConnectorKind::Socket] {
            let c = connector_round(k, d1, l, 0.04);
            check_body(&c);
            prop_assert!((dist(c.ports[0].position, c.ports[1].position) - l).abs() < PORT_TOLERANCE);
        }
    }

    /// Zug Rohr → Nippel → Rohr → Muffe-freier Bogen: verbundene Ports gleiche Lage (Z42),
    /// entgegengesetzte Normale, gleicher Querschnitt.
    #[test]
    fn mated_chain(di in 0usize..8, l1 in 0.3f64..3.0, ai in 0usize..5, rot in 0.0f64..360.0) {
        let d = D[di];
        let start = Transform::rot_z(rot, [2_600_000.0, 1_200_000.0, 3.1]);
        let duct = duct_round(d, l1);
        let duct_b = start.port(duct.port("port[b]").expect("port[b]"));
        let nip = connector_round(ConnectorKind::Nipple, d, 0.08, 0.04);
        let tn = mate(nip.port("port[a]").expect("port[a]"), &duct_b);
        let nip_a = tn.port(nip.port("port[a]").expect("port[a]"));
        prop_assert!(dist(nip_a.position, duct_b.position) < PORT_TOLERANCE);
        prop_assert!((dot(nip_a.normal, duct_b.normal) + 1.0).abs() < 1e-9);
        let nip_b = tn.port(nip.port("port[b]").expect("port[b]"));
        let bend = bend_round(d, d, ANGLES[ai], 0.04);
        let tb = mate(bend.port("port[a]").expect("port[a]"), &nip_b);
        let bend_a = tb.port(bend.port("port[a]").expect("port[a]"));
        prop_assert!(dist(bend_a.position, nip_b.position) < PORT_TOLERANCE);
        prop_assert!((dot(bend_a.normal, nip_b.normal) + 1.0).abs() < 1e-9);
        prop_assert_eq!(bend_a.shape, nip_b.shape);
        // Nippel (male) in Bogen (male) wäre falsch: Regel verlangt eine Muffe.
        prop_assert_eq!(connector_for(&nip_b, &bend_a), Ok(Some(ConnectorKind::Socket)));
    }

    /// Transformation kommutiert mit dem Generator (1e-6 m), auch bei LV95-Koordinaten.
    #[test]
    fn transform_commutes(di in 0usize..8, ai in 0usize..5, rot in 0.0f64..360.0) {
        let d = D[di];
        let t = Transform::rot_z(rot, [2_600_000.0, 1_200_000.0, 0.0]);
        let p = bend_round(d, 1.5 * d, ANGLES[ai], 0.03);
        let moved: Vec<_> = p.ports.iter().map(|q| t.port(q)).collect();
        let back = Transform::rot_z(-rot, [0.0; 3]);
        for (orig, m) in p.ports.iter().zip(&moved) {
            let local = back.point([m.position[0] - 2_600_000.0, m.position[1] - 1_200_000.0, m.position[2]]);
            prop_assert!(dist(local, orig.position) < 1e-6);
        }
    }
}

fn port(shape: Shape, joint: Joint, gender: Gender, medium: &str) -> Port {
    Port {
        name: "port[a]".into(),
        position: [0.0; 3],
        normal: [1.0, 0.0, 0.0],
        shape,
        joint,
        gender,
        insertion: 0.0,
        overhang: 0.0,
        medium: medium.into(),
    }
}

/// Verbinder-Regel an 10 Fällen (Abnahme Paket 17).
#[test]
fn connector_rule_ten_cases() {
    let r = |d: f64| Shape::Round { d };
    let q = |b: f64, h: f64| Shape::Rect { b, h };
    let any = "wie Anschluss";
    let cases: [Case; 10] = [
        // 1 Rohr–Rohr: Nippel
        (
            port(r(0.25), Joint::Push, Gender::Female, any),
            port(r(0.25), Joint::Push, Gender::Female, any),
            Ok(Some(ConnectorKind::Nipple)),
        ),
        // 2 Bogen–Bogen: Muffe
        (
            port(r(0.25), Joint::Push, Gender::Male, any),
            port(r(0.25), Joint::Push, Gender::Male, any),
            Ok(Some(ConnectorKind::Socket)),
        ),
        // 3 Bogen in Rohr: direkt
        (
            port(r(0.16), Joint::Push, Gender::Male, any),
            port(r(0.16), Joint::Push, Gender::Female, any),
            Ok(None),
        ),
        // 4 Rohr auf Bogen: direkt (Reihenfolge egal)
        (
            port(r(0.16), Joint::Push, Gender::Female, any),
            port(r(0.16), Joint::Push, Gender::Male, any),
            Ok(None),
        ),
        // 5 Flansch–Flansch eckig: Flanschpaar
        (
            port(q(0.4, 0.2), Joint::Flange, Gender::Neutral, any),
            port(q(0.4, 0.2), Joint::Flange, Gender::Neutral, any),
            Ok(Some(ConnectorKind::FlangePair)),
        ),
        // 6 Durchmesser verschieden: Reduktion nötig
        (
            port(r(0.25), Joint::Push, Gender::Female, any),
            port(r(0.2), Joint::Push, Gender::Female, any),
            Err("Dimension"),
        ),
        // 7 rund an eckig: Übergang nötig
        (
            port(r(0.25), Joint::Push, Gender::Female, any),
            port(q(0.25, 0.25), Joint::Push, Gender::Female, any),
            Err("Querschnittsform"),
        ),
        // 8 Steck an Flansch
        (
            port(q(0.4, 0.2), Joint::Push, Gender::Male, any),
            port(q(0.4, 0.2), Joint::Flange, Gender::Neutral, any),
            Err("Verbindungsart"),
        ),
        // 9 Medium Luft an Wasser
        (
            port(r(0.1), Joint::Push, Gender::Female, "Luft"),
            port(r(0.1), Joint::Push, Gender::Female, "Wasser"),
            Err("Medium"),
        ),
        // 10 eckig gleich, aber gedreht (400x200 vs 200x400): passt nicht
        (
            port(q(0.4, 0.2), Joint::Flange, Gender::Neutral, any),
            port(q(0.2, 0.4), Joint::Flange, Gender::Neutral, any),
            Err("Dimension"),
        ),
    ];
    for (i, (a, b, want)) in cases.iter().enumerate() {
        let got = connector_for(a, b);
        match want {
            Ok(k) => assert_eq!(got.as_ref().ok(), Some(k), "Fall {}", i + 1),
            Err(w) => {
                let e = got.expect_err("Fehler erwartet").to_string();
                assert!(e.contains(w), "Fall {}: {e}", i + 1);
            }
        }
    }
}

#[test]
fn cut_length_from_insertion() {
    // Rohr zwischen zwei Bögen mit Stutzen 40 mm: 1'000 mm Portabstand → 1'080 mm Schnitt.
    assert!((generators::cut_length(1.0, 0.04, 0.04) - 1.08).abs() < 1e-12);
    // Ein Ende an Nippel (Nippel greift 40 mm), anderes an Bogen (30 mm).
    assert!((generators::cut_length(2.5, 0.04, 0.03) - 2.57).abs() < 1e-12);
}

#[test]
fn port_table_is_deterministic() {
    let rows = || {
        D.iter()
            .flat_map(|&d| {
                [
                    (format!("rohr {d}"), duct_round(d, 1.0)),
                    (format!("bogen90 {d}"), bend_round(d, d, 90.0, 0.04)),
                    (
                        format!("nippel {d}"),
                        connector_round(ConnectorKind::Nipple, d, 0.08, 0.04),
                    ),
                ]
            })
            .collect::<Vec<_>>()
    };
    let a = port_table(&rows());
    assert_eq!(a, port_table(&rows()));
    assert!(a.lines().count() == 1 + D.len() * 6);
    assert!(
        a.contains("bogen90 0.25;gen:bogen_rund;port[b];250;290;0;0;1;0;Ø250;Push;Male;40"),
        "{a}"
    );
}
