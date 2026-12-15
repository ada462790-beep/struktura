//! `fitting.update` (Paket 32): Winkel, Radius oder Typ eines gesetzten Bogens ändern.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{element, params?: {angle, radius}, type?}`;
//! nur wenn der Ausgang frei ist. Umfang Paket 32: Bögen (rund); andere Arten folgen.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, ShortId};

use crate::features::{P3, dot};
use crate::fitting::fit_kit;
use crate::place::angle_deg;
use crate::polyline::{add3, len3, mul3, q3, qn, sub3, unit3};
use crate::scene::{PortAt, Scene, mm_num};

/// Formstück ändern (Felder freigegeben 15.12.2026).
#[command(name = "fitting.update", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FittingUpdate {
    pub element: String,
    pub params: Option<BTreeMap<String, Value>>,
    #[serde(rename = "type")]
    pub type_ref: Option<String>,
}

impl JsonSchema for FittingUpdate {
    fn schema_name() -> Cow<'static, str> {
        "FittingUpdate".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["element"],
            "properties": {
                "element": {"$ref": "struktura://schema/place/v1#/$defs/Ref"},
                "params":  {"type": "object", "additionalProperties": false,
                            "properties": {"angle": {"$ref": "struktura://schema/place/v1#/$defs/Angle"},
                                           "radius": {"$ref": "struktura://schema/place/v1#/$defs/Length"}}},
                "type":    {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"}
            }
        })
    }
}

impl Execute for FittingUpdate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "fitting.update läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Bibliothekspfad im Vorbereiten.
#[derive(Debug, Default)]
pub struct FittingUpdatePlanner;

impl ExternalPlanner for FittingUpdatePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: FittingUpdate = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if inp.params.as_ref().is_none_or(BTreeMap::is_empty) && inp.type_ref.is_none() {
            return Err(CommandError::validation(
                "",
                "Nichts zu ändern: params.angle, params.radius oder type angeben",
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
            .map_err(|_| CommandError::internal("fitting.update: falsche Vorbereitung"))?;
        let inp: FittingUpdate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_update(&inp, library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

#[allow(clippy::too_many_lines)]
fn plan_update(
    inp: &FittingUpdate,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    let id = stk_core::cmds::resolve(state, &inp.element, "/element")?;
    let e = state
        .entity(&id)
        .ok_or_else(|| CommandError::internal("Element fehlt"))?;
    let sid: ShortId = e
        .short_id
        .ok_or_else(|| CommandError::validation("/element", "Element ohne Kurz-ID"))?;
    let kind = e
        .components
        .get("fitting")
        .and_then(|c| c.data["kind"].as_str())
        .unwrap_or_default()
        .to_string();
    if e.category != "fitting" || kind != "bend" {
        return Err(CommandError::validation(
            "/element",
            &format!(
                "«{}» ist kein Bogen (Kategorie {}, Art {kind}); fitting.update ändert vorerst nur Bögen",
                inp.element, e.category
            ),
        ));
    }
    let item = e
        .components
        .get("catalog_item")
        .map(|c| c.data.clone())
        .unwrap_or_default();
    let old_type = item["type"].as_str().unwrap_or_default().to_string();
    let size = item["size"].as_str().unwrap_or_default().to_string();
    let type_ref = inp.type_ref.clone().unwrap_or_else(|| old_type.clone());
    let kit = fit_kit("bend", &type_ref, &size, library)?;
    let (r, ins, angles) = kit
        .bend
        .clone()
        .ok_or_else(|| CommandError::internal("Bogen ohne Bogendaten"))?;
    let old_angle = e.components["fitting"].data["params"]["angle"]
        .as_f64()
        .unwrap_or(90.0);
    let params = inp.params.clone().unwrap_or_default();
    let want = match params.get("angle") {
        Some(v) => angle_deg(Some(v), "/params/angle")?,
        None => old_angle,
    };
    if let Some(v) = params.get("radius") {
        let rr = crate::snap::length(v, "/params/radius")?;
        if (rr - r).abs() > 1e-6 {
            return Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!(
                    "{type_ref} {size} hat Radius {} mm, nicht {} mm",
                    mm_num(r),
                    mm_num(rr)
                ),
            )
            .field("/params/radius")
            .hint("Anderen Radius über einen anderen Bogentyp (type) wählen.")
            .suggest(
                "fitting.select",
                json!({"a": format!("{sid}.port[a]"), "kind": "bend"}),
            ));
        }
    }
    let Some(alpha) = angles.iter().copied().find(|x| (x - want).abs() <= 0.01) else {
        return Err(CommandError::new(
            ErrorCode::E_NO_FITTING,
            format!("Kein Bogen {want}° in {type_ref} (Winkelreihe)"),
        )
        .field("/params/angle")
        .hint(format!(
            "Verfügbare Winkel: {}",
            angles
                .iter()
                .map(|x| format!("{x}°"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    };

    // Treiberport: der verbundene; der andere muss frei sein.
    let pa = scene.port(&format!("{sid}.port[a]"), "/element")?;
    let pb = scene.port(&format!("{sid}.port[b]"), "/element")?;
    let (ta, tb) = (scene.port_taken(&pa), scene.port_taken(&pb));
    let (drv, out): (&PortAt, &PortAt) = match (ta, tb) {
        (_, false) => (&pa, &pb),
        (false, true) => (&pb, &pa),
        (true, true) => {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!("{sid}: beide Enden sind verbunden; ein Bogen ändert sich nur mit freiem Ausgang"),
            )
            .field("/element")
            .suggest("connector.list", json!({"refs": [sid.to_string()]})));
        }
    };
    // Ebene des Bogens beibehalten: n = in den Bogen, m = Querrichtung zum alten Ausgang.
    let n = mul3(unit3(drv.normal), -1.0);
    let dout_old = unit3(out.normal);
    let perp = sub3(dout_old, mul3(n, dot(dout_old, n)));
    if len3(perp) < 1e-9 {
        return Err(CommandError::internal("Bogenebene unbestimmt"));
    }
    let m = unit3(perp);
    let ar = alpha.to_radians();
    let t = r * libm::tan(ar / 2.0) + ins;
    let vertex = add3(drv.position, mul3(n, t));
    let dout: P3 = add3(mul3(n, libm::cos(ar)), mul3(m, libm::sin(ar)));
    let p_out = add3(vertex, mul3(dout, t));
    let port = |name: &str, pos: P3, nrm: P3| {
        json!({"name": name, "position": q3(pos), "normal": qn(nrm), "d": mm_num(drv.d), "shape": "round",
               "joint": "push", "gender": "male", "insertion": mm_num(ins)})
    };
    let (a_json, b_json) = if drv.name == "port[a]" {
        (
            port("port[a]", drv.position, mul3(n, -1.0)),
            port("port[b]", p_out, dout),
        )
    } else {
        (
            port("port[a]", p_out, dout),
            port("port[b]", drv.position, mul3(n, -1.0)),
        )
    };
    let mut ops = Vec::new();
    let pc = &e.components["placement"];
    let patch = json!({"vertex": q3(vertex), "ports": [a_json, b_json]});
    ops.push(Op::Set {
        id,
        key: "placement".into(),
        post: Component::new(pc.v, stk_core::ops::merge_patch(&pc.data, &patch)).hash("placement"),
        pre: pc.hash("placement"),
        patch,
    });
    let fc = &e.components["fitting"];
    let patch = json!({"params": {"angle": alpha, "radius": mm_num(r)}});
    ops.push(Op::Set {
        id,
        key: "fitting".into(),
        post: Component::new(fc.v, stk_core::ops::merge_patch(&fc.data, &patch)).hash("fitting"),
        pre: fc.hash("fitting"),
        patch,
    });
    let mut changed = Vec::new();
    if (alpha - old_angle).abs() > 0.01 {
        changed.push("angle");
    }
    if type_ref != old_type {
        let cc = &e.components["catalog_item"];
        let patch = json!({"type": type_ref, "article": kit.article});
        ops.push(Op::Set {
            id,
            key: "catalog_item".into(),
            post: Component::new(cc.v, stk_core::ops::merge_patch(&cc.data, &patch))
                .hash("catalog_item"),
            pre: cc.hash("catalog_item"),
            patch,
        });
        changed.push("type");
    }
    if params.contains_key("radius") && changed.is_empty() {
        changed.push("radius");
    }
    let mut notes = vec![format!(
        "{sid}: Bogen {old_angle}° → {alpha}°, R {} mm, Ausgang {}",
        mm_num(r),
        out.name
    )];
    if kit.untrusted {
        notes.push(
            "Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen"
                .into(),
        );
    }
    Ok(Planned {
        ops,
        result: json!({
            "element": sid.to_string(),
            "changed": changed,
            "angle": format!("{alpha}°"),
            "ports_open": [format!("{sid}.{}", out.name)],
            "outlet": {"position": [mm_num(p_out[0]), mm_num(p_out[1]), mm_num(p_out[2])], "normal": qn(dout)},
        }),
        untrusted: if kit.untrusted {
            vec!["/element".into()]
        } else {
            vec![]
        },
        notes,
        next: vec!["duct_create_polyline".into(), "connector_connect".into()],
        ..Default::default()
    })
}
