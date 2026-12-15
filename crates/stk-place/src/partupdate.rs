//! `part.update` (Paket 34): Typ, Grösse, Drehung oder Auslegungswerte eines gesetzten Bauteils
//! ändern.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{element, type?, size?, rotation?, design?}`
//! (Namen wie bei `part.place`, C §6.0.5). Die Lage bleibt am Bezug der ursprünglichen Platzierung:
//! `point` am Ursprung, `connector` am gesteckten Port, `insert_into` am Anker (Mitte, port_a,
//! port_b). Verbundene Ports dürfen sich nicht verändern – ausser wenn der Gegenport das Ende eines
//! geraden Kanals ist und sich der Port nur entlang seiner Achse verschiebt: dann wird der Kanal
//! verlängert bzw. gekürzt («angrenzende Elemente werden nachgeführt»).

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, EntityId, ShortId};

use crate::features::{P3, cross, dot};
use crate::place::{Frame, align, angle_deg, load_part_kit};
use crate::polyline::{add3, len3, mul3, q3, qn, sub3, unit3};
use crate::scene::{Scene, mm_num};

/// Bauteil ändern (Felder freigegeben 15.12.2026).
#[command(name = "part.update", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartUpdate {
    pub element: String,
    #[serde(rename = "type")]
    pub type_ref: Option<String>,
    pub size: Option<Value>,
    pub rotation: Option<Value>,
    pub design: Option<BTreeMap<String, Value>>,
}

impl JsonSchema for PartUpdate {
    fn schema_name() -> Cow<'static, str> {
        "PartUpdate".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["element"],
            "properties": {
                "element":  {"$ref": "struktura://schema/place/v1#/$defs/Ref"},
                "type":     {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":     {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "rotation": {"$ref": "struktura://schema/place/v1#/$defs/Angle"},
                "design":   {"type": "object", "description": "Auslegungswerte; null entfernt einen Wert",
                             "additionalProperties": {"type": ["string", "number", "null"]}}
            }
        })
    }
}

impl Execute for PartUpdate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "part.update läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Bibliothekspfad im Vorbereiten.
#[derive(Debug, Default)]
pub struct PartUpdatePlanner;

impl ExternalPlanner for PartUpdatePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: PartUpdate = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if inp.type_ref.is_none()
            && inp.size.is_none()
            && inp.rotation.is_none()
            && inp.design.as_ref().is_none_or(BTreeMap::is_empty)
        {
            return Err(CommandError::validation(
                "",
                "Nichts zu ändern: type, size, rotation oder design angeben",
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
            .map_err(|_| CommandError::internal("part.update: falsche Vorbereitung"))?;
        let inp: PartUpdate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_update(&inp, library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

/// Gespeicherter Port eines Bauteils (Welt, m).
struct OldPort {
    position: P3,
    normal: P3,
}

fn v3(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}

fn v3m(v: &Value) -> Option<P3> {
    v3(v).map(|p| mul3(p, 0.001))
}

/// Gerader Kanal, dessen Ende nachgeführt wird (Arbeitskopie).
struct DuctEdit {
    sid: String,
    axis: [P3; 2],
    ports: Vec<Value>,
}

#[allow(clippy::too_many_lines)]
fn plan_update(
    inp: &PartUpdate,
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
    let pc = e.components.get("placement");
    if pc.and_then(|c| c.data["generator"].as_str()) != Some("gen:bauteil") {
        return Err(CommandError::validation(
            "/element",
            &format!(
                "«{}» ist kein Bauteil (Kategorie {}); part.update ändert mit part.place gesetzte Bauteile",
                inp.element, e.category
            ),
        )
        .suggest("model.get", json!({"refs": [inp.element]})));
    }
    let pc = pc.ok_or_else(|| CommandError::internal("placement fehlt"))?;
    let pd = &pc.data;
    let item = e
        .components
        .get("catalog_item")
        .map(|c| c.data.clone())
        .unwrap_or_default();
    let old_type = item["type"].as_str().unwrap_or_default().to_string();
    let old_size = item["size"].as_str().unwrap_or_default().to_string();
    let type_ref = inp.type_ref.clone().unwrap_or_else(|| old_type.clone());
    let size = inp.size.clone().unwrap_or_else(|| json!(old_size));
    let kit = load_part_kit(&e.category, &type_ref, &size, library)?;

    // Alte Lage
    let old_ports: BTreeMap<String, OldPort> = pd["ports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some((
                p["name"].as_str()?.to_string(),
                OldPort {
                    position: v3m(&p["position"])?,
                    normal: v3(&p["normal"])?,
                },
            ))
        })
        .collect();
    let (Some(origin), Some(ax), Some(az)) = (
        v3m(&pd["origin"]),
        v3(&pd["axes"]["x"]),
        v3(&pd["axes"]["z"]),
    ) else {
        return Err(CommandError::internal("Bauteil ohne Ursprung/Achsen"));
    };
    let old_fr = Frame {
        x: ax,
        y: cross(az, ax),
        z: az,
        t: origin,
    };
    let up = [0.0, 0.0, 1.0];
    let rot = match &inp.rotation {
        Some(v) => Some(angle_deg(Some(v), "/rotation")?),
        None => None,
    };
    let old_port = |name: &str| -> Result<&OldPort, CommandError> {
        old_ports
            .get(name)
            .ok_or_else(|| CommandError::internal(&format!("{sid}: Port {name} fehlt")))
    };

    // Neue Lage am Bezug der ursprünglichen Platzierung
    let mode;
    let mut fr = old_fr;
    if pd.get("insert_into").is_some() {
        mode = "insert_into";
        if kit.ports.len() < 2 {
            return Err(CommandError::validation(
                "/type",
                "Ein eingesetztes Bauteil braucht einen Typ mit zwei Ports",
            ));
        }
        let (ta, tb) = (&kit.ports[0], &kit.ports[1]);
        let (oa, ob) = (old_port(&ta.name)?, old_port(&tb.name)?);
        let anchor = pd["insert_into"]["anchor"].as_str().unwrap_or("center");
        let (anchor_w, anchor_l) = match anchor {
            "port_a" => (oa.position, ta.pos),
            "port_b" => (ob.position, tb.pos),
            _ => (
                mul3(add3(oa.position, ob.position), 0.5),
                mul3(add3(ta.pos, tb.pos), 0.5),
            ),
        };
        if let Some(r) = rot {
            let u = unit3(sub3(ob.position, oa.position));
            fr = align(sub3(tb.pos, ta.pos), u, up, r);
        }
        fr.t = sub3(anchor_w, fr.rot(anchor_l));
    } else if pd.get("connector").is_some() {
        mode = "connector";
        let ta = &kit.ports[0];
        let oa = old_port(&ta.name)?;
        if let Some(r) = rot {
            fr = align(ta.dir, oa.normal, up, r);
        }
        fr.t = sub3(oa.position, fr.rot(ta.pos));
    } else {
        mode = "point";
        if let Some(r) = rot {
            let (c, s) = (libm::cos(r.to_radians()), libm::sin(r.to_radians()));
            fr = Frame {
                x: [c, s, 0.0],
                y: [-s, c, 0.0],
                z: [0.0, 0.0, 1.0],
                t: origin,
            };
        }
    }

    // Neue Ports und Prüfung der Verbindungen
    let new_ports: Vec<(String, P3, P3)> = kit
        .ports
        .iter()
        .map(|p| (p.name.clone(), fr.apply(p.pos), unit3(fr.rot(p.dir))))
        .collect();
    let mut ducts: BTreeMap<EntityId, DuctEdit> = BTreeMap::new();
    let mut connected: Vec<String> = Vec::new();
    let rels: Vec<_> = state
        .relations
        .values()
        .filter(|r| r.rtype == "connects" && (r.from == id || r.to == id))
        .collect();
    for r in rels {
        let (mine, other, other_port) = if r.from == id {
            (r.from_part.clone(), r.to, r.to_part.clone())
        } else {
            (r.to_part.clone(), r.from, r.from_part.clone())
        };
        let (Some(mine), Some(other_port)) = (mine, other_port) else {
            continue;
        };
        connected.push(mine.clone());
        let oe = state
            .entity(&other)
            .ok_or_else(|| CommandError::internal("Gegenstück fehlt"))?;
        let olabel = oe.short_id.map(|s| s.to_string()).unwrap_or_default();
        let cp = scene.port(&format!("{olabel}.{other_port}"), "/element")?;
        let incompatible = |msg: String| {
            CommandError::new(ErrorCode::E_PORT_INCOMPATIBLE, msg)
                .field("/element")
                .hint("Verbindung zuerst lösen (connector.disconnect) oder den Kanal anpassen.")
                .suggest(
                    "connector.disconnect",
                    json!({"a": format!("{sid}.{mine}"), "b": format!("{olabel}.{other_port}")}),
                )
        };
        let Some((_, np, nn)) = new_ports.iter().find(|(n, _, _)| *n == mine) else {
            return Err(incompatible(format!(
                "{type_ref} hat keinen Port {mine}; {sid}.{mine} ist mit {olabel}.{other_port} verbunden"
            )));
        };
        let tpl = kit
            .ports
            .iter()
            .find(|p| p.name == mine)
            .ok_or_else(|| CommandError::internal("Port-Schablone fehlt"))?;
        if (tpl.d - cp.d).abs() > 1e-6 {
            return Err(incompatible(format!(
                "{sid}.{mine} hätte Ø {} mm, {olabel}.{other_port} hat Ø {} mm",
                mm_num(tpl.d),
                mm_num(cp.d)
            ))
            .suggest(
                "duct.resize",
                json!({"element": olabel, "size": format!("{}", mm_num(tpl.d))}),
            ));
        }
        if !matches!(
            (tpl.gender.as_str(), cp.gender.as_str()),
            ("male", "female") | ("female", "male")
        ) {
            return Err(incompatible(format!(
                "{sid}.{mine} wäre {}, {olabel}.{other_port} ist {}: direkt steckbar nur male an female (A13)",
                tpl.gender, cp.gender
            )));
        }
        let old = old_port(&mine)?;
        if dot(*nn, old.normal) < 1.0 - 1e-9 {
            return Err(incompatible(format!(
                "{sid}.{mine} würde seine Richtung ändern, ist aber mit {olabel}.{other_port} verbunden"
            )));
        }
        let delta = sub3(*np, old.position);
        if len3(delta) <= 1e-6 {
            continue;
        }
        // Nur ein gerades Kanalende entlang seiner Achse nachführen.
        let axis_ok = len3(cross(delta, old.normal)) <= 1e-6;
        let end_ix = match other_port.as_str() {
            "port[a]" => Some(0),
            "port[b]" => Some(1),
            _ => None,
        };
        let oplace = oe.components.get("placement").map(|c| &c.data);
        let oaxis: Vec<P3> = oplace
            .and_then(|p| p["axis"].as_array())
            .map(|a| a.iter().filter_map(v3m).collect())
            .unwrap_or_default();
        let oports = oplace
            .and_then(|p| p["ports"].as_array().cloned())
            .unwrap_or_default();
        let plain = oports
            .iter()
            .all(|p| p["name"] == "port[a]" || p["name"] == "port[b]");
        let (true, Some(k), true, 2, true) =
            (axis_ok, end_ix, oe.category == "duct", oaxis.len(), plain)
        else {
            return Err(incompatible(format!(
                "{sid}.{mine} würde sich um {} mm verschieben; {olabel} ist kein gerades Kanalende ohne Abzweige",
                mm_num(len3(delta))
            )));
        };
        let edit = ducts.entry(other).or_insert_with(|| DuctEdit {
            sid: olabel.clone(),
            axis: [oaxis[0], oaxis[1]],
            ports: oports.clone(),
        });
        edit.axis[k] = add3(edit.axis[k], delta);
        let len = len3(sub3(edit.axis[1], edit.axis[0]));
        let dir_kept = dot(
            unit3(sub3(edit.axis[1], edit.axis[0])),
            unit3(sub3(oaxis[1], oaxis[0])),
        ) > 0.0;
        if len <= 1e-4 || !dir_kept {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!(
                    "{type_ref} {} passt nicht: {olabel} würde auf {} mm gekürzt",
                    kit.size,
                    mm_num(if dir_kept { len } else { 0.0 })
                ),
            )
            .field("/type")
            .hint("Kürzeren Typ wählen oder das Bauteil zuerst verschieben (entity.move)."));
        }
        let pos = q3(edit.axis[k]);
        for p in &mut edit.ports {
            if p["name"] == other_port.as_str() {
                p["position"] = pos.clone();
            }
        }
    }

    // Änderungen schreiben
    let mut ops: Vec<Op> = Vec::new();
    let mut changed: Vec<&str> = Vec::new();
    if kit.type_ref != old_type || kit.size != old_size {
        let cc = &e.components["catalog_item"];
        let patch = json!({"type": kit.type_ref, "size": kit.size, "article": kit.article});
        ops.push(Op::Set {
            id,
            key: "catalog_item".into(),
            post: Component::new(cc.v, stk_core::ops::merge_patch(&cc.data, &patch))
                .hash("catalog_item"),
            pre: cc.hash("catalog_item"),
            patch,
        });
        if kit.type_ref != old_type {
            changed.push("type");
        }
        if kit.size != old_size {
            changed.push("size");
        }
    }
    if rot.is_some() {
        changed.push("rotation");
    }
    let pj: Vec<Value> = new_ports
        .iter()
        .zip(&kit.ports)
        .map(|((name, pos, n), t)| {
            json!({"name": name, "position": q3(*pos), "normal": qn(*n), "d": mm_num(t.d),
                   "shape": "round", "joint": t.joint, "gender": t.gender, "insertion": mm_num(t.insertion)})
        })
        .collect();
    let patch = json!({"origin": q3(fr.t), "axes": {"x": qn(fr.x), "z": qn(fr.z)}, "ports": pj});
    let post_place = stk_core::ops::merge_patch(pd, &patch);
    if post_place != *pd {
        ops.push(Op::Set {
            id,
            key: "placement".into(),
            post: Component::new(pc.v, post_place).hash("placement"),
            pre: pc.hash("placement"),
            patch,
        });
    }
    if let Some(d) = inp.design.as_ref().filter(|d| !d.is_empty()) {
        let patch = Value::Object(d.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        match e.components.get("design") {
            Some(dc) => ops.push(Op::Set {
                id,
                key: "design".into(),
                post: Component::new(dc.v, stk_core::ops::merge_patch(&dc.data, &patch))
                    .hash("design"),
                pre: dc.hash("design"),
                patch,
            }),
            None => {
                let data: Map<String, Value> = d
                    .iter()
                    .filter(|(_, v)| !v.is_null())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                ops.push(Op::Add {
                    id,
                    key: "design".into(),
                    v: 1,
                    data: Value::Object(data),
                });
            }
        }
        changed.push("design");
    }
    let mut adjusted = Vec::new();
    let mut notes = Vec::new();
    for (did, edit) in &ducts {
        let de = state
            .entity(did)
            .ok_or_else(|| CommandError::internal("Kanal fehlt"))?;
        let dc = &de.components["placement"];
        let patch = json!({"axis": [q3(edit.axis[0]), q3(edit.axis[1])], "ports": edit.ports});
        ops.push(Op::Set {
            id: *did,
            key: "placement".into(),
            post: Component::new(dc.v, stk_core::ops::merge_patch(&dc.data, &patch))
                .hash("placement"),
            pre: dc.hash("placement"),
            patch,
        });
        notes.push(format!(
            "{}: Achse jetzt {} mm (nachgeführt)",
            edit.sid,
            mm_num(len3(sub3(edit.axis[1], edit.axis[0])))
        ));
        adjusted.push(edit.sid.clone());
    }
    let ports_open: Vec<String> = new_ports
        .iter()
        .filter(|(n, _, _)| !connected.contains(n))
        .map(|(n, _, _)| format!("{sid}.{n}"))
        .collect();
    notes.insert(
        0,
        format!(
            "{sid}: {} {} ({mode}), geändert: {}",
            kit.type_ref,
            kit.size,
            if changed.is_empty() {
                "nichts".to_string()
            } else {
                changed.join(", ")
            }
        ),
    );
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
            "ports": new_ports.iter().zip(&kit.ports).map(|((n, p, nn), t)| json!({"name": format!("{sid}.{n}"), "position": q3(*p), "normal": qn(*nn), "d": mm_num(t.d)})).collect::<Vec<_>>(),
            "adjusted": adjusted,
            "ports_open": ports_open,
        }),
        untrusted: if kit.untrusted {
            vec!["/element".into()]
        } else {
            vec![]
        },
        notes,
        next: vec!["connector_list".into(), "network_open_ends".into()],
        ..Default::default()
    })
}
