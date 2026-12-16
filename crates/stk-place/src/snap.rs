//! `model.snap_points` (Paket 18, C §6.0.8): Fangkandidaten um einen Punkt, gleich für UI und Agent.
//!
//! Prototyp: Achsen und Achsschnitte (`grid`, `grid_intersection`), Decken (`slab_bottom` = `uk`,
//! `slab_bottom_min` = `uk_min`, `slab_top` = `ok`), Unterzüge (`beam_bottom`), Wände
//! (`wall_face` = `seite.a`/`seite.b`, `wall_axis` = `achse`) aus der Referenzschicht, mit der
//! Ausrichtung des Referenzmodells (`ref_model.align`). Ports folgen mit den Platzierbefehlen.
//! Vorauswahl über eine BVH der Hüllquader; Merkmale werden je Mesh einmal abgeleitet und gehalten.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Entity, EntityId, Hash, Snapshot, State};

use crate::features::{self, Horizontal, MeshM, P3, WallFeatures, dot};

/// Arten von Fangkandidaten (C §6.0.8).
#[derive(
    Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum SnapKind {
    Port,
    GridIntersection,
    Grid,
    WallFace,
    WallAxis,
    WallEnd,
    SlabBottom,
    SlabBottomMin,
    SlabTop,
    BeamBottom,
    CeilingTop,
    CeilingBottom,
    CeilingGrid,
    Opening,
    ElementAxis,
    ElementSide,
    Construction,
    MeshVertex,
    Underlay,
}

/// Fangkandidaten um eine Position oder entlang einer Linie.
#[command(name = "model.snap_points", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelSnapPoints {
    /// Bezugspunkt (PointRef, C §6.0): `{"xyz": [x, y, z]}` oder `{"intersect": ["grid:C", "grid:2"]}`.
    pub near: Value,
    /// Suchradius (Länge nach A08); Standard 1000 mm.
    pub radius: Option<Value>,
    /// Linie, entlang der gesucht wird (z. B. `grid:C`); Abstand zur Linie statt zum Punkt.
    pub along: Option<String>,
    /// Nur diese Arten.
    pub kinds: Option<Vec<SnapKind>>,
    /// Nur Objekte dieses Geschosses (über die Geschosszuordnung des Referenzmodells).
    pub level: Option<String>,
}

impl Execute for ModelSnapPoints {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::new(
            ErrorCode::E_INTERNAL,
            "model.snap_points läuft über die Sitzung (braucht die Meshes der Referenzschicht)",
        ))
    }
}

/// Standardradius 1000 mm (Entscheid 15.12.2026, docs/tasks/18).
pub const DEFAULT_RADIUS: f64 = 1.0;
/// Höchstens so viele Kandidaten.
pub const MAX_CANDIDATES: usize = 50;

// ───────────────────────────── Geometrie-Helfer ─────────────────────────────

/// Starre Transformation Datei → Projekt (Drehung um z, Versatz).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rigid {
    pub theta: f64,
    pub t: P3,
}

impl Rigid {
    pub const IDENTITY: Rigid = Rigid {
        theta: 0.0,
        t: [0.0; 3],
    };

    pub fn apply(&self, p: P3) -> P3 {
        let (s, c) = self.theta.sin_cos();
        [
            c * p[0] - s * p[1] + self.t[0],
            s * p[0] + c * p[1] + self.t[1],
            p[2] + self.t[2],
        ]
    }

    pub fn inverse(&self, p: P3) -> P3 {
        let (s, c) = self.theta.sin_cos();
        let q = [p[0] - self.t[0], p[1] - self.t[1], p[2] - self.t[2]];
        [c * q[0] + s * q[1], -s * q[0] + c * q[1], q[2]]
    }
}

pub(crate) fn len_m(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().map(|x| x / 1000.0),
        Value::String(s) => {
            let s = s.trim();
            if let Some(x) = s.strip_suffix("mm") {
                x.trim().parse::<f64>().ok().map(|x| x / 1000.0)
            } else if let Some(x) = s.strip_suffix('m') {
                x.trim().parse::<f64>().ok()
            } else {
                s.parse::<f64>().ok().map(|x| x / 1000.0)
            }
        }
        Value::Object(o) if o.get("unit") == Some(&json!("mm")) => {
            o.get("value")?.as_f64().map(|x| x / 1000.0)
        }
        _ => None,
    }
}

pub(crate) fn length(v: &Value, field: &str) -> Result<f64, CommandError> {
    len_m(v).filter(|x| x.is_finite()).ok_or_else(|| {
        CommandError::new(ErrorCode::E_UNIT, format!("{field}: Länge erwartet"))
            .field(field)
            .hint("z. B. \"500 mm\"")
    })
}

/// Länge in m als String in mm, gerundet auf 0,01 mm (A17).
pub fn mm(m: f64) -> String {
    let v = (m * 100_000.0).round() / 100.0;
    let v = if v == 0.0 { 0.0 } else { v };
    let s = format!("{v:.2}");
    format!("{} mm", s.trim_end_matches('0').trim_end_matches('.'))
}

pub(crate) fn transform_of(e: &Entity) -> Rigid {
    let t = &e
        .components
        .get("ref_model")
        .map(|c| c.data.clone())
        .unwrap_or(Value::Null)["transform"];
    if t.is_null() {
        return Rigid::IDENTITY;
    }
    let tr: Vec<f64> = t["translation"]
        .as_array()
        .map(|a| a.iter().filter_map(len_m).collect())
        .unwrap_or_default();
    let theta = t["rotation"]
        .as_str()
        .and_then(|r| r.trim_end_matches('°').trim().parse::<f64>().ok())
        .unwrap_or(0.0)
        .to_radians();
    Rigid {
        theta,
        t: [
            tr.first().copied().unwrap_or(0.0),
            tr.get(1).copied().unwrap_or(0.0),
            tr.get(2).copied().unwrap_or(0.0),
        ],
    }
}

// ───────────────────────────── BVH ─────────────────────────────

pub(crate) type Aabb = (P3, P3);

/// Hüllquader-Hierarchie (Mittelwert-Teilung entlang der längsten Achse). Blätter halten Indizes.
#[derive(Debug, Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    items: Vec<(Aabb, usize)>,
}

#[derive(Debug)]
struct Node {
    bb: Aabb,
    /// Blatt: Bereich in `items`; innerer Knoten: Kinder.
    kind: NodeKind,
}

#[derive(Debug)]
enum NodeKind {
    Leaf(usize, usize),
    Inner(usize, usize),
}

fn union(a: Aabb, b: Aabb) -> Aabb {
    (
        [a.0[0].min(b.0[0]), a.0[1].min(b.0[1]), a.0[2].min(b.0[2])],
        [a.1[0].max(b.1[0]), a.1[1].max(b.1[1]), a.1[2].max(b.1[2])],
    )
}

impl Bvh {
    pub fn build(items: Vec<(Aabb, usize)>) -> Self {
        let mut b = Bvh {
            nodes: Vec::new(),
            items,
        };
        if !b.items.is_empty() {
            let n = b.items.len();
            b.split(0, n);
        }
        b
    }

    fn split(&mut self, lo: usize, hi: usize) -> usize {
        let bb = self.items[lo..hi]
            .iter()
            .map(|x| x.0)
            .reduce(union)
            .unwrap_or(([0.0; 3], [0.0; 3]));
        let idx = self.nodes.len();
        self.nodes.push(Node {
            bb,
            kind: NodeKind::Leaf(lo, hi),
        });
        if hi - lo > 8 {
            let ext = [bb.1[0] - bb.0[0], bb.1[1] - bb.0[1], bb.1[2] - bb.0[2]];
            let ax = (0..3)
                .max_by(|a, b| ext[*a].total_cmp(&ext[*b]))
                .unwrap_or(0);
            self.items[lo..hi].sort_by(|a, b| {
                (a.0.0[ax] + a.0.1[ax])
                    .total_cmp(&(b.0.0[ax] + b.0.1[ax]))
                    .then(a.1.cmp(&b.1))
            });
            let mid = (lo + hi) / 2;
            let l = self.split(lo, mid);
            let r = self.split(mid, hi);
            self.nodes[idx].kind = NodeKind::Inner(l, r);
        }
        idx
    }

    /// Indizes aller Einträge, deren Hüllquader die Kugel (p, r) schneidet (über Quader-Test).
    pub fn query(&self, p: P3, r: f64, out: &mut Vec<usize>) {
        if self.nodes.is_empty() {
            return;
        }
        let hit = |bb: &Aabb| (0..3).all(|k| p[k] >= bb.0[k] - r && p[k] <= bb.1[k] + r);
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i];
            if !hit(&n.bb) {
                continue;
            }
            match n.kind {
                NodeKind::Leaf(lo, hi) => {
                    out.extend(self.items[lo..hi].iter().filter(|x| hit(&x.0)).map(|x| x.1));
                }
                NodeKind::Inner(l, r2) => {
                    stack.push(l);
                    stack.push(r2);
                }
            }
        }
    }
}

// ───────────────────────────── Index und Merkmale ─────────────────────────────

#[derive(Debug)]
pub(crate) enum Feat {
    Horizontal(Horizontal, MeshM),
    Wall(WallFeatures),
    None,
}

/// Fangbares Objekt der Referenzschicht.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) label: String,
    pub(crate) category: String,
    pub(crate) mesh: Hash,
    pub(crate) bbox: Aabb,
    pub(crate) rm: Option<EntityId>,
    pub(crate) storey: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct Index {
    rev: i64,
    state_ptr: usize,
    pub(crate) items: Vec<Item>,
    pub(crate) bvh: Bvh,
    pub(crate) axes: Vec<Axis>,
    pub(crate) transforms: BTreeMap<EntityId, Rigid>,
    /// Referenzmodell → (IFC-Geschoss-GlobalId → eigenes Geschoss).
    level_map: BTreeMap<EntityId, BTreeMap<String, String>>,
}

#[derive(Debug, Clone)]
pub(crate) struct Axis {
    pub(crate) tag: String,
    pub(crate) a: P3,
    pub(crate) b: P3,
}

/// Geometrie einer Referenzentität (`ref_geometry`) bzw. einer eigenen Wand (`geometry`).
fn geometry_of(e: &Entity) -> Option<&Value> {
    e.components
        .get("ref_geometry")
        .or_else(|| e.components.get("geometry"))
        .map(|c| &c.data)
}

fn bbox_of(e: &Entity) -> Option<Aabb> {
    let bb = &geometry_of(e)?["bbox"];
    let p = |k: &str| -> Option<P3> {
        let a = bb[k].as_array()?;
        Some([len_m(a.first()?)?, len_m(a.get(1)?)?, len_m(a.get(2)?)?])
    };
    Some((p("min")?, p("max")?))
}

fn build_index(snap: &Snapshot) -> Index {
    let mut idx = build_index_state(&snap.state);
    idx.rev = snap.rev;
    idx.state_ptr = Arc::as_ptr(&snap.state) as usize;
    idx
}

/// Index über einen Stand (ohne Cache-Schlüssel), z. B. für Platzierbefehle auf dem Overlay.
pub(crate) fn build_index_state(st: &State) -> Index {
    let mut idx = Index::default();
    for e in st.entities.values().filter(|e| e.category == "ref_model") {
        idx.transforms.insert(e.id, transform_of(e));
        let mut m = BTreeMap::new();
        if let Some(a) = e
            .components
            .get("ref_model")
            .and_then(|c| c.data["levels"].as_array().cloned())
        {
            for l in a {
                if let (Some(g), Some(t)) = (l["global_id"].as_str(), l["mapped_to"].as_str()) {
                    m.insert(g.to_string(), t.to_string());
                }
            }
        }
        idx.level_map.insert(e.id, m);
    }
    let mut boxes = Vec::new();
    for e in st.entities.values() {
        if let Some(ax) = e
            .components
            .get("grid_axes")
            .and_then(|c| c.data.as_array().cloned())
        {
            let tf = e
                .ref_model
                .and_then(|r| idx.transforms.get(&r).copied())
                .unwrap_or(Rigid::IDENTITY);
            for a in ax {
                let pt = |k: &str| -> Option<P3> {
                    let v = a[k].as_array()?;
                    Some([len_m(v.first()?)?, len_m(v.get(1)?)?, len_m(v.get(2)?)?])
                };
                if let (Some(tag), Some(s), Some(t)) = (a["tag"].as_str(), pt("start"), pt("end")) {
                    idx.axes.push(Axis {
                        tag: tag.to_string(),
                        a: tf.apply(s),
                        b: tf.apply(t),
                    });
                }
            }
        }
        if !matches!(e.category.as_str(), "slab" | "beam" | "wall" | "roof") {
            continue;
        }
        let (Some(bb), Some(mesh)) = (
            bbox_of(e),
            geometry_of(e).and_then(|g| serde_json::from_value::<Hash>(g["mesh"].clone()).ok()),
        ) else {
            continue;
        };
        let label = e
            .short_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| e.id.0.to_string());
        // Referenz: IFC-Geschoss (GlobalId); eigene Wand: eigenes Geschoss (Kurz-ID).
        let storey = e
            .components
            .get("provenance")
            .and_then(|c| c.data["storey"].as_str().map(str::to_string))
            .or_else(|| {
                e.components
                    .get("wall")
                    .and_then(|c| c.data["level"].as_str().map(str::to_string))
            });
        // Achse einer eigenen Wand als Linie `WD-….achse` (A13).
        if let Some(w) = e.components.get("wall") {
            let pt = |k: &str| -> Option<P3> {
                let v = w.data["axis"][k].as_array()?;
                Some([len_m(v.first()?)?, len_m(v.get(1)?)?, len_m(v.get(2)?)?])
            };
            if let (Some(s), Some(t)) = (pt("start"), pt("end")) {
                idx.axes.push(Axis {
                    tag: format!("{label}.achse"),
                    a: s,
                    b: t,
                });
            }
        }
        boxes.push((bb, idx.items.len()));
        idx.items.push(Item {
            label,
            category: e.category.clone(),
            mesh,
            bbox: bb,
            rm: e.ref_model,
            storey,
        });
    }
    idx.axes.sort_by(|a, b| a.tag.cmp(&b.tag));
    idx.bvh = Bvh::build(boxes);
    idx
}

/// Leser für `model.snap_points`, eingehängt in `Session::readers`. Hält Index und Merkmale.
#[derive(Debug, Default)]
pub struct SnapReader {
    index: Mutex<Option<Arc<Index>>>,
    feats: Mutex<BTreeMap<Hash, Arc<Feat>>>,
}

/// Merkmale eines Objekts ohne Cache (für Platzierbefehle).
pub(crate) fn feat_of(item: &Item, blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>) -> Feat {
    blobs(&item.mesh)
        .and_then(|d| stk_model::mesh::decode(&d))
        .map(|(v, t)| MeshM::from_blob_data(&v, &t))
        .map(|m| match item.category.as_str() {
            "wall" => features::wall(&m).map_or(Feat::None, Feat::Wall),
            _ => Feat::Horizontal(features::horizontal(&m), m),
        })
        .unwrap_or(Feat::None)
}

impl SnapReader {
    fn index(&self, snap: &Snapshot) -> Arc<Index> {
        let ptr = Arc::as_ptr(&snap.state) as usize;
        let mut g = self
            .index
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = g.as_ref()
            && i.rev == snap.rev
            && i.state_ptr == ptr
        {
            return i.clone();
        }
        let i = Arc::new(build_index(snap));
        *g = Some(i.clone());
        i
    }

    fn feat(&self, item: &Item, blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>) -> Arc<Feat> {
        if let Some(f) = self
            .feats
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&item.mesh)
        {
            return f.clone();
        }
        let f = blobs(&item.mesh)
            .and_then(|d| stk_model::mesh::decode(&d))
            .map(|(v, t)| MeshM::from_blob_data(&v, &t))
            .map(|m| match item.category.as_str() {
                "wall" => features::wall(&m).map_or(Feat::None, Feat::Wall),
                _ => Feat::Horizontal(features::horizontal(&m), m),
            })
            .unwrap_or(Feat::None);
        let f = Arc::new(f);
        self.feats
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(item.mesh, f.clone());
        f
    }
}

/// Ein Kandidat vor der Ausgabe (Projektkoordinaten in m).
#[derive(Debug, Clone)]
struct Cand {
    kind: SnapKind,
    reference: Value,
    xyz: P3,
    z: Option<f64>,
    dist: f64,
    bindable: bool,
    hint: Option<String>,
}

pub(crate) fn seg_closest(p: P3, a: P3, b: P3, planar: bool) -> (P3, f64) {
    let d = [
        b[0] - a[0],
        b[1] - a[1],
        if planar { 0.0 } else { b[2] - a[2] },
    ];
    let w = [
        p[0] - a[0],
        p[1] - a[1],
        if planar { 0.0 } else { p[2] - a[2] },
    ];
    let dd = dot(d, d);
    let t = if dd > 0.0 {
        (dot(w, d) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [
        a[0] + d[0] * t,
        a[1] + d[1] * t,
        if planar { p[2] } else { a[2] + d[2] * t },
    ];
    let e = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    (q, dot(e, e).sqrt())
}

pub(crate) fn line_intersection(a: &Axis, b: &Axis) -> Option<P3> {
    let (p, r) = ([a.a[0], a.a[1]], [a.b[0] - a.a[0], a.b[1] - a.a[1]]);
    let (q, s) = ([b.a[0], b.a[1]], [b.b[0] - b.a[0], b.b[1] - b.a[1]]);
    let den = r[0] * s[1] - r[1] * s[0];
    let lr = (r[0] * r[0] + r[1] * r[1]).sqrt();
    let ls = (s[0] * s[0] + s[1] * s[1]).sqrt();
    if den.abs() < 1e-9 * lr * ls {
        return None;
    }
    let t = ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / den;
    Some([p[0] + r[0] * t, p[1] + r[1] * t, a.a[2]])
}

impl SnapReader {
    pub(crate) fn axis<'a>(idx: &'a Index, r: &str, field: &str) -> Result<&'a Axis, CommandError> {
        let tag = r
            .strip_prefix("grid:")
            .map(|t| t.trim_matches('"'))
            .or_else(|| r.ends_with(".achse").then_some(r))
            .ok_or_else(|| {
                CommandError::validation(
                    field,
                    "Achse als «grid:<Bezeichnung>» oder Wandachse «WD-….achse» angeben",
                )
            })?;
        let found: Vec<&Axis> = idx.axes.iter().filter(|a| a.tag == tag).collect();
        match found.as_slice() {
            [a] => Ok(a),
            [] => Err(CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("Achse «{tag}» gibt es nicht"),
            )
            .field(field)),
            _ => Err(CommandError::new(
                ErrorCode::E_AMBIGUOUS_REF,
                format!("Achse «{tag}» gibt es {}-mal", found.len()),
            )
            .field(field)),
        }
    }

    fn near_point(idx: &Index, near: &Value) -> Result<P3, CommandError> {
        if let Some(a) = near.get("xyz").and_then(Value::as_array) {
            if a.len() != 3 {
                return Err(CommandError::validation(
                    "/near/xyz",
                    "drei Koordinaten angeben",
                ));
            }
            let mut p = [0.0; 3];
            for (k, v) in a.iter().enumerate() {
                p[k] = length(v, &format!("/near/xyz/{k}"))?;
            }
            return Ok(p);
        }
        if let Some(a) = near.get("intersect").and_then(Value::as_array) {
            let r: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            if r.len() != 2 {
                return Err(CommandError::validation(
                    "/near/intersect",
                    "zwei Achsen angeben",
                ));
            }
            let x = Self::axis(idx, r[0], "/near/intersect/0")?;
            let y = Self::axis(idx, r[1], "/near/intersect/1")?;
            return line_intersection(x, y).ok_or_else(|| {
                CommandError::validation("/near/intersect", "Achsen sind parallel")
            });
        }
        Err(CommandError::validation(
            "/near",
            "near als {\"xyz\": [x, y, z]} oder {\"intersect\": [\"grid:C\", \"grid:2\"]} angeben",
        )
        .hint("Fang-IDs (snp_…) und Flächenbezüge als Punkt folgen mit den Platzierbefehlen."))
    }
}

impl ExternalReader for SnapReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _services: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ModelSnapPoints = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let idx = self.index(snap);
        let p = Self::near_point(&idx, &inp.near)?;
        let r = match &inp.radius {
            Some(v) => length(v, "/radius")?,
            None => DEFAULT_RADIUS,
        };
        if r <= 0.0 {
            return Err(CommandError::validation(
                "/radius",
                "Radius muss positiv sein",
            ));
        }
        let along = match &inp.along {
            Some(a) => Some(Self::axis(&idx, a, "/along")?.clone()),
            None => None,
        };
        let level = match &inp.level {
            Some(l) => Some(stk_core::cmds::resolve(&snap.state, l, "/level").map(|id| {
                snap.state
                    .entity(&id)
                    .and_then(|e| e.short_id)
                    .map(|s| s.to_string())
                    .unwrap_or_default()
            })?),
            None => None,
        };
        let want = |k: SnapKind| inp.kinds.as_ref().is_none_or(|ks| ks.contains(&k));
        // Abstand eines Kandidaten zum Suchort (Punkt bzw. Linie `along`).
        let dist = |q: P3| -> f64 {
            match &along {
                Some(ax) => seg_closest(q, ax.a, ax.b, true).1,
                None => {
                    let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                    dot(e, e).sqrt()
                }
            }
        };
        let mut out: Vec<Cand> = Vec::new();

        // Achsen und Achsschnitte (exakt aus IfcGrid).
        let tag_count = |t: &str| idx.axes.iter().filter(|a| a.tag == t).count();
        for ax in &idx.axes {
            if want(SnapKind::Grid) && along.is_none() {
                let (q, d) = seg_closest(p, ax.a, ax.b, true);
                if d <= r {
                    out.push(Cand {
                        kind: SnapKind::Grid,
                        reference: json!(format!("grid:{}", ax.tag)),
                        xyz: q,
                        z: None,
                        dist: d,
                        bindable: tag_count(&ax.tag) == 1,
                        hint: None,
                    });
                }
            }
        }
        if want(SnapKind::GridIntersection) {
            for (i, a) in idx.axes.iter().enumerate() {
                for b in &idx.axes[i + 1..] {
                    if let Some(mut q) = line_intersection(a, b) {
                        q[2] = p[2];
                        let on = seg_closest(q, a.a, a.b, true).1 < 1e-6
                            && seg_closest(q, b.a, b.b, true).1 < 1e-6;
                        let d = dist(q);
                        if on && d <= r {
                            let mut tags = [a.tag.clone(), b.tag.clone()];
                            tags.sort();
                            out.push(Cand {
                                kind: SnapKind::GridIntersection,
                                reference: json!({"intersect": [format!("grid:{}", tags[0]), format!("grid:{}", tags[1])]}),
                                xyz: q, z: None, dist: d,
                                bindable: tag_count(&a.tag) == 1 && tag_count(&b.tag) == 1, hint: None,
                            });
                        }
                    }
                }
            }
        }

        // Objekte der Referenzschicht: Vorauswahl je Referenzmodell in Dateikoordinaten.
        let mut hits = Vec::new();
        let probe: Vec<(P3, f64)> = match &along {
            None => vec![(p, r)],
            Some(ax) => {
                // Linie in Stücke ≤ r teilen; jede Kugel mit Radius 2r deckt den Schlauch ab.
                let l = features::norm(features::sub(ax.b, ax.a));
                let n = ((l / r).ceil() as usize).clamp(1, 10_000);
                (0..=n)
                    .map(|k| {
                        let t = k as f64 / n as f64;
                        (
                            [
                                ax.a[0] + (ax.b[0] - ax.a[0]) * t,
                                ax.a[1] + (ax.b[1] - ax.a[1]) * t,
                                p[2],
                            ],
                            2.0 * r,
                        )
                    })
                    .collect()
            }
        };
        let mut tfs: Vec<Rigid> = idx.transforms.values().copied().collect();
        tfs.push(Rigid::IDENTITY);
        tfs.dedup();
        for tf in &tfs {
            for (q, rr) in &probe {
                idx.bvh.query(tf.inverse(*q), *rr, &mut hits);
            }
        }
        hits.sort_unstable();
        hits.dedup();
        for i in hits {
            let it = &idx.items[i];
            let tf = it
                .rm
                .and_then(|m| idx.transforms.get(&m).copied())
                .unwrap_or(Rigid::IDENTITY);
            if let Some(l) = &level {
                let mapped = match it.rm {
                    Some(m) => idx
                        .level_map
                        .get(&m)
                        .and_then(|m| it.storey.as_ref().and_then(|s| m.get(s))),
                    None => it.storey.as_ref(),
                };
                if mapped != Some(l) {
                    continue;
                }
            }
            let pf = tf.inverse(p); // Suchpunkt in Dateikoordinaten
            let feat = self.feat(it, blobs);
            match (&*feat, it.category.as_str()) {
                (Feat::Horizontal(h, mesh), cat) => {
                    let (lo, hi) = it.bbox;
                    let x = pf[0].clamp(lo[0], hi[0]);
                    let y = pf[1].clamp(lo[1], hi[1]);
                    let mut push = |kind: SnapKind, part: &str, z: Option<f64>, down: bool| {
                        let Some(z) = z else { return };
                        if !want(kind) {
                            return;
                        }
                        // Punkt auf der Fläche unter dem Suchpunkt, sonst am Rand des Hüllquaders.
                        let on = features::z_at(mesh, x, y, z, down).is_some();
                        let q = tf.apply([x, y, z]);
                        let d = dist(q);
                        if d <= r {
                            out.push(Cand {
                                kind, reference: json!(format!("{}.{part}", it.label)), xyz: q, z: Some(q[2]), dist: d, bindable: true,
                                hint: (!on).then(|| "Punkt am Rand: Fläche liegt nicht unter dem Suchpunkt".to_string())
                                    .or_else(|| (part == "uk" && h.stepped()).then(|| "Mehrere Unterseiten-Ebenen über 5 % der Fläche (uk_min beachten)".to_string())),
                            });
                        }
                    };
                    match cat {
                        "beam" => push(SnapKind::BeamBottom, "uk", h.uk_min(), true),
                        _ => {
                            push(SnapKind::SlabBottom, "uk", h.uk(), true);
                            if h.uk_min() != h.uk() {
                                push(SnapKind::SlabBottomMin, "uk_min", h.uk_min(), true);
                            }
                            push(SnapKind::SlabTop, "ok", h.ok(), false);
                        }
                    }
                }
                (Feat::Wall(w), _) => {
                    let s0 = dot(w.dir, w.start);
                    let s1 = dot(w.dir, w.end);
                    let s = dot(w.dir, pf).clamp(s0.min(s1), s0.max(s1));
                    let z = pf[2].clamp(w.z_min, w.z_max);
                    let la = [-w.dir[1], w.dir[0], 0.0];
                    let mid_off = dot(la, w.start);
                    let base =
                        |off: f64| [w.dir[0] * s + la[0] * off, w.dir[1] * s + la[1] * off, z];
                    let faces = [
                        (SnapKind::WallFace, "seite.a", w.side_a.d),
                        (SnapKind::WallFace, "seite.b", -w.side_b.d),
                        (SnapKind::WallAxis, "achse", mid_off),
                    ];
                    for (kind, part, off) in faces {
                        if !want(kind) {
                            continue;
                        }
                        let q = tf.apply(base(off));
                        let d = dist(q);
                        if d <= r {
                            out.push(Cand {
                                kind,
                                reference: json!(format!("{}.{part}", it.label)),
                                xyz: q,
                                z: None,
                                dist: d,
                                bindable: true,
                                hint: None,
                            });
                        }
                    }
                }
                (Feat::None, _) => {}
            }
        }

        out.sort_by(|a, b| {
            a.dist
                .total_cmp(&b.dist)
                .then(a.reference.to_string().cmp(&b.reference.to_string()))
                .then(a.kind.cmp(&b.kind))
        });
        let total = out.len();
        out.truncate(MAX_CANDIDATES);
        let candidates: Vec<Value> = out
            .into_iter()
            .map(|c| {
                let id = Hash::of(&json!([snap.rev, c.kind, c.reference]));
                let mut v = json!({
                    "snap_id": format!("snp_{}", &id.to_hex()[..16]),
                    "kind": c.kind,
                    "ref": c.reference,
                    "xyz": c.xyz.map(mm),
                    "source": "reference",
                    "bindable": c.bindable,
                    "score": ((1.0 - c.dist / r) * 10_000.0).round() / 10_000.0,
                    "distance": mm(c.dist),
                });
                if let Some(z) = c.z {
                    v["z"] = json!(mm(z));
                }
                if let Some(h) = c.hint {
                    v["hint"] = json!(h);
                }
                v
            })
            .collect();
        Ok(json!({"candidates": candidates, "truncated": total > MAX_CANDIDATES, "radius": mm(r)}))
    }
}
