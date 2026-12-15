//! `network.describe` (Paket 40): Netz eines Teilsystems als Text – Baum von Teilstrecken vom
//! Gerät bzw. Anfang bis zu den Endpunkten, mit Längen, Ø und Volumenströmen.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{system, from?}`.
//! Eine Teilstrecke ist hier eine Folge von Elementen ohne Verzweigung; sie endet an einem
//! Abzweig, einem Endpunkt (Bauteil ohne weiteren Anschluss), einem offenen Ende oder einer
//! Endkappe. Volumenströme kommen aus `design.flow` der Bauteile und werden stromaufwärts summiert.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Entity, EntityId, Hash, Snapshot, State};

/// Netz als Text (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "network.describe", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["lueftung_rechnen", "lueftung_planen", "hlk", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkDescribe {
    /// Teilsystem (z. B. `SY-0001`) oder Anlage (`AN-0001`).
    pub system: String,
    /// Startelement; ohne Angabe das erste Gerät, sonst das erste Element mit offenem Ende.
    pub from: Option<String>,
}

impl Execute for NetworkDescribe {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "network.describe läuft nur über die Sitzung",
        ))
    }
}

/// Leser für `network.describe`.
#[derive(Debug, Default)]
pub struct DescribeReader;

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

fn parent(st: &State, id: &EntityId) -> Option<EntityId> {
    st.relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == *id)
        .map(|r| r.to)
}

/// Volumenstrom in m³/h aus `design.flow` («125 m3/h», «125 m³/h» oder Zahl = m³/h).
fn flow_of(e: &Entity) -> Option<f64> {
    let v = &e.components.get("design")?.data["flow"];
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let t = s.trim();
            let (num, unit) = t.split_once(' ').unwrap_or((t, "m3/h"));
            let x: f64 = num.replace('\'', "").parse().ok()?;
            match unit.trim() {
                "m3/h" | "m³/h" => Some(x),
                "l/s" => Some(x * 3.6),
                _ => None,
            }
        }
        _ => None,
    }
}

fn axis_len(e: &Entity) -> f64 {
    let pts: Vec<[f64; 3]> = e
        .components
        .get("placement")
        .and_then(|c| c.data["axis"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| {
            let a = p.as_array()?;
            Some([
                a.first()?.as_f64()?,
                a.get(1)?.as_f64()?,
                a.get(2)?.as_f64()?,
            ])
        })
        .collect();
    pts.windows(2)
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum()
}

fn port_count(e: &Entity) -> usize {
    e.components
        .get("placement")
        .and_then(|c| c.data["ports"].as_array().map(Vec::len))
        .unwrap_or(0)
}

struct Seg {
    elements: Vec<EntityId>,
    parent: Option<usize>,
    end: &'static str,
    children: Vec<usize>,
}

impl ExternalReader for DescribeReader {
    #[allow(clippy::too_many_lines)]
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        _: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: NetworkDescribe = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st: &State = &snap.state;
        let sys = stk_core::cmds::resolve(st, &inp.system, "/system")?;
        let cat = st
            .entity(&sys)
            .map(|e| e.category.clone())
            .unwrap_or_default();
        if !matches!(cat.as_str(), "subsystem" | "system") {
            return Err(CommandError::validation(
                "/system",
                &format!(
                    "«{}» ist kein Teilsystem und keine Anlage ({cat})",
                    inp.system
                ),
            )
            .suggest("model.query", json!({"where": "category == 'subsystem'"})));
        }
        // Knoten: Elemente mit Ports im Teilsystem bzw. in einem Teilsystem der Anlage.
        let nodes: BTreeSet<EntityId> = st
            .entities
            .values()
            .filter(|e| e.ref_model.is_none() && port_count(e) > 0)
            .filter(|e| {
                let p = parent(st, &e.id);
                p == Some(sys) || p.and_then(|x| parent(st, &x)) == Some(sys)
            })
            .map(|e| e.id)
            .collect();
        let mut adj: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
        let mut used_ports: BTreeMap<EntityId, usize> = BTreeMap::new();
        for r in st.relations.values().filter(|r| r.rtype == "connects") {
            *used_ports.entry(r.from).or_default() += 1;
            *used_ports.entry(r.to).or_default() += 1;
            if nodes.contains(&r.from) && nodes.contains(&r.to) {
                adj.entry(r.from).or_default().insert(r.to);
                adj.entry(r.to).or_default().insert(r.from);
            }
        }
        let ent = |id: &EntityId| st.entity(id);
        let lbl = |id: &EntityId| ent(id).map(label).unwrap_or_default();
        let open = |id: &EntityId| {
            ent(id)
                .map_or(0, port_count)
                .saturating_sub(used_ports.get(id).copied().unwrap_or(0))
        };
        // Wurzel
        let root = match &inp.from {
            Some(r) => {
                let id = stk_core::cmds::resolve(st, r, "/from")?;
                if !nodes.contains(&id) {
                    return Err(CommandError::validation(
                        "/from",
                        &format!("«{r}» gehört nicht zum Netz von {}", inp.system),
                    ));
                }
                Some(id)
            }
            None => {
                let by_label = |f: &dyn Fn(&EntityId) -> bool| {
                    nodes
                        .iter()
                        .filter(|id| f(id))
                        .min_by_key(|id| lbl(id))
                        .copied()
                };
                by_label(&|id| ent(id).is_some_and(|e| e.category == "equipment"))
                    .or_else(|| {
                        by_label(&|id| open(id) > 0 && adj.get(id).map_or(0, BTreeSet::len) <= 1)
                    })
                    .or_else(|| by_label(&|_| true))
            }
        };
        let Some(root) = root else {
            return Ok(
                json!({"system": inp.system, "root": null, "segments": [], "lines": ["Netz ist leer"],
                             "open_ends": 0, "unreached": [], "cycle": false, "total_flow": null}),
            );
        };

        // Teilstrecken per Tiefensuche
        let mut segs: Vec<Seg> = Vec::new();
        let mut seen: BTreeSet<EntityId> = BTreeSet::new();
        let mut cycle = false;
        let mut stack: Vec<(EntityId, Option<usize>)> = vec![(root, None)];
        while let Some((start, par)) = stack.pop() {
            if seen.contains(&start) {
                cycle = true;
                continue;
            }
            let ix = segs.len();
            segs.push(Seg {
                elements: Vec::new(),
                parent: par,
                end: "open",
                children: Vec::new(),
            });
            if let Some(p) = par {
                segs[p].children.push(ix);
            }
            let mut cur = start;
            loop {
                seen.insert(cur);
                segs[ix].elements.push(cur);
                let next: Vec<EntityId> = adj
                    .get(&cur)
                    .into_iter()
                    .flatten()
                    .filter(|n| !seen.contains(n))
                    .copied()
                    .collect();
                let back = adj
                    .get(&cur)
                    .into_iter()
                    .flatten()
                    .filter(|n| seen.contains(n))
                    .count();
                if back > 1 || (cur == root && back > 0) {
                    cycle = true;
                }
                match next.len() {
                    0 => {
                        let e = ent(&cur);
                        let kind = e
                            .and_then(|e| e.components.get("fitting"))
                            .and_then(|c| c.data["kind"].as_str())
                            .unwrap_or_default();
                        segs[ix].end = if kind == "end_cap" {
                            "cap"
                        } else if open(&cur) > 0 {
                            "open"
                        } else {
                            "terminal"
                        };
                        break;
                    }
                    1 if open(&cur) == 0 || cur == start => {
                        cur = next[0];
                    }
                    _ => {
                        segs[ix].end = "branch";
                        let mut nx = next;
                        nx.sort_by_key(|n| std::cmp::Reverse(lbl(n)));
                        for n in nx {
                            stack.push((n, Some(ix)));
                        }
                        break;
                    }
                }
            }
        }
        // Volumenströme stromaufwärts (Kinder haben höhere Indizes).
        let mut flow: Vec<Option<f64>> = segs
            .iter()
            .map(|s| {
                let v: Vec<f64> = s
                    .elements
                    .iter()
                    .filter_map(|id| ent(id).and_then(flow_of))
                    .collect();
                (!v.is_empty()).then(|| v.iter().sum())
            })
            .collect();
        for i in (0..segs.len()).rev() {
            if let Some(p) = segs[i].parent
                && let Some(f) = flow[i]
            {
                flow[p] = Some(flow[p].unwrap_or(0.0) + f);
            }
        }
        // Ausgabe
        let names: Vec<String> = (1..=segs.len()).map(|k| format!("TS-{k}")).collect();
        let mut out = Vec::new();
        for (i, s) in segs.iter().enumerate() {
            let len: f64 = s.elements.iter().filter_map(ent).map(axis_len).sum();
            let ds: BTreeSet<String> = s
                .elements
                .iter()
                .filter_map(ent)
                .filter(|e| e.category == "duct")
                .filter_map(|e| {
                    e.components
                        .get("catalog_item")
                        .and_then(|c| c.data["size"].as_str().map(str::to_string))
                })
                .collect();
            let ends: Vec<String> = s
                .elements
                .iter()
                .filter_map(ent)
                .filter(|e| e.category != "duct" && e.category != "fitting")
                .map(label)
                .collect();
            out.push(json!({
                "id": names[i],
                "parent": s.parent.map(|p| names[p].clone()),
                "elements": s.elements.iter().map(&lbl).collect::<Vec<_>>(),
                "length": (len * 100.0).round() / 100.0,
                "sizes": ds,
                "parts": ends,
                "flow": flow[i],
                "end": s.end,
                "children": s.children.iter().map(|c| names[*c].clone()).collect::<Vec<_>>(),
            }));
        }
        let mut lines = vec![format!(
            "{} ab {}: {} Teilstrecken, {} Elemente",
            inp.system,
            lbl(&root),
            segs.len(),
            seen.len()
        )];
        fn walk(i: usize, depth: usize, segs: &[Seg], out: &[Value], lines: &mut Vec<String>) {
            let s = &out[i];
            let end = match s["end"].as_str().unwrap_or_default() {
                "branch" => "→ Abzweig",
                "terminal" => "→ Endpunkt",
                "cap" => "→ Endkappe",
                _ => "→ offen",
            };
            let els: Vec<&str> = s["elements"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let sizes: Vec<&str> = s["sizes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            lines.push(format!(
                "{}{} {} · Ø {} · {:.2} m · {} {end}",
                "  ".repeat(depth),
                s["id"].as_str().unwrap_or_default(),
                els.join(", "),
                if sizes.is_empty() {
                    "–".into()
                } else {
                    sizes.join("/")
                },
                s["length"].as_f64().unwrap_or(0.0) / 1000.0,
                s["flow"]
                    .as_f64()
                    .map_or_else(|| "– m³/h".to_string(), |f| format!("{f} m³/h")),
            ));
            for c in &segs[i].children {
                walk(*c, depth + 1, segs, out, lines);
            }
        }
        walk(0, 0, &segs, &out, &mut lines);
        let unreached: Vec<String> = nodes
            .iter()
            .filter(|n| !seen.contains(n))
            .map(&lbl)
            .collect();
        if !unreached.is_empty() {
            lines.push(format!(
                "Nicht erreicht (getrennte Teile): {}",
                unreached.join(", ")
            ));
        }
        let open_ends: usize = nodes.iter().map(&open).sum();
        Ok(json!({
            "system": inp.system,
            "root": lbl(&root),
            "segments": out,
            "lines": lines,
            "open_ends": open_ends,
            "unreached": unreached,
            "cycle": cycle,
            "total_flow": flow[0],
        }))
    }
}
