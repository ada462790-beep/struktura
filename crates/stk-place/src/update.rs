//! `duct.update` (Paket 29): Höhenbezug, Seitenbezug, Dämmung oder Typ eines geraden Kanals ändern.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{element, height?, lateral?, roll?,
//! insulation?, type?, fittings?}` mit den Typen aus C §6.0.
//!
//! Umfang Paket 29 (Übergabenotiz docs/tasks/29): waagrechte runde Kanäle. Verschiebt die Änderung
//! einen verbundenen Port, lehnt der Befehl ab (Etage im Zug: `duct.offset`). `roll` (nur eckige
//! Kanäle) und `fittings` folgen.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, ShortId};

use crate::features::P3;
use crate::polyline::{
    ChainIn, Hull, Vertex, apply_lateral, build_chain, clash, len_json, load_kit_cat, sub3, unit3,
};
use crate::scene::{Scene, kote, mm_num};
use crate::snap;

/// Kanal ändern (Felder freigegeben 15.12.2026).
#[command(name = "duct.update", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuctUpdate {
    pub element: String,
    pub height: Option<Value>,
    pub lateral: Option<Value>,
    pub roll: Option<Value>,
    pub insulation: Option<Value>,
    #[serde(rename = "type")]
    pub type_ref: Option<String>,
    pub fittings: Option<Value>,
}

impl JsonSchema for DuctUpdate {
    fn schema_name() -> Cow<'static, str> {
        "DuctUpdate".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["element"],
            "properties": {
                "element":    {"$ref": "struktura://schema/place/v1#/$defs/Ref"},
                "height":     {"$ref": "struktura://schema/place/v1#/$defs/HeightSpec"},
                "lateral":    {"$ref": "struktura://schema/place/v1#/$defs/LateralSpec"},
                "roll":       {"$ref": "struktura://schema/place/v1#/$defs/Angle"},
                "insulation": {"anyOf": [{"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec"}, {"type": "null"}],
                               "description": "null = Dämmung entfernen"},
                "type":       {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "fittings":   {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for DuctUpdate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "duct.update läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

struct Prep {
    library: Option<std::path::PathBuf>,
    raw: Map<String, Value>,
}

/// Planer: Bibliothekspfad im Vorbereiten, Katalog und Lage in `plan`.
#[derive(Debug, Default)]
pub struct DuctUpdatePlanner;

impl ExternalPlanner for DuctUpdatePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: DuctUpdate = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(Prep {
            library: services.library.clone(),
            raw: input.as_object().cloned().unwrap_or_default(),
        }))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let prep = *prepared
            .downcast::<Prep>()
            .map_err(|_| CommandError::internal("duct.update: falsche Vorbereitung"))?;
        let inp: DuctUpdate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_update(&inp, &prep.raw, prep.library.as_deref(), ctx, "duct")
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

fn v3mm(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()? / 1000.0,
        a.get(1)?.as_f64()? / 1000.0,
        a.get(2)?.as_f64()? / 1000.0,
    ])
}

pub(crate) fn ins_thickness(v: &Value, field: &str) -> Result<f64, CommandError> {
    match v {
        Value::Null => Ok(0.0),
        Value::String(_) => Err(CommandError::validation(
            field.trim_end_matches("/thickness"),
            "Dämmung nach Regel («rule») folgt mit dem Normpaket; Typ und Dicke angeben",
        )),
        v => snap::length(v.get("thickness").unwrap_or(&Value::Null), field),
    }
}

#[allow(clippy::too_many_lines)]
pub(crate) fn plan_update(
    inp: &DuctUpdate,
    raw: &Map<String, Value>,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
    cat: &str,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    if inp.roll.is_some() {
        return Err(CommandError::validation(
            "/roll",
            "Verdrehung gibt es nur bei eckigen Kanälen; die folgen in einem späteren Paket",
        ));
    }
    if inp.fittings.is_some() {
        return Err(CommandError::validation(
            "/fittings",
            "Formstück-Politik wirkt bei duct.update erst mit verbundenen Enden (folgt)",
        )
        .hint("Für eine Etage im Zug duct.offset verwenden."));
    }
    let has_ins = raw.contains_key("insulation");
    if inp.height.is_none() && inp.lateral.is_none() && !has_ins && inp.type_ref.is_none() {
        return Err(CommandError::validation(
            "",
            "Nichts zu ändern: height, lateral, insulation oder type angeben",
        ));
    }

    // Element
    let id = stk_core::cmds::resolve(state, &inp.element, "/element")?;
    let e = state
        .entity(&id)
        .ok_or_else(|| CommandError::internal("Element fehlt"))?;
    let sid: ShortId = e
        .short_id
        .ok_or_else(|| CommandError::validation("/element", "Element ohne Kurz-ID"))?;
    let axis = e
        .components
        .get("placement")
        .and_then(|c| c.data["axis"].as_array().cloned())
        .unwrap_or_default();
    let item = e.components.get("catalog_item");
    if e.category != cat || axis.len() != 2 || item.is_none() {
        return Err(CommandError::validation(
            "/element",
            &format!(
                "«{}» ist kein {} aus dem Katalog (Kategorie {})",
                inp.element,
                if cat == "pipe" {
                    "gerades Rohr"
                } else {
                    "gerader Kanal"
                },
                e.category
            ),
        ));
    }
    let item = item.map(|c| c.data.clone()).unwrap_or_default();
    let (Some(a), Some(b)) = (v3mm(&axis[0]), v3mm(&axis[1])) else {
        return Err(CommandError::internal("Achse ohne Koordinaten"));
    };
    let old_type = item["type"].as_str().unwrap_or_default().to_string();
    let old_kit = load_kit_cat(&old_type, &item["size"], library, cat)?;
    let type_ref = inp.type_ref.clone().unwrap_or_else(|| old_type.clone());
    let kit = if type_ref == old_type {
        old_kit.clone()
    } else {
        load_kit_cat(&type_ref, &item["size"], library, cat).map_err(|mut er| {
            if er.field.as_deref() == Some("/size") {
                er.field = Some("/type".into());
            }
            er
        })?
    };
    let run = e
        .components
        .get("run")
        .map_or(json!({}), |c| c.data.clone());
    let insulation = if has_ins {
        raw.get("insulation").cloned().unwrap_or(Value::Null)
    } else {
        run.get("insulation").cloned().unwrap_or(Value::Null)
    };
    let ins = ins_thickness(&insulation, "/insulation/thickness")?;
    let hull = Hull {
        body: kit.d / 2.0,
        ins,
        bottom: kit.allowance_bottom,
        side: kit.allowance_side,
    };
    let sys = crate::place::subsystem_of(state, &id).ok_or_else(|| {
        CommandError::validation("/element", "Element gehört zu keinem Teilsystem")
    })?;

    // Neue Lage
    let u = unit3(sub3(b, a));
    let mut verts = vec![Vertex { p: a, port: None }, Vertex { p: b, port: None }];
    let mut notes: Vec<String> = kit.notes.clone();
    let mut changed: Vec<&str> = Vec::new();
    let mut run_patch = Map::new();
    let height = inp.height.clone().or_else(|| {
        // Dämmung oder Typ ändern die Hülle: gebundene Höhe neu rechnen.
        (has_ins || inp.type_ref.is_some())
            .then(|| run.get("height").cloned())
            .flatten()
            .filter(|h| !h.is_null())
    });
    let geom = inp.height.is_some() || inp.lateral.is_some() || height.is_some();
    if geom && u[2].abs() > 1e-6 {
        return Err(CommandError::validation(
            "/element",
            if cat == "pipe" {
                "Höhe und Seite ändert pipe.update nur an waagrechten Rohren; geneigte Züge mit pipe.set_slope"
            } else {
                "Höhe und Seite ändert duct.update vorerst nur an waagrechten Kanälen"
            },
        ));
    }
    let base = scene.level_base(a[2]).map_or(0.0, |(_, z)| z);
    let mut heights = Vec::new();
    if let Some(h) = &height {
        let edge = h["edge"].as_str().unwrap_or("axis");
        let envelope = h["envelope"].as_str().unwrap_or("body");
        if envelope == "insulation" && ins == 0.0 {
            return Err(CommandError::validation(
                "/height/envelope",
                "Hülle «insulation» braucht eine Dämmung",
            ));
        }
        let offset = match h.get("offset") {
            Some(o) => snap::length(o, "/height/offset")?,
            None => 0.0,
        };
        let (dz, dname, _) = scene.datum_z(&h["datum"], "/height/datum")?;
        let shift = if dname.contains(".port[") {
            0.0
        } else {
            hull.edge_shift(edge, envelope, "/height/edge")?
        };
        let z = dz + offset - shift;
        for v in &mut verts {
            v.p[2] = z;
        }
        heights.push(
            json!({"element": sid.to_string(), "edge": edge, "envelope": envelope,
                            "z": len_json(z + shift - base)}),
        );
        notes.push(format!("Achse auf {} (ab FBOK)", kote(z - base)));
        if inp.height.is_some() {
            run_patch.insert("height".into(), h.clone());
            changed.push("height");
        }
    }
    if let Some(lat) = &inp.lateral {
        let datum = lat["datum"].as_str().ok_or_else(|| {
            CommandError::validation("/lateral/datum", "Bezug als Referenz angeben")
        })?;
        let line = scene.lateral_line(datum, "/lateral/datum")?;
        let dist = snap::length(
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
        let axis_off = match lat["edge"].as_str().unwrap_or("side_near") {
            "axis" => dist,
            "side_near" => dist + side_r,
            "side_far" => dist - side_r,
            o => {
                return Err(CommandError::new(
                    ErrorCode::E_ENUM,
                    format!("Kante «{o}» gibt es nicht"),
                )
                .field("/lateral/edge"));
            }
        };
        apply_lateral(&mut verts, &line, axis_off)?;
        notes.push(format!(
            "Achse {} mm vor {datum} (gebunden)",
            mm_num(axis_off)
        ));
        run_patch.insert("lateral".into(), lat.clone());
        changed.push("lateral");
    }
    if has_ins {
        run_patch.insert("insulation".into(), insulation.clone());
        changed.push("insulation");
    }
    if inp.type_ref.is_some() && type_ref != old_type {
        changed.push("type");
    }

    // Verbundene Ports dürfen sich nicht bewegen und müssen passen.
    let moved = [("port[a]", a, verts[0].p), ("port[b]", b, verts[1].p)];
    for (pname, old, new) in moved {
        let rel = state.relations.values().find(|r| {
            r.rtype == "connects"
                && ((r.from == id && r.from_part.as_deref() == Some(pname))
                    || (r.to == id && r.to_part.as_deref() == Some(pname)))
        });
        let Some(r) = rel else { continue };
        let other = if r.from == id { r.to } else { r.from };
        let olbl = state
            .entity(&other)
            .and_then(|o| o.short_id)
            .map(|s| s.to_string())
            .unwrap_or_default();
        if crate::polyline::len3(sub3(new, old)) > 1e-5 {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!(
                    "{sid}.{pname} ist mit {olbl} verbunden; die neue Lage würde das Ende verschieben"
                ),
            )
            .field(if inp.height.is_some() {
                "/height"
            } else if inp.lateral.is_some() {
                "/lateral"
            } else {
                "/insulation"
            })
            .hint("Höhenwechsel im Zug mit duct.offset, sonst zuerst connector.disconnect.")
            .suggest("duct.offset", json!({"element": sid.to_string()})));
        }
        if kit.duct_gender != old_kit.duct_gender || (kit.d - old_kit.d).abs() > 1e-6 {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!(
                    "{type_ref} passt an {sid}.{pname} nicht mehr zu {olbl} (Ø bzw. Steckende anders)"
                ),
            )
            .field("/type")
            .suggest("connector.check", json!({"a": format!("{sid}.{pname}"), "b": olbl})));
        }
    }

    // Placement neu (Achse, Ports) über die gemeinsame Kette, dann Laufdaten und Typ.
    let chain = build_chain(
        &ChainIn {
            state,
            kit: &kit,
            verts: &verts,
            sys,
            run_data: run.clone(),
            insulation: insulation.clone(),
            mode: "auto",
            connectors: "auto",
            reuse_first: Some((id, sid)),
            field: "/element",
        },
        ctx,
    )?;
    let mut ops = chain.ops;
    if !run_patch.is_empty() {
        let patch = Value::Object(run_patch);
        let (pre, post, v) = match e.components.get("run") {
            Some(c) => (
                c.hash("run"),
                Component::new(c.v, stk_core::ops::merge_patch(&c.data, &patch)).hash("run"),
                c.v,
            ),
            None => (
                Component::new(1, json!({})).hash("run"),
                Component::new(1, stk_core::ops::merge_patch(&json!({}), &patch)).hash("run"),
                1,
            ),
        };
        if e.components.contains_key("run") {
            ops.push(Op::Set {
                id,
                key: "run".into(),
                patch,
                pre,
                post,
            });
        } else {
            let _ = (pre, post);
            ops.push(Op::Add {
                id,
                key: "run".into(),
                v,
                data: stk_core::ops::merge_patch(&json!({}), &patch),
            });
        }
    }
    if changed.contains(&"type") {
        let c = e
            .components
            .get("catalog_item")
            .ok_or_else(|| CommandError::internal("catalog_item fehlt"))?;
        let patch = json!({"type": kit.type_ref, "article": kit.article});
        ops.push(Op::Set {
            id,
            key: "catalog_item".into(),
            post: Component::new(c.v, stk_core::ops::merge_patch(&c.data, &patch))
                .hash("catalog_item"),
            pre: c.hash("catalog_item"),
            patch,
        });
        notes.push(format!("Typ {old_type} → {type_ref}"));
    }
    if ops.is_empty() {
        return Err(CommandError::validation("", "Nichts zu ändern"));
    }

    // Kollision und Abstand auf der Montagehülle (A26)
    let mut warnings = Vec::new();
    for ob in &scene.obstacles() {
        if let Some(w) = clash(verts[0].p, verts[1].p, &hull, ob, &sid, base) {
            warnings.push(w);
        }
    }
    let untrusted = if kit.untrusted {
        notes.push(
            "Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen"
                .into(),
        );
        vec!["/element".to_string()]
    } else {
        vec![]
    };
    let ports: Vec<Value> = [("port[a]", 0usize), ("port[b]", 1usize)]
        .iter()
        .map(|(n, i)| {
            let p = verts[*i].p;
            json!({"name": format!("{sid}.{n}"), "position": [mm_num(p[0]), mm_num(p[1]), mm_num(p[2])]})
        })
        .collect();
    Ok(Planned {
        ops,
        result: json!({
            "element": sid.to_string(),
            "changed": changed,
            "ports": ports,
            "heights": heights,
        }),
        untrusted,
        warnings,
        notes,
        next: vec!["network_open_ends".into(), "duct_offset".into()],
        ..Default::default()
    })
}
