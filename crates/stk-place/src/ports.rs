//! Ports prüfen und lösen (Pakete 27–28): `connector.check` und `connector.disconnect`.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `connector.check {a, b}` → `compatible`,
//! `joint` (`direct` | `nipple` | `muff`), nötige Teile aus dem Katalog oder Grund;
//! `connector.disconnect {a, b, remove_fittings?}`. `a`/`b` wie bei `connector.connect`
//! (C §6.0.6, ConnectorRef), hier nur in der Form `<Kurz-ID>.port[<name>]`.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, ExternalReader, Prepared, ProgressHandle};
use stk_model::{EntityId, Hash, Snapshot, State};

use crate::features::dot;
use crate::place::subsystem_of;
use crate::polyline::{len3, load_kit_for, sub3};
use crate::scene::{PortAt, Scene, mm_num};

fn port_ref_schema() -> Value {
    json!({"$ref": "struktura://schema/place/v1#/$defs/ConnectorRef"})
}

/// Zwei Ports auf Verträglichkeit prüfen (A13).
#[command(name = "connector.check", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorCheck {
    pub a: String,
    pub b: String,
}

impl JsonSchema for ConnectorCheck {
    fn schema_name() -> Cow<'static, str> {
        "ConnectorCheck".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let r = port_ref_schema();
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["a", "b"],
            "properties": {"a": r, "b": r}
        })
    }
}

/// Verbindung zweier Ports lösen.
#[command(name = "connector.disconnect", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorDisconnect {
    pub a: String,
    pub b: String,
    pub remove_fittings: Option<bool>,
}

impl JsonSchema for ConnectorDisconnect {
    fn schema_name() -> Cow<'static, str> {
        "ConnectorDisconnect".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let r = port_ref_schema();
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["a", "b"],
            "properties": {"a": r, "b": r,
                           "remove_fittings": {"type": "boolean", "default": false,
                                               "description": "Verbinder bzw. Formstück zwischen a und b mit entfernen"}}
        })
    }
}

impl Execute for ConnectorCheck {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "connector.check läuft über die Sitzung (braucht das Modell)",
        ))
    }
}

impl Execute for ConnectorDisconnect {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "connector.disconnect läuft über die Sitzung (braucht das Modell)",
        ))
    }
}

fn port_only(r: &str, field: &str) -> Result<(), CommandError> {
    if r.contains(".achse.at[") || !r.contains(".port[") {
        return Err(CommandError::validation(
            field,
            "Hier nur Ports «<Kurz-ID>.port[<name>]»; Abzweig auf der Achse prüft connector.connect mit dry_run",
        )
        .suggest("connector.list", json!({"refs": [r.split('.').next().unwrap_or(r)]})));
    }
    Ok(())
}

fn label(st: &State, id: &EntityId) -> String {
    st.entity(id)
        .map(|e| {
            e.short_id
                .map(|s| s.to_string())
                .unwrap_or_else(|| e.id.0.to_string())
        })
        .unwrap_or_default()
}

fn medium(st: &State, id: &EntityId) -> Option<Value> {
    let plant = subsystem_of(st, id).and_then(|s| subsystem_of(st, &s))?;
    st.entity(&plant)?
        .components
        .get("plant")
        .map(|c| c.data["medium"].clone())
}

fn shape(st: &State, p: &PortAt) -> Value {
    st.entity(&p.owner)
        .and_then(|e| e.components.get("placement"))
        .and_then(|c| c.data["ports"].as_array().cloned())
        .and_then(|a| a.into_iter().find(|x| x["name"] == p.name.as_str()))
        .map(|x| x["shape"].clone())
        .unwrap_or(Value::Null)
}

/// Gegenport eines Ports, wenn verbunden: (Beziehung, Entität, Port).
fn connected(st: &State, p: &PortAt) -> Option<(EntityId, EntityId, String)> {
    st.relations.values().find_map(|r| {
        if r.rtype != "connects" {
            return None;
        }
        if r.from == p.owner && r.from_part.as_deref() == Some(&p.name) {
            Some((r.id, r.to, r.to_part.clone().unwrap_or_default()))
        } else if r.to == p.owner && r.to_part.as_deref() == Some(&p.name) {
            Some((r.id, r.from, r.from_part.clone().unwrap_or_default()))
        } else {
            None
        }
    })
}

/// Nippeltyp aus dem Kanaltyp eines der beiden Elemente (`system.nipple`).
fn nipple_part(
    st: &State,
    ps: [&PortAt; 2],
    library: Option<&std::path::Path>,
) -> Result<Option<Value>, CommandError> {
    for p in ps {
        let Some(e) = st.entity(&p.owner) else {
            continue;
        };
        if e.category != "duct" {
            continue;
        }
        let Some(ci) = e.components.get("catalog_item") else {
            continue;
        };
        let t = ci.data["type"].as_str().unwrap_or_default();
        let kit = load_kit_for(t, &ci.data["size"], library)?;
        if let Some(n) = kit.nipple {
            return Ok(Some(
                json!({"kind": "nipple", "type": n.type_ref, "size": kit.size,
                                  "article": n.article, "length": {"value": mm_num(n.l), "unit": "mm"}}),
            ));
        }
    }
    Ok(None)
}

fn fail(reason: &mut Option<(ErrorCode, String)>, code: ErrorCode, msg: String) {
    if reason.is_none() {
        *reason = Some((code, msg));
    }
}

/// Leser für `connector.check`.
#[derive(Debug, Default)]
pub struct ConnectorCheckReader;

impl ExternalReader for ConnectorCheckReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        services: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ConnectorCheck = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        port_only(&inp.a, "/a")?;
        port_only(&inp.b, "/b")?;
        let st: &State = &snap.state;
        let scene = Scene::new(st, blobs);
        let a = scene.port(&inp.a, "/a")?;
        let b = scene.port(&inp.b, "/b")?;
        if a.owner == b.owner && a.name == b.name {
            return Err(CommandError::validation("/b", "a und b sind derselbe Port"));
        }
        let mut checks = serde_json::Map::new();
        let mut reason: Option<(ErrorCode, String)> = None;
        // Medium
        let (ma, mb) = (medium(st, &a.owner), medium(st, &b.owner));
        let med_ok = match (&ma, &mb) {
            (Some(x), Some(y)) => x == y,
            _ => true,
        };
        checks.insert("medium".into(), json!({"ok": med_ok, "a": ma, "b": mb}));
        if !med_ok {
            fail(
                &mut reason,
                ErrorCode::E_PORT_INCOMPATIBLE,
                "Medien verschieden (Anlagen mit anderem Medium)".into(),
            );
        }
        // Form
        let (sa, sb) = (shape(st, &a), shape(st, &b));
        let shape_ok = sa == sb;
        checks.insert("shape".into(), json!({"ok": shape_ok, "a": sa, "b": sb}));
        if !shape_ok {
            fail(
                &mut reason,
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!("Formen verschieden ({sa} / {sb}): Übergangsformstück nötig"),
            );
        }
        // Dimension
        let d_ok = (a.d - b.d).abs() < 1e-6;
        checks.insert(
            "dimension".into(),
            json!({"ok": d_ok, "a": mm_num(a.d), "b": mm_num(b.d)}),
        );
        if !d_ok {
            fail(
                &mut reason,
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!(
                    "Ø {} mm und Ø {} mm: Reduktion nötig",
                    mm_num(a.d),
                    mm_num(b.d)
                ),
            );
        }
        // Belegung
        let ta = connected(st, &a);
        let tb = connected(st, &b);
        let same_pair = ta
            .as_ref()
            .is_some_and(|(_, o, n)| *o == b.owner && *n == b.name);
        let free_ok = same_pair || (ta.is_none() && tb.is_none());
        let busy = |t: &Option<(EntityId, EntityId, String)>| {
            t.as_ref().map(|(_, o, n)| format!("{}.{n}", label(st, o)))
        };
        checks.insert(
            "free".into(),
            json!({"ok": free_ok, "a": busy(&ta), "b": busy(&tb)}),
        );
        if !free_ok {
            fail(
                &mut reason,
                ErrorCode::E_PORT_INCOMPATIBLE,
                "Mindestens ein Port ist schon verbunden".into(),
            );
        }
        // Geschlecht → Verbindungsart (A13)
        let joint = match (a.gender.as_str(), b.gender.as_str()) {
            ("male", "female") | ("female", "male") => "direct",
            ("female", "female") => "nipple",
            _ => "muff",
        };
        checks.insert(
            "gender".into(),
            json!({"a": a.gender, "b": b.gender, "joint": joint}),
        );
        let mut parts = Vec::new();
        if reason.is_none() {
            match joint {
                "nipple" => match nipple_part(st, [&a, &b], services.library.as_deref())? {
                    Some(p) => parts.push(p),
                    None => fail(
                        &mut reason,
                        ErrorCode::E_NO_FITTING,
                        "female an female: kein Nippel im Kanaltyp (system.nipple)".into(),
                    ),
                },
                "muff" => fail(
                    &mut reason,
                    ErrorCode::E_NO_FITTING,
                    format!(
                        "{} an {}: Muffe bzw. Flanschpaar gibt es im Katalog noch nicht",
                        a.gender, b.gender
                    ),
                ),
                _ => {}
            }
        }
        // Lage: für direktes Stecken liegen die Ports aufeinander und zeigen gegeneinander.
        let gap = len3(sub3(b.position, a.position));
        let opp = (-dot(a.normal, b.normal)).clamp(-1.0, 1.0);
        let angle = libm::acos(opp).to_degrees();
        let aligned = gap < 1e-5 && angle < 0.01;
        checks.insert(
            "position".into(),
            json!({"gap": {"value": mm_num(gap), "unit": "mm"}, "angle": format!("{}°", (angle * 100.0).round() / 100.0), "aligned": aligned}),
        );
        let compatible = reason.is_none();
        let mut notes: Vec<String> = Vec::new();
        if compatible && !aligned && !same_pair {
            notes.push(
                "Ports liegen nicht aufeinander: connector.connect legt den Weg dazwischen".into(),
            );
        }
        let mut next = Vec::new();
        if compatible && !same_pair {
            next.push("connector_connect");
        }
        if !d_ok {
            next.push("fitting_insert");
        }
        Ok(json!({
            "compatible": compatible,
            "joint": if compatible { json!(joint) } else { Value::Null },
            "parts": parts,
            "reason": reason.map(|(c, m)| json!({"code": c.code(), "message": m})),
            "connected": same_pair,
            "checks": checks,
            "notes": notes,
            "next": next,
        }))
    }
}

/// Planer für `connector.disconnect`.
#[derive(Debug, Default)]
pub struct ConnectorDisconnectPlanner;

impl ExternalPlanner for ConnectorDisconnectPlanner {
    fn prepare(
        &self,
        input: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: ConnectorDisconnect = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        port_only(&inp.a, "/a")?;
        port_only(&inp.b, "/b")?;
        Ok(Box::new(()))
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: ConnectorDisconnect = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        let scene = Scene::new(st, ctx.blobs);
        let a = scene.port(&inp.a, "/a")?;
        let b = scene.port(&inp.b, "/b")?;
        let rel = |x: &PortAt, y_owner: &EntityId, y_name: Option<&str>| {
            st.relations.values().find(|r| {
                r.rtype == "connects"
                    && ((r.from == x.owner
                        && r.from_part.as_deref() == Some(&x.name)
                        && r.to == *y_owner
                        && y_name.is_none_or(|n| r.to_part.as_deref() == Some(n)))
                        || (r.to == x.owner
                            && r.to_part.as_deref() == Some(&x.name)
                            && r.from == *y_owner
                            && y_name.is_none_or(|n| r.from_part.as_deref() == Some(n))))
            })
        };
        // 1. direkt verbunden
        if let Some(r) = rel(&a, &b.owner, Some(&b.name)) {
            return Ok(Planned {
                ops: vec![Op::Unrelate {
                    rel_id: r.id,
                    pre: r.hash(),
                }],
                result: json!({"disconnected": [inp.a, inp.b], "removed": [], "ports_open": [inp.a, inp.b]}),
                notes: vec![format!("Verbindung {} ↔ {} gelöst", inp.a, inp.b)],
                next: vec!["network_open_ends".into(), "connector_connect".into()],
                ..Default::default()
            });
        }
        // 2. über ein Zwischenstück (Nippel, Formstück) verbunden
        let mid = connected(st, &a).and_then(|(_, o, _)| {
            let e = st.entity(&o)?;
            let via_b = connected(st, &b).is_some_and(|(_, ob, _)| ob == o);
            (via_b && matches!(e.category.as_str(), "fitting" | "connector")).then_some(o)
        });
        let Some(m) = mid else {
            return Err(CommandError::validation(
                "/b",
                &format!("{} und {} sind nicht miteinander verbunden", inp.a, inp.b),
            )
            .suggest(
                "connector.list",
                json!({"refs": [label(st, &a.owner), label(st, &b.owner)]}),
            ));
        };
        let ml = label(st, &m);
        if inp.remove_fittings != Some(true) {
            return Err(CommandError::validation(
                "/remove_fittings",
                &format!(
                    "{} und {} hängen über {ml} zusammen; mit remove_fittings: true wird {ml} mit entfernt",
                    inp.a, inp.b
                ),
            )
            .hint("Oder nur eine Seite lösen: connector.disconnect mit dem Port von {ml}.")
            .suggest(
                "connector.disconnect",
                json!({"a": inp.a, "b": inp.b, "remove_fittings": true}),
            ));
        }
        let mut ops: Vec<Op> = st
            .relations
            .values()
            .filter(|r| r.from == m || r.to == m)
            .map(|r| Op::Unrelate {
                rel_id: r.id,
                pre: r.hash(),
            })
            .collect();
        let e = st
            .entity(&m)
            .ok_or_else(|| CommandError::internal("Zwischenstück fehlt"))?;
        // Nach dem Lösen aller Beziehungen ist der eingehende Index leer.
        ops.push(Op::Delete {
            id: m,
            pre: e.hash(),
            pre_in: Hash::of(&Value::Array(vec![])),
        });
        let others: Vec<String> = st
            .relations
            .values()
            .filter(|r| r.rtype == "connects" && (r.from == m || r.to == m))
            .filter_map(|r| {
                let (o, n) = if r.from == m {
                    (r.to, r.to_part.clone())
                } else {
                    (r.from, r.from_part.clone())
                };
                let s = format!("{}.{}", label(st, &o), n.unwrap_or_default());
                (s != inp.a && s != inp.b).then_some(s)
            })
            .collect();
        let mut notes = vec![format!("{ml} ({}) entfernt", e.category)];
        if !others.is_empty() {
            notes.push(format!(
                "{ml} war auch mit {} verbunden; diese Ports sind jetzt offen",
                others.join(", ")
            ));
        }
        let mut open = vec![inp.a.clone(), inp.b.clone()];
        open.extend(others);
        Ok(Planned {
            ops,
            result: json!({"disconnected": [inp.a, inp.b], "removed": [ml], "ports_open": open}),
            notes,
            next: vec!["network_open_ends".into(), "connector_connect".into()],
            ..Default::default()
        })
    }
}
