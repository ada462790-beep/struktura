//! `entity.align` (Paket 42): Elemente an einer Referenz ausrichten – Höhe (`HeightSpec`) und Seite
//! (`LateralSpec`) nach C §6.0, gemessen am ersten Element; alle Elemente der Auswahl wandern um
//! denselben Versatz, die Bindung wird gespeichert (A26 (4), A22: Komponentenfeld `run`).
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{refs, height?,
//! lateral?}`. Umfang Paket 42: verschieben (bündig bzw. mit Abstand); Drehen auf «parallel» folgt.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{EntityId, State};

use crate::entmove::{movable, move_ops};
use crate::features::P3;
use crate::polyline::{Hull, load_kit_for};
use crate::scene::{Line2, Scene, kote, mm_num};
use crate::update::ins_thickness;

/// Ausrichten (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "entity.align", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityAlign {
    pub refs: Vec<String>,
    pub height: Option<Value>,
    pub lateral: Option<Value>,
}

impl JsonSchema for EntityAlign {
    fn schema_name() -> Cow<'static, str> {
        "EntityAlign".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["refs"],
            "properties": {
                "refs":    {"type": "array", "minItems": 1, "items": {"$ref": "struktura://schema/place/v1#/$defs/Ref"},
                            "description": "Erstes Element = Messelement (gerader, waagrechter Kanal); alle wandern mit"},
                "height":  {"$ref": "struktura://schema/place/v1#/$defs/HeightSpec"},
                "lateral": {"$ref": "struktura://schema/place/v1#/$defs/LateralSpec"}
            }
        })
    }
}

impl Execute for EntityAlign {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "entity.align läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Bibliothekspfad im Vorbereiten.
#[derive(Debug, Default)]
pub struct EntityAlignPlanner;

impl ExternalPlanner for EntityAlignPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: EntityAlign = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if inp.height.is_none() && inp.lateral.is_none() {
            return Err(CommandError::validation(
                "",
                "Nichts auszurichten: height oder lateral angeben",
            ));
        }
        Ok(Box::new(services.library.clone()))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let library = *prepared
            .downcast::<Option<std::path::PathBuf>>()
            .map_err(|_| CommandError::internal("entity.align: falsche Vorbereitung"))?;
        let inp: EntityAlign = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_align(&inp, library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

/// Gerader Kanal mit Hülle.
pub(crate) struct Straight {
    pub a: P3,
    pub b: P3,
    pub hull: Hull,
}

fn straight(
    st: &State,
    id: &EntityId,
    library: Option<&std::path::Path>,
) -> Result<Option<Straight>, CommandError> {
    straight_any(st, id, library, true)
}

/// Gerader Kanal (2 Achspunkte) mit Hülle; `horizontal` verlangt eine waagrechte Achse.
pub(crate) fn straight_any(
    st: &State,
    id: &EntityId,
    library: Option<&std::path::Path>,
    horizontal: bool,
) -> Result<Option<Straight>, CommandError> {
    let Some(e) = st.entity(id) else {
        return Ok(None);
    };
    if e.category != "duct" {
        return Ok(None);
    }
    let pts: Vec<P3> = e
        .components
        .get("placement")
        .and_then(|c| c.data["axis"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| {
            let q = p.as_array()?;
            Some([
                q.first()?.as_f64()? / 1000.0,
                q.get(1)?.as_f64()? / 1000.0,
                q.get(2)?.as_f64()? / 1000.0,
            ])
        })
        .collect();
    if pts.len() != 2 || (horizontal && (pts[1][2] - pts[0][2]).abs() > 1e-6) {
        return Ok(None);
    }
    let item = e
        .components
        .get("catalog_item")
        .map(|c| c.data.clone())
        .unwrap_or_default();
    let kit = load_kit_for(
        item["type"].as_str().unwrap_or_default(),
        &item["size"],
        library,
    )?;
    let ins = ins_thickness(
        e.components
            .get("run")
            .map_or(&Value::Null, |c| &c.data["insulation"]),
        "/refs",
    )?;
    Ok(Some(Straight {
        a: pts[0],
        b: pts[1],
        hull: Hull {
            body: kit.d / 2.0,
            ins,
            bottom: kit.allowance_bottom,
            side: kit.allowance_side,
        },
    }))
}

/// Ziel-Achshöhe (m) für eine Höhenbindung.
fn target_z(scene: &Scene<'_>, h: &Value, hull: &Hull) -> Result<f64, CommandError> {
    let edge = h["edge"].as_str().unwrap_or("axis");
    let envelope = h["envelope"].as_str().unwrap_or("body");
    if envelope == "insulation" && hull.ins == 0.0 {
        return Err(CommandError::validation(
            "/height/envelope",
            "Hülle «insulation» braucht eine Dämmung",
        ));
    }
    let offset = match h.get("offset") {
        Some(o) => crate::snap::length(o, "/height/offset")?,
        None => 0.0,
    };
    let (dz, dname, _) = scene.datum_z(&h["datum"], "/height/datum")?;
    let shift = if dname.contains(".port[") {
        0.0
    } else {
        hull.edge_shift(edge, envelope, "/height/edge")?
    };
    Ok(dz + offset - shift)
}

/// Seitenbezug: Bezugslinie und Sollabstand der Achse (m).
fn lateral_target(
    scene: &Scene<'_>,
    lat: &Value,
    hull: &Hull,
) -> Result<(Line2, f64), CommandError> {
    let datum = lat["datum"]
        .as_str()
        .ok_or_else(|| CommandError::validation("/lateral/datum", "Bezug als Referenz angeben"))?;
    let line = scene.lateral_line(datum, "/lateral/datum")?;
    let dist = crate::snap::length(
        lat.get("distance").unwrap_or(&Value::Null),
        "/lateral/distance",
    )?;
    if dist < 0.0 {
        return Err(CommandError::validation(
            "/lateral/distance",
            "Abstand ≥ 0 angeben",
        ));
    }
    let side_r = hull.body + hull.ins;
    let off = match lat["edge"].as_str().unwrap_or("side_near") {
        "axis" => dist,
        "side_near" => dist + side_r,
        "side_far" => dist - side_r,
        o => {
            return Err(
                CommandError::new(ErrorCode::E_ENUM, format!("Kante «{o}» gibt es nicht"))
                    .field("/lateral/edge"),
            );
        }
    };
    Ok((line, off))
}

/// Querverschiebung (dx, dy) eines zur Linie parallelen Stücks auf den Achsabstand `off`;
/// `None`, wenn nicht parallel.
fn lateral_shift(s: &Straight, line: &Line2, off: f64) -> Result<Option<[f64; 2]>, CommandError> {
    let l = (line.dir[0] * line.dir[0] + line.dir[1] * line.dir[1]).sqrt();
    let u = [line.dir[0] / l, line.dir[1] / l];
    let nrm = [-u[1], u[0]];
    let d = [s.b[0] - s.a[0], s.b[1] - s.a[1]];
    let dl = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if dl < 1e-9 || ((d[0] * u[1] - d[1] * u[0]) / dl).abs() > 1e-6 {
        return Ok(None);
    }
    let mid = [(s.a[0] + s.b[0]) / 2.0, (s.a[1] + s.b[1]) / 2.0];
    let cur = (mid[0] - line.p[0]) * nrm[0] + (mid[1] - line.p[1]) * nrm[1];
    if cur.abs() < 1e-9 {
        return Err(CommandError::new(
            ErrorCode::E_AMBIGUOUS_REF,
            "Seite zum Bezug ist nicht eindeutig (Kanal liegt auf der Bezugslinie)",
        )
        .field("/lateral"));
    }
    let k = off * cur.signum() - cur;
    Ok(Some([nrm[0] * k, nrm[1] * k]))
}

#[allow(clippy::too_many_lines)]
fn plan_align(
    inp: &EntityAlign,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let st = ctx.state;
    let ids = movable(st, &inp.refs, "entity.align")?;
    let lead = straight(st, &ids[0], library)?.ok_or_else(|| {
        CommandError::validation(
            "/refs/0",
            &format!(
                "«{}» ist kein gerader, waagrechter Kanal; das erste Element ist das Messelement",
                inp.refs[0]
            ),
        )
    })?;
    let mut d = [0.0; 3];
    if let Some(h) = &inp.height {
        d[2] = target_z(&scene, h, &lead.hull)? - lead.a[2];
    }
    let lat = match &inp.lateral {
        Some(l) => {
            let (line, off) = lateral_target(&scene, l, &lead.hull)?;
            let sh = lateral_shift(&lead, &line, off)?.ok_or_else(|| {
                CommandError::validation(
                    "/lateral/datum",
                    "Messelement liegt nicht parallel zum Seitenbezug; Drehen auf parallel folgt",
                )
            })?;
            d[0] = sh[0];
            d[1] = sh[1];
            Some(l)
        }
        None => None,
    };
    // Bindungen: jeder gerade, waagrechte Kanal, den dieselbe Angabe nach dem Verschieben trifft.
    let mut rebind: BTreeMap<EntityId, Map<String, Value>> = BTreeMap::new();
    let mut bound = Vec::new();
    let mut not_bound = Vec::new();
    let label = |id: &EntityId| {
        st.entity(id)
            .and_then(|e| e.short_id)
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    for id in &ids {
        let Some(s) = straight(st, id, library)? else {
            continue;
        };
        let moved = Straight {
            a: [s.a[0] + d[0], s.a[1] + d[1], s.a[2] + d[2]],
            b: [s.b[0] + d[0], s.b[1] + d[1], s.b[2] + d[2]],
            hull: s.hull,
        };
        let mut m = Map::new();
        if let Some(h) = &inp.height {
            if (target_z(&scene, h, &s.hull)? - moved.a[2]).abs() <= 1e-6 {
                m.insert("height".into(), h.clone());
            } else {
                not_bound.push(format!("{} (Höhe: andere Hülle)", label(id)));
            }
        }
        if let Some(l) = lat {
            let (line, off) = lateral_target(&scene, l, &s.hull)?;
            match lateral_shift(&moved, &line, off) {
                Ok(Some(k)) if k[0].abs() <= 1e-6 && k[1].abs() <= 1e-6 => {
                    m.insert("lateral".into(), l.clone());
                }
                _ => not_bound.push(format!(
                    "{} (Seite: nicht parallel oder andere Hülle)",
                    label(id)
                )),
            }
        }
        if !m.is_empty() {
            bound.push(json!({"element": label(id), "height": m.contains_key("height"), "lateral": m.contains_key("lateral")}));
            rebind.insert(*id, m);
        }
    }
    let (ops, moved, _) = move_ops(st, &ids, d, &rebind)?;
    let base = scene.level_base(lead.a[2] + d[2]).map_or(0.0, |(_, f)| f);
    let mut notes = vec![format!(
        "{} um [{} mm, {} mm, {} mm] ausgerichtet; Achse {} auf {} (ab FBOK)",
        moved.join(", "),
        mm_num(d[0]),
        mm_num(d[1]),
        mm_num(d[2]),
        label(&ids[0]),
        kote(lead.a[2] + d[2] - base)
    )];
    if !not_bound.is_empty() {
        notes.push(format!("Ohne Bindung verschoben: {}", not_bound.join(", ")));
    }
    notes.push("Kollisionen der neuen Lage nicht geprüft (folgt)".into());
    Ok(Planned {
        ops,
        result: json!({
            "moved": moved,
            "offset": [mm_num(d[0]), mm_num(d[1]), mm_num(d[2])],
            "bound": bound,
            "axis_z": mm_num(lead.a[2] + d[2]),
        }),
        notes,
        next: vec!["view_section_text".into(), "model_measure".into()],
        ..Default::default()
    })
}
