//! `entity.move` (Paket 35): Kanäle, Formstücke und Bauteile um einen Versatz verschieben.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{refs, offset? [x, y, z] | from + to
//! (PointRef)}`; Verbindungen nach aussen müssen frei sein. Verbindungen innerhalb der Auswahl
//! bleiben, weil alle Ports um denselben Versatz wandern.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, EntityId, State};

use crate::features::P3;
use crate::polyline::{add3, len3, mul3, sub3};
use crate::scene::{Scene, mm_num};

/// Entitäten verschieben (Felder freigegeben 15.12.2026).
#[command(name = "entity.move", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["architektur", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityMove {
    pub refs: Vec<String>,
    pub offset: Option<Vec<Value>>,
    pub from: Option<Value>,
    pub to: Option<Value>,
}

impl JsonSchema for EntityMove {
    fn schema_name() -> Cow<'static, str> {
        "EntityMove".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["refs"],
            "properties": {
                "refs":   {"type": "array", "minItems": 1, "items": {"$ref": "struktura://schema/place/v1#/$defs/Ref"}},
                "offset": {"type": "array", "minItems": 3, "maxItems": 3,
                           "items": {"$ref": "struktura://schema/place/v1#/$defs/Length"},
                           "description": "Versatz [x, y, z]"},
                "from":   {"$ref": "struktura://schema/place/v1#/$defs/PointRef"},
                "to":     {"$ref": "struktura://schema/place/v1#/$defs/PointRef"}
            },
            "oneOf": [{"required": ["offset"]}, {"required": ["from", "to"]}]
        })
    }
}

impl Execute for EntityMove {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "entity.move läuft nur über die Sitzung (braucht das Modell)",
        ))
    }
}

/// Planer ohne Vorbereitung (kein Katalog nötig).
#[derive(Debug, Default)]
pub struct EntityMovePlanner;

impl ExternalPlanner for EntityMovePlanner {
    fn prepare(
        &self,
        input: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: EntityMove = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        match (&inp.offset, &inp.from, &inp.to) {
            (Some(_), None, None) | (None, Some(_), Some(_)) => Ok(Box::new(())),
            _ => Err(CommandError::validation(
                "/offset",
                "Versatz als offset [x, y, z] oder als from + to angeben (nicht beides)",
            )),
        }
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: EntityMove = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_move(&inp, ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

fn shift(v: &Value, d: P3) -> Option<Value> {
    let a = v.as_array()?;
    let p = [
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ];
    let q = add3(p, mul3(d, 1000.0));
    Some(json!([
        mm_num(q[0] / 1000.0),
        mm_num(q[1] / 1000.0),
        mm_num(q[2] / 1000.0)
    ]))
}

#[allow(clippy::too_many_lines)]
fn plan_move(inp: &EntityMove, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    let d: P3 = if let Some(o) = &inp.offset {
        if o.len() != 3 {
            return Err(CommandError::validation("/offset", "Versatz als [x, y, z]"));
        }
        [
            crate::snap::length(&o[0], "/offset/0")?,
            crate::snap::length(&o[1], "/offset/1")?,
            crate::snap::length(&o[2], "/offset/2")?,
        ]
    } else {
        let (a, az) = scene.point(inp.from.as_ref().unwrap_or(&Value::Null), "/from")?;
        let (b, bz) = scene.point(inp.to.as_ref().unwrap_or(&Value::Null), "/to")?;
        let mut v = sub3(b, a);
        if !(az && bz) {
            v[2] = 0.0;
        }
        v
    };
    if len3(d) <= 1e-6 {
        return Err(CommandError::validation("/offset", "Versatz ist null"));
    }

    let ids = movable(state, &inp.refs, "entity.move")?;
    let (ops, moved, unbound) = move_ops(state, &ids, d, &BTreeMap::new())?;
    let off = json!([mm_num(d[0]), mm_num(d[1]), mm_num(d[2])]);
    let mut notes = vec![format!(
        "{} verschoben um [{} mm, {} mm, {} mm]",
        moved.join(", "),
        mm_num(d[0]),
        mm_num(d[1]),
        mm_num(d[2])
    )];
    if !unbound.is_empty() {
        notes.push(format!(
            "Höhenbindung gelöst: {} (Lage jetzt fest)",
            unbound.join(", ")
        ));
    }
    notes.push("Kollisionen der neuen Lage nicht geprüft (folgt)".into());
    Ok(Planned {
        ops,
        result: json!({"moved": moved, "offset": off, "unbound": unbound}),
        notes,
        next: vec!["network_open_ends".into(), "connector_connect".into()],
        ..Default::default()
    })
}

/// Referenzen auflösen: nur eigene, generierte Elemente (Kanäle, Formstücke, Bauteile).
pub(crate) fn movable(
    state: &State,
    refs: &[String],
    what: &str,
) -> Result<Vec<EntityId>, CommandError> {
    let mut ids: Vec<EntityId> = Vec::new();
    for (k, r) in refs.iter().enumerate() {
        let field = format!("/refs/{k}");
        let id = stk_core::cmds::resolve(state, r, &field)?;
        let e = state
            .entity(&id)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        if e.ref_model.is_some() {
            return Err(CommandError::validation(
                &field,
                &format!("«{r}» gehört zu einem Referenzmodell und ist schreibgeschützt"),
            )
            .suggest("ref_model.align", json!({})));
        }
        let generated = e
            .components
            .get("placement")
            .and_then(|c| c.data["generator"].as_str())
            .is_some_and(|g| g.starts_with("gen:"));
        if !generated {
            return Err(CommandError::validation(
                &field,
                &format!(
                    "«{r}» (Kategorie {}) verschiebt {what} vorerst nicht; nur Kanäle, Formstücke und Bauteile",
                    e.category
                ),
            ));
        }
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

/// Ops, verschobene und entbundene Kurz-IDs.
pub(crate) type Moved = (Vec<Op>, Vec<String>, Vec<String>);

/// Ops zum Verschieben um `d` (m). Verbindungen nach aussen müssen frei sein. `rebind` setzt je
/// Kanal neue Bindungen in `run` (sonst wird eine Höhenbindung bei senkrechter Verschiebung
/// gelöst). Liefert Ops, verschobene und entbundene Kurz-IDs.
pub(crate) fn move_ops(
    state: &State,
    ids: &[EntityId],
    d: P3,
    rebind: &BTreeMap<EntityId, Map<String, Value>>,
) -> Result<Moved, CommandError> {
    let set: BTreeSet<EntityId> = ids.iter().copied().collect();
    let label = |id: &EntityId| {
        state
            .entity(id)
            .and_then(|e| e.short_id)
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    for r in state.relations.values().filter(|r| r.rtype == "connects") {
        let (inside, outside, ip, op) = match (set.contains(&r.from), set.contains(&r.to)) {
            (true, false) => (r.from, r.to, &r.from_part, &r.to_part),
            (false, true) => (r.to, r.from, &r.to_part, &r.from_part),
            _ => continue,
        };
        let a = format!("{}.{}", label(&inside), ip.clone().unwrap_or_default());
        let b = format!("{}.{}", label(&outside), op.clone().unwrap_or_default());
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!("{a} ist mit {b} ausserhalb der Auswahl verbunden"),
        )
        .field("/refs")
        .hint(format!(
            "{} mitverschieben oder die Verbindung zuerst lösen.",
            label(&outside)
        ))
        .suggest("connector.disconnect", json!({"a": a, "b": b})));
    }

    // Verschieben
    let mut ops: Vec<Op> = Vec::new();
    let mut moved = Vec::new();
    let mut unbound = Vec::new();
    for id in ids {
        let e = state
            .entity(id)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        let pc = &e.components["placement"];
        let pd = &pc.data;
        let mut patch = Map::new();
        for k in ["origin", "vertex"] {
            if let Some(v) = pd.get(k).and_then(|v| shift(v, d)) {
                patch.insert(k.into(), v);
            }
        }
        if let Some(a) = pd["axis"].as_array() {
            patch.insert(
                "axis".into(),
                Value::Array(a.iter().map(|p| shift(p, d).unwrap_or(p.clone())).collect()),
            );
        }
        if let Some(ps) = pd["ports"].as_array() {
            let ps: Vec<Value> = ps
                .iter()
                .map(|p| {
                    let mut p = p.clone();
                    if let Some(v) = shift(&p["position"], d) {
                        p["position"] = v;
                    }
                    p
                })
                .collect();
            patch.insert("ports".into(), Value::Array(ps));
        }
        // Frei gesetztes Bauteil: Punkt und Höhenbindung durch die neue Lage ersetzen.
        if pd.get("point").is_some() {
            if let Some(o) = patch.get("origin").and_then(Value::as_array) {
                let s: Vec<String> = o
                    .iter()
                    .map(|x| format!("{} mm", x.as_f64().unwrap_or(0.0)))
                    .collect();
                patch.insert("point".into(), json!({"xyz": s}));
            }
            if pd.get("height").is_some_and(|h| !h.is_null()) {
                patch.insert("height".into(), Value::Null);
                unbound.push(label(id));
            }
        }
        let patch = Value::Object(patch);
        ops.push(Op::Set {
            id: *id,
            key: "placement".into(),
            post: Component::new(pc.v, stk_core::ops::merge_patch(pd, &patch)).hash("placement"),
            pre: pc.hash("placement"),
            patch,
        });
        // Kanal mit gebundener Höhe: senkrecht verschoben → Bindung lösen.
        if let Some(rp) = rebind.get(id) {
            let patch = Value::Object(rp.clone());
            match e.components.get("run") {
                Some(rc) => ops.push(Op::Set {
                    id: *id,
                    key: "run".into(),
                    post: Component::new(rc.v, stk_core::ops::merge_patch(&rc.data, &patch))
                        .hash("run"),
                    pre: rc.hash("run"),
                    patch,
                }),
                None => ops.push(Op::Add {
                    id: *id,
                    key: "run".into(),
                    v: 1,
                    data: patch,
                }),
            }
        } else if let Some(rc) = e.components.get("run")
            && d[2].abs() > 1e-6
            && rc.data.get("height").is_some_and(|h| !h.is_null())
        {
            let patch = json!({"height": null});
            ops.push(Op::Set {
                id: *id,
                key: "run".into(),
                post: Component::new(rc.v, stk_core::ops::merge_patch(&rc.data, &patch))
                    .hash("run"),
                pre: rc.hash("run"),
                patch,
            });
            unbound.push(label(id));
        }
        moved.push(label(id));
    }
    Ok((ops, moved, unbound))
}
