//! `view.render_svg` (Paket 48): Grundriss eines Geschosses als vereinfachtes SVG mit Kurz-IDs
//! (K06: Zustand für Agenten als Text/Struktur). Eigene Elemente maßstäblich (Kanäle mit Ø als
//! Strichbreite, Formstücke als Linienzug durch die Ports, Bauteile als Quadrat), dazu die
//! Referenzschicht als Umrisse: Wände voll, Unterzüge gestrichelt (über der Schnitthöhe).
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt:
//! `{level, area?: {from, to}, labels?, reference?}`. Ausgabe deterministisch (Reihenfolge nach
//! Kurz-ID, Koordinaten auf 1 mm gerundet).

use std::borrow::Cow;
use std::fmt::Write as _;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Entity, Hash, Snapshot, State};

use crate::scene::Scene;

/// Mindeststrichstärke in mm: kleine Rohre bleiben im Grundriss sichtbar (einlinig).
const MIN_STROKE: f64 = 30.0;

/// Grundriss als SVG (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "view.render_svg", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewRenderSvg {
    pub level: String,
    pub area: Option<Area>,
    pub labels: Option<bool>,
    pub reference: Option<bool>,
    pub style: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub from: Value,
    pub to: Value,
}

impl JsonSchema for ViewRenderSvg {
    fn schema_name() -> Cow<'static, str> {
        "ViewRenderSvg".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["level"],
            "properties": {
                "level": {"type": "string", "description": "Geschoss, z. B. GE-0001 oder level:\"3.OG\""},
                "area": {"type": "object", "additionalProperties": false, "required": ["from", "to"],
                         "description": "Ausschnitt (zwei Ecken); ohne Angabe alles auf dem Geschoss",
                         "properties": {
                             "from": {"$ref": "struktura://schema/place/v1#/$defs/PointRef"},
                             "to":   {"$ref": "struktura://schema/place/v1#/$defs/PointRef"}}},
                "labels": {"type": "boolean", "default": true, "description": "Kurz-IDs anschreiben"},
                "reference": {"type": "boolean", "default": true, "description": "Referenzschicht (Wände, Unterzüge) zeigen"},
                "style": {"enum": ["schema", "plan"], "default": "plan",
                          "description": "plan (Standard): Planstil 1:50 wie pdf.export – zweilinig, Beschriftung, Farben nach Teilsystem; dieses Bild dem Menschen zeigen. schema: einlinige Prüfansicht mit Kurz-IDs, nur zum Nachsehen von Kennungen, nie als Plan zeigen"}
            }
        })
    }
}

impl Execute for ViewRenderSvg {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "view.render_svg läuft über die Sitzung",
        ))
    }
}

/// Leser für `view.render_svg`.
#[derive(Debug, Default)]
pub struct RenderSvgReader;

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

fn pts_mm(v: &Value) -> Vec<[f64; 3]> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let q = p.as_array()?;
                    Some([
                        q.first()?.as_f64()?,
                        q.get(1)?.as_f64()?,
                        q.get(2)?.as_f64()?,
                    ])
                })
                .collect()
        })
        .unwrap_or_default()
}

fn r(x: f64) -> i64 {
    // auf 1 mm runden, −0 vermeiden
    let v = x.round() as i64;
    if v == 0 { 0 } else { v }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Linienart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dash {
    Solid,
    /// verdeckt / Dämmung
    Dashed,
    /// Achse
    Axis,
}

/// Zeichenelement in mm (y nach oben); SVG und PDF zeichnen dieselbe Liste.
#[derive(Debug, Clone)]
pub(crate) enum Prim {
    Rect {
        class: &'static str,
        lo: [f64; 2],
        hi: [f64; 2],
    },
    Line {
        class: &'static str,
        pts: Vec<[f64; 2]>,
        width: f64,
        dash: Dash,
    },
    Polygon {
        class: &'static str,
        pts: Vec<[f64; 2]>,
    },
    Text {
        class: Option<&'static str>,
        at: [f64; 2],
        text: String,
        /// Schrifthöhe in Modell-mm (Planstil); `None` = Standardgrösse der Ausgabe.
        size: Option<f64>,
        /// Drehung in Grad gegen den Uhrzeigersinn.
        rot: f64,
    },
}

/// Ein Objekt der Zeichnung.
#[derive(Debug, Clone)]
pub(crate) struct Shape {
    pub(crate) key: String,
    pub(crate) kind: &'static str,
    pub(crate) prims: Vec<Prim>,
    pub(crate) lo: [f64; 2],
    pub(crate) hi: [f64; 2],
}

/// Grundriss eines Geschosses als Zeichenliste.
#[derive(Debug, Clone)]
pub(crate) struct Drawing {
    pub(crate) level: String,
    pub(crate) shapes: Vec<Shape>,
    pub(crate) lo: [f64; 2],
    pub(crate) hi: [f64; 2],
    /// Planstil: Positionen der Bauteile (gleicher Typ und gleiche Grösse = eine Position).
    pub(crate) positions: Vec<PosRow>,
}

/// Zeile der Positionstabelle (Art, Fabrikat, Typ, Grösse, Menge) wie in Montageplänen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PosRow {
    pub(crate) pos: usize,
    pub(crate) art: String,
    pub(crate) manufacturer: String,
    pub(crate) type_name: String,
    pub(crate) size: String,
    pub(crate) refs: Vec<String>,
}

impl PosRow {
    pub(crate) fn to_json(&self) -> Value {
        json!({"pos": self.pos, "art": self.art, "manufacturer": self.manufacturer,
               "type": self.type_name, "size": self.size, "count": self.refs.len(), "refs": self.refs})
    }
}

impl Drawing {
    pub(crate) fn count(&self, k: &str) -> usize {
        self.shapes.iter().filter(|s| s.kind == k).count()
    }
}

/// Eingabe für [`draw`].
pub(crate) struct DrawIn<'a> {
    pub(crate) level: &'a str,
    pub(crate) area: Option<&'a Area>,
    pub(crate) labels: bool,
    pub(crate) reference: bool,
    /// Planstil mit Massstab (Nenner, z. B. 50): Kanäle zweilinig, Beschriftung, Farben nach
    /// Teilsystem; `None` = Schema für Agenten (einlinig, Kurz-IDs).
    pub(crate) plan: Option<f64>,
    /// Anmerkungen der Ansicht (`annotation.place`); nur im Planstil gezeichnet.
    pub(crate) annotations: &'a [Value],
}

/// Wände und Stützen des Geschosses als Grundrissrechtecke (lo, hi) in mm.
fn wall_boxes(scene: &Scene, fbok: f64, top: f64) -> Vec<([f64; 2], [f64; 2])> {
    scene
        .obstacles()
        .iter()
        .filter(|ob| matches!(ob.category.as_str(), "wall" | "column"))
        .filter(|ob| ob.bbox.0[2] * 1000.0 < top && ob.bbox.1[2] * 1000.0 > fbok)
        .map(|ob| {
            (
                [ob.bbox.0[0] * 1000.0, ob.bbox.0[1] * 1000.0],
                [ob.bbox.1[0] * 1000.0, ob.bbox.1[1] * 1000.0],
            )
        })
        .collect()
}

fn bounds(pts: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

fn mm_of(v: &Value) -> Option<f64> {
    crate::snap::len_m(v).map(|m| m * 1000.0)
}

/// Zeichenliste eines Geschosses (Reihenfolge Räume, Wände, Unterzüge, Kanäle, Formstücke,
/// Bauteile, je nach Kurz-ID).
#[allow(clippy::too_many_lines)]
pub(crate) fn draw(
    st: &State,
    blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
    inp: &DrawIn<'_>,
) -> Result<Drawing, CommandError> {
    let lid = stk_core::cmds::resolve(st, inp.level, "/level")?;
    let levels = stk_core::reads::level_elevations(st);
    let pos = levels
        .iter()
        .position(|(e, _, _)| e.id == lid)
        .ok_or_else(|| {
            CommandError::validation("/level", &format!("«{}» ist kein Geschoss", inp.level))
        })?;
    let level_sid = label(levels[pos].0);
    let fbok = levels[pos].2.unwrap_or(0.0) * 1000.0;
    let top = levels
        .get(pos + 1)
        .and_then(|l| l.2)
        .map_or(f64::INFINITY, |z| z * 1000.0);
    // Decke des Geschosses für Steigleitungen: nächstes Geschoss, beim obersten die Oberkante
    // der eigenen Wände
    let ceiling = if top.is_finite() {
        top
    } else {
        st.entities
            .values()
            .filter_map(|e| e.components.get("wall"))
            .filter(|w| w.data["level"].as_str() == Some(level_sid.as_str()))
            .filter_map(|w| Some(mm_of(&w.data["axis"]["start"][2])? + mm_of(&w.data["height"])?))
            .fold(
                f64::INFINITY,
                |acc: f64, z| if acc.is_finite() { acc.max(z) } else { z },
            )
    };
    let lname = levels[pos]
        .0
        .name
        .clone()
        .unwrap_or_else(|| label(levels[pos].0));
    let scene = Scene::new(st, blobs);
    let area = match inp.area {
        Some(a) => {
            let (p, _) = scene.point(&a.from, "/area/from")?;
            let (q, _) = scene.point(&a.to, "/area/to")?;
            let lo = [p[0].min(q[0]) * 1000.0, p[1].min(q[1]) * 1000.0];
            let hi = [p[0].max(q[0]) * 1000.0, p[1].max(q[1]) * 1000.0];
            if hi[0] - lo[0] < 1.0 || hi[1] - lo[1] < 1.0 {
                return Err(CommandError::validation("/area", "Ausschnitt ohne Fläche"));
            }
            Some((lo, hi))
        }
        None => None,
    };
    let in_level = |z: f64| z >= fbok - 1e-3 && z < top - 1e-3;
    let labels = inp.labels;
    let mut shapes: Vec<Shape> = Vec::new();
    let mut own_walls = std::collections::BTreeSet::new();
    // Planstil: Achsen der Kanäle/Rohre für die Massketten
    let mut runs: Vec<(String, Vec<[f64; 2]>)> = Vec::new();
    // Planstil: Bauteile für Positionsnummern (Kennung, Mitte, halbe Symbolgrösse)
    let mut parts: Vec<(String, [f64; 2], f64, stk_model::EntityId)> = Vec::new();
    // Gedämmte Stränge: Kasten «Thermisch 50mm»
    let mut insul_notes: Vec<(String, [f64; 2], f64, String)> = Vec::new();
    // Steigleitungen: (Schlüssel, Lage, Ø, Teilsystem-Art, läuft nach unten, läuft nach oben)
    let mut risers: Vec<Riser> = Vec::new();
    // Bögen mit senkrechtem Schenkel: Hinweis «Bogen nach oben/unten»
    let mut bend_notes: Vec<(String, [f64; 2], f64, &str)> = Vec::new();
    // Oberkante der Durchlässe (mm), für die Höhenangabe «OK= … UKD»
    let mut terminal_top: std::collections::BTreeMap<String, f64> = Default::default();
    // Planstil: gerade Stücke eines Strangs nur einmal beschriften und vermassen
    let quiet = if inp.plan.is_some() && labels {
        let items: Vec<(stk_model::EntityId, [[f64; 3]; 2], f64)> = st
            .entities
            .values()
            .filter(|e| e.ref_model.is_none() && matches!(e.category.as_str(), "duct" | "pipe"))
            .filter_map(|e| {
                let pl = e.components.get("placement")?;
                let axis = pts_mm(&pl.data["axis"]);
                let [a, b] = axis.as_slice() else { return None };
                if !in_level((a[2] + b[2]) / 2.0) {
                    return None;
                }
                let d = pl.data["ports"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["d"].as_f64())
                    .fold(0.0, f64::max);
                Some((e.id, [*a, *b], d))
            })
            .collect();
        crate::planstil::quiet_runs(st, &items)
    } else {
        std::collections::BTreeSet::new()
    };
    for e in st.entities.values() {
        if e.ref_model.is_some() {
            continue;
        }
        let lbl = label(e);
        // Räume: Umriss mit Nummer, Name und Fläche
        if let Some(sp) = e.components.get("space") {
            if sp.data["level"].as_str() != Some(level_sid.as_str()) {
                continue;
            }
            let pts: Vec<[f64; 2]> = sp.data["boundary"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some([mm_of(p.get(0)?)?, mm_of(p.get(1)?)?]))
                .collect();
            if pts.len() < 3 {
                continue;
            }
            let (lo, hi) = bounds(&pts);
            let mut prims = vec![Prim::Polygon {
                class: if inp.plan.is_some() {
                    "space-plan"
                } else {
                    "space"
                },
                pts,
            }];
            if labels {
                let area = sp.data["area"]["value"].as_f64().unwrap_or(0.0);
                let num = sp.data["number"]
                    .as_str()
                    .map(|n| format!("{n} "))
                    .unwrap_or_default();
                // Planstil: Raumstempel oben im Raum, damit Durchlässe in der Mitte frei bleiben
                let at = match inp.plan {
                    Some(sc) => [(lo[0] + hi[0]) / 2.0, hi[1] - 6.0 * sc],
                    None => [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
                };
                prims.push(Prim::Text {
                    class: Some("space"),
                    at,
                    text: format!("{num}{} {area:.2} m²", e.name.clone().unwrap_or_default()),
                    size: inp.plan.map(|sc| 2.5 * sc),
                    rot: 0.0,
                });
            }
            shapes.push(Shape {
                key: lbl,
                kind: "space",
                prims,
                lo,
                hi,
            });
            continue;
        }
        // Eigene Wände: Umriss aus Achse und Dicke
        if let Some(w) = e.components.get("wall") {
            own_walls.insert(lbl.clone());
            if w.data["level"].as_str() != Some(level_sid.as_str()) {
                continue;
            }
            let pt = |k: &str| -> Option<[f64; 2]> {
                let v = w.data["axis"][k].as_array()?;
                Some([mm_of(v.first()?)?, mm_of(v.get(1)?)?])
            };
            let (Some(a), Some(b), Some(t)) = (pt("start"), pt("end"), mm_of(&w.data["thickness"]))
            else {
                continue;
            };
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-9);
            let n = [-d[1] / l * t / 2.0, d[0] / l * t / 2.0];
            let pts = vec![
                [a[0] + n[0], a[1] + n[1]],
                [b[0] + n[0], b[1] + n[1]],
                [b[0] - n[0], b[1] - n[1]],
                [a[0] - n[0], a[1] - n[1]],
            ];
            let (lo, hi) = bounds(&pts);
            let wall_class = if inp.plan.is_some() {
                "wall-plan"
            } else {
                "wall"
            };
            let mut prims = vec![Prim::Polygon {
                class: wall_class,
                pts: pts.clone(),
            }];
            if let Some(sc) = inp.plan {
                prims.extend(crate::planstil::hatch(&pts, 1.5 * sc, 0.1 * sc));
            }
            if labels && inp.plan.is_none() {
                prims.push(Prim::Text {
                    class: Some("ref"),
                    at: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
                    text: lbl.clone(),
                    size: None,
                    rot: 0.0,
                });
            }
            shapes.push(Shape {
                key: lbl,
                kind: "wall",
                prims,
                lo,
                hi,
            });
            continue;
        }
        let Some(pl) = e.components.get("placement") else {
            continue;
        };
        let axis = pts_mm(&pl.data["axis"]);
        let ports: Vec<([f64; 3], f64)> = pl.data["ports"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        let q = pts_mm(&json!([p["position"].clone()]));
                        Some((*q.first()?, p["d"].as_f64().unwrap_or(0.0)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let d = ports.iter().map(|p| p.1).fold(0.0, f64::max);
        let (kind, line): (&str, Vec<[f64; 3]>) = match e.category.as_str() {
            "duct" if axis.len() >= 2 => ("duct", axis),
            "pipe" if axis.len() >= 2 => ("pipe", axis),
            _ if ports.len() >= 2 && e.category == "fitting" => {
                ("fitting", ports.iter().map(|p| p.0).collect())
            }
            _ if !ports.is_empty() => ("part", ports.iter().map(|p| p.0).collect()),
            _ => continue,
        };
        let zmid = line.iter().map(|p| p[2]).sum::<f64>() / line.len() as f64;
        // Steigleitungen zeigt jedes Geschoss, das sie durchqueren
        let flat: Vec<[f64; 2]> = line.iter().map(|p| [p[0], p[1]]).collect();
        let riser = matches!(kind, "duct" | "pipe")
            && crate::planstil::vertical_at(&flat).is_some()
            && line.iter().any(|p| p[2] < top)
            && line.iter().any(|p| p[2] > fbok);
        if !riser && !in_level(zmid) {
            continue;
        }
        // Steigleitung, die das Geschoss verlässt: Kasten «… (n.u./n.o.)»
        let (down, up) = (
            line.iter().any(|p| p[2] < fbok - 1.0),
            line.iter().any(|p| p[2] > ceiling + 1.0),
        );
        if riser && labels && (down || up) {
            risers.push((
                lbl.clone(),
                flat[0],
                d,
                crate::planstil::subsystem_kind(st, e).unwrap_or("?"),
                down,
                up,
            ));
        }
        let mut lo = [
            line.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - d / 2.0,
            line.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - d / 2.0,
        ];
        let mut hi = [
            line.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) + d / 2.0,
            line.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) + d / 2.0,
        ];
        let cx = (lo[0] + hi[0]) / 2.0;
        let cy = (lo[1] + hi[1]) / 2.0;
        let mut prims = Vec::new();
        if let Some(sc) = inp.plan {
            prims = match kind {
                "duct" | "pipe" => {
                    let lab = labels
                        && !quiet.contains(&e.id)
                        && crate::planstil::vertical_at(&flat).is_none();
                    if lab {
                        runs.push((lbl.clone(), line.iter().map(|p| [p[0], p[1]]).collect()));
                        if let (Some(text), Some(at)) = (
                            crate::planstil::insulation_text(e),
                            crate::planstil::axis_point(&flat),
                        ) {
                            let half = d / 2.0 + crate::planstil::insulation_mm(e);
                            insul_notes.push((lbl.clone(), at, half, text));
                        }
                    }
                    crate::planstil::run(st, e, &line, d, fbok, sc, lab)
                }
                "fitting" => {
                    if labels && let Some((at, text)) = crate::planstil::vertical_bend(e, &ports) {
                        bend_notes.push((lbl.clone(), at, d / 2.0, text));
                    }
                    crate::planstil::fitting(st, e, &ports, sc)
                }
                _ => {
                    // Geräte mit Grundriss (Breite × Tiefe) sitzen auf ihrem Ursprung
                    let fp = crate::planstil::footprint(st, e);
                    let c = fp.map_or([cx, cy], |f| f.0);
                    let (prims, half) = crate::planstil::part(st, e, c, &flat, d, sc, labels);
                    if fp.is_some() {
                        lo = [lo[0].min(c[0] - half), lo[1].min(c[1] - half)];
                        hi = [hi[0].max(c[0] + half), hi[1].max(c[1] + half)];
                    }
                    parts.push((lbl.clone(), c, half, e.id));
                    if crate::planstil::part_category(st, e) == "terminal" {
                        let top = line.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
                        terminal_top.insert(lbl.clone(), top);
                    }
                    prims
                }
            };
            let ins = crate::planstil::insulation_mm(e);
            shapes.push(Shape {
                key: lbl,
                kind,
                prims,
                lo: [lo[0] - ins, lo[1] - ins],
                hi: [hi[0] + ins, hi[1] + ins],
            });
            continue;
        }
        match kind {
            "part" => {
                let s = d.max(100.0);
                prims.push(Prim::Rect {
                    class: "part",
                    lo: [cx - s / 2.0, cy - s / 2.0],
                    hi: [cx + s / 2.0, cy + s / 2.0],
                });
            }
            _ => prims.push(Prim::Line {
                class: kind,
                pts: line.iter().map(|p| [p[0], p[1]]).collect(),
                // Kleine Rohre einlinig mit Mindeststrichstärke, sonst massstäblich (Ø).
                width: d.max(MIN_STROKE),
                dash: Dash::Solid,
            }),
        }
        if labels && kind != "fitting" {
            // Rohr mit Gefälle: Gefälle hinter die Kennung.
            let slope = (kind == "pipe")
                .then(|| e.components.get("run"))
                .flatten()
                .and_then(|c| c.data["slope"]["value"].as_str().map(str::to_string));
            let text = match slope {
                Some(sl) => format!("{lbl} {sl}"),
                None => lbl.clone(),
            };
            prims.push(Prim::Text {
                class: None,
                at: [cx, cy],
                text,
                size: None,
                rot: 0.0,
            });
        }
        shapes.push(Shape {
            key: lbl,
            kind,
            prims,
            lo,
            hi,
        });
    }
    // Unterlagen (dxf.import): hellgrauer Hintergrund je Layer
    if inp.reference {
        for e in st.entities.values().filter(|e| e.category == "underlay") {
            let Some(u) = e.components.get("underlay") else {
                continue;
            };
            if u.data["level"].as_str() != Some(level_sid.as_str()) {
                continue;
            }
            let Some(bytes) = serde_json::from_value::<Hash>(u.data["lines"].clone())
                .ok()
                .and_then(|h| blobs(&h))
            else {
                continue;
            };
            let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            let sid = label(e);
            for (lname, items) in doc["layers"].as_object().into_iter().flatten() {
                let mut prims = Vec::new();
                let mut pts_all: Vec<[f64; 2]> = Vec::new();
                for it in items.as_array().into_iter().flatten() {
                    let xy = |v: &Value| Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]);
                    if let Some(p) = it["p"].as_array() {
                        let mut pts: Vec<[f64; 2]> = p.iter().filter_map(xy).collect();
                        if it["c"].as_bool() == Some(true)
                            && let Some(f) = pts.first().copied()
                        {
                            pts.push(f);
                        }
                        pts_all.extend(pts.iter().copied());
                        prims.push(Prim::Line {
                            class: "underlay",
                            pts,
                            width: inp.plan.map_or(MIN_STROKE / 2.0, |sc| 0.13 * sc),
                            dash: Dash::Solid,
                        });
                    } else if let (Some(t), Some(at)) = (it["t"].as_str(), xy(&it["at"])) {
                        pts_all.push(at);
                        prims.push(Prim::Text {
                            class: Some("underlay"),
                            at,
                            text: t.to_string(),
                            size: it["h"].as_f64().filter(|h| *h > 0.0),
                            rot: it["r"].as_f64().unwrap_or(0.0),
                        });
                    }
                }
                if prims.is_empty() {
                    continue;
                }
                let (lo, hi) = bounds(&pts_all);
                shapes.push(Shape {
                    key: format!("{sid}.layer[{lname}]"),
                    kind: "underlay",
                    prims,
                    lo,
                    hi,
                });
            }
        }
    }
    // Referenzschicht
    if inp.reference {
        for ob in scene.obstacles() {
            if own_walls.contains(&ob.label) {
                continue;
            }
            let (bl, bh) = ob.bbox;
            let (zl, zh) = (bl[2] * 1000.0, bh[2] * 1000.0);
            let class = match ob.category.as_str() {
                "wall" | "column" if zl < top && zh > fbok => "wall",
                "beam" if zl < top && zh > fbok => "beam",
                _ => continue,
            };
            let lo = [bl[0] * 1000.0, bl[1] * 1000.0];
            let hi = [bh[0] * 1000.0, bh[1] * 1000.0];
            let class = match (class, inp.plan.is_some()) {
                ("wall", true) => "wall-plan",
                ("beam", true) => "beam-plan",
                (c, _) => c,
            };
            let mut prims = vec![Prim::Rect { class, lo, hi }];
            if let (Some(sc), "wall-plan") = (inp.plan, class) {
                let poly = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
                prims.extend(crate::planstil::hatch(&poly, 1.5 * sc, 0.1 * sc));
            }
            if labels && inp.plan.is_none() {
                prims.push(Prim::Text {
                    class: Some("ref"),
                    at: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
                    text: ob.label.clone(),
                    size: None,
                    rot: 0.0,
                });
            }
            shapes.push(Shape {
                key: ob.label.clone(),
                kind: if class.starts_with("beam") {
                    "beam"
                } else {
                    "wall"
                },
                prims,
                lo,
                hi,
            });
        }
    }
    // Planstil: Anmerkungen der Ansicht (Hinweis-Box, Etappenlinie, Freitext)
    if let Some(sc) = inp.plan {
        for an in inp.annotations {
            let prims = crate::planstil::annotation(an, sc);
            if prims.is_empty() {
                continue;
            }
            let mut pts: Vec<[f64; 2]> = Vec::new();
            for p in &prims {
                match p {
                    Prim::Line { pts: q, .. } | Prim::Polygon { pts: q, .. } => {
                        pts.extend(q.iter().copied());
                    }
                    Prim::Rect { lo, hi, .. } => pts.extend([*lo, *hi]),
                    Prim::Text { at, .. } => pts.push(*at),
                }
            }
            let (lo, hi) = bounds(&pts);
            shapes.push(Shape {
                key: format!("annotation[{}]", an["n"].as_u64().unwrap_or(0)),
                kind: "note",
                prims,
                lo,
                hi,
            });
        }
    }
    // Ausschnitt
    if let Some((alo, ahi)) = area {
        shapes.retain(|s| {
            s.hi[0] >= alo[0] && s.lo[0] <= ahi[0] && s.hi[1] >= alo[1] && s.lo[1] <= ahi[1]
        });
    }
    // Planstil: Positionsnummern der sichtbaren Bauteile
    let mut positions = Vec::new();
    if let (Some(sc), true) = (inp.plan, labels) {
        let shown: std::collections::BTreeSet<&str> = shapes
            .iter()
            .filter(|s| s.kind == "part")
            .map(|s| s.key.as_str())
            .collect();
        parts.retain(|p| shown.contains(p.0.as_str()));
        positions = crate::planstil::positions(st, parts.iter().map(|p| (p.0.as_str(), p.3)));
        let slabs: Vec<crate::planstil::Bx3> = scene
            .obstacles()
            .iter()
            .filter(|o| matches!(o.category.as_str(), "slab" | "roof"))
            .map(|o| {
                (
                    [
                        o.bbox.0[0] * 1000.0,
                        o.bbox.0[1] * 1000.0,
                        o.bbox.0[2] * 1000.0,
                    ],
                    [
                        o.bbox.1[0] * 1000.0,
                        o.bbox.1[1] * 1000.0,
                        o.bbox.1[2] * 1000.0,
                    ],
                )
            })
            .collect();
        let room_walls = wall_boxes(&scene, fbok, top);
        for row in &positions {
            for r in &row.refs {
                let Some((_, c, h, _)) = parts.iter().find(|p| &p.0 == r) else {
                    continue;
                };
                let device = st
                    .entities
                    .values()
                    .find(|x| {
                        x.short_id.as_ref().map(ToString::to_string).as_deref() == Some(r.as_str())
                    })
                    .filter(|x| crate::planstil::footprint(st, x).is_some());
                let inline = st
                    .entities
                    .values()
                    .find(|x| {
                        x.short_id.as_ref().map(ToString::to_string).as_deref() == Some(r.as_str())
                    })
                    .filter(|x| crate::planstil::inline_kind(st, x).is_some());
                let prims = if let Some(x) = inline {
                    // Klappe/Regler/SD: Kasten «Hersteller / Typ» statt Positionskreis, wie im
                    // Büro-Ausführungsplan (Entscheid Auftraggeber 17.12.: Variante B)
                    let size = if crate::planstil::is_round(st, x)
                        && !row.size.is_empty()
                        && row.size.chars().all(|ch| ch.is_ascii_digit())
                    {
                        format!("Ø {}", row.size)
                    } else {
                        row.size.clone()
                    };
                    let rows = vec![
                        row.manufacturer.clone(),
                        format!("{} {size}", row.type_name).trim().to_string(),
                    ];
                    let obstacles = label_obstacles(&shapes, r, sc);
                    crate::planstil::device_label(*c, *h, &rows, sc, &obstacles)
                } else if let Some(x) = device {
                    let mut rows = vec![
                        "Lüftungsgerät".to_string(),
                        format!("Fabrikat {}", row.manufacturer),
                        format!("Typ {}", row.type_name),
                    ];
                    if let Some(f) = x
                        .components
                        .get("design")
                        .and_then(|c| c.data["flow"].as_str())
                    {
                        rows.push(format!("Volumenstrom {}", f.replace("m3/", "m³/")));
                    }
                    let obstacles = label_obstacles(&shapes, r, sc);
                    crate::planstil::device_label(*c, *h, &rows, sc, &obstacles)
                } else {
                    crate::planstil::position_mark(*c, *h, row.pos, sc)
                };
                let pts: Vec<[f64; 2]> = prims
                    .iter()
                    .filter_map(|p| match p {
                        Prim::Line { pts, .. } => Some(pts.clone()),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                let (lo, hi) = bounds(&pts);
                shapes.push(Shape {
                    key: format!("{r}.pos"),
                    kind: "pos",
                    prims,
                    lo,
                    hi,
                });
                // Durchlass: Höhe der Oberkante ab Unterkante Decke im Kasten, wie in
                // Montageplänen («OK= -30mm UKD»)
                let Some(top) = terminal_top.get(r) else {
                    continue;
                };
                // Luftpfeil neben dem Durchlass (Zuluft weg, Abluft hin)
                if let Some(kind) = st
                    .entities
                    .values()
                    .find(|x| {
                        x.short_id.as_ref().map(ToString::to_string).as_deref() == Some(r.as_str())
                    })
                    .and_then(|x| crate::planstil::subsystem_kind(st, x))
                {
                    // weg von der Wand; liegt dort Text oder ein Kasten, quer dazu oder zur Wand
                    let mut obstacles = label_obstacles(&shapes, "", sc);
                    for x in &shapes {
                        obstacles.extend(crate::planstil::prim_boxes(&x.prims, 2.5 * sc, true));
                    }
                    let d0 = crate::planstil::into_room(*c, &room_walls);
                    let free = |dir: [f64; 2]| {
                        let p = crate::planstil::air_arrow(*c, *h, dir, kind, sc);
                        let b = bounds_of(&crate::planstil::prim_boxes(&p, 2.5 * sc, false));
                        !crate::planstil::hits(&b, &obstacles)
                    };
                    let dir = [d0, [-d0[1], d0[0]], [d0[1], -d0[0]], [-d0[0], -d0[1]]]
                        .into_iter()
                        .find(|d| free(*d))
                        .unwrap_or(d0);
                    let prims = crate::planstil::air_arrow(*c, *h, dir, kind, sc);
                    if !prims.is_empty() {
                        let pts: Vec<[f64; 2]> = prims
                            .iter()
                            .flat_map(|p| match p {
                                Prim::Line { pts, .. } | Prim::Polygon { pts, .. } => pts.clone(),
                                _ => Vec::new(),
                            })
                            .collect();
                        let (lo, hi) = bounds(&pts);
                        shapes.push(Shape {
                            key: format!("{r}.luftpfeil"),
                            kind: "pos",
                            prims,
                            lo,
                            hi,
                        });
                    }
                }
                let Some(uk) = slab_above(&slabs, *c, *top) else {
                    continue;
                };
                let rows = [crate::planstil::ukd_text(*top - uk)];
                let obstacles = label_obstacles(&shapes, r, sc);
                let prims = crate::planstil::device_label(*c, *h, &rows, sc, &obstacles);
                let (lo, hi) = bounds_of(&crate::planstil::prim_boxes(&prims, 2.5 * sc, false));
                shapes.push(Shape {
                    key: format!("{r}.hoehe"),
                    kind: "pos",
                    prims,
                    lo,
                    hi,
                });
            }
        }
    }
    // Planstil: Steigzonen-Kasten «FOL / AUL (n.u./n.o.)»; nahe beieinander liegende
    // Steigleitungen mit gleicher Richtung teilen sich einen Kasten
    if let (Some(sc), true) = (inp.plan, labels) {
        let mut done = vec![false; risers.len()];
        for i in 0..risers.len() {
            if done[i] {
                continue;
            }
            let (key, c0, d0, _, down, up) = &risers[i];
            let mut group = vec![i];
            for (j, r) in risers.iter().enumerate().skip(i + 1) {
                let near = (r.1[0] - c0[0]).hypot(r.1[1] - c0[1]) <= 1000.0;
                if !done[j] && near && r.4 == *down && r.5 == *up {
                    group.push(j);
                }
            }
            let mut kinds: Vec<&str> = Vec::new();
            let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for &j in &group {
                done[j] = true;
                let r = &risers[j];
                if !kinds.contains(&r.3) {
                    kinds.push(r.3);
                }
                lo = [lo[0].min(r.1[0] - r.2 / 2.0), lo[1].min(r.1[1] - r.2 / 2.0)];
                hi = [hi[0].max(r.1[0] + r.2 / 2.0), hi[1].max(r.1[1] + r.2 / 2.0)];
            }
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let half = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 2.0).max(d0 / 2.0);
            let rows = [crate::planstil::riser_text(&kinds, *down, *up)];
            let obstacles = label_obstacles(&shapes, key, sc);
            let prims = crate::planstil::device_label(c, half, &rows, sc, &obstacles);
            let (blo, bhi) = bounds_of(&crate::planstil::prim_boxes(&prims, 2.5 * sc, false));
            shapes.push(Shape {
                key: format!("{key}.steig"),
                kind: "pos",
                prims,
                lo: blo,
                hi: bhi,
            });
        }
    }
    // Planstil: Dämmkasten «Thermisch 50mm» je gedämmtem Strang
    if let (Some(sc), true) = (inp.plan, labels) {
        for (key, at, half, text) in &insul_notes {
            // auch der eigene Strang ist Hindernis: der Kasten steht neben dem Kanal
            let obstacles = label_obstacles(&shapes, "", sc);
            let rows = [text.clone()];
            let prims = crate::planstil::device_label(*at, *half, &rows, sc, &obstacles);
            let (lo, hi) = bounds_of(&crate::planstil::prim_boxes(&prims, 2.5 * sc, false));
            shapes.push(Shape {
                key: format!("{key}.daemmung"),
                kind: "pos",
                prims,
                lo,
                hi,
            });
        }
    }
    // Planstil: Hinweiskasten an Bögen mit senkrechtem Schenkel (vor den Massen, damit diese
    // ausweichen)
    if let (Some(sc), true) = (inp.plan, labels) {
        for (key, at, half, text) in &bend_notes {
            // Senkrechter Schenkel zu einem Gerät oder Durchlass: das Bauteil zeigt es schon
            let on_part = shapes.iter().any(|s| {
                s.kind == "part"
                    && at[0] >= s.lo[0]
                    && at[0] <= s.hi[0]
                    && at[1] >= s.lo[1]
                    && at[1] <= s.hi[1]
            });
            // Läuft der senkrechte Schenkel als Steigleitung weiter, sagt es deren Kasten
            let on_riser = risers
                .iter()
                .any(|r| (r.1[0] - at[0]).hypot(r.1[1] - at[1]) < 1.0);
            if on_part || on_riser {
                continue;
            }
            let obstacles = label_obstacles(&shapes, key, sc);
            let rows = [text.to_string()];
            let prims = crate::planstil::device_label(*at, *half, &rows, sc, &obstacles);
            let (lo, hi) = bounds_of(&crate::planstil::prim_boxes(&prims, 2.5 * sc, false));
            shapes.push(Shape {
                key: format!("{key}.hinweis"),
                kind: "pos",
                prims,
                lo,
                hi,
            });
        }
    }
    // Planstil: Mass von der nächsten Wand zur Kanalachse (nach den Beschriftungskästen,
    // damit es ihnen ausweicht)
    if let (Some(sc), true) = (inp.plan, labels) {
        let walls = wall_boxes(&scene, fbok, top);
        // Masse kreuzen Kanäle, überdecken aber keine Beschriftung und kein anderes Mass
        let mut blocked: Vec<crate::planstil::Bx> = shapes
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    "duct" | "pipe" | "fitting" | "part" | "pos" | "note"
                )
            })
            .flat_map(|s| {
                // Beschriftungskästen und Hinweise ganz, bei Kanälen nur die Texte
                let whole = matches!(s.kind, "pos" | "note");
                crate::planstil::prim_boxes(&s.prims, 2.5 * sc, !whole)
            })
            .collect();
        for (key, prims) in crate::planstil::wall_chains(&runs, &walls, sc, &mut blocked) {
            let pts: Vec<[f64; 2]> = prims
                .iter()
                .filter_map(|p| match p {
                    Prim::Line { pts, .. } => Some(pts.clone()),
                    _ => None,
                })
                .flatten()
                .collect();
            let (lo, hi) = bounds(&pts);
            shapes.push(Shape {
                key: format!("{key}.mass"),
                kind: "dim",
                prims,
                lo,
                hi,
            });
        }
    }
    // Planstil: Raumstempel an eine Stelle, die kein Kanal, Bauteil, Mass oder Text belegt
    if let (Some(sc), true) = (inp.plan, labels) {
        let obstacles: Vec<crate::planstil::Bx> = shapes
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    "duct" | "pipe" | "fitting" | "part" | "pos" | "dim" | "note"
                )
            })
            .flat_map(|s| crate::planstil::prim_boxes(&s.prims, 2.5 * sc, false))
            .collect();
        for s in shapes.iter_mut().filter(|s| s.kind == "space") {
            let room = (s.lo, s.hi);
            for p in &mut s.prims {
                if let Prim::Text {
                    class: Some("space"),
                    at,
                    text,
                    size: Some(size),
                    ..
                } = p
                {
                    *at = crate::planstil::room_stamp_at(room, text, *size, &obstacles);
                }
            }
        }
    }
    shapes.sort_by(|a, b| {
        let order = |k: &str| match k {
            "underlay" => -1,
            "space" => 0,
            "wall" => 1,
            "beam" => 2,
            "duct" | "pipe" => 3,
            "fitting" => 4,
            "dim" => 6,
            "pos" => 7,
            "note" => 8,
            _ => 5,
        };
        (order(a.kind), &a.key).cmp(&(order(b.kind), &b.key))
    });
    let (lo, hi) = match area {
        Some(a) => a,
        None if shapes.is_empty() => ([0.0, 0.0], [1000.0, 1000.0]),
        None => (
            [
                shapes.iter().map(|s| s.lo[0]).fold(f64::INFINITY, f64::min) - 500.0,
                shapes.iter().map(|s| s.lo[1]).fold(f64::INFINITY, f64::min) - 500.0,
            ],
            [
                shapes
                    .iter()
                    .map(|s| s.hi[0])
                    .fold(f64::NEG_INFINITY, f64::max)
                    + 500.0,
                shapes
                    .iter()
                    .map(|s| s.hi[1])
                    .fold(f64::NEG_INFINITY, f64::max)
                    + 500.0,
            ],
        ),
    };
    Ok(Drawing {
        level: lname,
        shapes,
        lo,
        hi,
        positions,
    })
}

fn pts_attr(pts: &[[f64; 2]]) -> String {
    pts.iter()
        .map(|p| format!("{},{}", r(p[0]), r(-p[1])))
        .collect::<Vec<_>>()
        .join(" ")
}

/// SVG einer Zeichenliste (y im SVG gespiegelt).
pub(crate) fn to_svg(dr: &Drawing) -> String {
    let (lo, hi) = (dr.lo, dr.hi);
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let font = (w.max(h) / 60.0).clamp(80.0, 600.0);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" data-level="{}" data-unit="mm">"#,
        r(lo[0]),
        r(-hi[1]),
        r(w),
        r(h),
        esc(&dr.level)
    );
    let _ = write!(
        svg,
        "<style>.space{{fill:#eef6ee;stroke:#7aa37a;stroke-width:10}}.wall{{fill:#ddd;stroke:#555;stroke-width:20}}.beam{{fill:none;stroke:#888;stroke-width:20;stroke-dasharray:200 100}}.duct{{fill:none;stroke:#1f6fb2;stroke-linecap:butt}}.pipe{{fill:none;stroke:#b5352a;stroke-linecap:butt}}.fitting{{fill:none;stroke:#1f6fb2;stroke-linejoin:round}}.part{{fill:#f2b84b;stroke:#7a5200;stroke-width:15}}text{{font:{}px sans-serif;text-anchor:middle;dominant-baseline:middle;fill:#000}}text.ref{{fill:#666}}text.space{{fill:#2f5f2f}}text.label{{fill:#000;text-anchor:middle}}.sys-zul,.sys-abl,.sys-aul,.sys-fol,.sys-uml,.sys-vl,.sys-rl,.sys-kon,.sys-none{{fill:none;stroke-linecap:butt;stroke-linejoin:miter}}.sys-zul{{stroke:#d91a1a}}.sys-abl{{stroke:#c89600}}.sys-aul{{stroke:#1a8c1a}}.sys-fol{{stroke:#993300}}.sys-uml{{stroke:#e67300}}.sys-vl{{stroke:#cc0000}}.sys-rl{{stroke:#004dcc}}.sys-kon{{stroke:#80339a}}.sys-none{{stroke:#1f6fb2}}.contour{{fill:none;stroke:#000;stroke-linecap:butt}}.dim{{fill:none;stroke:#0033cc}}text.dim{{fill:#0033cc;stroke:none}}.fill-zul{{fill:#f5a3a3}}.fill-abl{{fill:#f4e3a2}}.fill-aul{{fill:#99ff99}}.fill-fol{{fill:#cc9980}}.fill-device{{fill:#bfbfbf}}.box{{fill:#fff;stroke:#000;stroke-width:25}}.fill-uml{{fill:#f8c471}}.fill-vl{{fill:#f4a6a6}}.fill-rl{{fill:#a6c8f4}}.fill-kon{{fill:#d7bde2}}.fill-none{{fill:#cce0f2}}.fill-black{{fill:#000}}.fill-valve{{fill:#c2d4e8}}.contour-white{{fill:none;stroke:#fff;stroke-linecap:butt}}.underlay{{fill:none;stroke:#b3b3b3}}text.underlay{{fill:#8c8c8c;stroke:none}}.note{{fill:#fff;stroke:#d90000;stroke-width:25}}.stage{{fill:none;stroke:#d90000}}text.note{{fill:#d90000}}.wall-plan{{fill:#e6e6e6;stroke:#737373;stroke-width:12}}.hatch{{fill:none;stroke:#8c8c8c}}.bsk{{fill:none;stroke:#d90000}}.fill-white{{fill:#fff}}.air-zul{{fill:#ffabab;stroke:#ffabab;stroke-linejoin:round;stroke-linecap:round}}.air-abl{{fill:#feeda9;stroke:#feeda9;stroke-linejoin:round;stroke-linecap:round}}.space-plan{{fill:#fff;stroke:#b3b3b3;stroke-width:6}}.beam-plan{{fill:none;stroke:#999;stroke-width:9;stroke-dasharray:150 75}}text.space{{fill:#2f5f2f}}</style>",
        r(font)
    );
    for s in &dr.shapes {
        let key = esc(&s.key);
        for p in &s.prims {
            match p {
                Prim::Rect { class, lo, hi } => {
                    let _ = write!(
                        svg,
                        r#"<rect class="{class}" data-ref="{key}" x="{}" y="{}" width="{}" height="{}"/>"#,
                        r(lo[0]),
                        r(-hi[1]),
                        r(hi[0] - lo[0]),
                        r(hi[1] - lo[1])
                    );
                }
                Prim::Line {
                    class,
                    pts,
                    width,
                    dash,
                } => {
                    let da = match dash {
                        Dash::Solid => String::new(),
                        Dash::Dashed => {
                            // wie PDF: 0,35/0,39 mm bei 0,17 mm Strich
                            format!(
                                r#" stroke-dasharray="{} {}""#,
                                r(width * 2.06),
                                r(width * 2.29)
                            )
                        }
                        // wie PDF: 1,6/0,4/0,1/0,4 mm bei 0,21 mm Strich
                        Dash::Axis => format!(
                            r#" stroke-dasharray="{} {} {} {}""#,
                            r(width * 7.62),
                            r(width * 1.9),
                            r(width * 0.48),
                            r(width * 1.9)
                        ),
                    };
                    let _ = write!(
                        svg,
                        r#"<polyline class="{class}" data-ref="{key}" stroke-width="{}"{da} points="{}"/>"#,
                        r(*width).max(1),
                        pts_attr(pts)
                    );
                }
                Prim::Polygon { class, pts } => {
                    let _ = write!(
                        svg,
                        r#"<polygon class="{class}" data-ref="{key}" points="{}"/>"#,
                        pts_attr(pts)
                    );
                }
                Prim::Text {
                    class,
                    at,
                    text,
                    size,
                    rot,
                } => {
                    let c = class
                        .map(|c| format!(r#" class="{c}""#))
                        .unwrap_or_default();
                    let sz = size
                        .map(|z| format!(r#" style="font-size:{}px""#, r(z)))
                        .unwrap_or_default();
                    let tr = if rot.abs() > 1e-9 {
                        format!(
                            r#" transform="rotate({:.1} {} {})""#,
                            -rot,
                            r(at[0]),
                            r(-at[1])
                        )
                    } else {
                        String::new()
                    };
                    let _ = write!(
                        svg,
                        r#"<text{c}{sz}{tr} x="{}" y="{}">{}</text>"#,
                        r(at[0]),
                        r(-at[1]),
                        esc(text)
                    );
                }
            }
        }
    }
    svg.push_str("</svg>");
    svg
}

impl ExternalReader for RenderSvgReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ViewRenderSvg = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let dr = draw(
            &snap.state,
            blobs,
            &DrawIn {
                level: &inp.level,
                area: inp.area.as_ref(),
                labels: inp.labels.unwrap_or(true),
                reference: inp.reference.unwrap_or(true),
                // Standard ist der Plan; die einlinige Schemaansicht nur auf ausdrücklichen Wunsch
                plan: match inp.style.as_deref() {
                    Some("schema") => None,
                    _ => Some(50.0),
                },
                annotations: &[],
            },
        )?;
        let svg = to_svg(&dr);
        let (lo, hi) = (dr.lo, dr.hi);
        Ok(json!({
            "level": dr.level,
            "unit": "mm",
            "view_box": [r(lo[0]), r(lo[1]), r(hi[0]), r(hi[1])],
            "counts": {"ducts": dr.count("duct"), "pipes": dr.count("pipe"), "fittings": dr.count("fitting"), "parts": dr.count("part"),
                       "walls": dr.count("wall"), "beams": dr.count("beam"), "spaces": dr.count("space")},
            "refs": dr.shapes.iter().map(|s| s.key.clone()).collect::<Vec<_>>(),
            "positions": dr.positions.iter().map(PosRow::to_json).collect::<Vec<_>>(),
            "svg": svg,
        }))
    }
}

/// Belegte Flächen für einen Beschriftungskasten: alle gezeichneten Objekte ausser Räumen,
/// Unterlagen und dem Bauteil selbst; Kästen und Kreise mit ihrer ganzen Fläche.
fn label_obstacles(shapes: &[Shape], own: &str, sc: f64) -> Vec<crate::planstil::Bx> {
    let mut out = Vec::new();
    for s in shapes
        .iter()
        .filter(|s| !matches!(s.kind, "space" | "underlay") && s.key != own)
    {
        if s.kind == "pos" {
            out.extend(crate::planstil::prim_boxes(&s.prims, 2.5 * sc, false));
        } else {
            out.push((s.lo, s.hi));
        }
    }
    out
}

/// Unterkante der nächsten Decke über einem Punkt (mm). Liegt die Oberkante des Bauteils in
/// der Decke (Einlage), zählt diese Decke.
fn slab_above(slabs: &[crate::planstil::Bx3], c: [f64; 2], top: f64) -> Option<f64> {
    slabs
        .iter()
        .filter(|(lo, hi)| c[0] >= lo[0] && c[0] <= hi[0] && c[1] >= lo[1] && c[1] <= hi[1])
        .filter(|(_, hi)| hi[2] > top)
        .map(|(lo, _)| lo[2])
        .min_by(f64::total_cmp)
}

fn bounds_of(boxes: &[crate::planstil::Bx]) -> ([f64; 2], [f64; 2]) {
    let pts: Vec<[f64; 2]> = boxes.iter().flat_map(|b| [b.0, b.1]).collect();
    bounds(&pts)
}

/// Steigleitung im Grundriss: (Schlüssel, Lage, Ø, Teilsystem-Art, läuft nach unten, läuft nach
/// oben).
type Riser = (String, [f64; 2], f64, &'static str, bool, bool);
