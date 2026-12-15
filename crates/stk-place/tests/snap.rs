//! Paket 18: `model.snap_points` am Leitbeispiel (C §6.0, A V74) und Lage-Eigenschaften nach Z42
//! (≤ 0,1 mm). Braucht den IFC-Worker für den Import (lokal übersprungen, in CI Pflicht).

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use proptest::prelude::*;
use serde_json::{Value, json};
use stk_catalog::Extension;
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;
use stk_ifc::{EXTENSION, IfcWorker, WorkerConfig};

const Z42: f64 = 0.1; // mm

fn worker() -> Option<Arc<dyn Extension>> {
    let mut c = WorkerConfig::from_env();
    c.script = WorkerConfig::source_script();
    let w = IfcWorker::new(c);
    match w.call("ping", json!({})) {
        Ok(_) => Some(Arc::new(w)),
        Err(e) if std::env::var("STK_REQUIRE_IFCD").as_deref() == Ok("1") => {
            panic!("IFC-Worker verlangt, aber nicht verfügbar: {}", e.message)
        }
        Err(e) => {
            eprintln!("übersprungen, kein IFC-Worker: {}", e.message);
            None
        }
    }
}

/// Leitbeispiel einmal importieren; jeder Test bekommt eine Kopie der Projektdatei.
fn template() -> Option<&'static PathBuf> {
    static T: OnceLock<Option<(tempfile::TempDir, PathBuf)>> = OnceLock::new();
    T.get_or_init(|| {
        let w = worker()?;
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/ifc/leitbeispiel/leitbeispiel.ifc"),
            dir.path().join("leitbeispiel.ifc"),
        )
        .expect("copy");
        let path = dir.path().join("t.stk");
        let mut s = Session::create(
            &path,
            "PR-0001",
            SteppingClock::new(1_797_206_400_000, 1000),
            18,
            Principal::human("u:test"),
        )
        .expect("create");
        s.services.extensions.insert(EXTENSION.into(), w);
        s.planners
            .insert("ifc.import".into(), stk_ifc::import_planner());
        s.call(
            "level.create",
            json!({"name": "3.OG", "fbok": "10500 mm", "apply": true}),
        )
        .expect("3.OG");
        let env = s
            .call(
                "ifc.import",
                json!({"path": "leitbeispiel.ifc", "apply": true}),
            )
            .expect("import");
        assert_eq!(env["proposal"]["status"], json!("accepted"));
        drop(s);
        Some((dir, path))
    })
    .as_ref()
    .map(|(_, p)| p)
}

fn session() -> Option<(tempfile::TempDir, Session<SteppingClock>)> {
    let t = template()?;
    let dir = tempfile::tempdir().expect("tmp");
    let p = dir.path().join("p.stk");
    std::fs::copy(t, &p).expect("copy");
    let actor = stk_core::Actor::open(&p).expect("open");
    let mut s = Session::new(
        actor,
        SteppingClock::new(1_797_206_500_000, 1000),
        18,
        Principal::human("u:test"),
        None,
    );
    s.readers
        .insert("model.snap_points".into(), stk_place::snap_reader());
    Some((dir, s))
}

fn snap(s: &mut Session<SteppingClock>, input: Value) -> Vec<Value> {
    let env = s
        .call("model.snap_points", input)
        .unwrap_or_else(|e| panic!("{e}"));
    env["result"]["candidates"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn mm(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| s.strip_suffix(" mm"))
        .and_then(|s| s.parse().ok())
        .unwrap_or(f64::NAN)
}

fn find<'a>(c: &'a [Value], r: &Value) -> Option<&'a Value> {
    c.iter().find(|x| &x["ref"] == r)
}

#[test]
fn leitbeispiel_slab_and_beam_bottom_found() {
    let Some((_d, mut s)) = session() else { return };
    // 50 mm unter UK Rohdecke, zwischen den Achsen: «OK Kanal 50 mm unter UK Rohdecke».
    let c = snap(
        &mut s,
        json!({"near": {"xyz": ["9000 mm", "2000 mm", "13350 mm"]}, "radius": "500 mm"}),
    );
    let first = &c[0];
    assert_eq!(first["ref"], json!("DE-0001.uk"), "{c:?}");
    assert_eq!(first["kind"], json!("slab_bottom"));
    assert_eq!(first["z"], json!("13400 mm"));
    assert_eq!(first["distance"], json!("50 mm"));
    assert_eq!(first["bindable"], json!(true));
    assert!(
        first["snap_id"]
            .as_str()
            .is_some_and(|x| x.starts_with("snp_"))
    );
    // Unter dem Unterzug: UK Unterzug +2'700 ab FBOK 3.OG.
    let c = snap(
        &mut s,
        json!({"near": {"xyz": ["9000 mm", "6000 mm", "13150 mm"]}, "radius": "500 mm"}),
    );
    let tr = find(&c, &json!("TR-0001.uk")).expect("TR-0001.uk");
    assert_eq!(tr["kind"], json!("beam_bottom"));
    assert_eq!(tr["z"], json!("13200 mm"));
    // Achse 2 liegt genau über dem Suchpunkt (Abstand in der Ebene 0); unter den Flächen ist der
    // Unterzug am nächsten.
    let flat: Vec<&Value> = c.iter().filter(|x| x["z"].is_string()).collect();
    assert_eq!(flat[0]["ref"], json!("TR-0001.uk"));
    assert!(
        find(&c, &json!("DE-0001.uk")).is_some(),
        "Decke auch im Radius"
    );
}

#[test]
fn grid_intersection_and_axes() {
    let Some((_d, mut s)) = session() else { return };
    let c = snap(
        &mut s,
        json!({"near": {"intersect": ["grid:C", "grid:2"]}, "radius": "100 mm", "kinds": ["grid_intersection", "grid"]}),
    );
    let x = find(&c, &json!({"intersect": ["grid:2", "grid:C"]})).expect("Schnitt C/2");
    assert_eq!(x["xyz"][0], json!("12000 mm"));
    assert_eq!(x["xyz"][1], json!("6000 mm"));
    assert_eq!(x["distance"], json!("0 mm"));
    assert!(find(&c, &json!("grid:C")).is_some() && find(&c, &json!("grid:2")).is_some());
    // entlang Achse C: alle Schnitte auf C, nicht die Achse selbst.
    let c = snap(
        &mut s,
        json!({"near": {"xyz": [12000, 0, 0]}, "along": "grid:C", "radius": "10 mm", "kinds": ["grid_intersection"]}),
    );
    assert_eq!(c.len(), 4, "{c:?}");
}

#[test]
fn wall_sides_and_axis() {
    let Some((_d, mut s)) = session() else { return };
    let c = snap(
        &mut s,
        json!({"near": {"xyz": ["6300 mm", "9000 mm", "12000 mm"]}, "radius": "400 mm", "kinds": ["wall_face", "wall_axis"]}),
    );
    let xs: Vec<(String, f64)> = c
        .iter()
        .map(|x| {
            (
                x["ref"].as_str().unwrap_or("").to_string(),
                mm(&x["xyz"][0]),
            )
        })
        .collect();
    let side = |r: &str| xs.iter().find(|x| x.0 == r).map(|x| x.1).expect(r);
    let (a, b) = (side("WD-0001.seite.a"), side("WD-0001.seite.b"));
    let mut ab = [a, b];
    ab.sort_by(f64::total_cmp);
    assert!(
        (ab[0] - 5925.0).abs() <= Z42 && (ab[1] - 6075.0).abs() <= Z42,
        "{xs:?}"
    );
    assert!((side("WD-0001.achse") - 6000.0).abs() <= Z42);
    assert_eq!(
        c[0]["ref"],
        json!(if a > b {
            "WD-0001.seite.a"
        } else {
            "WD-0001.seite.b"
        })
    );
}

#[test]
fn filters_and_errors() {
    let Some((_d, mut s)) = session() else { return };
    let near = json!({"xyz": ["9000 mm", "6000 mm", "13150 mm"]});
    let c = snap(
        &mut s,
        json!({"near": near, "radius": "500 mm", "kinds": ["slab_bottom"]}),
    );
    assert!(c.iter().all(|x| x["kind"] == json!("slab_bottom")) && !c.is_empty());
    let c = snap(
        &mut s,
        json!({"near": near, "radius": "500 mm", "level": "level:3.OG", "kinds": ["beam_bottom"]}),
    );
    assert_eq!(c.len(), 1, "3.OG zugeordnet");
    for (input, code, field) in [
        (
            json!({"near": {"xyz": [0, 0]}}),
            "E_VALIDATION",
            "/near/xyz",
        ),
        (json!({"near": "DE-0001.uk"}), "E_VALIDATION", "/near"),
        (
            json!({"near": {"xyz": [0, 0, 0]}, "radius": "-5 mm"}),
            "E_VALIDATION",
            "/radius",
        ),
        (
            json!({"near": {"xyz": [0, 0, 0]}, "radius": "fünf"}),
            "E_UNIT",
            "/radius",
        ),
        (
            json!({"near": {"intersect": ["grid:X", "grid:1"]}}),
            "E_NOT_FOUND",
            "/near/intersect/0",
        ),
        (
            json!({"near": {"intersect": ["grid:A", "grid:B"]}}),
            "E_VALIDATION",
            "/near/intersect",
        ),
        (
            json!({"near": {"xyz": [0, 0, 0]}, "along": "TR-0001"}),
            "E_VALIDATION",
            "/along",
        ),
    ] {
        let e = s
            .call("model.snap_points", input.clone())
            .expect_err("Fehler");
        assert_eq!(e["error"]["code"], json!(code), "{input}: {e}");
        assert_eq!(e["error"]["field"], json!(field), "{input}: {e}");
    }
    let e = s
        .call(
            "model.snap_points",
            json!({"near": {"xyz": [0, 0, 0]}, "kinds": ["foo"]}),
        )
        .expect_err("Schema");
    assert_eq!(e["error"]["code"], json!("E_VALIDATION"));
}

fn rotate(theta_deg: f64, p: [f64; 3], t: [f64; 3]) -> [f64; 3] {
    let (s, c) = theta_deg.to_radians().sin_cos();
    [
        c * p[0] - s * p[1] + t[0],
        s * p[0] + c * p[1] + t[1],
        p[2] + t[2],
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 20, ..ProptestConfig::default() })]

    /// Z42: Der Fangpunkt auf UK Decke liegt unter dem Suchpunkt (x, y gleich) auf +13'400.
    #[test]
    fn slab_bottom_under_point(x in 100.0f64..17900.0, y in 100.0f64..5700.0, dz in 1.0f64..400.0) {
        let Some((_d, mut s)) = session() else { return Ok(()) };
        let c = snap(&mut s, json!({"near": {"xyz": [x, y, 13400.0 - dz]}, "radius": "500 mm", "kinds": ["slab_bottom"]}));
        let u = find(&c, &json!("DE-0001.uk")).expect("uk");
        prop_assert!((mm(&u["xyz"][0]) - x).abs() <= Z42 + 0.005);
        prop_assert!((mm(&u["xyz"][1]) - y).abs() <= Z42 + 0.005);
        prop_assert!((mm(&u["z"]) - 13400.0).abs() <= Z42);
        prop_assert!(u.get("hint").is_none());
    }

    /// Z42: Nach `ref_model.align` (Versatz, Drehung) folgen Achsschnitt, UK und Wandachse exakt.
    #[test]
    fn aligned_features_follow(rot in -180.0f64..180.0, tx in -50000.0f64..50000.0, ty in -50000.0f64..50000.0, tz in -500.0f64..500.0) {
        let Some((_d, mut s)) = session() else { return Ok(()) };
        s.call("ref_model.align", json!({"ref_model": "ref_model:leitbeispiel", "mode": "by_offset",
            "offset": {"x": format!("{tx:.2} mm"), "y": format!("{ty:.2} mm"), "z": format!("{tz:.2} mm")},
            "rotation": format!("{rot:.4}°"), "apply": true})).expect("align");
        let t = [tx, ty, tz];
        let (tx, ty, tz) = ((tx * 100.0).round() / 100.0, (ty * 100.0).round() / 100.0, (tz * 100.0).round() / 100.0);
        let t2 = [tx, ty, tz];
        let _ = t;
        let rot = (rot * 1e4).round() / 1e4;
        // Achsschnitt C/2 (Datei 12'000/6'000).
        let c2 = rotate(rot, [12000.0, 6000.0, 0.0], t2);
        let c = snap(&mut s, json!({"near": {"intersect": ["grid:C", "grid:2"]}, "radius": "10 mm", "kinds": ["grid_intersection"]}));
        prop_assert_eq!(c.len(), 1);
        prop_assert!((mm(&c[0]["xyz"][0]) - c2[0]).abs() <= Z42 && (mm(&c[0]["xyz"][1]) - c2[1]).abs() <= Z42, "{:?} {:?}", c[0], c2);
        // UK Decke unter einem Punkt der Datei (9'000/2'000).
        let p = rotate(rot, [9000.0, 2000.0, 13350.0], t2);
        let c = snap(&mut s, json!({"near": {"xyz": p}, "radius": "100 mm", "kinds": ["slab_bottom"]}));
        let u = find(&c, &json!("DE-0001.uk")).expect("uk");
        prop_assert!((mm(&u["z"]) - (13400.0 + tz)).abs() <= Z42);
        prop_assert!((mm(&u["xyz"][0]) - p[0]).abs() <= Z42 && (mm(&u["xyz"][1]) - p[1]).abs() <= Z42);
        // Wandachse (Datei x = 6'000) neben einem Punkt bei 6'300/9'000.
        let p = rotate(rot, [6300.0, 9000.0, 12000.0], t2);
        let w = rotate(rot, [6000.0, 9000.0, 12000.0], t2);
        let c = snap(&mut s, json!({"near": {"xyz": p}, "radius": "400 mm", "kinds": ["wall_axis"]}));
        let a = find(&c, &json!("WD-0001.achse")).expect("achse");
        prop_assert!((mm(&a["xyz"][0]) - w[0]).abs() <= Z42 && (mm(&a["xyz"][1]) - w[1]).abs() <= Z42, "{:?} {:?}", a, w);
    }
}

/// Z04 (p95 < 50 ms, lesend) auf einem Geschoss des synthetischen Z01-Modells. Manuell:
/// `STK_Z01_STK=<importierte .stk> cargo test --release -p stk-place --test snap -- --ignored`
/// (Modell aus `fixtures/ifc/z01/make_z01.py`, mit `ifc.import` importiert).
#[test]
#[ignore = "Messung, braucht STK_Z01_STK"]
fn perf_z04_on_z01_storey() {
    let Ok(path) = std::env::var("STK_Z01_STK") else {
        return;
    };
    let dir = tempfile::tempdir().expect("tmp");
    let p = dir.path().join("z.stk");
    std::fs::copy(path, &p).expect("copy");
    let actor = stk_core::Actor::open(&p).expect("open");
    let mut s = Session::new(
        actor,
        SteppingClock::new(1_797_206_500_000, 1000),
        18,
        Principal::human("u:perf"),
        None,
    );
    s.readers
        .insert("model.snap_points".into(), stk_place::snap_reader());
    let t0 = std::time::Instant::now();
    snap(
        &mut s,
        json!({"near": {"xyz": [100, 100, 3000]}, "radius": "500 mm"}),
    );
    eprintln!("erster Aufruf (Index aufbauen): {:?}", t0.elapsed());
    // 3.OG: z 10'800 … 14'400; Punkte unter der Decke, zufällig verteilt (fester Seed).
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut times = Vec::new();
    let mut found = 0;
    for _ in 0..500 {
        let near = [
            rnd() * 60000.0,
            rnd() * 25000.0,
            10800.0 + 2900.0 + rnd() * 300.0,
        ];
        let t = std::time::Instant::now();
        let c = snap(&mut s, json!({"near": {"xyz": near}, "radius": "500 mm"}));
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        found += usize::from(!c.is_empty());
    }
    times.sort_by(f64::total_cmp);
    let p50 = times[times.len() / 2];
    let p95 = times[times.len() * 95 / 100];
    eprintln!(
        "snap_points 3.OG: p50 {p50:.2} ms, p95 {p95:.2} ms, max {:.2} ms, Treffer {found}/500",
        times[times.len() - 1]
    );
    assert!(p95 < 50.0, "Z04 verfehlt: p95 {p95:.2} ms");
}
