//! `space.create` (Paket 59): Raum aus Begrenzung oder Punkt anlegen.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `level`, `boundary?` (PointRef-Folge) oder
//! `point?` (PointRef im Raum), `name`, `number?`, `height?`. Mit `point` sucht der Kern den
//! geschlossenen Bereich zwischen den Wänden des Geschosses (eigene und Referenzwände): Raster
//! 10 mm, Füllung ab dem Punkt, Umriss vereinfacht und an den Wandflächen exakt eingerastet.

use std::collections::{BTreeMap, VecDeque};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

use crate::scene::{Scene, mm_num};
use crate::snap::{self, Feat, Rigid};

/// Raum aus Begrenzung oder Punkt anlegen.
#[command(name = "space.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["architektur"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpaceCreate {
    /// Geschoss, z. B. `level:EG`.
    #[schemars(length(min = 1))]
    pub level: String,
    /// Umriss als Folge von PointRef (C §6.0), mindestens 3, ohne Wiederholung des ersten Punkts.
    #[schemars(length(min = 3, max = 500))]
    pub boundary: Option<Vec<Value>>,
    /// Punkt im Raum (PointRef); der Raum ist der geschlossene Bereich zwischen den Wänden.
    pub point: Option<Value>,
    /// Raumname, z. B. «Küche».
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    /// Raumnummer, z. B. «3.012».
    #[schemars(length(min = 1, max = 50))]
    pub number: Option<String>,
    /// Lichte Höhe ab FBOK; ohne Angabe bis FBOK des nächsten Geschosses.
    pub height: Option<Value>,
}

impl Execute for SpaceCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "space.create läuft nur über die Sitzung (Session::call)",
        ))
    }
}

type P2 = [f64; 2];

/// Wandumriss im Grundriss: vier Ecken (m) und die vier Kantenlinien.
struct Footprint {
    corners: [P2; 4],
}

fn footprint(start: P2, end: P2, t: f64) -> Option<Footprint> {
    let d = [end[0] - start[0], end[1] - start[1]];
    let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if l < 1e-6 {
        return None;
    }
    let n = [-d[1] / l * t / 2.0, d[0] / l * t / 2.0];
    Some(Footprint {
        corners: [
            [start[0] + n[0], start[1] + n[1]],
            [end[0] + n[0], end[1] + n[1]],
            [end[0] - n[0], end[1] - n[1]],
            [start[0] - n[0], start[1] - n[1]],
        ],
    })
}

fn inside_convex(c: &[P2; 4], p: P2) -> bool {
    let mut sign = 0.0;
    for i in 0..4 {
        let a = c[i];
        let b = c[(i + 1) % 4];
        let cr = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if cr.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return false;
        }
    }
    true
}

/// Wände des Geschosses, deren Höhe den Bereich FBOK + 0,2 … 1,0 m schneidet.
fn walls(
    scene_state: &stk_model::State,
    blobs: &dyn Fn(&stk_model::Hash) -> Option<Vec<u8>>,
    fbok: f64,
) -> Vec<Footprint> {
    let idx = snap::build_index_state(scene_state);
    let mut out = Vec::new();
    for it in idx.items.iter().filter(|i| i.category == "wall") {
        let tf = it
            .rm
            .and_then(|m| idx.transforms.get(&m).copied())
            .unwrap_or(Rigid::IDENTITY);
        let Feat::Wall(w) = snap::feat_of(it, blobs) else {
            continue;
        };
        let z0 = w.z_min + tf.t[2];
        let z1 = w.z_max + tf.t[2];
        if z1 < fbok + 0.2 || z0 > fbok + 1.0 {
            continue;
        }
        let s = tf.apply(w.start);
        let e = tf.apply(w.end);
        if let Some(f) = footprint([s[0], s[1]], [e[0], e[1]], w.thickness) {
            out.push(f);
        }
    }
    out
}

fn area_perimeter(p: &[P2]) -> (f64, f64) {
    let mut a = 0.0;
    let mut l = 0.0;
    for i in 0..p.len() {
        let q = p[i];
        let r = p[(i + 1) % p.len()];
        a += q[0] * r[1] - r[0] * q[1];
        l += ((r[0] - q[0]).powi(2) + (r[1] - q[1]).powi(2)).sqrt();
    }
    (a / 2.0, l)
}

fn seg_cross(a: P2, b: P2, c: P2, d: P2) -> bool {
    let o = |p: P2, q: P2, r: P2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    d1 * d2 < -1e-12 && d3 * d4 < -1e-12
}

fn self_intersects(p: &[P2]) -> bool {
    let n = p.len();
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if seg_cross(p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

/// Douglas-Peucker auf einem geschlossenen Ring.
fn simplify(ring: &[P2], tol: f64) -> Vec<P2> {
    fn dp(pts: &[P2], tol: f64, out: &mut Vec<P2>) {
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
        let (mut best, mut idx) = (0.0, 0);
        for (i, p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
            let dist = ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]).abs() / l;
            if dist > best {
                best = dist;
                idx = i;
            }
        }
        if best > tol {
            dp(&pts[..=idx], tol, out);
            dp(&pts[idx..], tol, out);
        } else {
            out.push(a);
        }
    }
    if ring.len() < 4 {
        return ring.to_vec();
    }
    // am weitesten entfernten Punkt vom ersten teilen
    let far = (1..ring.len())
        .max_by(|&i, &j| {
            let di = (ring[i][0] - ring[0][0]).powi(2) + (ring[i][1] - ring[0][1]).powi(2);
            let dj = (ring[j][0] - ring[0][0]).powi(2) + (ring[j][1] - ring[0][1]).powi(2);
            di.total_cmp(&dj)
        })
        .unwrap_or(1);
    let mut out = Vec::new();
    let first: Vec<P2> = ring[..=far].to_vec();
    let mut second: Vec<P2> = ring[far..].to_vec();
    second.push(ring[0]);
    dp(&first, tol, &mut out);
    dp(&second, tol, &mut out);
    out
}

/// Ecke an den nächsten Wandkanten einrasten: Schnitt zweier nicht paralleler Kanten, sonst Lot.
fn snap_corner(p: P2, lines: &[(P2, P2)], tol: f64) -> P2 {
    let mut near: Vec<(f64, P2, P2)> = lines
        .iter()
        .filter_map(|&(a, b)| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if l < 1e-9 {
                return None;
            }
            let u = [d[0] / l, d[1] / l];
            let dist = ((p[0] - a[0]) * u[1] - (p[1] - a[1]) * u[0]).abs();
            (dist < tol).then_some((dist, a, u))
        })
        .collect();
    near.sort_by(|x, y| x.0.total_cmp(&y.0));
    for i in 0..near.len() {
        for j in i + 1..near.len() {
            let (_, a, u) = near[i];
            let (_, c, v) = near[j];
            let den = u[0] * v[1] - u[1] * v[0];
            if den.abs() < 0.05 {
                continue;
            }
            let t = ((c[0] - a[0]) * v[1] - (c[1] - a[1]) * v[0]) / den;
            let q = [a[0] + u[0] * t, a[1] + u[1] * t];
            if ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt() < tol * 1.5 {
                return q;
            }
        }
    }
    if let Some(&(_, a, u)) = near.first() {
        let t = (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1];
        return [a[0] + u[0] * t, a[1] + u[1] * t];
    }
    p
}

/// Geschlossener Bereich um `p` zwischen den Wänden; Fehler mit Lage der Lücke.
fn region(walls: &[Footprint], p: P2) -> Result<(Vec<P2>, usize), CommandError> {
    if walls.is_empty() {
        return Err(CommandError::new(
            ErrorCode::E_SPACE_NOT_CLOSED,
            "Auf diesem Geschoss gibt es keine Wände, die einen Raum begrenzen",
        )
        .field("/point")
        .hint("Umriss mit boundary angeben oder Wände mit wall.create anlegen."));
    }
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    for w in walls {
        for c in w.corners {
            for k in 0..2 {
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
    }
    if p[0] < lo[0] || p[0] > hi[0] || p[1] < lo[1] || p[1] > hi[1] {
        return Err(CommandError::new(
            ErrorCode::E_SPACE_NOT_CLOSED,
            "Der Punkt liegt ausserhalb aller Wände des Geschosses",
        )
        .field("/point"));
    }
    let margin = 0.5;
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]) + 2.0 * margin;
    let cell = (span / 4000.0).max(0.01);
    let ox = lo[0] - margin;
    let oy = lo[1] - margin;
    let nx = ((hi[0] - lo[0] + 2.0 * margin) / cell).ceil() as usize + 1;
    let ny = ((hi[1] - lo[1] + 2.0 * margin) / cell).ceil() as usize + 1;
    let center = |i: usize, j: usize| [ox + (i as f64 + 0.5) * cell, oy + (j as f64 + 0.5) * cell];
    let mut solid = vec![false; nx * ny];
    for w in walls {
        // Umriss um eine halbe Zelle aufgeweitet, damit schräge Wände dicht sind.
        let c = w.corners;
        let mid = [(c[0][0] + c[2][0]) / 2.0, (c[0][1] + c[2][1]) / 2.0];
        let grow = cell * 0.75;
        let g = c.map(|q| {
            let d = [q[0] - mid[0], q[1] - mid[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
            [q[0] + d[0] / l * grow, q[1] + d[1] / l * grow]
        });
        let (mut bl, mut bh) = ([f64::MAX; 2], [f64::MIN; 2]);
        for q in g {
            for k in 0..2 {
                bl[k] = bl[k].min(q[k]);
                bh[k] = bh[k].max(q[k]);
            }
        }
        let i0 = ((bl[0] - ox) / cell).floor().max(0.0) as usize;
        let i1 = (((bh[0] - ox) / cell).ceil() as usize).min(nx - 1);
        let j0 = ((bl[1] - oy) / cell).floor().max(0.0) as usize;
        let j1 = (((bh[1] - oy) / cell).ceil() as usize).min(ny - 1);
        for j in j0..=j1 {
            for i in i0..=i1 {
                if inside_convex(&g, center(i, j)) {
                    solid[j * nx + i] = true;
                }
            }
        }
    }
    let si = ((p[0] - ox) / cell) as usize;
    let sj = ((p[1] - oy) / cell) as usize;
    if solid[sj * nx + si] {
        return Err(CommandError::validation(
            "/point",
            "Der Punkt liegt in einer Wand",
        ));
    }
    let mut fill = vec![false; nx * ny];
    let mut q = VecDeque::from([(si, sj)]);
    fill[sj * nx + si] = true;
    let mut cells = 0usize;
    while let Some((i, j)) = q.pop_front() {
        cells += 1;
        if i == 0 || j == 0 || i == nx - 1 || j == ny - 1 {
            // Ausgetreten: Lücke = letzte Zelle innerhalb des Wandbereichs auf dem Weg nach aussen.
            let c = center(i, j);
            let gap = [c[0].clamp(lo[0], hi[0]), c[1].clamp(lo[1], hi[1])];
            return Err(CommandError::new(
                ErrorCode::E_SPACE_NOT_CLOSED,
                format!(
                    "Raumbegrenzung ist nicht geschlossen: Lücke ungefähr bei x {} mm, y {} mm",
                    mm_num(gap[0]).round(),
                    mm_num(gap[1]).round()
                ),
            )
            .field("/point")
            .hint("Wand schliessen (wall.create) oder Umriss mit boundary angeben; Raumtrennlinien (space.create_separator) folgen in I2."));
        }
        for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (a, b) = ((i as i64 + di) as usize, (j as i64 + dj) as usize);
            let k = b * nx + a;
            if !solid[k] && !fill[k] {
                fill[k] = true;
                q.push_back((a, b));
            }
        }
    }
    // Umriss: Randkanten der gefüllten Zellen zu einem Ring verketten (äusserer Ring).
    let is = |i: i64, j: i64| {
        i >= 0
            && j >= 0
            && (i as usize) < nx
            && (j as usize) < ny
            && fill[j as usize * nx + i as usize]
    };
    let mut next: BTreeMap<(i64, i64), (i64, i64)> = BTreeMap::new();
    for j in 0..ny as i64 {
        for i in 0..nx as i64 {
            if !is(i, j) {
                continue;
            }
            // Kanten gegen den Uhrzeigersinn um das Gebiet (Gebiet links)
            if !is(i, j - 1) {
                next.insert((i, j), (i + 1, j));
            }
            if !is(i + 1, j) {
                next.insert((i + 1, j), (i + 1, j + 1));
            }
            if !is(i, j + 1) {
                next.insert((i + 1, j + 1), (i, j + 1));
            }
            if !is(i - 1, j) {
                next.insert((i, j + 1), (i, j));
            }
        }
    }
    // Startpunkt: kleinster Gitterpunkt (liegt auf dem äusseren Ring)
    let start = *next
        .keys()
        .next()
        .ok_or_else(|| CommandError::internal("leerer Bereich"))?;
    let mut ring = vec![start];
    let mut cur = next[&start];
    let mut guard = 0usize;
    while cur != start && guard < next.len() + 1 {
        ring.push(cur);
        cur = *next
            .get(&cur)
            .ok_or_else(|| CommandError::internal("Umriss offen"))?;
        guard += 1;
    }
    let pts: Vec<P2> = ring
        .iter()
        .map(|&(i, j)| [ox + i as f64 * cell, oy + j as f64 * cell])
        .collect();
    let simple = simplify(&pts, cell * 1.5);
    let lines: Vec<(P2, P2)> = walls
        .iter()
        .flat_map(|w| (0..4).map(move |k| (w.corners[k], w.corners[(k + 1) % 4])))
        .collect();
    let snapped: Vec<P2> = simple
        .iter()
        .map(|&c| snap_corner(c, &lines, cell * 3.0))
        .collect();
    let mut dedup: Vec<P2> = Vec::new();
    for c in snapped {
        if dedup
            .last()
            .is_none_or(|l: &P2| ((l[0] - c[0]).powi(2) + (l[1] - c[1]).powi(2)).sqrt() > 1e-4)
        {
            dedup.push(c);
        }
    }
    while dedup.len() > 1 && {
        let (f, l) = (dedup[0], dedup[dedup.len() - 1]);
        ((l[0] - f[0]).powi(2) + (l[1] - f[1]).powi(2)).sqrt() <= 1e-4
    } {
        dedup.pop();
    }
    // kollineare Punkte entfernen
    let mut out: Vec<P2> = Vec::new();
    let n = dedup.len();
    for i in 0..n {
        let a = dedup[(i + n - 1) % n];
        let b = dedup[i];
        let c = dedup[(i + 1) % n];
        let cr = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cr.abs() > 1e-7 {
            out.push(b);
        }
    }
    Ok((out, cells))
}

fn mm(m: f64) -> String {
    format!("{} mm", mm_num(m))
}

/// Planer für `space.create`.
#[derive(Debug, Default)]
pub struct SpaceCreatePlanner;

impl ExternalPlanner for SpaceCreatePlanner {
    fn prepare(
        &self,
        _: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        Ok(Box::new(()))
    }

    fn wants_blobs(&self) -> bool {
        true
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: SpaceCreate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        let lid = stk_core::cmds::resolve(st, &inp.level, "/level")?;
        let levels = stk_core::reads::level_elevations(st);
        let pos = levels
            .iter()
            .position(|(e, _, _)| e.id == lid)
            .ok_or_else(|| {
                CommandError::validation("/level", &format!("«{}» ist kein Geschoss", inp.level))
                    .suggest("level.list", json!({}))
            })?;
        let (le, _, fbok) = &levels[pos];
        let fbok = fbok.ok_or_else(|| {
            CommandError::validation(
                "/level",
                &format!("Höhe von «{}» ist nicht bestimmt", inp.level),
            )
        })?;
        let level_sid = le
            .short_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| le.id.0.to_string());
        let level_name = le.name.clone().unwrap_or_default();
        let height = match &inp.height {
            Some(v) => snap::length(v, "/height")?,
            None => {
                let next = levels
                    .iter()
                    .skip(pos + 1)
                    .find_map(|(_, _, f)| *f)
                    .ok_or_else(|| {
                        CommandError::validation(
                            "/height",
                            &format!("«{level_name}» ist das oberste Geschoss: Höhe angeben"),
                        )
                    })?;
                next - fbok
            }
        };
        if !(0.5..=50.0).contains(&height) {
            return Err(CommandError::validation(
                "/height",
                "Raumhöhe zwischen 500 mm und 50 m angeben",
            ));
        }
        if let Some(n) = &inp.number
            && st.entities.values().any(|e| {
                e.category == "space"
                    && e.components
                        .get("space")
                        .is_some_and(|c| c.data["number"] == json!(n))
            })
        {
            return Err(CommandError::validation(
                "/number",
                &format!("Raumnummer «{n}» gibt es schon"),
            ));
        }
        let blobs = ctx.blobs;
        let scene = Scene::new(st, blobs);
        let (poly, how) = match (&inp.boundary, &inp.point) {
            (Some(b), None) => {
                let mut pts = Vec::with_capacity(b.len());
                for (i, v) in b.iter().enumerate() {
                    let (p, _) = scene.point(v, &format!("/boundary/{i}"))?;
                    pts.push([p[0], p[1]]);
                }
                if self_intersects(&pts) {
                    return Err(CommandError::validation(
                        "/boundary",
                        "Umriss überschneidet sich selbst",
                    ));
                }
                (pts, "boundary")
            }
            (None, Some(v)) => {
                let (p, _) = scene.point(v, "/point")?;
                let ws = walls(st, blobs, fbok);
                (region(&ws, [p[0], p[1]])?.0, "point")
            }
            _ => {
                return Err(CommandError::validation(
                    "",
                    "Genau eines von boundary oder point angeben",
                )
                .hint("boundary: Folge von Punkten; point: Punkt im Raum zwischen Wänden"));
            }
        };
        let (signed, perimeter) = area_perimeter(&poly);
        let area = signed.abs();
        if area < 0.01 {
            return Err(CommandError::validation(
                "/boundary",
                "Fläche unter 0,01 m²",
            ));
        }
        // gegen den Uhrzeigersinn speichern
        let mut poly = poly;
        if signed < 0.0 {
            poly.reverse();
        }
        let boundary: Vec<Value> = poly.iter().map(|p| json!([mm(p[0]), mm(p[1])])).collect();
        let r2 = |x: f64| (x * 100.0).round() / 100.0;
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("RM")?;
        let data = json!({
            "level": level_sid,
            "number": inp.number,
            "boundary": boundary,
            "height": mm(height),
            "area": {"value": r2(area), "unit": "m2"},
            "perimeter": mm(perimeter),
            "volume": {"value": r2(area * height), "unit": "m3"},
            "source": how,
        });
        let mut components = BTreeMap::new();
        components.insert("space".to_string(), Component::new(1, data.clone()));
        let sid_s = sid.to_string();
        Ok(Planned {
            ops: vec![Op::Create {
                id,
                short_id: Some(sid),
                category: "space".into(),
                name: Some(inp.name.clone()),
                components,
                ref_model: None,
            }],
            result: json!({
                "id": sid_s,
                "name": inp.name,
                "number": inp.number,
                "level": level_name,
                "area": data["area"],
                "perimeter": data["perimeter"],
                "height": data["height"],
                "volume": data["volume"],
                "corners": poly.len(),
                "boundary": boundary,
                "source": how,
            }),
            notes: vec![format!("Raum {sid_s} «{}»: {:.2} m²", inp.name, area)],
            ..Default::default()
        })
    }
}
