//! Planstil Lüftung/HLK (Paket 65–68) für `view.create_plan`, `pdf.export` und
//! `view.render_svg {"style": "plan"}`: Kanäle und Rohre zweilinig mit strichpunktierter Achse,
//! Dämmung als gestrichelte äussere Kontur, Bögen mit echter Bogengeometrie, Abzweige und
//! Reduktionen über die Ports, Bauteile als Umriss mit Kreuz, Beschriftung am Kanal
//! (Teilsystem, Ø, Unterkante ab FBOK). Farben nach Teilsystem-Art (DIN 1946-1, wie Nova:
//! Zuluft rot, Abluft gelb, Aussenluft grün, Fortluft braun, Umluft orange; Vorlauf rot,
//! Rücklauf blau, Kondensat violett).
//!
//! Strichstärken und Schrifthöhen sind Papiermasse; das Modell rechnet sie mit dem Massstab um.

use std::collections::BTreeMap;

use serde_json::Value;
use stk_model::{Entity, State};

use crate::svg::{Dash, PosRow, Prim};

/// Strichstärken in mm auf Papier.
pub(crate) const CONTOUR: f64 = 0.34;
pub(crate) const AXIS: f64 = 0.21;
pub(crate) const INSULATION: f64 = 0.17;
/// Schrifthöhe der Beschriftung in mm auf Papier.
pub(crate) const LABEL: f64 = 2.0;

/// Füllklasse zur Farbklasse (heller Farbton zwischen den schwarzen Konturen).
pub(crate) fn fill_of(class: &str) -> &'static str {
    match class {
        "sys-zul" => "fill-zul",
        "sys-abl" => "fill-abl",
        "sys-aul" => "fill-aul",
        "sys-fol" => "fill-fol",
        "sys-uml" => "fill-uml",
        "sys-vl" => "fill-vl",
        "sys-rl" => "fill-rl",
        "sys-kon" => "fill-kon",
        _ => "fill-none",
    }
}

/// Farbklasse eines Elements aus der Art seines Teilsystems.
pub(crate) fn class_of(st: &State, e: &Entity) -> &'static str {
    let kind = st
        .relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == e.id)
        .and_then(|r| st.entities.get(&r.to))
        .and_then(|s| s.components.get("subsystem"))
        .and_then(|c| c.data["kind"].as_str().map(str::to_string));
    match kind.as_deref() {
        Some("ZUL") => "sys-zul",
        Some("ABL") => "sys-abl",
        Some("AUL") => "sys-aul",
        Some("FOL") => "sys-fol",
        Some("UML") => "sys-uml",
        Some("VL") => "sys-vl",
        Some("RL") => "sys-rl",
        Some("KON") => "sys-kon",
        _ => "sys-none",
    }
}

/// Name des Teilsystems (z. B. «ZUL-1»).
pub(crate) fn subsystem_name(st: &State, e: &Entity) -> Option<String> {
    st.relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == e.id)
        .and_then(|r| st.entities.get(&r.to))
        .filter(|s| s.components.contains_key("subsystem"))
        .and_then(|s| s.name.clone())
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn mul(a: [f64; 2], k: f64) -> [f64; 2] {
    [a[0] * k, a[1] * k]
}
fn len(a: [f64; 2]) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}
fn unit(a: [f64; 2]) -> [f64; 2] {
    let l = len(a).max(1e-9);
    [a[0] / l, a[1] / l]
}
fn perp(a: [f64; 2]) -> [f64; 2] {
    [-a[1], a[0]]
}

/// Linienzug seitlich versetzt (Gehrung an den Ecken).
fn offset(pts: &[[f64; 2]], d: f64) -> Vec<[f64; 2]> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let prev = if i > 0 {
                Some(unit(sub(pts[i], pts[i - 1])))
            } else {
                None
            };
            let next = if i + 1 < n {
                Some(unit(sub(pts[i + 1], pts[i])))
            } else {
                None
            };
            let nrm = match (prev, next) {
                (Some(a), Some(b)) => {
                    let m = unit(add(perp(a), perp(b)));
                    let c = (m[0] * perp(a)[0] + m[1] * perp(a)[1]).max(0.2);
                    mul(m, 1.0 / c)
                }
                (Some(a), None) | (None, Some(a)) => perp(a),
                (None, None) => [0.0, 0.0],
            };
            add(pts[i], mul(nrm, d))
        })
        .collect()
}

fn line(class: &'static str, pts: Vec<[f64; 2]>, width: f64, dash: Dash) -> Prim {
    Prim::Line {
        class,
        pts,
        width,
        dash,
    }
}

/// Schraffur 45° für geschnittene Wände im Grundriss (wie Architekturpläne): parallele Linien
/// im Abstand `spacing`, beschnitten auf das konvexe Polygon `poly`.
pub(crate) fn hatch(poly: &[[f64; 2]], spacing: f64, width: f64) -> Vec<Prim> {
    let mut out = Vec::new();
    if poly.len() < 3 || spacing <= 0.0 {
        return out;
    }
    // Linienschar y − x = c
    let f = |p: &[f64; 2]| p[1] - p[0];
    let lo = poly.iter().map(f).fold(f64::INFINITY, f64::min);
    let hi = poly.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    let mut c = (lo / spacing).floor() * spacing + spacing;
    while c < hi {
        let mut hits: Vec<[f64; 2]> = Vec::new();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (fp, fq) = (f(&p) - c, f(&q) - c);
            if (fp < 0.0) != (fq < 0.0) {
                let t = fp / (fp - fq);
                hits.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
            }
        }
        if hits.len() >= 2 {
            hits.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
            let (a, b) = (hits[0], hits[hits.len() - 1]);
            if len(sub(b, a)) > 1e-6 {
                out.push(line("hatch", vec![a, b], width, Dash::Solid));
            }
        }
        c += spacing;
    }
    out
}

/// Zweilinige Darstellung eines Achsenzugs mit Ø `d` (mm), Achse, optional Dämmung.
fn band(
    out: &mut Vec<Prim>,
    class: &'static str,
    axis: &[[f64; 2]],
    d: f64,
    ins: f64,
    scale: f64,
    ends: bool,
) {
    if axis.len() < 2 {
        return;
    }
    let left = offset(axis, d / 2.0);
    let right = offset(axis, -d / 2.0);
    // Fläche in der Farbe des Teilsystems, Konturen schwarz, Achse strichpunktiert (wie
    // Montagepläne: Kontur 0,35, Achse 0,13)
    let mut poly = left.clone();
    poly.extend(right.iter().rev());
    out.push(Prim::Polygon {
        class: fill_of(class),
        pts: poly,
    });
    if ends {
        out.push(line(
            "contour",
            vec![left[0], right[0]],
            CONTOUR * scale,
            Dash::Solid,
        ));
        let k = axis.len() - 1;
        out.push(line(
            "contour",
            vec![left[k], right[k]],
            CONTOUR * scale,
            Dash::Solid,
        ));
    }
    out.push(line("contour", left, CONTOUR * scale, Dash::Solid));
    out.push(line("contour", right, CONTOUR * scale, Dash::Solid));
    out.push(line("contour", axis.to_vec(), AXIS * scale, Dash::Axis));
    if ins > 0.0 {
        out.push(line(
            class,
            offset(axis, d / 2.0 + ins),
            INSULATION * scale,
            Dash::Dashed,
        ));
        out.push(line(
            class,
            offset(axis, -d / 2.0 - ins),
            INSULATION * scale,
            Dash::Dashed,
        ));
    }
}

/// Flexrohr: Querstriche («Leiter») entlang der Achse.
fn ticks(out: &mut Vec<Prim>, axis: &[[f64; 2]], d: f64, scale: f64) {
    let step = (d * 0.6).max(1.2 * scale);
    let mut carry = step / 2.0;
    for w in axis.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = len(sub(b, a));
        let dir = unit(sub(b, a));
        let n = mul(perp(dir), d / 2.0);
        let mut t = carry;
        while t < l {
            let p = add(a, mul(dir, t));
            out.push(line(
                "contour",
                vec![add(p, n), sub(p, n)],
                AXIS * scale,
                Dash::Solid,
            ));
            t += step;
        }
        carry = t - l;
    }
}

/// Flexrohr nach Katalogtyp oder Generator.
pub(crate) fn is_flex(e: &Entity) -> bool {
    let has = |c: &str, k: &str| {
        e.components
            .get(c)
            .and_then(|x| x.data[k].as_str())
            .is_some_and(|v| v.to_lowercase().contains("flex"))
    };
    has("catalog_item", "type") || has("placement", "generator")
}

/// Dämmdicke in mm aus `run.insulation.thickness`.
pub(crate) fn insulation_mm(e: &Entity) -> f64 {
    e.components
        .get("run")
        .map(|c| &c.data["insulation"]["thickness"])
        .and_then(|v: &Value| crate::snap::len_m(v))
        .map_or(0.0, |m| m * 1000.0)
}

/// Dämmkasten wie in den Montageplänen des Auftraggebers, z. B. «Thermisch 50mm». Die Art
/// kommt aus dem Dämmtyp (thermisch, Brandschutz, Schall), sonst «Dämmung».
pub(crate) fn insulation_text(e: &Entity) -> Option<String> {
    let t = insulation_mm(e);
    if t < 0.5 {
        return None;
    }
    let ty = e
        .components
        .get("run")
        .and_then(|c| c.data["insulation"]["type"].as_str())
        .unwrap_or("")
        .to_lowercase();
    let art = if ty.contains("brand") {
        "Brandschutz"
    } else if ty.contains("schall") || ty.contains("akust") {
        "Schall"
    } else if ty.contains("therm") || ty.contains("waerme") || ty.contains("wärme") {
        "Thermisch"
    } else {
        "Dämmung"
    };
    Some(format!("{art} {}mm", t.round()))
}

/// Punkt bei 85 % des längsten Abschnitts einer Achse (für Hinweiskästen: der Hinweisstrich
/// soll die Beschriftung in der Mitte und das Mass auf einem Drittel nicht kreuzen).
pub(crate) fn axis_point(axis: &[[f64; 2]]) -> Option<[f64; 2]> {
    let (a, b) = axis
        .windows(2)
        .map(|w| (w[0], w[1]))
        .max_by(|x, y| len(sub(x.1, x.0)).total_cmp(&len(sub(y.1, y.0))))?;
    Some(add(a, mul(sub(b, a), 0.85)))
}

/// Kote in m mit Vorzeichen, wie im Plan («+2.60»).
fn kote(mm: f64) -> String {
    let m = mm / 1000.0;
    let s = format!("{m:+.2}");
    if s == "-0.00" { "+0.00".into() } else { s }
}

/// Flexrohr-Beschriftung wie im Einlageplan: schräger Strich über das Rohr kurz vor
/// dem Ende, von dort eine Hinweislinie quer zum Rohr, der Text steht auf der Linie.
fn flex_label(out: &mut Vec<Prim>, axis: &[[f64; 2]], d: f64, scale: f64, text: String) {
    let [.., a, b] = axis else {
        return;
    };
    let l = len(sub(*b, *a));
    if l < 1e-6 {
        return;
    }
    let dir = unit(sub(*b, *a));
    let p = sub(*b, mul(dir, (1.5 * d).min(0.5 * l)));
    // Hinweislinie quer zum Rohr, lesbar: nach rechts oder nach oben
    let mut s = perp(dir);
    if s[0] < -1e-9 || (s[0].abs() <= 1e-9 && s[1] < 0.0) {
        s = mul(s, -1.0);
    }
    let size = LABEL * scale;
    let tick = mul(unit(add(dir, s)), d / 2.0 + 1.5 * scale);
    out.push(line(
        "contour",
        vec![sub(p, tick), add(p, tick)],
        AXIS * scale,
        Dash::Solid,
    ));
    let w = text.chars().count() as f64 * 0.6 * size;
    let start = add(p, mul(s, d / 2.0 + 1.5 * scale));
    let end = add(start, mul(s, w + 2.0 * scale));
    out.push(line(
        "contour",
        vec![add(p, mul(s, d / 2.0)), end],
        AXIS * scale,
        Dash::Solid,
    ));
    out.push(Prim::Text {
        class: Some("label"),
        at: add(mul(add(start, end), 0.5), mul(perp(s), 0.7 * size)),
        text,
        size: Some(size),
        rot: s[1].atan2(s[0]).to_degrees(),
    });
}

/// Beschriftung parallel zum längsten Abschnitt, oberhalb der Kontur.
fn label_along(out: &mut Vec<Prim>, axis: &[[f64; 2]], d: f64, scale: f64, text: String) {
    let Some((a, b)) = axis
        .windows(2)
        .map(|w| (w[0], w[1]))
        .max_by(|x, y| len(sub(x.1, x.0)).total_cmp(&len(sub(y.1, y.0))))
    else {
        return;
    };
    let mut dir = unit(sub(b, a));
    // lesbar halten: Text läuft nach rechts oder nach oben
    if dir[0] < -1e-9 || (dir[0].abs() <= 1e-9 && dir[1] < 0.0) {
        dir = mul(dir, -1.0);
    }
    let mid = mul(add(a, b), 0.5);
    let at = add(mid, mul(perp(dir), d / 2.0 + 1.6 * scale));
    out.push(Prim::Text {
        class: Some("label"),
        at,
        text,
        size: Some(LABEL * scale),
        rot: dir[1].atan2(dir[0]).to_degrees(),
    });
}

/// Kanal oder Rohr im Planstil.
pub(crate) fn run(
    st: &State,
    e: &Entity,
    axis3: &[[f64; 3]],
    d: f64,
    fbok: f64,
    scale: f64,
    labels: bool,
) -> Vec<Prim> {
    let class = class_of(st, e);
    let axis: Vec<[f64; 2]> = axis3.iter().map(|p| [p[0], p[1]]).collect();
    let mut out = Vec::new();
    if let Some(c) = vertical_at(&axis) {
        // Senkrechter Kanal (Steigleitung): Doppelkreis wie in den Lüftungsplänen, Fläche in
        // Teilsystemfarbe; ohne eigene Beschriftung – die steht im Steigzonen-Kasten
        let ring = |r: f64| -> Vec<[f64; 2]> {
            (0..=36)
                .map(|i| {
                    let a = f64::from(i) * std::f64::consts::PI / 18.0;
                    [c[0] + r * libm::cos(a), c[1] + r * libm::sin(a)]
                })
                .collect()
        };
        let outer = ring(d / 2.0);
        out.push(Prim::Polygon {
            class: fill_of(class),
            pts: outer[..36].to_vec(),
        });
        out.push(line("contour", outer, CONTOUR * scale, Dash::Solid));
        out.push(line(
            "contour",
            ring((d / 2.0 - 0.8 * scale).max(d / 4.0)),
            AXIS * scale,
            Dash::Solid,
        ));
        return out;
    }
    band(&mut out, class, &axis, d, insulation_mm(e), scale, true);
    if is_flex(e) {
        ticks(&mut out, &axis, d, scale);
    }
    if labels && is_flex(e) {
        // Flexrohr wie im Einlageplan: nur «Ø 90» am Hinweisstrich
        flex_label(&mut out, &axis, d, scale, format!("Ø {}", d.round()));
    } else if labels {
        let zmin = axis3.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let mut t = String::new();
        if let Some(n) = subsystem_name(st, e) {
            t.push_str(&n);
            t.push_str("  ");
        }
        t.push_str(&format!(
            "Ø {}  UK {}",
            d.round(),
            kote(zmin - d / 2.0 - fbok)
        ));
        if let Some(sl) = e
            .components
            .get("run")
            .and_then(|c| c.data["slope"]["value"].as_str())
        {
            t.push_str(&format!("  {sl}"));
        }
        // Text über der Dämmung, nicht über der Kanalkontur
        label_along(&mut out, &axis, d + 2.0 * insulation_mm(e), scale, t);
    }
    out
}

/// Grundrisspunkt eines senkrechten Kanals (alle Achspunkte im Grundriss auf 1 mm gleich).
pub(crate) fn vertical_at(axis: &[[f64; 2]]) -> Option<[f64; 2]> {
    let first = *axis.first()?;
    axis.iter()
        .all(|p| (p[0] - first[0]).hypot(p[1] - first[1]) < 1.0)
        .then_some(first)
}

/// Bogen: Mittellinie als Kreisbogen tangential an beide Ports.
fn bend_axis(a: [f64; 2], v: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
    let (ta, tb) = (len(sub(v, a)), len(sub(b, v)));
    if ta < 1e-6 || tb < 1e-6 {
        return vec![a, b];
    }
    let (da, db) = (unit(sub(v, a)), unit(sub(b, v)));
    let cross = da[0] * db[1] - da[1] * db[0];
    let dot = (da[0] * db[0] + da[1] * db[1]).clamp(-1.0, 1.0);
    let theta = dot.acos();
    if theta < 1e-3 || (ta - tb).abs() > 0.02 * ta.max(tb) {
        return vec![a, v, b];
    }
    let r = ta / (theta / 2.0).tan();
    let side = if cross >= 0.0 {
        perp(da)
    } else {
        mul(perp(da), -1.0)
    };
    let c = add(a, mul(side, r));
    let a0 = (a[1] - c[1]).atan2(a[0] - c[0]);
    let sgn = if cross >= 0.0 { 1.0 } else { -1.0 };
    let n = ((theta.to_degrees() / 3.0).ceil() as usize).max(2);
    let mut pts: Vec<[f64; 2]> = (0..=n)
        .map(|i| {
            let t = a0 + sgn * theta * i as f64 / n as f64;
            [c[0] + r * t.cos(), c[1] + r * t.sin()]
        })
        .collect();
    // kurze Stücke entlang der Tangente: Stirnkanten an den Ports stehen rechtwinklig
    let eps = 0.5;
    pts.insert(1, add(a, mul(da, eps)));
    let k = pts.len() - 1;
    pts.insert(k, sub(b, mul(db, eps)));
    pts
}

/// Formstück im Planstil über seine Ports (Bogen mit Geometrie, sonst Bänder zur Mitte).
pub(crate) fn fitting(st: &State, e: &Entity, ports: &[([f64; 3], f64)], scale: f64) -> Vec<Prim> {
    let class = class_of(st, e);
    let mut out = Vec::new();
    let p2 = |p: &[f64; 3]| [p[0], p[1]];
    let kind = e
        .components
        .get("fitting")
        .and_then(|c| c.data["kind"].as_str())
        .unwrap_or("");
    let vertex = e
        .components
        .get("placement")
        .and_then(|c| c.data["vertex"].as_array())
        .and_then(|v| Some([v.first()?.as_f64()?, v.get(1)?.as_f64()?]));
    match (kind, ports, vertex) {
        ("bend", [(a, d), (b, _)], Some(v)) => {
            let axis = bend_axis(p2(a), v, p2(b));
            band(&mut out, class, &axis, *d, 0.0, scale, true);
        }
        (_, [(a, da), (b, db)], _) => {
            // Reduktion, Nippel, Muffe: Trapez zwischen den Ports
            let (a, b) = (p2(a), p2(b));
            let dir = unit(sub(b, a));
            let (na, nb) = (mul(perp(dir), da / 2.0), mul(perp(dir), db / 2.0));
            let poly = vec![add(a, na), add(b, nb), sub(b, nb), sub(a, na), add(a, na)];
            out.push(Prim::Polygon {
                class: fill_of(class),
                pts: poly[..4].to_vec(),
            });
            out.push(line("contour", poly, CONTOUR * scale, Dash::Solid));
            out.push(line("contour", vec![a, b], AXIS * scale, Dash::Axis));
        }
        (_, ps, _) if ps.len() >= 3 => {
            // Abzweig: Band von jedem Port zur Mitte der Ports
            let n = ps.len() as f64;
            let c = [
                ps.iter().map(|p| p.0[0]).sum::<f64>() / n,
                ps.iter().map(|p| p.0[1]).sum::<f64>() / n,
            ];
            for (p, d) in ps {
                band(&mut out, class, &[p2(p), c], *d, 0.0, scale, false);
            }
        }
        _ => {}
    }
    out
}

/// Ins Projekt geladener Katalogtyp (`library.load`) eines Bauteils, falls vorhanden.
fn loaded_type<'a>(st: &'a State, e: &Entity) -> Option<&'a Value> {
    let tref = e.components.get("catalog_item")?.data["type"].as_str()?;
    st.entities
        .values()
        .filter(|t| t.category == "type")
        .filter_map(|t| t.components.get("catalog_type"))
        .map(|c| &c.data)
        .find(|c| c["ref"].as_str() == Some(tref))
}

/// Katalogkategorie eines Bauteils: aus dem geladenen Typ, sonst die Kategorie der Entität.
pub(crate) fn part_category<'a>(st: &'a State, e: &'a Entity) -> &'a str {
    loaded_type(st, e)
        .and_then(|t| t["doc"]["category"].as_str())
        .unwrap_or(e.category.as_str())
}

/// Grundriss eines Geräts aus dem geladenen Katalogtyp: Ursprung (Mitte, Plan-mm), x-Richtung
/// und Breite `b` × Tiefe `t` (Spalten der Grössenzeile, z. B. aus `library from-ifc`).
/// `None` für Durchlässe (dort ist `b` die Frontplatte) und Typen ohne beide Spalten.
pub(crate) fn footprint(st: &State, e: &Entity) -> Option<([f64; 2], [f64; 2], f64, f64)> {
    // Durchlässe und Kanalbauteile (Klappe, Regler, SD) haben ein eigenes Symbol, auch wenn der
    // Katalog (z. B. aus Hersteller-IFC) einen Hüllquader b × t nennt
    if part_category(st, e) == "terminal" || inline_kind(st, e).is_some() {
        return None;
    }
    let t = loaded_type(st, e)?;
    let size = e.components.get("catalog_item")?.data["size"].as_str()?;
    let row = t["doc"]["sizes"]
        .as_array()?
        .iter()
        .find(|r| r["key"].as_str() == Some(size))?;
    let b = crate::polyline::col_m(row, "b")? * 1000.0;
    let depth = crate::polyline::col_m(row, "t")? * 1000.0;
    let pl = &e.components.get("placement")?.data;
    let o = pl["origin"].as_array()?;
    let x = pl["axes"]["x"].as_array()?;
    let (ox, oy) = (o.first()?.as_f64()?, o.get(1)?.as_f64()?);
    let (xx, xy) = (x.first()?.as_f64()?, x.get(1)?.as_f64()?);
    let n = (xx * xx + xy * xy).sqrt();
    if n < 1e-9 || b <= 0.0 || depth <= 0.0 {
        return None;
    }
    Some(([ox, oy], [xx / n, xy / n], b, depth))
}

/// Gerät im Grundriss: Umriss Breite × Tiefe in Lage und Drehung, Luftanschlüsse als Kreis (nach
/// oben/unten) oder als Stutzenlinie quer zur Anschlussrichtung (seitlich) – wie Gerätesymbole in
/// Montageplänen. Kleine Anschlüsse (< 50 mm, z. B. Kondensat) bleiben weg.
fn device(
    st: &State,
    e: &Entity,
    (c, xd, b, t): ([f64; 2], [f64; 2], f64, f64),
    scale: f64,
) -> Vec<Prim> {
    let yd = [-xd[1], xd[0]];
    let at = |u: f64, v: f64| [c[0] + u * xd[0] + v * yd[0], c[1] + u * xd[1] + v * yd[1]];
    let corners = vec![
        at(-b / 2.0, -t / 2.0),
        at(b / 2.0, -t / 2.0),
        at(b / 2.0, t / 2.0),
        at(-b / 2.0, t / 2.0),
    ];
    let mut outline = corners.clone();
    outline.push(corners[0]);
    let mut out = vec![
        Prim::Polygon {
            class: "fill-device",
            pts: corners,
        },
        line("contour", outline, CONTOUR * scale, Dash::Solid),
    ];
    // Teilsystem je Anschluss (ahu.place systems) → Farbe des Stutzens
    let assigned = e.components.get("ahu").map(|c| c.data["systems"].clone());
    let port_class = |name: &str| -> &'static str {
        let kind = assigned
            .as_ref()
            .and_then(|m| m.get(name))
            .and_then(Value::as_str)
            .and_then(|id| st.entities.values().find(|x| x.id.to_string() == id))
            .and_then(|x| x.components.get("subsystem"))
            .and_then(|c| c.data["kind"].as_str());
        match kind {
            Some("ZUL") => "sys-zul",
            Some("ABL") => "sys-abl",
            Some("AUL") => "sys-aul",
            Some("FOL") => "sys-fol",
            Some("UML") => "sys-uml",
            _ => "contour",
        }
    };
    let ports = e
        .components
        .get("placement")
        .and_then(|p| p.data["ports"].as_array().cloned())
        .unwrap_or_default();
    for p in &ports {
        let d = p["d"].as_f64().unwrap_or(0.0);
        let (Some(pos), Some(nz)) = (p["position"].as_array(), p["normal"].as_array()) else {
            continue;
        };
        let (Some(px), Some(py)) = (
            pos.first().and_then(Value::as_f64),
            pos.get(1).and_then(Value::as_f64),
        ) else {
            continue;
        };
        if d < 50.0 {
            continue;
        }
        let n: Vec<f64> = nz.iter().filter_map(Value::as_f64).collect();
        if n.len() != 3 {
            continue;
        }
        if n[2].abs() > 0.7 {
            // Stutzen von oben: Doppelkreis in Teilsystemfarbe mit Mittelkreuz (Montagepläne)
            let pname = p["name"].as_str().unwrap_or_default();
            let pc = port_class(pname);
            for (r, w) in [(d / 2.0, 0.25), (d / 2.0 - 0.6 * scale, AXIS)] {
                let circle: Vec<[f64; 2]> = (0..=36)
                    .map(|i| {
                        let a = f64::from(i) * std::f64::consts::PI / 18.0;
                        [px + r * libm::cos(a), py + r * libm::sin(a)]
                    })
                    .collect();
                out.push(line(pc, circle, w * scale, Dash::Solid));
            }
            let k = d * 0.35;
            out.push(line(
                "contour",
                vec![[px - k, py], [px + k, py]],
                AXIS * scale,
                Dash::Solid,
            ));
            out.push(line(
                "contour",
                vec![[px, py - k], [px, py + k]],
                AXIS * scale,
                Dash::Solid,
            ));
        } else {
            let h = (n[0] * n[0] + n[1] * n[1]).sqrt().max(1e-9);
            let q = [-n[1] / h * d / 2.0, n[0] / h * d / 2.0];
            out.push(line(
                "contour",
                vec![[px - q[0], py - q[1]], [px + q[0], py + q[1]]],
                CONTOUR * scale,
                Dash::Solid,
            ));
        }
    }
    out
}

/// Bauteil im Kanalzug, gezeichnet wie in der Legende «Bauteile Eckig / Rund» der
/// Montagepläne (A-003324 Steigzone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Inline {
    /// Brandschutzklappe (rot)
    Bsk,
    /// variabler Volumenstromregler
    Vav,
    /// konstanter Volumenstromregler
    Cav,
    /// Schalldämpfer
    Sd,
    /// Drosselklappe (auch übrige Klappen)
    Dk,
    /// Rückschlagklappe (Vorschlag, vom Auftraggeber am 17.12. freigegeben)
    Rk,
    /// Jalousieklappe (Vorschlag, vom Auftraggeber am 17.12. freigegeben)
    Jk,
}

impl Inline {
    /// Bezeichnung wie in der Legende der Montagepläne (Spalte «Art»).
    pub(crate) fn art(self) -> &'static str {
        match self {
            Inline::Bsk => "Brandschutzklappe",
            Inline::Vav => "Volumenstromregler variabel",
            Inline::Cav => "Volumenstromregler konstant",
            Inline::Sd => "Schalldämpfer",
            Inline::Dk => "Drosselklappe",
            Inline::Rk => "Rückschlagklappe",
            Inline::Jk => "Jalousieklappe",
        }
    }
}

/// Art des Bauteils aus Katalogkategorie, Typschlüssel und Typname.
pub(crate) fn inline_kind(st: &State, e: &Entity) -> Option<Inline> {
    let cat = part_category(st, e);
    let mut text = e
        .components
        .get("catalog_item")
        .and_then(|c| c.data["type"].as_str())
        .unwrap_or_default()
        .to_lowercase();
    if let Some(t) = loaded_type(st, e) {
        text.push(' ');
        text.push_str(&t["doc"]["name"].as_str().unwrap_or_default().to_lowercase());
    }
    let has = |w: &[&str]| w.iter().any(|x| text.contains(x));
    // Kategorie aus part.place geht vor dem Typnamen
    match e.category.as_str() {
        "fire_damper" => return Some(Inline::Bsk),
        "vav" => {
            return Some(if has(&["cav", "konstant"]) {
                Inline::Cav
            } else {
                Inline::Vav
            });
        }
        "silencer" => return Some(Inline::Sd),
        _ => {}
    }
    if has(&["schall", "silencer"]) {
        return Some(Inline::Sd);
    }
    // Rückschlag-/Jalousieklappe auch als Ventil oder «übriges» Bauteil gesetzt
    if matches!(e.category.as_str(), "damper" | "valve" | "other") || cat == "damper" {
        if has(&["rückschlag", "rueckschlag", "check valve", "non-return"]) {
            return Some(Inline::Rk);
        }
        if has(&[
            "jalousie",
            "glieder",
            "lamellen",
            "multi-blade",
            "multiblade",
        ]) {
            return Some(Inline::Jk);
        }
    }
    if cat != "damper" && e.category != "damper" {
        return None;
    }
    Some(if has(&["brand", "bsk", "fire"]) {
        Inline::Bsk
    } else if has(&["vav", "variab"]) {
        Inline::Vav
    } else if has(&["regler", "cav", "konstant", "volumenstrom"]) {
        Inline::Cav
    } else {
        Inline::Dk
    })
}

/// Rundes Bauteil (Katalogform), sonst eckig.
pub(crate) fn is_round(st: &State, e: &Entity) -> bool {
    loaded_type(st, e)
        .and_then(|t| t["doc"]["shape"].as_str())
        .is_none_or(|s| s == "round")
}

/// Symbol zwischen den Anschlüssen `a` → `b`: Kasten Baulänge × Ø, weiss gefüllt, darin die
/// Zeichen der Legende; Masse als Anteile des Kastens (x längs ab `a`, y quer ab Oberkante).
pub(crate) fn inline_symbol(
    kind: Inline,
    round: bool,
    a: [f64; 2],
    b: [f64; 2],
    d: f64,
    scale: f64,
) -> Vec<Prim> {
    let l0 = len(sub(b, a));
    let dir = if l0 > 1e-6 {
        unit(sub(b, a))
    } else {
        [1.0, 0.0]
    };
    let h = d.max(80.0);
    let l = l0.max(1.2 * h);
    let mid = mul(add(a, b), 0.5);
    let n = perp(dir);
    // Anteil (x, y) → Plan-mm
    let at = |x: f64, y: f64| add(add(mid, mul(dir, (x - 0.5) * l)), mul(n, (0.5 - y) * h));
    let class = if kind == Inline::Bsk {
        "bsk"
    } else {
        "contour"
    };
    let (w, thin) = (CONTOUR * scale, AXIS * scale);
    let seg = |x0: f64, y0: f64, x1: f64, y1: f64, wd: f64| {
        line(class, vec![at(x0, y0), at(x1, y1)], wd, Dash::Solid)
    };
    let rect = |x0: f64, y0: f64, x1: f64, y1: f64, wd: f64| {
        line(
            class,
            vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1), at(x0, y0)],
            wd,
            Dash::Solid,
        )
    };
    // Ellipse um (cx, cy) mit Halbachsen rx, ry (Anteile)
    let ellipse = |cx: f64, cy: f64, rx: f64, ry: f64| {
        let pts = (0..=36)
            .map(|i| {
                let t = i as f64 / 36.0 * std::f64::consts::TAU;
                at(cx + rx * t.cos(), cy + ry * t.sin())
            })
            .collect();
        line(class, pts, thin, Dash::Solid)
    };
    let mut out = Vec::new();
    // Kasten (bei SD rund: Mittelteil mit Stutzen)
    let (bx0, bx1) = if kind == Inline::Sd && round {
        (0.15, 0.85)
    } else {
        (0.0, 1.0)
    };
    // grau gefüllt wie im Büro-Ausführungsplan (Entscheid Auftraggeber 17.12.: Variante B)
    out.push(Prim::Polygon {
        class: "fill-device",
        pts: vec![at(bx0, 0.0), at(bx1, 0.0), at(bx1, 1.0), at(bx0, 1.0)],
    });
    out.push(rect(bx0, 0.0, bx1, 1.0, w));
    // Kreis eines runden Bauteils: Durchmesser = Kastenhöhe
    let rx = 0.45 * h / l;
    match kind {
        Inline::Bsk => {
            if round {
                out.push(ellipse(0.5, 0.5, rx, 0.45));
                out.push(ellipse(0.5, 0.5, rx * 0.85, 0.38));
                out.push(seg(0.0, 0.5, 1.0, 0.5, thin));
            } else {
                out.push(seg(0.2, 0.0, 0.2, 1.0, thin));
                out.push(seg(0.8, 0.0, 0.8, 1.0, thin));
            }
            out.push(seg(0.47, 0.0, 0.47, 1.0, thin));
            out.push(seg(0.53, 0.0, 0.53, 1.0, thin));
            out.push(rect(0.35, 1.0, 0.65, 1.25, w));
        }
        Inline::Vav | Inline::Cav => {
            out.push(seg(0.65, 0.0, 0.65, 1.0, thin));
            out.push(seg(0.0, 0.38, 1.0, 0.17, thin));
            out.push(seg(0.0, 0.6, 1.0, 0.82, thin));
            out.push(seg(0.72, 0.38, 0.95, 0.38, w));
            out.push(seg(0.72, 0.6, 0.95, 0.6, w));
            if kind == Inline::Vav {
                out.push(seg(0.76, 0.28, 0.9, 0.72, w));
            }
            if round {
                out.push(ellipse(0.62, 0.5, 0.6 * rx, 0.45));
                out.push(line(
                    class,
                    vec![at(0.0, 0.5), at(1.0, 0.5)],
                    thin,
                    Dash::Axis,
                ));
            }
            out.push(rect(0.33, 1.0, 0.65, 1.25, w));
        }
        Inline::Sd => {
            if round {
                out.push(rect(0.0, 0.25, 0.15, 0.75, w));
                out.push(rect(0.85, 0.25, 1.0, 0.75, w));
                out.push(line(
                    class,
                    vec![at(0.0, 0.5), at(1.0, 0.5)],
                    thin,
                    Dash::Axis,
                ));
            } else {
                out.push(seg(0.25, 1.0, 0.25, 0.45, thin));
                out.push(seg(0.75, 1.0, 0.75, 0.45, thin));
                out.push(seg(0.5, 0.0, 0.5, 0.3, thin));
            }
        }
        Inline::Dk => {
            if round {
                out.push(ellipse(0.5, 0.5, rx, 0.45));
                out.push(seg(0.0, 0.5, 1.0, 0.5, thin));
            }
            out.push(seg(0.47, 0.0, 0.47, 1.0, thin));
            out.push(seg(0.53, 0.0, 0.53, 1.0, thin));
            // Handhebel: von der Klappe nach unten, dann zur Seite
            out.push(line(
                class,
                vec![at(0.5, 1.0), at(0.5, 1.35), at(0.0, 1.35)],
                w,
                Dash::Solid,
            ));
        }
        Inline::Rk => {
            if round {
                out.push(ellipse(0.5, 0.5, rx, 0.45));
            }
            // Blatt oben am Drehpunkt aufgehängt, schräg in Strömungsrichtung (a → b),
            // Anschlag unten, Pfeil = Durchlassrichtung
            out.push(seg(0.35, 0.07, 0.7, 0.9, 2.0 * thin));
            out.push(dot(at(0.35, 0.07), 0.6 * scale));
            out.push(seg(0.25, 1.0, 0.25, 0.87, w));
            out.push(seg(0.33, 1.27, 0.6, 1.27, thin));
            out.push(Prim::Polygon {
                class: "fill-black",
                pts: vec![at(0.6, 1.2), at(0.72, 1.27), at(0.6, 1.34)],
            });
        }
        Inline::Jk => {
            if round {
                out.push(ellipse(0.5, 0.5, rx, 0.45));
            }
            // drei Lamellen mit Drehpunkt, Gestänge, Antriebskästchen unten
            for cy in [1.0 / 6.0, 0.5, 5.0 / 6.0] {
                out.push(seg(0.27, cy + 0.1, 0.73, cy - 0.1, 2.0 * thin));
                out.push(dot(at(0.5, cy), 0.6 * scale));
            }
            out.push(seg(0.5, 1.0 / 6.0, 0.5, 5.0 / 6.0, thin));
            out.push(rect(0.33, 1.0, 0.67, 1.17, w));
        }
    }
    out
}

/// Drehpunkt: kleiner gefüllter Kreis.
fn dot(c: [f64; 2], r: f64) -> Prim {
    let mut pts = circle_pts(c, r);
    pts.pop();
    Prim::Polygon {
        class: "fill-black",
        pts,
    }
}

/// Bauteilsymbol um die Mitte `c` mit dem Anschluss-Ø `d`; gibt die Zeichnung und die halbe
/// Symbolgrösse zurück.
///
/// - Luftdurchlass: schwarz gefülltes Quadrat in Frontplattengrösse (Spalte `b` des geladenen
///   Katalogtyps, sonst Ø + 100 mm), daneben «Ø160» und der Volumenstrom – wie in Montageplänen.
/// - Gerät: Umriss in Teilsystemfarbe ohne Kreuz.
/// - übrige (Klappe, Ventil …): Umriss mit Kreuz.
pub(crate) fn part(
    st: &State,
    e: &Entity,
    c: [f64; 2],
    axis: &[[f64; 2]],
    d: f64,
    scale: f64,
    labels: bool,
) -> (Vec<Prim>, f64) {
    let class = class_of(st, e);
    let category = part_category(st, e);
    if let Some(fp) = footprint(st, e) {
        let half = fp.2.max(fp.3) / 2.0;
        let out = device(st, e, fp, scale);
        let _ = labels; // Beschriftung im Gerätekasten (device_label)
        return (out, half);
    }
    let w = CONTOUR * scale;
    let front = loaded_type(st, e).and_then(|t| {
        let size = e.components.get("catalog_item")?.data["size"].as_str()?;
        let row = t["doc"]["sizes"]
            .as_array()?
            .iter()
            .find(|r| r["key"].as_str() == Some(size))?;
        crate::polyline::col_m(row, "b").map(|m| m * 1000.0)
    });
    let half = match category {
        "terminal" => front.unwrap_or(d.max(100.0) + 100.0) / 2.0,
        _ => (d.max(100.0) + 100.0) / 2.0,
    };
    let inline = inline_kind(st, e).zip(match axis {
        [a, .., b] => Some((*a, *b)),
        _ => None,
    });
    let half = inline.map_or(half, |(_, (a, b))| {
        (len(sub(b, a)) / 2.0).max(0.6 * d.max(80.0))
    });
    let mut out = Vec::new();
    // Tellerventil (Durchlass ohne Frontplatte im Katalog): schwarzer Ring, Kern hellblau
    let teller = category == "terminal" && front.is_none() && inline.is_none();
    let half = if teller { 0.75 * d.max(80.0) } else { half };
    let lo = [c[0] - half, c[1] - half];
    let hi = [c[0] + half, c[1] + half];
    if teller {
        out = valve_symbol(c, d.max(80.0), scale);
    } else if let Some((kind, (a, b))) = inline {
        out = inline_symbol(kind, is_round(st, e), a, b, d, scale);
    } else {
        let square = vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
        let mut outline = square.clone();
        outline.push(lo);
        out.push(Prim::Polygon {
            class: if category == "terminal" {
                "fill-black"
            } else {
                fill_of(class)
            },
            pts: square,
        });
        out.push(line("contour", outline, w, Dash::Solid));
        if category == "terminal" && d > 0.0 {
            // Schlauch-/Rohranschluss als heller Kreis im schwarzen Gehäuse (Montagepläne)
            out.push(line(
                "contour-white",
                circle_pts(c, d / 2.0),
                AXIS * scale,
                Dash::Solid,
            ));
        }
    }
    if inline.is_none() && !matches!(category, "terminal" | "equipment") {
        out.push(line("contour", vec![lo, hi], AXIS * scale, Dash::Solid));
        out.push(line(
            "contour",
            vec![[lo[0], hi[1]], [hi[0], lo[1]]],
            AXIS * scale,
            Dash::Solid,
        ));
    }
    if !labels {
        return (out, half);
    }
    // Kennung steht in der Positionsnummer; am Symbol Ø (Durchlass) und Volumenstrom
    let flow = e
        .components
        .get("design")
        .and_then(|c| c.data["flow"].as_str())
        .map(|f| f.replace("m3/", "m³/"));
    let mut parts = Vec::new();
    if category == "terminal" && d > 0.0 {
        parts.push(format!("Ø {}", d.round()));
    }
    parts.extend(flow);
    if !parts.is_empty() {
        // rechts neben dem Symbol, ausserhalb des Kanals (Text wird mittig gesetzt)
        let text = parts.join("  ");
        let tw = text.chars().count() as f64 * 0.5 * LABEL / 2.0;
        out.push(Prim::Text {
            class: Some("label"),
            at: [hi[0] + (2.0 + tw) * scale, c[1]],
            text,
            size: Some(LABEL * scale),
            rot: 0.0,
        });
    }
    (out, half)
}

/// Gerade Kanal-/Rohrstücke, die keine eigene Beschriftung und kein eigenes Mass bekommen: Liegen
/// mehrere gerade Stücke desselben Teilsystems mit gleichem Ø auf derselben Achse (z. B. zwischen
/// zwei Klappen) und höchstens 2 m auseinander, beschriftet und vermasst der Plan nur das längste
/// – wie ein Strang in Montageplänen.
pub(crate) fn quiet_runs(
    st: &State,
    items: &[(stk_model::EntityId, [[f64; 3]; 2], f64)],
) -> std::collections::BTreeSet<stk_model::EntityId> {
    type Key = (&'static str, Option<String>, i64, [i64; 2], i64, i64);
    let mut groups: BTreeMap<Key, Vec<(f64, f64, stk_model::EntityId)>> = BTreeMap::new();
    for (id, [a, b], d) in items {
        let Some(e) = st.entity(id) else { continue };
        let a2 = [a[0], a[1]];
        let b2 = [b[0], b[1]];
        let l = len(sub(b2, a2));
        if l < 1.0 {
            continue;
        }
        let mut dir = unit(sub(b2, a2));
        if dir[0] < -1e-9 || (dir[0].abs() <= 1e-9 && dir[1] < 0.0) {
            dir = mul(dir, -1.0);
        }
        let n = perp(dir);
        let off = a2[0] * n[0] + a2[1] * n[1];
        let (t0, t1) = {
            let (p, q) = (
                a2[0] * dir[0] + a2[1] * dir[1],
                b2[0] * dir[0] + b2[1] * dir[1],
            );
            (p.min(q), p.max(q))
        };
        let key = (
            class_of(st, e),
            subsystem_name(st, e),
            d.round() as i64,
            [
                (dir[0] * 1000.0).round() as i64,
                (dir[1] * 1000.0).round() as i64,
            ],
            off.round() as i64,
            ((a[2] + b[2]) / 2.0).round() as i64,
        );
        groups.entry(key).or_default().push((t0, t1, *id));
    }
    let mut quiet = std::collections::BTreeSet::new();
    for mut v in groups.into_values() {
        v.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.2.cmp(&y.2)));
        let mut cluster: Vec<(f64, f64, stk_model::EntityId)> = Vec::new();
        let mut end = f64::NEG_INFINITY;
        let flush = |c: &mut Vec<(f64, f64, stk_model::EntityId)>,
                     q: &mut std::collections::BTreeSet<stk_model::EntityId>| {
            if let Some(best) = c
                .iter()
                .max_by(|x, y| (x.1 - x.0).total_cmp(&(y.1 - y.0)).then(y.2.cmp(&x.2)))
                .map(|x| x.2)
            {
                q.extend(c.iter().map(|x| x.2).filter(|i| *i != best));
            }
            c.clear();
        };
        for it in v {
            if !cluster.is_empty() && it.0 - end > 2000.0 {
                flush(&mut cluster, &mut quiet);
            }
            end = end.max(it.1);
            cluster.push(it);
        }
        flush(&mut cluster, &mut quiet);
    }
    quiet
}

/// Anmerkung einer Ansicht (`annotation.place`) im Planstil, Masse in Modell-mm.
///
/// - `text`: schwarzer Text 2,5 mm, Mitte bei `at`.
/// - `note`: rote Box (0,5 mm) mit weissem Grund, linke obere Ecke bei `at`, Zeilen rot 2,5 mm.
/// - `stage_line`: rote strichpunktierte Linie 0,7 mm von `at` nach `to`, Text in der Mitte
///   parallel zur Linie.
pub(crate) fn annotation(an: &Value, scale: f64) -> Vec<Prim> {
    let pt = |v: &Value| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
    let Some(at) = pt(&an["at"]) else {
        return Vec::new();
    };
    let text = an["text"].as_str().unwrap_or_default();
    let size = 2.5 * scale;
    match an["kind"].as_str() {
        Some("text") => vec![Prim::Text {
            class: Some("label"),
            at,
            text: text.to_string(),
            size: Some(size),
            rot: 0.0,
        }],
        Some("note") => {
            let lines: Vec<&str> = text.lines().collect();
            let chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
            let w = chars * 0.5 * size + 4.0 * scale;
            let row = 1.6 * size;
            let h = lines.len() as f64 * row + 2.0 * scale;
            let lo = [at[0], at[1] - h];
            let hi = [at[0] + w, at[1]];
            let mut out = vec![Prim::Rect {
                class: "note",
                lo,
                hi,
            }];
            for (i, l) in lines.iter().enumerate() {
                out.push(Prim::Text {
                    class: Some("note"),
                    at: [at[0] + w / 2.0, at[1] - scale - (i as f64 + 0.5) * row],
                    text: (*l).to_string(),
                    size: Some(size),
                    rot: 0.0,
                });
            }
            out
        }
        Some("stage_line") => {
            let Some(to) = pt(&an["to"]) else {
                return Vec::new();
            };
            let mut out = vec![line("stage", vec![at, to], 0.7 * scale, Dash::Axis)];
            if !text.is_empty() {
                let dir = unit(sub(to, at));
                let mut rot = dir[1].atan2(dir[0]).to_degrees();
                if rot > 90.0 {
                    rot -= 180.0;
                } else if rot <= -90.0 {
                    rot += 180.0;
                }
                let mid = mul(add(at, to), 0.5);
                out.push(Prim::Text {
                    class: Some("note"),
                    at: add(mid, mul(perp(dir), 2.5 * scale)),
                    text: text.to_string(),
                    size: Some(size),
                    rot,
                });
            }
            out
        }
        _ => Vec::new(),
    }
}

/// Deutsche Bezeichnung der Katalogkategorie für die Spalte «Art».
fn art_of(category: &str) -> &'static str {
    match category {
        "damper" => "Klappe",
        "terminal" => "Luftdurchlass",
        "equipment" => "Gerät",
        "valve" => "Ventil",
        "flex" => "Flexrohr",
        "support" => "Befestigung",
        "connector" => "Verbinder",
        "fitting" => "Formstück",
        "insulation" => "Dämmung",
        "duct" => "Kanal",
        "pipe" => "Rohr",
        _ => "Bauteil",
    }
}

/// Positionen der Bauteile: gleicher Katalogtyp und gleiche Grösse ergeben eine Position.
/// Name, Kategorie und Hersteller kommen aus dem ins Projekt geladenen Katalogtyp
/// (`library.load`); ist der Typ nicht geladen, steht der Typschlüssel und «–».
/// Nummeriert wird nach Art, Typ und Grösse, damit der Plan bei gleichem Modell gleich bleibt.
pub(crate) fn positions<'a>(
    st: &State,
    parts: impl Iterator<Item = (&'a str, stk_model::EntityId)>,
) -> Vec<PosRow> {
    let loaded: BTreeMap<String, &Value> = st
        .entities
        .values()
        .filter(|e| e.category == "type")
        .filter_map(|e| {
            let c = e.components.get("catalog_type")?;
            Some((c.data["ref"].as_str()?.to_string(), &c.data))
        })
        .collect();
    let mut groups: BTreeMap<(String, String, String, String), Vec<String>> = BTreeMap::new();
    for (key, id) in parts {
        let Some(e) = st.entity(&id) else {
            continue;
        };
        let item = e.components.get("catalog_item").map(|c| &c.data);
        let tref = item
            .and_then(|i| i["type"].as_str())
            .unwrap_or_default()
            .to_string();
        let size = item
            .and_then(|i| i["size"].as_str())
            .unwrap_or_default()
            .to_string();
        let t = loaded.get(&tref);
        let category = part_category(st, e);
        let name = t.and_then(|t| t["doc"]["name"].as_str()).map_or_else(
            || tref.trim_start_matches("lib:").to_string(),
            str::to_string,
        );
        let maker = t
            .and_then(|t| t["catalog_doc"]["manufacturer"].as_str())
            .unwrap_or("–")
            .to_string();
        let art = inline_kind(st, e).map_or(art_of(category), Inline::art);
        groups
            .entry((art.to_string(), name, size, maker))
            .or_default()
            .push(key.to_string());
    }
    groups
        .into_iter()
        .enumerate()
        .map(|(i, ((art, type_name, size, manufacturer), mut refs))| {
            refs.sort();
            PosRow {
                pos: i + 1,
                art,
                manufacturer,
                type_name,
                size,
                refs,
            }
        })
        .collect()
}

/// Kreis als geschlossener Linienzug (36 Stützpunkte).
fn circle_pts(m: [f64; 2], r: f64) -> Vec<[f64; 2]> {
    (0..=36)
        .map(|k| {
            let a = f64::from(k) * 10.0_f64.to_radians();
            [m[0] + r * a.cos(), m[1] + r * a.sin()]
        })
        .collect()
}

/// Runder Deckendurchlass (Tellerventil) wie in Montageplänen: schwarze Scheibe Ø 1,5 × d, darin
/// der Kern Ø d hellblau mit schwarzem Achsenkreuz.
pub(crate) fn valve_symbol(c: [f64; 2], d: f64, scale: f64) -> Vec<Prim> {
    let outer = circle_pts(c, 0.75 * d);
    let inner = circle_pts(c, 0.5 * d);
    let r = 0.5 * d;
    vec![
        Prim::Polygon {
            class: "fill-black",
            pts: outer[..36].to_vec(),
        },
        Prim::Polygon {
            class: "fill-valve",
            pts: inner[..36].to_vec(),
        },
        line(
            "contour",
            vec![[c[0] - r, c[1]], [c[0] + r, c[1]]],
            AXIS * scale,
            Dash::Solid,
        ),
        line(
            "contour",
            vec![[c[0], c[1] - r], [c[0], c[1] + r]],
            AXIS * scale,
            Dash::Solid,
        ),
    ]
}

/// Positionskreis rechts unterhalb des Bauteilsymbols mit Hinweisstrich (Kreis Ø 6 mm Papier).
pub(crate) fn position_mark(c: [f64; 2], half: f64, pos: usize, scale: f64) -> Vec<Prim> {
    let r = 3.0 * scale;
    let corner = [c[0] + half, c[1] - half];
    let m = [corner[0] + 4.0 * scale + r, corner[1] - 4.0 * scale - r];
    let circle: Vec<[f64; 2]> = (0..=36)
        .map(|k| {
            let a = f64::from(k) * 10.0_f64.to_radians();
            [m[0] + r * a.cos(), m[1] + r * a.sin()]
        })
        .collect();
    let toward = unit(sub(corner, m));
    vec![
        line("contour", circle, AXIS * scale * 1.5, Dash::Solid),
        line(
            "contour",
            vec![corner, add(m, mul(toward, r))],
            AXIS * scale,
            Dash::Solid,
        ),
        Prim::Text {
            class: Some("label"),
            at: m,
            text: pos.to_string(),
            size: Some(LABEL * 1.25 * scale),
            rot: 0.0,
        },
    ]
}

/// Beschriftungskasten eines Geräts wie in Montageplänen: Kopf «Lüftungsgerät», darunter
/// «Fabrikat …» und «Typ …», mit Hinweisstrich zur Geräteecke. Ersetzt beim Gerät den
/// Positionskreis; die Positionstabelle führt es weiter.
pub(crate) fn device_label(
    c: [f64; 2],
    half: f64,
    rows_in: &[String],
    scale: f64,
    obstacles: &[([f64; 2], [f64; 2])],
) -> Vec<Prim> {
    let size = 2.5 * scale;
    let row = 1.7 * size;
    let chars = rows_in.iter().map(|r| r.chars().count()).max().unwrap_or(1) as f64;
    let w = chars * 0.6 * size + 3.0 * scale;
    let h = rows_in.len() as f64 * row;
    // Lage: rechts, unten (bündig links, mittig, bündig rechts), links, oben – die erste, die
    // nichts anderes überdeckt; zuerst mit weitem, dann mit engem Abstand zum Gerät. Ist
    // alles belegt, die Lage mit der kleinsten überdeckten Fläche.
    let cands_for = |gap: f64| {
        [
            (
                [c[0] + half + gap, c[1] - h / 2.0],
                [c[0] + half, c[1]],
                [c[0] + half + gap, c[1]],
            ),
            (
                [c[0] - half, c[1] - half - gap - h],
                [c[0], c[1] - half],
                [c[0], c[1] - half - gap],
            ),
            (
                [c[0] - w / 2.0, c[1] - half - gap - h],
                [c[0], c[1] - half],
                [c[0], c[1] - half - gap],
            ),
            (
                [c[0] + half - w, c[1] - half - gap - h],
                [c[0], c[1] - half],
                [c[0], c[1] - half - gap],
            ),
            (
                [c[0] - half - gap - w, c[1] - h / 2.0],
                [c[0] - half, c[1]],
                [c[0] - half - gap, c[1]],
            ),
            (
                [c[0] - w / 2.0, c[1] + half + gap],
                [c[0], c[1] + half],
                [c[0], c[1] + half + gap],
            ),
        ]
    };
    let mut cands = cands_for(8.0 * scale).to_vec();
    cands.extend(cands_for(2.5 * scale));
    // Alles nahe belegt (z. B. mehrere Bauteile auf kurzem Strang): weiter weg mit längerem
    // Hinweisstrich, wie im Büroplan, statt einen anderen Kasten zu überdecken
    for k in [16.0, 24.0, 32.0] {
        cands.extend(cands_for(k * scale));
    }
    let overlap = |lo: [f64; 2], hi: [f64; 2]| -> f64 {
        obstacles
            .iter()
            .map(|(a, b)| {
                (hi[0].min(b[0]) - lo[0].max(a[0])).max(0.0)
                    * (hi[1].min(b[1]) - lo[1].max(a[1])).max(0.0)
            })
            .sum()
    };
    // Kasten und Hinweisstrich (als schmaler Streifen) dürfen nichts anderes überdecken
    let covered = |(lo, from, to): ([f64; 2], [f64; 2], [f64; 2])| -> f64 {
        let t = 0.5 * scale;
        let (slo, shi) = if (from[0] - to[0]).abs() < 1e-9 {
            (
                [from[0] - t, from[1].min(to[1])],
                [from[0] + t, from[1].max(to[1])],
            )
        } else {
            (
                [from[0].min(to[0]), from[1] - t],
                [from[0].max(to[0]), from[1] + t],
            )
        };
        overlap(lo, [lo[0] + w, lo[1] + h]) + overlap(slo, shi)
    };
    let (lo, from, to) = cands
        .iter()
        .copied()
        .find(|c| covered(*c) <= 0.0)
        .or_else(|| {
            cands
                .iter()
                .copied()
                .min_by(|x, y| covered(*x).total_cmp(&covered(*y)))
        })
        .unwrap_or(cands[0]);
    let hi = [lo[0] + w, lo[1] + h];
    let mut out = vec![
        Prim::Rect {
            class: "box",
            lo,
            hi,
        },
        line("contour", vec![from, to], AXIS * scale, Dash::Solid),
    ];
    for k in 1..rows_in.len() {
        let y = hi[1] - k as f64 * row;
        out.push(line(
            "contour",
            vec![[lo[0], y], [hi[0], y]],
            AXIS * scale,
            Dash::Solid,
        ));
    }
    for (k, r) in rows_in.iter().enumerate() {
        let tw = r.chars().count() as f64 * 0.5 * size;
        out.push(Prim::Text {
            class: Some("label"),
            at: [
                lo[0] + 1.5 * scale + tw / 2.0,
                hi[1] - (k as f64 + 0.5) * row,
            ],
            text: r.clone(),
            size: Some(size),
            rot: 0.0,
        });
    }
    out
}

/// Masslinie von `a` nach `b` mit Schrägstrichen an den Enden (Architektenstriche) und dem Mass
/// in mm ohne Einheit, wie in Montageplänen (blau).
pub(crate) fn dimension(a: [f64; 2], b: [f64; 2], scale: f64) -> Vec<Prim> {
    let l = len(sub(b, a));
    if l < 1.0 {
        return Vec::new();
    }
    let dir = unit(sub(b, a));
    let tick = mul(unit(add(dir, perp(dir))), 1.2 * scale);
    let w = AXIS * scale;
    let mut out = vec![
        line("dim", vec![a, b], w, Dash::Solid),
        line(
            "dim",
            vec![sub(a, tick), add(a, tick)],
            0.25 * scale,
            Dash::Solid,
        ),
        line(
            "dim",
            vec![sub(b, tick), add(b, tick)],
            0.25 * scale,
            Dash::Solid,
        ),
    ];
    let mut tdir = dir;
    if tdir[0] < -1e-9 || (tdir[0].abs() <= 1e-9 && tdir[1] < 0.0) {
        tdir = mul(tdir, -1.0);
    }
    out.push(Prim::Text {
        class: Some("dim"),
        at: add(mul(add(a, b), 0.5), mul(perp(tdir), 1.6 * scale)),
        text: format!("{}", l.round()),
        size: Some(LABEL * scale),
        rot: tdir[1].atan2(tdir[0]).to_degrees(),
    });
    out
}

/// Bogen mit senkrechtem Schenkel: Lage des senkrechten Ports im Grundriss und Hinweistext
/// wie in Montageplänen («Bogen nach oben» / «Bogen nach unten»). Senkrecht heisst: ein Port
/// liegt im Grundriss auf dem Scheitel und höher oder tiefer als der andere.
pub(crate) fn vertical_bend(
    e: &Entity,
    ports: &[([f64; 3], f64)],
) -> Option<([f64; 2], &'static str)> {
    let kind = e.components.get("fitting")?.data["kind"].as_str()?;
    if kind != "bend" {
        return None;
    }
    let [(a, _), (b, _)] = ports else {
        return None;
    };
    if (a[2] - b[2]).abs() < 1.0 {
        return None;
    }
    let near = |p: &[f64; 3], q: &[f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1.0;
    // senkrechter Port: steht im Grundriss auf dem Scheitel
    let vertex = e
        .components
        .get("placement")
        .and_then(|c| c.data["vertex"].as_array())
        .and_then(|v| Some([v.first()?.as_f64()?, v.get(1)?.as_f64()?, 0.0]));
    let v = vertex?;
    let (up, other) = if near(a, &v) {
        (a, b)
    } else if near(b, &v) {
        (b, a)
    } else {
        return None;
    };
    let text = if up[2] > other[2] {
        "Bogen nach oben"
    } else {
        "Bogen nach unten"
    };
    Some(([up[0], up[1]], text))
}

/// Rechteck im Grundriss (lo, hi) in mm.
pub(crate) type Bx = ([f64; 2], [f64; 2]);

/// Quader (lo, hi) in mm.
pub(crate) type Bx3 = ([f64; 3], [f64; 3]);

/// Höhenangabe eines Durchlasses wie in den Montageplänen des Auftraggebers: Oberkante ab
/// Unterkante Decke, «OK= -30mm UKD», bündig «OK=UKD», darüber «OK= 15mm UKD».
pub(crate) fn ukd_text(off: f64) -> String {
    let v = off.round() as i64;
    match v {
        0 => "OK=UKD".to_string(),
        v => format!("OK= {v}mm UKD"),
    }
}

/// Teilsystem-Art eines Elements in Grossbuchstaben («ZUL», «FOL» …), aus der Planklasse.
pub(crate) fn subsystem_kind(st: &State, e: &Entity) -> Option<&'static str> {
    match class_of(st, e) {
        "sys-zul" => Some("ZUL"),
        "sys-abl" => Some("ABL"),
        "sys-aul" => Some("AUL"),
        "sys-fol" => Some("FOL"),
        "sys-uml" => Some("UML"),
        "sys-vl" => Some("VL"),
        "sys-rl" => Some("RL"),
        "sys-kon" => Some("KON"),
        _ => None,
    }
}

/// Kasten an Steigleitungen wie in den Lüftungsplänen des Auftraggebers:
/// «FOL / AUL (n.u./n.o.)» – Teilsystem-Arten, dann ob die Leitung nach unten (n.u.) und/oder
/// nach oben (n.o.) weiterläuft.
pub(crate) fn riser_text(kinds: &[&str], down: bool, up: bool) -> String {
    let dir = match (down, up) {
        (true, true) => "n.u./n.o.",
        (true, false) => "n.u.",
        _ => "n.o.",
    };
    // Reihenfolge wie auf den Plänen: «ZUL / ABL», «FOL / AUL»
    let rank = |k: &str| {
        ["ZUL", "ABL", "FOL", "AUL", "UML", "VL", "RL", "KON"]
            .iter()
            .position(|x| *x == k)
            .unwrap_or(99)
    };
    let mut kinds = kinds.to_vec();
    kinds.sort_by_key(|k| rank(k));
    format!("{} ({dir})", kinds.join(" / "))
}

/// Ungefährer Platzbedarf eines mittig gesetzten Texts (Zeichenbreite 0,55 × Höhe).
pub(crate) fn text_box(at: [f64; 2], text: &str, size: f64, rot: f64) -> Bx {
    let mut w = text.chars().count() as f64 * 0.55 * size;
    let mut h = size;
    if rot.to_radians().sin().abs() > 0.7 {
        std::mem::swap(&mut w, &mut h);
    }
    (
        [at[0] - w / 2.0, at[1] - h / 2.0],
        [at[0] + w / 2.0, at[1] + h / 2.0],
    )
}

/// Belegte Rechtecke einer Zeichenliste: Linien je Teilstück, Flächen und Texte. Mit
/// `texts_only` nur die Texte (für Masse, die Kanäle kreuzen dürfen, aber keine Beschriftung).
pub(crate) fn prim_boxes(prims: &[Prim], text_size: f64, texts_only: bool) -> Vec<Bx> {
    let mut out = Vec::new();
    for p in prims {
        match p {
            Prim::Text {
                at,
                text,
                size,
                rot,
                ..
            } => out.push(text_box(*at, text, size.unwrap_or(text_size), *rot)),
            _ if texts_only => {}
            Prim::Rect { lo, hi, .. } => out.push((*lo, *hi)),
            Prim::Polygon { pts, .. } => {
                if let Some(b) = pts_box(pts) {
                    out.push(b);
                }
            }
            Prim::Line { pts, width, .. } => {
                for w in pts.windows(2) {
                    if let Some((lo, hi)) = pts_box(w) {
                        let r = width / 2.0;
                        out.push(([lo[0] - r, lo[1] - r], [hi[0] + r, hi[1] + r]));
                    }
                }
            }
        }
    }
    out
}

fn pts_box(pts: &[[f64; 2]]) -> Option<Bx> {
    let first = pts.first()?;
    let mut lo = *first;
    let mut hi = *first;
    for p in pts {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    Some((lo, hi))
}

/// Überdeckt `b` eines der Rechtecke?
pub(crate) fn hits(b: &Bx, obstacles: &[Bx]) -> bool {
    obstacles
        .iter()
        .any(|(lo, hi)| lo[0] < b.1[0] && hi[0] > b.0[0] && lo[1] < b.1[1] && hi[1] > b.0[1])
}

/// Raumstempel an eine freie Stelle im Raum: zuerst oben mittig (wie bisher), dann in
/// Zeilen nach unten, je mittig, links und rechts. Bleibt alles belegt, bleibt er oben.
pub(crate) fn room_stamp_at(room: Bx, text: &str, size: f64, obstacles: &[Bx]) -> [f64; 2] {
    let (lo, hi) = room;
    let w = text.chars().count() as f64 * 0.55 * size;
    let top = [(lo[0] + hi[0]) / 2.0, hi[1] - 2.4 * size];
    let margin = size;
    let step = 1.6 * size;
    let mut y = top[1];
    while y - size / 2.0 >= lo[1] + margin {
        for x in [
            (lo[0] + hi[0]) / 2.0,
            lo[0] + margin + w / 2.0,
            hi[0] - margin - w / 2.0,
        ] {
            if x - w / 2.0 < lo[0] + margin / 2.0 || x + w / 2.0 > hi[0] - margin / 2.0 {
                continue;
            }
            // mit etwas Luft, damit der Stempel nicht an Linien klebt
            let (blo, bhi) = text_box([x, y], text, size, 0.0);
            let m = 0.4 * size;
            let padded = ([blo[0] - m, blo[1] - m], [bhi[0] + m, bhi[1] + m]);
            if !hits(&padded, obstacles) {
                return [x, y];
            }
        }
        y -= step;
    }
    top
}

/// Längster Abschnitt einer Achse, wenn er achsparallel und mindestens 1 m lang ist:
/// (Anfang, Ende, Messrichtung k quer zum Abschnitt).
type Seg = ([f64; 2], [f64; 2], usize);

fn measured_segment(axis: &[[f64; 2]]) -> Option<Seg> {
    let (a, b) = axis
        .windows(2)
        .map(|w| (w[0], w[1]))
        .max_by(|x, y| len(sub(x.1, x.0)).total_cmp(&len(sub(y.1, y.0))))?;
    let d = sub(b, a);
    let k = if d[1].abs() < 1.0 {
        1
    } else if d[0].abs() < 1.0 {
        0
    } else {
        return None;
    };
    (len(d) >= 1000.0).then_some((a, b, k))
}

/// Nächste Wandfläche quer zum Abschnitt (Koordinate in Richtung k), höchstens 6 m entfernt.
fn nearest_face(m: [f64; 2], walls: &[Bx], k: usize) -> Option<f64> {
    let o = 1 - k;
    let mut best: Option<f64> = None;
    for (lo, hi) in walls {
        if m[o] < lo[o] || m[o] > hi[o] {
            continue;
        }
        if m[k] > lo[k] && m[k] < hi[k] {
            continue; // Achse liegt in der Wand
        }
        for face in [lo[k], hi[k]] {
            let dist = face - m[k];
            if dist.abs() <= 6000.0 && best.is_none_or(|b: f64| dist.abs() < b.abs()) {
                best = Some(dist);
            }
        }
    }
    best.map(|d| m[k] + d)
}

/// Richtung «in den Raum» an einem Durchlass: weg von der nächsten Wandfläche (x oder y), sonst +x.
pub(crate) fn into_room(c: [f64; 2], walls: &[Bx]) -> [f64; 2] {
    let mut best: Option<(f64, [f64; 2])> = None;
    for k in 0..2 {
        if let Some(f) = nearest_face(c, walls, k) {
            let d = c[k] - f;
            if best.is_none_or(|b| d.abs() < b.0) {
                let mut dir = [0.0, 0.0];
                dir[k] = if d >= 0.0 { 1.0 } else { -1.0 };
                best = Some((d.abs(), dir));
            }
        }
    }
    best.map_or([1.0, 0.0], |b| b.1)
}

/// Luftpfeil am Durchlass wie in den Montageplänen: Schaft mit Zickzack und gefüllter Spitze,
/// 5 mm Papier, 0,34 mm, in Luftartfarbe. Zuluft zeigt vom Durchlass weg in den Raum, Abluft
/// zum Durchlass hin. `half` ist die halbe Symbolgrösse, `dir` die Richtung in den Raum.
pub(crate) fn air_arrow(
    c: [f64; 2],
    half: f64,
    dir: [f64; 2],
    kind: &str,
    scale: f64,
) -> Vec<Prim> {
    let class = match kind {
        "ZUL" => "air-zul",
        "ABL" => "air-abl",
        _ => return Vec::new(),
    };
    let l = 5.0 * scale;
    let near = add(c, mul(dir, half + 2.0 * scale));
    let far = add(near, mul(dir, l));
    // Schaft von a nach b, Spitze bei b
    let (a, b) = if kind == "ZUL" {
        (near, far)
    } else {
        (far, near)
    };
    let u = unit(sub(b, a));
    let n = perp(u);
    let at = |t: f64, q: f64| add(add(a, mul(u, t * l)), mul(n, q * l));
    let shaft = vec![
        at(0.0, 0.0),
        at(0.33, 0.0),
        at(0.4, 0.2),
        at(0.47, -0.2),
        at(0.5, 0.0),
        at(0.72, 0.0),
    ];
    vec![
        line(class, shaft, CONTOUR * scale, Dash::Solid),
        Prim::Polygon {
            class,
            pts: vec![at(1.0, 0.0), at(0.7, 0.12), at(0.7, -0.12)],
        },
    ]
}

/// Mass von der nächsten parallelen Wandfläche zur Achse eines geraden, achsparallelen
/// Abschnitts (längster Abschnitt), als Kette aus einem Strang. `walls` sind
/// Grundrissrechtecke (lo, hi) in mm.
#[cfg(test)]
pub(crate) fn wall_dimension(
    axis: &[[f64; 2]],
    walls: &[([f64; 2], [f64; 2])],
    scale: f64,
    blocked: &[Bx],
) -> Vec<Prim> {
    let runs = [("r".to_string(), axis.to_vec())];
    let mut blocked = blocked.to_vec();
    wall_chains(&runs, walls, scale, &mut blocked)
        .into_iter()
        .next()
        .map(|c| c.1)
        .unwrap_or_default()
}

/// Massketten wie in Montageplänen: von der nächsten Wandfläche zur Achse eines Strangs und
/// weiter zu den Achsen paralleler Stränge, die dieselbe Wand als nächste haben – eine Kette
/// statt mehrerer übereinander liegender Einzelmasse. Der Messpunkt liegt auf einem Drittel
/// des längsten Abschnitts; überdeckt die Kette dort etwas aus `blocked`, wird der nächste
/// freie Punkt genommen (zwei Drittel, Mitte, Sechstel, fünf Sechstel). Gesetzte Ketten
/// kommen zu `blocked`. Ergebnis: (Schlüssel des ersten Strangs, Zeichenliste) je Kette.
pub(crate) fn wall_chains(
    runs: &[(String, Vec<[f64; 2]>)],
    walls: &[Bx],
    scale: f64,
    blocked: &mut Vec<Bx>,
) -> Vec<(String, Vec<Prim>)> {
    let segs: Vec<Option<Seg>> = runs.iter().map(|r| measured_segment(&r.1)).collect();
    let mut used = vec![false; runs.len()];
    let mut out = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        let Some((a, b, k)) = segs[i] else { continue };
        if used[i] {
            continue;
        }
        let o = 1 - k;
        let d = sub(b, a);
        let mut first: Option<(Vec<Prim>, Vec<usize>)> = None;
        let mut chosen = None;
        for f in [1.0 / 3.0, 2.0 / 3.0, 0.5, 1.0 / 6.0, 5.0 / 6.0] {
            let m = add(a, mul(d, f));
            let Some(face) = nearest_face(m, walls, k) else {
                continue;
            };
            // Achsen auf derselben Messlinie: parallele Stränge, deren nächste Wand dieselbe ist
            let mut members = vec![(i, m[k])];
            for (j, sj) in segs.iter().enumerate() {
                let Some((a2, b2, k2)) = *sj else { continue };
                if j == i || used[j] || k2 != k {
                    continue;
                }
                if m[o] <= a2[o].min(b2[o]) + 1.0 || m[o] >= a2[o].max(b2[o]) - 1.0 {
                    continue;
                }
                let mut q = m;
                q[k] = a2[k];
                if nearest_face(q, walls, k).is_some_and(|fj| (fj - face).abs() < 1.0) {
                    members.push((j, a2[k]));
                }
            }
            members.sort_by(|x, y| (x.1 - face).abs().total_cmp(&(y.1 - face).abs()));
            let mut p = m;
            p[k] = face;
            let mut prims = Vec::new();
            for (_, c) in &members {
                let mut q = m;
                q[k] = *c;
                if (q[k] - p[k]).abs() >= 1.0 {
                    prims.extend(dimension(p, q, scale));
                    p = q;
                }
            }
            if prims.is_empty() {
                continue;
            }
            let idx: Vec<usize> = members.iter().map(|x| x.0).collect();
            if !hits_any(&prims, blocked, scale) {
                chosen = Some((prims, idx));
                break;
            }
            if first.is_none() {
                first = Some((prims, idx));
            }
        }
        let Some((prims, idx)) = chosen.or(first) else {
            continue;
        };
        for j in idx {
            used[j] = true;
        }
        blocked.extend(prim_boxes(&prims, LABEL * scale, false));
        out.push((run.0.clone(), prims));
    }
    out
}

fn hits_any(prims: &[Prim], blocked: &[Bx], scale: f64) -> bool {
    prim_boxes(prims, LABEL * scale, false)
        .iter()
        .any(|b| hits(b, blocked))
}

#[cfg(test)]
mod tests {

    fn box_hi(prims: &[Prim]) -> [f64; 2] {
        prims
            .iter()
            .find_map(|p| match p {
                Prim::Rect {
                    class: "box", hi, ..
                } => Some(*hi),
                _ => None,
            })
            .expect("Kasten")
    }

    fn box_lo(prims: &[Prim]) -> [f64; 2] {
        prims
            .iter()
            .find_map(|p| match p {
                Prim::Rect {
                    class: "box", lo, ..
                } => Some(*lo),
                _ => None,
            })
            .expect("Kasten")
    }

    #[test]
    fn device_label_avoids_other_shapes() {
        let rows = vec!["Lüftungsgerät".to_string(), "Typ X".to_string()];
        // frei: rechts neben dem Gerät
        let free = device_label([0.0, 0.0], 400.0, &rows, 50.0, &[]);
        assert!(box_lo(&free)[0] > 400.0);
        // rechts belegt (Kanal) → unter dem Gerät, bündig links
        let busy = [([450.0, -300.0], [5000.0, 300.0])];
        let below = device_label([0.0, 0.0], 400.0, &rows, 50.0, &busy);
        let lo = box_lo(&below);
        assert!(lo[1] < -400.0, "{lo:?}");
        assert!((lo[0] + 400.0).abs() < 1e-9, "{lo:?}");
    }
    #[test]
    fn device_label_moves_further_out_when_near_places_are_taken() {
        let rows = vec!["TROX".to_string(), "CF050 L=500 Ø 160".to_string()];
        // rechts, unten, links und oben je ein Kasten dicht am Bauteil
        let busy = [
            ([200.0, -1000.0], [3000.0, 1000.0]),
            ([-3000.0, -1200.0], [3000.0, -200.0]),
            ([-3000.0, -1000.0], [-200.0, 1000.0]),
            ([-3000.0, 200.0], [3000.0, 1200.0]),
        ];
        let p = device_label([0.0, 0.0], 200.0, &rows, 50.0, &busy);
        let lo = box_lo(&p);
        let hi = box_hi(&p);
        let free = busy
            .iter()
            .all(|(a, b)| hi[0] <= a[0] || lo[0] >= b[0] || hi[1] <= a[1] || lo[1] >= b[1]);
        assert!(free, "{lo:?} {hi:?}");
    }
    use super::*;

    #[test]
    fn check_and_multi_blade_dampers_have_pivots() {
        let a = [0.0, 0.0];
        let b = [400.0, 0.0];
        let dots = |p: &[Prim]| {
            p.iter()
                .filter(
                    |q| matches!(q, Prim::Polygon { class: "fill-black", pts } if pts.len() == 36),
                )
                .count()
        };
        let rk = inline_symbol(Inline::Rk, false, a, b, 250.0, 50.0);
        assert_eq!(dots(&rk), 1, "Rückschlagklappe: ein Drehpunkt");
        // Pfeilspitze zeigt in Richtung a → b
        let tip = rk.iter().find_map(|q| match q {
            Prim::Polygon {
                class: "fill-black",
                pts,
            } if pts.len() == 3 => Some(pts[1]),
            _ => None,
        });
        assert!(tip.is_some_and(|t| t[0] > 200.0), "{tip:?}");
        let jk = inline_symbol(Inline::Jk, true, a, b, 250.0, 50.0);
        assert_eq!(dots(&jk), 3, "Jalousieklappe: drei Lamellen");
        assert_eq!(Inline::Rk.art(), "Rückschlagklappe");
        assert_eq!(Inline::Jk.art(), "Jalousieklappe");
    }

    #[test]
    fn plate_valve_black_ring_light_blue_core_with_axis_cross() {
        let p = valve_symbol([0.0, 0.0], 100.0, 50.0);
        let r = |pts: &[[f64; 2]]| pts.iter().map(|q| q[0].hypot(q[1])).fold(0.0, f64::max);
        match (&p[0], &p[1]) {
            (
                Prim::Polygon {
                    class: "fill-black",
                    pts: a,
                },
                Prim::Polygon {
                    class: "fill-valve",
                    pts: b,
                },
            ) => {
                assert!((r(a) - 75.0).abs() < 1e-6, "Ring aussen 1,5 × Ø");
                assert!((r(b) - 50.0).abs() < 1e-6, "Kern = Ø");
            }
            other => panic!("{other:?}"),
        }
        let cross: Vec<_> = p[2..]
            .iter()
            .filter_map(|q| match q {
                Prim::Line {
                    class: "contour",
                    pts,
                    ..
                } => Some(pts.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            cross,
            vec![
                vec![[-50.0, 0.0], [50.0, 0.0]],
                vec![[0.0, -50.0], [0.0, 50.0]]
            ]
        );
    }

    #[test]
    fn air_arrow_points_into_room_for_supply_and_back_for_extract() {
        // Wand links (x -200..0), Durchlass bei x 300: Richtung in den Raum = +x
        let walls = [([-200.0, -1000.0], [0.0, 3000.0])];
        let dir = into_room([300.0, 1000.0], &walls);
        assert_eq!(dir, [1.0, 0.0]);
        let tip = |prims: &[Prim]| match prims.get(1) {
            Some(Prim::Polygon { pts, .. }) => pts[0],
            _ => panic!("Spitze fehlt"),
        };
        let zul = air_arrow([300.0, 1000.0], 125.0, dir, "ZUL", 50.0);
        let abl = air_arrow([300.0, 1000.0], 125.0, dir, "ABL", 50.0);
        // ZUL-Spitze weit weg vom Durchlass, ABL-Spitze nahe dran
        assert!(
            (tip(&zul)[0] - (300.0 + 125.0 + 100.0 + 250.0)).abs() < 1e-6,
            "{zul:?}"
        );
        assert!(
            (tip(&abl)[0] - (300.0 + 125.0 + 100.0)).abs() < 1e-6,
            "{abl:?}"
        );
        assert!(
            matches!(zul.first(), Some(Prim::Line { class: "air-zul", pts, .. }) if pts.len() == 6)
        );
        assert!(air_arrow([0.0, 0.0], 100.0, dir, "AUL", 50.0).is_empty());
    }

    #[test]
    fn inline_symbols_follow_duct_axis() {
        // senkrechter Kanal Ø 250, Baulänge 400: Kasten längs der Achse, BSK rot
        let a = [0.0, 0.0];
        let b = [0.0, 400.0];
        let bsk = inline_symbol(Inline::Bsk, true, a, b, 250.0, 50.0);
        assert!(bsk.iter().all(|p| match p {
            Prim::Line { class, .. } => *class == "bsk",
            Prim::Polygon { class, .. } => *class == "fill-device",
            _ => false,
        }));
        // Kasten: 250 quer (x), 400 längs (y)
        if let Some(Prim::Polygon { pts, .. }) = bsk.first() {
            let xs: Vec<f64> = pts.iter().map(|p| p[0]).collect();
            let ys: Vec<f64> = pts.iter().map(|p| p[1]).collect();
            let span = |v: &[f64]| {
                v.iter().copied().fold(f64::MIN, f64::max)
                    - v.iter().copied().fold(f64::MAX, f64::min)
            };
            assert!((span(&xs) - 250.0).abs() < 1e-6, "{pts:?}");
            assert!((span(&ys) - 400.0).abs() < 1e-6, "{pts:?}");
        } else {
            panic!("Füllung zuerst");
        }
        // Drosselklappe schwarz mit Handhebel (3-Punkt-Linie)
        let dk = inline_symbol(Inline::Dk, false, a, b, 250.0, 50.0);
        assert!(
            dk.iter()
                .any(|p| matches!(p, Prim::Line { class: "contour", pts, .. } if pts.len() == 3))
        );
        // VAV hat den Schrägstrich, CAV nicht
        let vav = inline_symbol(Inline::Vav, false, a, b, 250.0, 50.0);
        let cav = inline_symbol(Inline::Cav, false, a, b, 250.0, 50.0);
        assert_eq!(vav.len(), cav.len() + 1);
    }

    #[test]
    fn flex_label_on_leader_across_pipe() {
        let mut out = Vec::new();
        // waagrechtes Flexrohr Ø 90, 2 m lang: Strich 135 mm vor dem Ende, Text senkrecht
        flex_label(
            &mut out,
            &[[0.0, 0.0], [2000.0, 0.0]],
            90.0,
            50.0,
            "Ø 90".into(),
        );
        let texts: Vec<_> = out
            .iter()
            .filter_map(|x| match x {
                Prim::Text { text, at, rot, .. } => Some((text.clone(), *at, *rot)),
                _ => None,
            })
            .collect();
        assert_eq!(texts.len(), 1);
        let (t, at, rot) = &texts[0];
        assert_eq!(t, "Ø 90");
        assert!((rot - 90.0).abs() < 1e-9, "{rot}");
        // Text oberhalb des Rohrs, links der Hinweislinie (x < 1865)
        assert!(at[1] > 45.0 && at[0] < 1865.0, "{at:?}");
        let lines: Vec<_> = out
            .iter()
            .filter_map(|x| match x {
                Prim::Line { pts, .. } => Some(pts.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 2);
        // schräger Strich kreuzt die Achse bei x = 1865
        let k = &lines[0];
        assert!((k[0][0] + k[1][0] - 2.0 * 1865.0).abs() < 1e-6, "{k:?}");
        assert!(k[0][1] < -45.0 && k[1][1] > 45.0, "{k:?}");
        // Hinweislinie senkrecht ab Rohrkante nach oben
        let h = &lines[1];
        assert!((h[0][0] - 1865.0).abs() < 1e-6 && (h[1][0] - 1865.0).abs() < 1e-6);
        assert!(h[1][1] > 45.0);
    }

    #[test]
    fn flex_ticks_follow_axis_spacing() {
        let mut out = Vec::new();
        // 1 m Achse, Ø 125: Abstand 75 mm → 13 Querstriche (ab halbem Abstand)
        ticks(&mut out, &[[0.0, 0.0], [1000.0, 0.0]], 125.0, 50.0);
        assert_eq!(out.len(), 13);
        if let Some(Prim::Line { pts, .. }) = out.first() {
            assert_eq!(pts[0], [37.5, 62.5]);
            assert_eq!(pts[1], [37.5, -62.5]);
        }
    }

    #[test]
    fn bend_axis_is_tangent_arc() {
        let pts = bend_axis([0.0, 0.0], [0.0, 250.0], [250.0, 250.0]);
        let first = pts[0];
        let last = pts[pts.len() - 1];
        assert!((first[0]).abs() < 1e-9 && (first[1]).abs() < 1e-9);
        assert!((last[0] - 250.0).abs() < 1e-6 && (last[1] - 250.0).abs() < 1e-6);
        // alle Punkte auf dem Kreis um (250, 0) mit R 250 (Tangentenstücke 0,5 mm: < 0,001 mm)
        for p in &pts {
            assert!((len(sub(*p, [250.0, 0.0])) - 250.0).abs() < 1e-3);
        }
    }

    #[test]
    fn wall_dimension_takes_nearest_parallel_face() {
        // senkrechter Kanal bei x = 6300, Wände links (5925..6075) und rechts (8000..8200)
        let walls = [
            ([5925.0, -500.0], [6075.0, 12000.0]),
            ([8000.0, 0.0], [8200.0, 5000.0]),
        ];
        let p = wall_dimension(&[[6300.0, 0.0], [6300.0, 9000.0]], &walls, 50.0, &[]);
        let text = p.iter().find_map(|x| match x {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
        assert_eq!(text.as_deref(), Some("225"));
        // schräger Abschnitt: kein Mass
        assert!(wall_dimension(&[[0.0, 0.0], [3000.0, 3000.0]], &walls, 50.0, &[]).is_empty());
        // keine Wand im Bereich: kein Mass
        assert!(wall_dimension(&[[20000.0, 0.0], [20000.0, 3000.0]], &walls, 50.0, &[]).is_empty());
    }

    fn dim_y(prims: &[Prim]) -> f64 {
        prims
            .iter()
            .find_map(|x| match x {
                Prim::Line {
                    class: "dim", pts, ..
                } => Some(pts[0][1]),
                _ => None,
            })
            .expect("Masslinie")
    }

    #[test]
    fn wall_dimension_moves_off_labels() {
        let walls = [([5925.0, -500.0], [6075.0, 12000.0])];
        let axis = [[6300.0, 0.0], [6300.0, 9000.0]];
        // frei: auf einem Drittel
        let free = wall_dimension(&axis, &walls, 50.0, &[]);
        assert!((dim_y(&free) - 3000.0).abs() < 1e-9);
        // Beschriftung eines Nachbarkanals auf einem Drittel → zwei Drittel
        let label = [([6000.0, 2800.0], [7000.0, 3200.0])];
        let moved = wall_dimension(&axis, &walls, 50.0, &label);
        assert!((dim_y(&moved) - 6000.0).abs() < 1e-9);
        // alles belegt → bleibt auf einem Drittel
        let all = [([5000.0, -1000.0], [8000.0, 10000.0])];
        let kept = wall_dimension(&axis, &walls, 50.0, &all);
        assert!((dim_y(&kept) - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn parallel_runs_share_one_chain() {
        // Wand unten (y -200..0), zwei waagrechte Kanäle bei y 300 und 700, 4 m lang
        let walls = [([-500.0, -200.0], [5000.0, 0.0])];
        let runs = [
            ("EL-0001".to_string(), vec![[0.0, 300.0], [4000.0, 300.0]]),
            ("EL-0002".to_string(), vec![[0.0, 700.0], [4000.0, 700.0]]),
        ];
        let mut blocked = Vec::new();
        let chains = wall_chains(&runs, &walls, 50.0, &mut blocked);
        assert_eq!(chains.len(), 1, "eine Kette");
        let texts: Vec<String> = chains[0]
            .1
            .iter()
            .filter_map(|p| match p {
                Prim::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["300", "400"]);
        assert!(!blocked.is_empty());
    }

    #[test]
    fn hatch_clips_to_wall() {
        // Wand 1000 × 200, Abstand 100: Linien y − x = c für c in (−1000, 200)
        let poly = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 200.0], [0.0, 200.0]];
        let h = hatch(&poly, 100.0, 5.0);
        assert_eq!(h.len(), 11);
        for p in &h {
            let Prim::Line { pts, .. } = p else {
                panic!("Linie erwartet")
            };
            for q in pts {
                assert!(q[0] >= -1e-9 && q[0] <= 1000.0 + 1e-9, "{q:?}");
                assert!(q[1] >= -1e-9 && q[1] <= 200.0 + 1e-9, "{q:?}");
            }
        }
    }

    #[test]
    fn axis_point_on_longest_segment() {
        let p = axis_point(&[[0.0, 0.0], [300.0, 0.0], [300.0, 3000.0]]).expect("Punkt");
        assert!(
            (p[0] - 300.0).abs() < 1e-9 && (p[1] - 2550.0).abs() < 1e-9,
            "{p:?}"
        );
    }

    #[test]
    fn ukd_text_signs() {
        // Schreibweisen aus den Montageplänen des Auftraggebers
        assert_eq!(ukd_text(-30.2), "OK= -30mm UKD");
        assert_eq!(ukd_text(0.3), "OK=UKD");
        assert_eq!(ukd_text(15.0), "OK= 15mm UKD");
        assert_eq!(
            riser_text(&["FOL", "AUL"], true, true),
            "FOL / AUL (n.u./n.o.)"
        );
        assert_eq!(riser_text(&["ZUL"], false, true), "ZUL (n.o.)");
        assert_eq!(riser_text(&["ABL"], true, false), "ABL (n.u.)");
    }

    #[test]
    fn room_stamp_avoids_ducts() {
        let room = ([0.0, 0.0], [6000.0, 4000.0]);
        let text = "3.001 Technik 12.00 m²";
        let size = 125.0;
        // frei: oben mittig wie bisher
        let top = room_stamp_at(room, text, size, &[]);
        assert_eq!(top, [3000.0, 4000.0 - 2.4 * size]);
        // Kanal quer durch den oberen Raumteil → Stempel darunter, frei
        let duct = [([-100.0, 3000.0], [6100.0, 4100.0])];
        let at = room_stamp_at(room, text, size, &duct);
        assert!(at[1] < 3000.0 - size / 2.0, "{at:?}");
        assert!(!hits(&text_box(at, text, size, 0.0), &duct));
        // Raum ganz belegt → bleibt oben
        let full = [([-100.0, -100.0], [6100.0, 4100.0])];
        assert_eq!(room_stamp_at(room, text, size, &full), top);
    }

    #[test]
    fn kote_has_sign_and_no_negative_zero() {
        assert_eq!(kote(2600.0), "+2.60");
        assert_eq!(kote(-0.001), "+0.00");
        assert_eq!(kote(-150.0), "-0.15");
    }
}
