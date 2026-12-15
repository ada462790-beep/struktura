//! `network.rebuild_topology` (Paket 41): Verbindungen aus der Lage der Ports neu aufbauen.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{system?, remove_stale?}`.
//! Freie Ports, die am selben Punkt liegen, gegeneinander zeigen, gleichen Ø haben und direkt
//! steckbar sind (male an female, A13), werden verbunden. Verbindungen, deren Ports nicht mehr
//! zusammenliegen, werden gemeldet und mit `remove_stale: true` gelöst. Passt ein Paar nur mit
//! Formstück, steht es unter `skipped` mit Hinweis auf `fitting.auto_insert`.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{EntityId, State};

use crate::features::{P3, dot};
use crate::polyline::{len3, sub3};
use crate::scene::mm_num;

/// Gleiche Lage zweier Ports (m).
const SAME: f64 = 1e-5;

/// Netzgraph neu aufbauen (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "network.rebuild_topology", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["lueftung_planen", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkRebuildTopology {
    /// Teilsystem oder Anlage; ohne Angabe das ganze Modell.
    pub system: Option<String>,
    /// Verbindungen lösen, deren Ports nicht mehr zusammenliegen (Standard: nur melden).
    pub remove_stale: Option<bool>,
}

impl Execute for NetworkRebuildTopology {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "network.rebuild_topology läuft nur über die Sitzung",
        ))
    }
}

/// Planer ohne Vorbereitung.
#[derive(Debug, Default)]
pub struct RebuildTopologyPlanner;

impl ExternalPlanner for RebuildTopologyPlanner {
    fn prepare(
        &self,
        input: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: NetworkRebuildTopology = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(()))
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: NetworkRebuildTopology = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_rebuild(&inp, ctx)
    }
}

#[derive(Debug, Clone)]
struct P {
    owner: EntityId,
    label: String,
    name: String,
    pos: P3,
    normal: P3,
    d: f64,
    gender: String,
}

fn v3(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}

fn parent(st: &State, id: &EntityId) -> Option<EntityId> {
    st.relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == *id)
        .map(|r| r.to)
}

#[allow(clippy::too_many_lines)]
fn plan_rebuild(
    inp: &NetworkRebuildTopology,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let st = ctx.state;
    let sys = match &inp.system {
        Some(r) => {
            let id = stk_core::cmds::resolve(st, r, "/system")?;
            let cat = st
                .entity(&id)
                .map(|e| e.category.clone())
                .unwrap_or_default();
            if !matches!(cat.as_str(), "subsystem" | "system") {
                return Err(CommandError::validation(
                    "/system",
                    &format!("«{r}» ist kein Teilsystem und keine Anlage ({cat})"),
                )
                .suggest("model.query", json!({"where": "category == 'subsystem'"})));
            }
            Some(id)
        }
        None => None,
    };
    let mut ports: BTreeMap<(EntityId, String), P> = BTreeMap::new();
    for e in st.entities.values().filter(|e| e.ref_model.is_none()) {
        if let Some(s) = sys {
            let p = parent(st, &e.id);
            if p != Some(s) && p.and_then(|x| parent(st, &x)) != Some(s) {
                continue;
            }
        }
        let label = e
            .short_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| e.id.0.to_string());
        for p in e
            .components
            .get("placement")
            .and_then(|c| c.data["ports"].as_array().cloned())
            .unwrap_or_default()
        {
            let (Some(name), Some(pos), Some(normal)) =
                (p["name"].as_str(), v3(&p["position"]), v3(&p["normal"]))
            else {
                continue;
            };
            ports.insert(
                (e.id, name.to_string()),
                P {
                    owner: e.id,
                    label: label.clone(),
                    name: name.to_string(),
                    pos: [pos[0] / 1000.0, pos[1] / 1000.0, pos[2] / 1000.0],
                    normal,
                    d: p["d"].as_f64().unwrap_or(0.0) / 1000.0,
                    gender: p["gender"].as_str().unwrap_or_default().to_string(),
                },
            );
        }
    }
    let r = |p: &P| format!("{}.{}", p.label, p.name);
    let mut ops: Vec<Op> = Vec::new();
    let mut taken: BTreeSet<(EntityId, String)> = BTreeSet::new();
    let mut stale = Vec::new();
    let mut removed = Vec::new();
    let mut kept = 0usize;
    for rel in st.relations.values().filter(|x| x.rtype == "connects") {
        let ka = (rel.from, rel.from_part.clone().unwrap_or_default());
        let kb = (rel.to, rel.to_part.clone().unwrap_or_default());
        let (Some(a), Some(b)) = (ports.get(&ka), ports.get(&kb)) else {
            // ausserhalb des Umfangs: belegt lassen
            taken.insert(ka);
            taken.insert(kb);
            continue;
        };
        let gap = len3(sub3(a.pos, b.pos));
        let facing = dot(a.normal, b.normal) < -1.0 + 1e-6;
        if gap <= SAME && facing {
            kept += 1;
            taken.insert(ka);
            taken.insert(kb);
            continue;
        }
        let row = json!({"a": r(a), "b": r(b), "gap": mm_num(gap), "facing": facing});
        if inp.remove_stale == Some(true) {
            ops.push(Op::Unrelate {
                rel_id: rel.id,
                pre: rel.hash(),
            });
            removed.push(row);
        } else {
            taken.insert(ka);
            taken.insert(kb);
            stale.push(row);
        }
    }
    let free: Vec<&P> = ports
        .iter()
        .filter(|(k, _)| !taken.contains(*k))
        .map(|(_, p)| p)
        .collect();
    let mut added = Vec::new();
    let mut skipped = Vec::new();
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for i in 0..free.len() {
        if used.contains(&i) {
            continue;
        }
        for j in (i + 1)..free.len() {
            if used.contains(&j) {
                continue;
            }
            let (a, b) = (free[i], free[j]);
            if a.owner == b.owner || len3(sub3(a.pos, b.pos)) > SAME {
                continue;
            }
            let why = if dot(a.normal, b.normal) > -1.0 + 1e-6 {
                Some("zeigen nicht gegeneinander (Richtungswechsel braucht einen Bogen)")
            } else if (a.d - b.d).abs() > 1e-6 {
                Some("verschiedener Ø (braucht eine Reduktion)")
            } else if !matches!(
                (a.gender.as_str(), b.gender.as_str()),
                ("male", "female") | ("female", "male")
            ) {
                Some("nicht direkt steckbar (braucht Nippel oder Muffe, A13)")
            } else {
                None
            };
            used.insert(i);
            used.insert(j);
            if let Some(w) = why {
                skipped.push(json!({"a": r(a), "b": r(b), "reason": w}));
            } else {
                ops.push(Op::Relate {
                    rel_id: (ctx.new_id)(),
                    rtype: "connects".into(),
                    from: a.owner,
                    from_part: Some(a.name.clone()),
                    to: b.owner,
                    to_part: Some(b.name.clone()),
                    attrs: None,
                });
                added.push(json!({"a": r(a), "b": r(b)}));
            }
            break;
        }
    }
    let mut notes = vec![format!(
        "{} Verbindungen geprüft, {} neu, {} veraltet{}",
        kept + stale.len() + removed.len(),
        added.len(),
        stale.len() + removed.len(),
        if removed.is_empty() {
            String::new()
        } else {
            format!(" ({} gelöst)", removed.len())
        }
    )];
    if !skipped.is_empty() {
        notes.push(format!(
            "{} Paare nur mit Formstück verbindbar: fitting.auto_insert",
            skipped.len()
        ));
    }
    let mut next = vec!["network_describe".to_string()];
    if !skipped.is_empty() {
        next.insert(0, "fitting_auto_insert".into());
    }
    Ok(Planned {
        ops,
        result: json!({
            "added": added,
            "stale": stale,
            "removed": removed,
            "skipped": skipped,
            "kept": kept,
        }),
        notes,
        next,
        ..Default::default()
    })
}
