//! `model.measure` (Paket 38): Abstand, Länge oder lichte Höhe messen.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{a, b?, kind?}` mit
//! `kind` = `distance` (Standard), `length` oder `clear_height`. Punkte sind `PointRef` (C §6.0.1),
//! ein Port (`EL-0001.port[a]`) oder ein Höhenbezug (`DE-0001.uk`, `level:3.OG.ffb`), der nur eine
//! Höhe liefert.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Hash, Snapshot};

use crate::features::P3;
use crate::polyline::len3;
use crate::scene::{Scene, kote, mm_num};

/// Messen (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "model.measure", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["lueftung_planen", "architektur", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelMeasure {
    pub a: Value,
    pub b: Option<Value>,
    pub kind: Option<String>,
}

impl JsonSchema for ModelMeasure {
    fn schema_name() -> Cow<'static, str> {
        "ModelMeasure".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["a"],
            "properties": {
                "a":    {"$ref": "struktura://schema/place/v1#/$defs/PointRef",
                         "description": "Punkt, Port, Höhenbezug (nur Höhe) oder bei kind=length ein Element"},
                "b":    {"$ref": "struktura://schema/place/v1#/$defs/PointRef"},
                "kind": {"enum": ["distance", "length", "clear_height"], "default": "distance"}
            }
        })
    }
}

impl Execute for ModelMeasure {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "model.measure läuft nur über die Sitzung (braucht die Referenzschicht)",
        ))
    }
}

/// Leser für `model.measure`.
#[derive(Debug, Default)]
pub struct MeasureReader;

/// Gemessener Ort: Lage in der Ebene und/oder Höhe (m).
struct Loc {
    xy: Option<[f64; 2]>,
    z: Option<f64>,
}

fn loc(scene: &Scene<'_>, v: &Value, field: &str) -> Result<Loc, CommandError> {
    if let Some(r) = v.as_str() {
        if r.contains(".port[") {
            let p = scene.port(r, field)?;
            return Ok(Loc {
                xy: Some([p.position[0], p.position[1]]),
                z: Some(p.position[2]),
            });
        }
        let (z, _, _) = scene.datum_z(&json!(r), field)?;
        return Ok(Loc {
            xy: None,
            z: Some(z),
        });
    }
    let (p, has_z): (P3, bool) = scene.point(v, field)?;
    Ok(Loc {
        xy: Some([p[0], p[1]]),
        z: has_z.then_some(p[2]),
    })
}

impl ExternalReader for MeasureReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ModelMeasure = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let scene = Scene::new(&snap.state, blobs);
        match inp.kind.as_deref().unwrap_or("distance") {
            "distance" => distance(&scene, &inp),
            "length" => length(&scene, &inp),
            "clear_height" => clear_height(&scene, &inp),
            o => Err(CommandError::new(
                stk_catalog::ErrorCode::E_ENUM,
                format!("kind «{o}»: distance, length oder clear_height"),
            )
            .field("/kind")),
        }
    }
}

fn distance(scene: &Scene<'_>, inp: &ModelMeasure) -> Result<Value, CommandError> {
    let b = inp.b.as_ref().ok_or_else(|| {
        CommandError::validation("/b", "Für einen Abstand den zweiten Punkt b angeben")
    })?;
    let a = loc(scene, &inp.a, "/a")?;
    let b = loc(scene, b, "/b")?;
    let horiz = match (a.xy, b.xy) {
        (Some(p), Some(q)) => Some([q[0] - p[0], q[1] - p[1]]),
        _ => None,
    };
    let dz = match (a.z, b.z) {
        (Some(p), Some(q)) => Some(q - p),
        _ => None,
    };
    let (dist, what) = match (horiz, dz) {
        (Some(h), Some(z)) => (len3([h[0], h[1], z]), "räumlich"),
        (Some(h), None) => (len3([h[0], h[1], 0.0]), "in der Ebene"),
        (None, Some(z)) => (z.abs(), "senkrecht"),
        (None, None) => {
            return Err(CommandError::validation(
                "/b",
                "Weder Lage noch Höhe vergleichbar: Höhenbezug mit einem Punkt ohne z",
            ));
        }
    };
    Ok(json!({
        "kind": "distance",
        "distance": mm_num(dist),
        "mode": what,
        "dx": horiz.map(|h| mm_num(h[0])),
        "dy": horiz.map(|h| mm_num(h[1])),
        "dz": dz.map(mm_num),
        "horizontal": horiz.map(|h| mm_num(len3([h[0], h[1], 0.0]))),
        "text": format!("Abstand {what} {} mm", mm_num(dist)),
    }))
}

fn length(scene: &Scene<'_>, inp: &ModelMeasure) -> Result<Value, CommandError> {
    let r = inp.a.as_str().ok_or_else(|| {
        CommandError::validation(
            "/a",
            "Für eine Länge ein Element angeben, z. B. \"EL-0001\"",
        )
    })?;
    let id = stk_core::cmds::resolve(scene.state, r, "/a")?;
    let e = scene
        .state
        .entity(&id)
        .ok_or_else(|| CommandError::internal("Element fehlt"))?;
    let pts: Vec<P3> = e
        .components
        .get("placement")
        .and_then(|c| c.data["axis"].as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let q = p.as_array()?;
                    Some([
                        q.first()?.as_f64()? / 1000.0,
                        q.get(1)?.as_f64()? / 1000.0,
                        q.get(2)?.as_f64()? / 1000.0,
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    if pts.len() < 2 {
        return Err(CommandError::validation(
            "/a",
            &format!(
                "«{r}» (Kategorie {}) hat keine Achse; Länge gibt es für Kanäle und Rohre",
                e.category
            ),
        ));
    }
    let l: f64 = pts
        .windows(2)
        .map(|w| len3([w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]]))
        .sum();
    Ok(
        json!({"kind": "length", "element": r, "length": mm_num(l), "text": format!("Achslänge {r} {} mm", mm_num(l))}),
    )
}

fn clear_height(scene: &Scene<'_>, inp: &ModelMeasure) -> Result<Value, CommandError> {
    let a = loc(scene, &inp.a, "/a")?;
    let (Some(xy), Some(z)) = (a.xy, a.z) else {
        return Err(CommandError::validation(
            "/a",
            "Lichte Höhe braucht einen Punkt mit Lage und Höhe",
        )
        .hint("z. B. {\"base\": {\"intersect\": [\"grid:B\", \"grid:2\"]}, \"offset\": {\"dz\": \"11000 mm\"}}"));
    };
    let inside = |lo: &P3, hi: &P3| {
        xy[0] >= lo[0] - 1e-6
            && xy[0] <= hi[0] + 1e-6
            && xy[1] >= lo[1] - 1e-6
            && xy[1] <= hi[1] + 1e-6
    };
    let mut above: Option<(f64, String)> = None;
    let mut below: Option<(f64, String)> = None;
    for o in scene.obstacles() {
        if !matches!(o.category.as_str(), "slab" | "beam" | "roof") || !inside(&o.bbox.0, &o.bbox.1)
        {
            continue;
        }
        let (lo, hi) = (o.bbox.0[2], o.bbox.1[2]);
        if lo >= z - 1e-6 && above.as_ref().is_none_or(|(u, _)| lo < *u) {
            above = Some((lo, format!("{}.uk", o.label)));
        }
        if hi <= z + 1e-6 && below.as_ref().is_none_or(|(u, _)| hi > *u) {
            below = Some((hi, format!("{}.ok", o.label)));
        }
    }
    if below.is_none()
        && let Some((name, f)) = scene.level_base(z)
    {
        below = Some((f, format!("level:{name}.ffb")));
    }
    let (Some((zu, lu)), Some((zb, lb))) = (above.clone(), below.clone()) else {
        return Err(CommandError::new(
            stk_catalog::ErrorCode::E_NOT_FOUND,
            format!(
                "Keine Decke {} an dieser Stelle",
                if above.is_none() {
                    "darüber"
                } else {
                    "und kein Geschoss darunter"
                }
            ),
        )
        .field("/a")
        .suggest(
            "model.snap_points",
            json!({"near": inp.a, "kinds": ["slab_bottom"]}),
        ));
    };
    let base = scene.level_base(zb + 1e-6).map_or(0.0, |(_, f)| f);
    Ok(json!({
        "kind": "clear_height",
        "clear_height": mm_num(zu - zb),
        "above": {"ref": lu, "z": mm_num(zu), "kote": kote(zu - base)},
        "below": {"ref": lb, "z": mm_num(zb), "kote": kote(zb - base)},
        "text": format!("Lichte Höhe {} mm ({lb} bis {lu})", mm_num(zu - zb)),
    }))
}
