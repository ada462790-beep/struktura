//! `view.section_text` (Paket 39): Schnitt entlang einer Linie als Text – je geschnittenem Objekt
//! ein Band mit Station und Höhen.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{from, to, depth?}`.
//! Gerechnet auf Hüllquadern: Referenzobjekte (Decken, Unterzüge, Wände, Dächer) und eigene
//! Elemente (Kanäle aus Achse und Ø, Formstücke und Bauteile aus ihren Ports).

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Hash, Snapshot};

use crate::features::P3;
use crate::scene::{Scene, kote, mm_num};

/// Schnitt als Text (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "view.section_text", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["lueftung_planen", "architektur", "plan", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewSectionText {
    pub from: Value,
    pub to: Value,
    pub depth: Option<Value>,
}

impl JsonSchema for ViewSectionText {
    fn schema_name() -> Cow<'static, str> {
        "ViewSectionText".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["from", "to"],
            "properties": {
                "from":  {"$ref": "struktura://schema/place/v1#/$defs/PointRef", "description": "Anfang der Schnittlinie (Lage in der Ebene)"},
                "to":    {"$ref": "struktura://schema/place/v1#/$defs/PointRef", "description": "Ende der Schnittlinie"},
                "depth": {"$ref": "struktura://schema/place/v1#/$defs/Length", "description": "Sichttiefe je Seite der Linie, Standard 0 mm (nur Geschnittenes)"}
            }
        })
    }
}

impl Execute for ViewSectionText {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "view.section_text läuft nur über die Sitzung (braucht die Referenzschicht)",
        ))
    }
}

/// Leser für `view.section_text`.
#[derive(Debug, Default)]
pub struct SectionTextReader;

struct Band {
    label: String,
    category: String,
    layer: &'static str,
    s: (f64, f64),
    z: (f64, f64),
}

fn v3m(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()? / 1000.0,
        a.get(1)?.as_f64()? / 1000.0,
        a.get(2)?.as_f64()? / 1000.0,
    ])
}

impl ExternalReader for SectionTextReader {
    #[allow(clippy::too_many_lines)]
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ViewSectionText = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let scene = Scene::new(&snap.state, blobs);
        let (a, _) = scene.point(&inp.from, "/from")?;
        let (b, _) = scene.point(&inp.to, "/to")?;
        let depth = match &inp.depth {
            Some(d) => crate::snap::length(d, "/depth")?,
            None => 0.0,
        };
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len < 1e-3 {
            return Err(CommandError::validation(
                "/to",
                "Schnittlinie ist kürzer als 1 mm",
            ));
        }
        let u = [d[0] / len, d[1] / len];
        let n = [-u[1], u[0]];
        // Hüllquader → Band, wenn er die Schnittebene (± Tiefe) berührt.
        let band = |lo: P3, hi: P3| -> Option<((f64, f64), (f64, f64))> {
            let mut smin = f64::INFINITY;
            let mut smax = f64::NEG_INFINITY;
            let mut tmin = f64::INFINITY;
            let mut tmax = f64::NEG_INFINITY;
            for x in [lo[0], hi[0]] {
                for y in [lo[1], hi[1]] {
                    let r = [x - a[0], y - a[1]];
                    let s = r[0] * u[0] + r[1] * u[1];
                    let t = r[0] * n[0] + r[1] * n[1];
                    smin = smin.min(s);
                    smax = smax.max(s);
                    tmin = tmin.min(t);
                    tmax = tmax.max(t);
                }
            }
            if tmin > depth + 1e-9 || tmax < -depth - 1e-9 || smax < -1e-9 || smin > len + 1e-9 {
                return None;
            }
            Some(((smin.max(0.0), smax.min(len)), (lo[2], hi[2])))
        };
        let mut bands: Vec<Band> = Vec::new();
        for o in scene.obstacles() {
            if let Some((s, z)) = band(o.bbox.0, o.bbox.1) {
                bands.push(Band {
                    label: o.label,
                    category: o.category,
                    layer: "reference",
                    s,
                    z,
                });
            }
        }
        for e in snap.state.entities.values() {
            let Some(pc) = e.components.get("placement") else {
                continue;
            };
            if e.ref_model.is_some() {
                continue;
            }
            let pd = &pc.data;
            let mut pts: Vec<(P3, f64)> = Vec::new();
            let ports = pd["ports"].as_array().cloned().unwrap_or_default();
            let d_of = |p: &Value| p["d"].as_f64().unwrap_or(0.0) / 1000.0;
            let d_main = ports.first().map_or(0.0, d_of);
            for p in pd["axis"].as_array().into_iter().flatten() {
                if let Some(q) = v3m(p) {
                    pts.push((q, d_main));
                }
            }
            for p in &ports {
                if let Some(q) = v3m(&p["position"]) {
                    pts.push((q, d_of(p)));
                }
            }
            if let Some(q) = pd.get("origin").and_then(v3m) {
                pts.push((q, 0.0));
            }
            if pts.is_empty() {
                continue;
            }
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for (q, dd) in &pts {
                for k in 0..3 {
                    lo[k] = lo[k].min(q[k] - dd / 2.0);
                    hi[k] = hi[k].max(q[k] + dd / 2.0);
                }
            }
            if let Some((s, z)) = band(lo, hi) {
                bands.push(Band {
                    label: e
                        .short_id
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| e.id.0.to_string()),
                    category: e.category.clone(),
                    layer: "model",
                    s,
                    z,
                });
            }
        }
        bands.sort_by(|x, y| {
            x.s.0
                .total_cmp(&y.s.0)
                .then(x.z.0.total_cmp(&y.z.0))
                .then(x.label.cmp(&y.label))
        });
        let base_of = |z: f64| scene.level_base(z).map_or(0.0, |(_, f)| f);
        let items: Vec<Value> = bands
            .iter()
            .map(|b| {
                let base = base_of(b.z.0);
                json!({
                    "ref": b.label, "category": b.category, "layer": b.layer,
                    "s": [mm_num(b.s.0), mm_num(b.s.1)],
                    "z": [mm_num(b.z.0), mm_num(b.z.1)],
                    "kote": [kote(b.z.0 - base), kote(b.z.1 - base)],
                })
            })
            .collect();
        let text: Vec<String> = bands
            .iter()
            .map(|b| {
                let base = base_of(b.z.0);
                format!(
                    "{} {}: s {}–{} mm, UK {} OK {}",
                    b.label,
                    b.category,
                    mm_num(b.s.0),
                    mm_num(b.s.1),
                    kote(b.z.0 - base),
                    kote(b.z.1 - base)
                )
            })
            .collect();
        Ok(json!({
            "length": mm_num(len),
            "depth": mm_num(depth),
            "items": items,
            "text": text,
        }))
    }
}
