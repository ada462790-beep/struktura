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
                "reference": {"type": "boolean", "default": true, "description": "Referenzschicht (Wände, Unterzüge) zeigen"}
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

struct Shape {
    key: String,
    kind: &'static str,
    svg: String,
    lo: [f64; 2],
    hi: [f64; 2],
}

impl ExternalReader for RenderSvgReader {
    #[allow(clippy::too_many_lines)]
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ViewRenderSvg = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st: &State = &snap.state;
        let lid = stk_core::cmds::resolve(st, &inp.level, "/level")?;
        let levels = stk_core::reads::level_elevations(st);
        let pos = levels
            .iter()
            .position(|(e, _, _)| e.id == lid)
            .ok_or_else(|| {
                CommandError::validation("/level", &format!("«{}» ist kein Geschoss", inp.level))
            })?;
        let fbok = levels[pos].2.unwrap_or(0.0) * 1000.0;
        let top = levels
            .get(pos + 1)
            .and_then(|l| l.2)
            .map_or(f64::INFINITY, |z| z * 1000.0);
        let lname = levels[pos]
            .0
            .name
            .clone()
            .unwrap_or_else(|| label(levels[pos].0));
        let scene = Scene::new(st, blobs);
        let area = match &inp.area {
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
        let labels = inp.labels.unwrap_or(true);
        let mut shapes: Vec<Shape> = Vec::new();
        // Eigene Elemente
        for e in st.entities.values() {
            if e.ref_model.is_some() {
                continue;
            }
            let Some(pl) = e.components.get("placement") else {
                continue;
            };
            let lbl = label(e);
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
            if !in_level(zmid) {
                continue;
            }
            let lo = [
                line.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - d / 2.0,
                line.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - d / 2.0,
            ];
            let hi = [
                line.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) + d / 2.0,
                line.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) + d / 2.0,
            ];
            let mut svg = String::new();
            let cx = (lo[0] + hi[0]) / 2.0;
            let cy = (lo[1] + hi[1]) / 2.0;
            match kind {
                "part" => {
                    let s = d.max(100.0);
                    let _ = write!(
                        svg,
                        r#"<rect class="part" data-ref="{}" x="{}" y="{}" width="{}" height="{}"/>"#,
                        esc(&lbl),
                        r(cx - s / 2.0),
                        r(-(cy + s / 2.0)),
                        r(s),
                        r(s)
                    );
                }
                _ => {
                    let pts: Vec<String> = line
                        .iter()
                        .map(|p| format!("{},{}", r(p[0]), r(-p[1])))
                        .collect();
                    // Kleine Rohre einlinig mit Mindeststrichstärke, sonst massstäblich (Ø).
                    let _ = write!(
                        svg,
                        r#"<polyline class="{kind}" data-ref="{}" stroke-width="{}" points="{}"/>"#,
                        esc(&lbl),
                        r(d.max(MIN_STROKE)),
                        pts.join(" ")
                    );
                }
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
                let _ = write!(
                    svg,
                    r#"<text x="{}" y="{}">{}</text>"#,
                    r(cx),
                    r(-cy),
                    esc(&text)
                );
            }
            shapes.push(Shape {
                key: lbl,
                kind,
                svg,
                lo,
                hi,
            });
        }
        // Referenzschicht
        if inp.reference.unwrap_or(true) {
            for ob in scene.obstacles() {
                let (bl, bh) = ob.bbox;
                let (zl, zh) = (bl[2] * 1000.0, bh[2] * 1000.0);
                let class = match ob.category.as_str() {
                    "wall" | "column" if zl < top && zh > fbok => "wall",
                    "beam" if zl < top && zh > fbok => "beam",
                    _ => continue,
                };
                let lo = [bl[0] * 1000.0, bl[1] * 1000.0];
                let hi = [bh[0] * 1000.0, bh[1] * 1000.0];
                let mut svg = format!(
                    r#"<rect class="{class}" data-ref="{}" x="{}" y="{}" width="{}" height="{}"/>"#,
                    esc(&ob.label),
                    r(lo[0]),
                    r(-hi[1]),
                    r(hi[0] - lo[0]),
                    r(hi[1] - lo[1])
                );
                if labels {
                    let _ = write!(
                        svg,
                        r#"<text class="ref" x="{}" y="{}">{}</text>"#,
                        r((lo[0] + hi[0]) / 2.0),
                        r(-(lo[1] + hi[1]) / 2.0),
                        esc(&ob.label)
                    );
                }
                shapes.push(Shape {
                    key: ob.label.clone(),
                    kind: if class == "beam" { "beam" } else { "wall" },
                    svg,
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
        shapes.sort_by(|a, b| {
            let order = |k: &str| match k {
                "wall" => 0,
                "beam" => 1,
                "duct" | "pipe" => 2,
                "fitting" => 3,
                _ => 4,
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
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        let font = (w.max(h) / 60.0).clamp(80.0, 600.0);
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" data-level="{}" data-unit="mm">"#,
            r(lo[0]),
            r(-hi[1]),
            r(w),
            r(h),
            esc(&lname)
        );
        let _ = write!(
            svg,
            "<style>.wall{{fill:#ddd;stroke:#555;stroke-width:20}}.beam{{fill:none;stroke:#888;stroke-width:20;stroke-dasharray:200 100}}.duct{{fill:none;stroke:#1f6fb2;stroke-linecap:butt}}.pipe{{fill:none;stroke:#b5352a;stroke-linecap:butt}}.fitting{{fill:none;stroke:#1f6fb2;stroke-linejoin:round}}.part{{fill:#f2b84b;stroke:#7a5200;stroke-width:15}}text{{font:{}px sans-serif;text-anchor:middle;dominant-baseline:middle;fill:#000}}text.ref{{fill:#666}}</style>",
            r(font)
        );
        for s in &shapes {
            svg.push_str(&s.svg);
        }
        svg.push_str("</svg>");
        let count = |k: &str| shapes.iter().filter(|s| s.kind == k).count();
        Ok(json!({
            "level": lname,
            "unit": "mm",
            "view_box": [r(lo[0]), r(lo[1]), r(hi[0]), r(hi[1])],
            "counts": {"ducts": count("duct"), "pipes": count("pipe"), "fittings": count("fitting"), "parts": count("part"),
                       "walls": count("wall"), "beams": count("beam")},
            "refs": shapes.iter().map(|s| s.key.clone()).collect::<Vec<_>>(),
            "svg": svg,
        }))
    }
}
