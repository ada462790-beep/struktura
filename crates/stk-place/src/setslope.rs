//! `pipe.set_slope` (Paket 51): Gefälle eines bestehenden Rohrzugs setzen.
//!
//! Felder von Claude im Auftrag «alles selber» festgelegt (15.12.2026): `{element, slope}` mit
//! `SlopeSpec` aus C §6.0. Der Zug ist die Kette aus geraden Rohren, Bögen und Nippeln, die über
//! `connects` an `element` hängt. Die Höhe am Bezugspunkt bleibt; die übrigen Ecken fallen bzw.
//! steigen mit der waagrechten Lauflänge. Die Elemente behalten ID und Kurz-ID; Ports, Achsen und
//! Bogenlagen rechnet dieselbe Kette wie `pipe.create_polyline` neu.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, EntityId, ShortId, State};

use crate::features::P3;
use crate::polyline::{ChainIn, Vertex, build_chain, len_json, load_kit_cat, slope_ratio, sub3};
use crate::scene::kote;

/// Gefälle eines Rohrzugs setzen (Felder: Claude, Auftrag «alles selber», 15.12.2026).
#[command(name = "pipe.set_slope", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren", "hlk"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeSetSlope {
    pub element: String,
    pub slope: Value,
}

impl JsonSchema for PipeSetSlope {
    fn schema_name() -> Cow<'static, str> {
        "PipeSetSlope".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["element", "slope"],
            "properties": {
                "element": {"$ref": "struktura://schema/place/v1#/$defs/Ref",
                            "description": "ein Rohr oder Formstück des Zugs, z. B. 'EL-0001'"},
                "slope":   {"$ref": "struktura://schema/place/v1#/$defs/SlopeSpec"}
            }
        })
    }
}

impl Execute for PipeSetSlope {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "pipe.set_slope läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

struct Prep {
    library: Option<std::path::PathBuf>,
}

/// Planer: Bibliothekspfad im Vorbereiten, Zug und Kette in `plan`.
#[derive(Debug, Default)]
pub struct PipeSetSlopePlanner;

impl ExternalPlanner for PipeSetSlopePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: PipeSetSlope = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(Prep {
            library: services.library.clone(),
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
            .map_err(|_| CommandError::internal("pipe.set_slope: falsche Vorbereitung"))?;
        let inp: PipeSetSlope = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_slope(&inp, prep.library.as_deref(), ctx)
    }
}

fn label(st: &State, id: &EntityId) -> String {
    st.entity(id)
        .and_then(|e| e.short_id)
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// Gehört zum Zug: gerades Rohr oder Bogen/Nippel.
fn in_run(st: &State, id: &EntityId) -> bool {
    st.entity(id).is_some_and(|e| match e.category.as_str() {
        "pipe" => true,
        "fitting" => e
            .components
            .get("fitting")
            .and_then(|c| c.data["kind"].as_str())
            .is_some_and(|k| k == "bend" || k == "nipple"),
        _ => false,
    })
}

fn p3mm(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()? / 1000.0,
        a.get(1)?.as_f64()? / 1000.0,
        a.get(2)?.as_f64()? / 1000.0,
    ])
}

fn port_pos(st: &State, id: &EntityId, name: &str) -> Option<P3> {
    st.entity(id)?.components.get("placement")?.data["ports"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p3mm(&p["position"]))
}

/// Interne Verbindung: (eigener Port, Nachbar, Port des Nachbarn).
type Link = (String, EntityId, String);

#[allow(clippy::too_many_lines)]
fn plan_slope(
    inp: &PipeSetSlope,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let st = ctx.state;
    let start = stk_core::cmds::resolve(st, &inp.element, "/element")?;
    if !in_run(st, &start) {
        let cat = st
            .entity(&start)
            .map(|e| e.category.clone())
            .unwrap_or_default();
        return Err(CommandError::validation(
            "/element",
            &format!(
                "«{}» ist kein Rohr und kein Rohrformstück (Kategorie {cat})",
                inp.element
            ),
        ));
    }
    let (ratio, text) = slope_ratio(inp.slope.get("value").unwrap_or(&Value::Null))?;

    // Zug sammeln
    let mut members: BTreeSet<EntityId> = BTreeSet::new();
    let mut todo = vec![start];
    while let Some(id) = todo.pop() {
        if !members.insert(id) {
            continue;
        }
        for r in st.relations.values().filter(|r| r.rtype == "connects") {
            let other = if r.from == id {
                r.to
            } else if r.to == id {
                r.from
            } else {
                continue;
            };
            if in_run(st, &other) && !members.contains(&other) {
                todo.push(other);
            }
        }
    }
    let mut links: BTreeMap<EntityId, Vec<Link>> = BTreeMap::new();
    let mut outside: Vec<(EntityId, String, EntityId, String)> = Vec::new();
    for r in st.relations.values().filter(|r| r.rtype == "connects") {
        let fp = r.from_part.clone().unwrap_or_default();
        let tp = r.to_part.clone().unwrap_or_default();
        match (members.contains(&r.from), members.contains(&r.to)) {
            (true, true) => {
                links
                    .entry(r.from)
                    .or_default()
                    .push((fp.clone(), r.to, tp.clone()));
                links.entry(r.to).or_default().push((tp, r.from, fp));
            }
            (true, false) => outside.push((r.from, fp, r.to, tp)),
            (false, true) => outside.push((r.to, tp, r.from, fp)),
            _ => {}
        }
    }
    let mixed = || {
        CommandError::validation(
            "/element",
            "Zug ist keine einfache Kette gleicher Richtung (Abzweig oder gedrehtes Element); pipe.set_slope wirkt vorerst nur auf Züge aus einem pipe.create_polyline",
        )
    };
    // Anfang: Element, dessen port[a] im Zug frei ist.
    let first = members
        .iter()
        .find(|id| {
            !links
                .get(id)
                .is_some_and(|l| l.iter().any(|(p, _, _)| p == "port[a]"))
        })
        .copied()
        .ok_or_else(mixed)?;
    let mut order = vec![first];
    let mut cur = first;
    loop {
        let next = links
            .get(&cur)
            .and_then(|l| l.iter().find(|(p, _, _)| p == "port[b]"))
            .cloned();
        let Some((_, n, np)) = next else { break };
        if np != "port[a]" || order.contains(&n) {
            return Err(mixed());
        }
        order.push(n);
        cur = n;
    }
    if order.len() != members.len() {
        return Err(mixed());
    }
    let cat = |id: &EntityId| {
        st.entity(id)
            .map(|e| e.category.clone())
            .unwrap_or_default()
    };
    let last = *order.last().unwrap_or(&first);
    if cat(&first) != "pipe" || cat(&last) != "pipe" {
        return Err(CommandError::validation(
            "/element",
            "Zug beginnt oder endet an einem Formstück; zuerst ein Rohr anschliessen",
        ));
    }

    // Ecken (m) aus Achsen, Bogenscheiteln und Nippeln
    let mut verts: Vec<P3> = Vec::new();
    let mut prev_pipe = false;
    for (k, id) in order.iter().enumerate() {
        let e = st
            .entity(id)
            .ok_or_else(|| CommandError::internal("Element fehlt"))?;
        let pd = &e.components["placement"].data;
        if e.category == "pipe" {
            let axis = pd["axis"].as_array().cloned().unwrap_or_default();
            let (Some(a), Some(b)) = (axis.first().and_then(p3mm), axis.get(1).and_then(p3mm))
            else {
                return Err(CommandError::internal("Rohr ohne Achse"));
            };
            if k == 0 || prev_pipe {
                verts.push(a);
            }
            if k == order.len() - 1 {
                verts.push(b);
            }
            prev_pipe = true;
        } else {
            let v = match pd.get("vertex").and_then(p3mm) {
                Some(v) => v,
                None => {
                    let (Some(a), Some(b)) =
                        (port_pos(st, id, "port[a]"), port_pos(st, id, "port[b]"))
                    else {
                        return Err(CommandError::internal("Nippel ohne Ports"));
                    };
                    [
                        (a[0] + b[0]) / 2.0,
                        (a[1] + b[1]) / 2.0,
                        (a[2] + b[2]) / 2.0,
                    ]
                }
            };
            verts.push(v);
            prev_pipe = false;
        }
    }
    let n = verts.len();

    // Bezugspunkt und Richtung
    let anchor = match inp.slope.get("anchor") {
        None => 0,
        Some(Value::String(a)) if a == "start" => 0,
        Some(Value::String(a)) if a == "end" => n - 1,
        Some(a) => {
            let r = a
                .as_str()
                .or_else(|| a.get("connector").and_then(Value::as_str))
                .unwrap_or_default();
            let (el, port) = r.split_once('.').unwrap_or((r, ""));
            let id = stk_core::cmds::resolve(st, el, "/slope/anchor")?;
            if id == first && port == "port[a]" {
                0
            } else if id == last && port == "port[b]" {
                n - 1
            } else {
                return Err(CommandError::validation(
                    "/slope/anchor",
                    &format!(
                        "{r} ist weder Anfang ({}.port[a]) noch Ende ({}.port[b]) des Zugs",
                        label(st, &first),
                        label(st, &last)
                    ),
                ));
            }
        }
    };
    let dir = inp
        .slope
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("to_end");
    let sign = match dir {
        "to_end" | "flow" => -1.0,
        "to_start" => 1.0,
        "to_drain_point" => {
            return Err(CommandError::new(
                ErrorCode::E_ENUM,
                "Richtung «to_drain_point» braucht Entleerungspunkte; die gibt es noch nicht",
            )
            .field("/slope/direction")
            .hint("to_end, to_start oder flow angeben"));
        }
        o => {
            return Err(CommandError::new(
                ErrorCode::E_ENUM,
                format!("Richtung «{o}» gibt es nicht"),
            )
            .field("/slope/direction"));
        }
    };

    // Verbindungen nach aussen: nur am Bezugspunkt erlaubt (dort bleibt die Lage).
    let anchor_port = if anchor == 0 {
        (first, "port[a]")
    } else {
        (last, "port[b]")
    };
    let mut notes: Vec<String> = Vec::new();
    for (m, mp, o, op) in &outside {
        if *m == anchor_port.0 && mp == anchor_port.1 {
            notes.push(format!(
                "Anschluss {}.{mp} → {}.{op} bleibt in Lage; Richtung neigt sich um {:.2}°",
                label(st, m),
                label(st, o),
                ratio.atan().to_degrees()
            ));
            continue;
        }
        let a = format!("{}.{mp}", label(st, m));
        let b = format!("{}.{op}", label(st, o));
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!("{a} ist mit {b} verbunden und würde sich mit dem Gefälle verschieben"),
        )
        .field("/element")
        .hint("Bezugspunkt (anchor) an diesen Anschluss legen oder die Verbindung zuerst lösen.")
        .suggest("connector.disconnect", json!({"a": a, "b": b})));
    }

    // Neue Höhen
    let mut run = vec![0.0; n];
    for i in 1..n {
        let d = sub3(verts[i], verts[i - 1]);
        run[i] = run[i - 1] + (d[0] * d[0] + d[1] * d[1]).sqrt();
    }
    let z0 = verts[anchor][2];
    let new_verts: Vec<Vertex> = verts
        .iter()
        .enumerate()
        .map(|(i, p)| Vertex {
            p: [p[0], p[1], z0 + sign * ratio * (run[i] - run[anchor])],
            port: None,
        })
        .collect();

    // Kette neu rechnen, mit den alten Kurz-IDs in derselben Reihenfolge.
    let fe = st
        .entity(&first)
        .ok_or_else(|| CommandError::internal("Rohr fehlt"))?;
    let item = fe
        .components
        .get("catalog_item")
        .map(|c| c.data.clone())
        .unwrap_or_default();
    let kit = load_kit_cat(
        item["type"].as_str().unwrap_or_default(),
        &item["size"],
        library,
        "pipe",
    )?;
    let sys = st
        .relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == first)
        .map(|r| r.to)
        .ok_or_else(|| CommandError::validation("/element", "Rohr gehört zu keinem Teilsystem"))?;
    let old_run = fe
        .components
        .get("run")
        .map(|c| c.data.clone())
        .unwrap_or(json!({}));
    let mut run_data = old_run.clone();
    run_data["slope"] = inp.slope.clone();
    let insulation = old_run.get("insulation").cloned().unwrap_or(Value::Null);
    let pipes: Vec<EntityId> = order
        .iter()
        .copied()
        .filter(|id| cat(id) == "pipe")
        .collect();
    let fits: Vec<EntityId> = order
        .iter()
        .copied()
        .filter(|id| cat(id) != "pipe")
        .collect();
    let shorts: Vec<ShortId> = pipes
        .iter()
        .chain(&fits)
        .filter_map(|id| st.entity(id).and_then(|e| e.short_id))
        .collect();
    let by_short: BTreeMap<ShortId, EntityId> = pipes
        .iter()
        .chain(&fits)
        .filter_map(|id| st.entity(id).and_then(|e| e.short_id).map(|s| (s, *id)))
        .collect();
    let mut queue = shorts.into_iter();
    let mut new_short = |_: &str| -> Result<ShortId, CommandError> {
        queue.next().ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                "Mit dem Gefälle braucht der Zug andere Formstücke; Zug mit pipe.create_polyline neu anlegen",
            )
        })
    };
    let chain = {
        let mut sub = PlanCtx {
            state: st,
            new_id: &mut *ctx.new_id,
            new_short: &mut new_short,
            blobs: ctx.blobs,
        };
        build_chain(
            &ChainIn {
                state: st,
                kit: &kit,
                verts: &new_verts,
                sys,
                run_data,
                insulation,
                mode: "auto",
                connectors: "auto",
                reuse_first: None,
                field: "/element",
            },
            &mut sub,
        )?
    };

    // Neu erzeugte Elemente → Änderungen an den alten
    let mut ops: Vec<Op> = Vec::new();
    let mut seen = 0usize;
    for op in &chain.ops {
        let Op::Create {
            short_id: Some(sid),
            category,
            components,
            ..
        } = op
        else {
            continue;
        };
        seen += 1;
        let old_id = by_short
            .get(sid)
            .copied()
            .ok_or_else(|| CommandError::internal("Kurz-ID ohne Element"))?;
        let old = st
            .entity(&old_id)
            .ok_or_else(|| CommandError::internal("Element fehlt"))?;
        let changed_part = old.category != *category
            || old.components.get("catalog_item").map(|c| &c.data)
                != components.get("catalog_item").map(|c| &c.data)
            || old.components.get("fitting").map(|c| &c.data["kind"])
                != components.get("fitting").map(|c| &c.data["kind"]);
        if changed_part {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!("Mit dem Gefälle braucht {sid} ein anderes Teil; Zug mit pipe.create_polyline neu anlegen"),
            )
            .field("/slope/value"));
        }
        for key in ["placement", "fitting", "run"] {
            let (Some(oc), Some(nc)) = (old.components.get(key), components.get(key)) else {
                continue;
            };
            if oc.data == nc.data {
                continue;
            }
            let patch = nc.data.clone();
            let post = Component::new(oc.v, stk_core::ops::merge_patch(&oc.data, &patch)).hash(key);
            let pre = oc.hash(key);
            if pre != post {
                ops.push(Op::Set {
                    id: old_id,
                    key: key.into(),
                    patch,
                    pre,
                    post,
                });
            }
        }
    }
    if seen != members.len() {
        return Err(CommandError::new(
            ErrorCode::E_DOES_NOT_FIT,
            "Mit dem Gefälle braucht der Zug andere Formstücke; Zug mit pipe.create_polyline neu anlegen",
        )
        .field("/slope/value"));
    }

    let drop = ratio * run[n - 1];
    notes.push(format!(
        "Gefälle {text} {} ab {} (Bezugspunkt {})",
        if sign < 0.0 {
            "fallend zum Ende"
        } else {
            "steigend zum Ende"
        },
        kote(z0),
        if anchor == 0 { "Anfang" } else { "Ende" }
    ));
    notes.push(
        "Mindestgefälle nicht geprüft: Regelsatz (slope_rules, W_SLOPE_BELOW_MIN) fehlt noch"
            .into(),
    );
    notes.push("Kollisionen der neuen Lage mit check.run prüfen".into());
    let elements: Vec<String> = order.iter().map(|id| label(st, id)).collect();
    // Koten ab FBOK des Geschosses (wie die übrigen Platzierbefehle).
    let base = crate::scene::Scene::new(st, ctx.blobs)
        .level_base(z0)
        .map_or(0.0, |(_, z)| z);
    let heights: Vec<Value> = new_verts
        .iter()
        .map(|v| json!({"axis": len_json(v.p[2] - base)}))
        .collect();
    Ok(Planned {
        ops,
        result: json!({
            "elements": elements,
            "slope": {"value": text, "ratio": ratio, "anchor": if anchor == 0 { "start" } else { "end" },
                      "direction": dir, "drop": len_json(drop)},
            "vertices": heights,
            "lengths": chain.lengths,
        }),
        notes,
        next: vec!["check_run".into(), "network_open_ends".into()],
        ..Default::default()
    })
}
