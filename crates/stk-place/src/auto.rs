//! `fitting.auto_insert` (Paket 33): offene Ports, die am selben Punkt liegen, verbinden und die
//! fehlenden Formstücke setzen (Nippel, Bogen, Reduktion) nach A13.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{system?, elements?, fittings?}`.
//! Umfang Paket 33: runde Kanäle; gekürzt werden nur gerade Kanäle.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, EntityId, State};

use crate::features::{P3, dot};
use crate::place::subsystem_of;
use crate::polyline::{Kit, add3, len3, load_kit_for, mul3, q3, qn, sub3, unit3};
use crate::resize::find_reducer;
use crate::scene::{PortAt, Scene, mm_num};

/// Gleiche Lage zweier Ports (m).
const SAME: f64 = 1e-5;

/// Fehlende Formstücke automatisch setzen (Felder freigegeben 15.12.2026).
#[command(name = "fitting.auto_insert", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FittingAutoInsert {
    pub system: Option<String>,
    pub elements: Option<Vec<String>>,
    pub fittings: Option<Value>,
}

impl JsonSchema for FittingAutoInsert {
    fn schema_name() -> Cow<'static, str> {
        "FittingAutoInsert".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false,
            "properties": {
                "system":   {"$ref": "struktura://schema/place/v1#/$defs/Ref",
                             "description": "Teilsystem oder Anlage; ohne system und elements: das ganze Modell"},
                "elements": {"type": "array", "minItems": 1, "items": {"$ref": "struktura://schema/place/v1#/$defs/Ref"}},
                "fittings": {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for FittingAutoInsert {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "fitting.auto_insert läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Bibliothekspfad im Vorbereiten.
#[derive(Debug, Default)]
pub struct AutoInsertPlanner;

impl ExternalPlanner for AutoInsertPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: FittingAutoInsert = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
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
            .map_err(|_| CommandError::internal("fitting.auto_insert: falsche Vorbereitung"))?;
        let inp: FittingAutoInsert = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_auto(&inp, library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

fn label(st: &State, id: &EntityId) -> String {
    st.entity(id)
        .and_then(|e| e.short_id)
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// Gerader Kanal: Kit und aktuelle Enden (a, b), ggf. schon gekürzt.
struct Duct {
    kit: Kit,
    ends: [P3; 2],
    orig: [P3; 2],
}

fn port_ix(name: &str) -> Option<usize> {
    match name {
        "port[a]" => Some(0),
        "port[b]" => Some(1),
        _ => None,
    }
}

#[allow(clippy::too_many_lines)]
fn plan_auto(
    inp: &FittingAutoInsert,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let st = ctx.state;
    let pol = inp.fittings.clone().unwrap_or(json!({}));
    let mode = pol["mode"].as_str().unwrap_or("auto");
    let connectors = pol["connectors"].as_str().unwrap_or("auto");
    let prefer: Vec<String> = pol["prefer_types"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    // Umfang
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
                ));
            }
            Some(id)
        }
        None => None,
    };
    let only: Option<Vec<EntityId>> = match &inp.elements {
        Some(v) => Some(
            v.iter()
                .enumerate()
                .map(|(i, r)| stk_core::cmds::resolve(st, r, &format!("/elements/{i}")))
                .collect::<Result<_, _>>()?,
        ),
        None => None,
    };
    let in_scope = |id: &EntityId| {
        if let Some(o) = &only
            && !o.contains(id)
        {
            return false;
        }
        if let Some(s) = sys {
            let my = subsystem_of(st, id);
            let plant = my.and_then(|x| subsystem_of(st, &x));
            return my == Some(s) || plant == Some(s);
        }
        true
    };
    // offene Ports
    let mut open: Vec<PortAt> = Vec::new();
    for e in st.entities.values().filter(|e| e.ref_model.is_none()) {
        if !in_scope(&e.id) {
            continue;
        }
        let Some(lbl) = e.short_id.map(|s| s.to_string()) else {
            continue;
        };
        for p in e
            .components
            .get("placement")
            .and_then(|c| c.data["ports"].as_array().cloned())
            .unwrap_or_default()
        {
            let name = p["name"].as_str().unwrap_or_default();
            let pa = scene.port(&format!("{lbl}.{name}"), "/elements")?;
            if !scene.port_taken(&pa) {
                open.push(pa);
            }
        }
    }
    open.sort_by(|a, b| (label(st, &a.owner), &a.name).cmp(&(label(st, &b.owner), &b.name)));

    // Paare am selben Punkt
    let mut used = vec![false; open.len()];
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for i in 0..open.len() {
        if used[i] {
            continue;
        }
        for j in i + 1..open.len() {
            if used[j] || open[j].owner == open[i].owner {
                continue;
            }
            if len3(sub3(open[i].position, open[j].position)) < SAME {
                used[i] = true;
                used[j] = true;
                pairs.push((i, j));
                break;
            }
        }
    }

    let mut ducts: BTreeMap<EntityId, Duct> = BTreeMap::new();
    let duct_of =
        |id: &EntityId, ducts: &mut BTreeMap<EntityId, Duct>| -> Result<bool, CommandError> {
            if ducts.contains_key(id) {
                return Ok(true);
            }
            let Some(e) = st.entity(id) else {
                return Ok(false);
            };
            let axis = e
                .components
                .get("placement")
                .and_then(|c| c.data["axis"].as_array().cloned())
                .unwrap_or_default();
            if e.category != "duct" || axis.len() != 2 {
                return Ok(false);
            }
            let ci = &e.components["catalog_item"].data;
            let kit = load_kit_for(
                ci["type"].as_str().unwrap_or_default(),
                &ci["size"],
                library,
            )?;
            let v = |x: &Value| -> P3 {
                [
                    x[0].as_f64().unwrap_or(0.0) / 1000.0,
                    x[1].as_f64().unwrap_or(0.0) / 1000.0,
                    x[2].as_f64().unwrap_or(0.0) / 1000.0,
                ]
            };
            let ends = [v(&axis[0]), v(&axis[1])];
            ducts.insert(
                *id,
                Duct {
                    kit,
                    ends,
                    orig: ends,
                },
            );
            Ok(true)
        };
    // Kanalende um `l` zurücknehmen; false, wenn zu kurz.
    let shorten = |d: &mut Duct, ix: usize, l: f64| -> bool {
        let other = d.ends[1 - ix];
        let dir = unit3(sub3(d.ends[ix], other));
        let np = sub3(d.ends[ix], mul3(dir, l));
        if dot(sub3(np, other), dir) < 0.001 {
            return false;
        }
        d.ends[ix] = np;
        true
    };

    let mut ops: Vec<Op> = Vec::new();
    let mut connected = Vec::new();
    let mut fittings_out = Vec::new();
    let mut skipped = Vec::new();
    let mut relates: Vec<(EntityId, String, EntityId, String)> = Vec::new();
    let mut untrusted = false;
    let pn = |p: &PortAt| format!("{}.{}", p.owner_label, p.name);
    for (i, j) in pairs {
        let (p, q) = (&open[i], &open[j]);
        let pair = json!([pn(p), pn(q)]);
        let turn = libm::acos((-dot(p.normal, q.normal)).clamp(-1.0, 1.0)).to_degrees();
        let same_d = (p.d - q.d).abs() < 1e-6;
        let mates = matches!(
            (p.gender.as_str(), q.gender.as_str()),
            ("male", "female") | ("female", "male")
        );
        // A) direkt stecken
        if same_d && mates && turn < 0.01 {
            relates.push((p.owner, p.name.clone(), q.owner, q.name.clone()));
            connected.push(pair);
            continue;
        }
        if mode == "none" {
            skipped.push(json!({"ports": pair, "reason": "Formstück nötig, fittings.mode none"}));
            continue;
        }
        let sys_of = subsystem_of(st, &p.owner).or_else(|| subsystem_of(st, &q.owner));
        // Formstück anlegen: (Art, Typ, Grösse, Artikel, Parameter, Placement-Ports, Generator, extra)
        let mut create = |kind: &str,
                          type_ref: &str,
                          size: &str,
                          article: &Option<String>,
                          params: Value,
                          ports: Vec<Value>,
                          generator: &str,
                          extra: Value,
                          driven: String,
                          ops: &mut Vec<Op>|
         -> Result<(EntityId, String), CommandError> {
            let id = (ctx.new_id)();
            let sid = (ctx.new_short)("EL")?;
            let mut comps = BTreeMap::new();
            comps.insert(
                "catalog_item".into(),
                Component::new(
                    1,
                    json!({"type": type_ref, "size": size, "article": article}),
                ),
            );
            comps.insert(
                "fitting".into(),
                Component::new(
                    1,
                    json!({"kind": kind, "params": params, "source": {"driven_by": driven}}),
                ),
            );
            let mut pl = json!({"generator": generator, "ports": ports});
            if let (Value::Object(m), Value::Object(x)) = (&mut pl, extra) {
                m.extend(x);
            }
            comps.insert("placement".into(), Component::new(1, pl));
            ops.push(Op::Create {
                id,
                short_id: Some(sid),
                category: if kind == "nipple" {
                    "connector".into()
                } else {
                    "fitting".into()
                },
                name: None,
                components: comps,
                ref_model: None,
            });
            if let Some(s) = sys_of {
                ops.push(Op::Relate {
                    rel_id: (ctx.new_id)(),
                    rtype: "part_of".into(),
                    from: id,
                    from_part: None,
                    to: s,
                    to_part: None,
                    attrs: None,
                });
            }
            Ok((id, sid.to_string()))
        };
        let pj = |name: &str, pos: P3, nrm: P3, d: f64, gender: &str, ins: f64| {
            json!({"name": name, "position": q3(pos), "normal": qn(nrm), "d": mm_num(d), "shape": "round",
                   "joint": "push", "gender": gender, "insertion": mm_num(ins)})
        };
        let (Some(ip), Some(iq)) = (port_ix(&p.name), port_ix(&q.name)) else {
            skipped.push(
                json!({"ports": pair, "reason": "nur Kanalenden port[a]/port[b] werden ergänzt"}),
            );
            continue;
        };
        let p_duct = duct_of(&p.owner, &mut ducts)?;
        let q_duct = duct_of(&q.owner, &mut ducts)?;
        // B) Nippel: gleiche Achse, female/female
        if same_d && turn < 0.01 && p.gender == "female" && q.gender == "female" {
            if connectors == "none" {
                skipped.push(
                    json!({"ports": pair, "reason": "Nippel nötig, fittings.connectors none"}),
                );
                continue;
            }
            let Some((dk, di, other)) = [(q, iq, p), (p, ip, q)]
                .into_iter()
                .find(|(x, _, _)| ducts.contains_key(&x.owner))
                .map(|(x, ix, o)| (x.owner, ix, o))
            else {
                skipped.push(json!({"ports": pair, "reason": "kein gerader Kanal zum Kürzen"}));
                continue;
            };
            let Some(nk) = ducts[&dk].kit.nipple.clone() else {
                skipped.push(json!({"ports": pair, "reason": "Kanaltyp ohne system.nipple"}));
                continue;
            };
            let size = ducts[&dk].kit.size.clone();
            let d = ducts.get_mut(&dk).expect("Kanal");
            if !shorten(d, di, nk.l) {
                skipped.push(json!({"ports": pair, "reason": "Kanal zu kurz für den Nippel"}));
                continue;
            }
            let pe = d.ends[di];
            untrusted |= d.kit.untrusted;
            let u = unit3(sub3(other.position, pe));
            let (nid, nsid) = create(
                "nipple",
                &nk.type_ref,
                &size,
                &nk.article,
                json!({"length": mm_num(nk.l)}),
                vec![
                    pj("port[a]", pe, mul3(u, -1.0), p.d, "male", nk.insertion),
                    pj("port[b]", other.position, u, p.d, "male", nk.insertion),
                ],
                "gen:verbinder.nippel",
                json!({}),
                pn(other),
                &mut ops,
            )?;
            let dname = if di == 0 { "port[a]" } else { "port[b]" };
            relates.push((dk, dname.into(), nid, "port[a]".into()));
            relates.push((other.owner, other.name.clone(), nid, "port[b]".into()));
            fittings_out.push(json!({"id": nsid, "kind": "nipple", "type": nk.type_ref, "size": size, "between": pair, "auto": true}));
            continue;
        }
        // C) Bogen: Knick zwischen zwei Kanälen gleicher Grösse
        if same_d && turn >= 0.01 && p_duct && q_duct {
            let Some(bk) = ducts[&p.owner].kit.bend.clone() else {
                skipped.push(json!({"ports": pair, "reason": "Kanaltyp ohne system.bend"}));
                continue;
            };
            // Richtungsänderung des Flusses = Abweichung der Normalen von gegenläufig
            let defl = turn;
            let Some(a) = bk.angles.iter().copied().find(|x| (x - defl).abs() <= 0.01) else {
                skipped.push(json!({"ports": pair, "reason": format!("Kein Bogen {}° in der Winkelreihe von {}", (defl * 100.0).round() / 100.0, bk.type_ref)}));
                continue;
            };
            let t = bk.r * libm::tan(a.to_radians() / 2.0) + bk.insertion;
            let vertex = p.position;
            let ok_p = shorten(ducts.get_mut(&p.owner).expect("Kanal"), ip, t);
            let ok_q = ok_p && shorten(ducts.get_mut(&q.owner).expect("Kanal"), iq, t);
            if !ok_q {
                if ok_p {
                    // zurücksetzen
                    let d = ducts.get_mut(&p.owner).expect("Kanal");
                    d.ends[ip] = add3(d.ends[ip], mul3(unit3(p.normal), t));
                }
                skipped.push(json!({"ports": pair, "reason": "Kanal zu kurz für den Bogen"}));
                continue;
            }
            let pa = ducts[&p.owner].ends[ip];
            let pb = ducts[&q.owner].ends[iq];
            let size = ducts[&p.owner].kit.size.clone();
            untrusted |= ducts[&p.owner].kit.untrusted;
            let (bid, bsid) = create(
                "bend",
                &bk.type_ref,
                &size,
                &bk.article,
                json!({"angle": a, "radius": mm_num(bk.r)}),
                vec![
                    pj(
                        "port[a]",
                        pa,
                        unit3(sub3(pa, vertex)),
                        p.d,
                        "male",
                        bk.insertion,
                    ),
                    pj(
                        "port[b]",
                        pb,
                        unit3(sub3(pb, vertex)),
                        p.d,
                        "male",
                        bk.insertion,
                    ),
                ],
                "gen:bogen_rund",
                json!({"vertex": q3(vertex)}),
                pn(p),
                &mut ops,
            )?;
            relates.push((p.owner, p.name.clone(), bid, "port[a]".into()));
            relates.push((q.owner, q.name.clone(), bid, "port[b]".into()));
            fittings_out.push(json!({"id": bsid, "kind": "bend", "angle": format!("{a}°"), "type": bk.type_ref, "size": size, "between": pair, "auto": true}));
            continue;
        }
        // D) Reduktion: gleiche Achse, Ø verschieden
        if !same_d && turn < 0.01 {
            let mut done = false;
            let mut why = "kein gerader Kanal zum Kürzen".to_string();
            for (x, ix, o) in [(q, iq, p), (p, ip, q)] {
                if !ducts.contains_key(&x.owner) {
                    continue;
                }
                let (big, small) = {
                    let dx = &ducts[&x.owner].kit;
                    let other_size =
                        crate::polyline::size_for_d(&dx.type_ref, o.d, library, "/elements");
                    let Ok(os) = other_size else {
                        why = format!("Ø {} nicht in der Reihe von {}", mm_num(o.d), dx.type_ref);
                        continue;
                    };
                    if dx.d > o.d {
                        (dx.size.clone(), os)
                    } else {
                        (os, dx.size.clone())
                    }
                };
                let dg = ducts[&x.owner].kit.duct_gender.clone();
                let (found, seen) =
                    find_reducer(&big, &small, o.d, &o.gender, &dg, &prefer, library)?;
                let Some((red, ix_n)) = found else {
                    why = if seen {
                        format!("Reduktion {big}/{small} bräuchte eine Muffe")
                    } else {
                        format!("Keine Reduktion {big}/{small} im Katalog")
                    };
                    continue;
                };
                let d = ducts.get_mut(&x.owner).expect("Kanal");
                if !shorten(d, ix, red.l) {
                    why = "Kanal zu kurz für die Reduktion".into();
                    continue;
                }
                let pe = d.ends[ix];
                untrusted |= red.untrusted || d.kit.untrusted;
                let u = unit3(sub3(o.position, pe));
                let names = ["port[a]", "port[b]"];
                let ix_e = 1 - ix_n;
                let pos = |k: usize| if k == ix_n { o.position } else { pe };
                let nrm = |k: usize| if k == ix_n { u } else { mul3(u, -1.0) };
                let ports = (0..2)
                    .map(|k| {
                        pj(
                            names[k],
                            pos(k),
                            nrm(k),
                            red.ports[k].0,
                            &red.ports[k].2,
                            red.ports[k].1,
                        )
                    })
                    .collect();
                let (rid, rsid) = create(
                    "reduction",
                    &red.type_ref,
                    &red.size,
                    &red.article,
                    json!({"length": mm_num(red.l)}),
                    ports,
                    "gen:reduktion_rund",
                    json!({}),
                    pn(o),
                    &mut ops,
                )?;
                let dname = if ix == 0 { "port[a]" } else { "port[b]" };
                relates.push((x.owner, dname.into(), rid, names[ix_e].into()));
                relates.push((o.owner, o.name.clone(), rid, names[ix_n].into()));
                fittings_out.push(json!({"id": rsid, "kind": "reduction", "type": red.type_ref, "size": red.size, "between": pair, "auto": true}));
                done = true;
                break;
            }
            if !done {
                skipped.push(json!({"ports": pair, "reason": why}));
            }
            continue;
        }
        skipped.push(json!({"ports": pair, "reason": format!(
            "Knick {}° mit Ø-Wechsel oder ohne zwei gerade Kanäle: von Hand mit fitting.insert lösen",
            (turn * 100.0).round() / 100.0
        )}));
    }

    // gekürzte Kanäle schreiben
    for (id, d) in &ducts {
        if d.ends == d.orig {
            continue;
        }
        let e = st
            .entity(id)
            .ok_or_else(|| CommandError::internal("Kanal fehlt"))?;
        let pc = &e.components["placement"];
        let u = unit3(sub3(d.ends[1], d.ends[0]));
        let mut ports = pc.data["ports"].as_array().cloned().unwrap_or_default();
        for p in &mut ports {
            match p["name"].as_str() {
                Some("port[a]") => {
                    p["position"] = q3(d.ends[0]);
                    p["normal"] = qn(mul3(u, -1.0));
                }
                Some("port[b]") => {
                    p["position"] = q3(d.ends[1]);
                    p["normal"] = qn(u);
                }
                _ => {}
            }
        }
        let patch = json!({"axis": [q3(d.ends[0]), q3(d.ends[1])], "ports": ports});
        ops.push(Op::Set {
            id: *id,
            key: "placement".into(),
            post: Component::new(pc.v, stk_core::ops::merge_patch(&pc.data, &patch))
                .hash("placement"),
            pre: pc.hash("placement"),
            patch,
        });
    }
    for (from, fp, to, tp) in relates {
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "connects".into(),
            from,
            from_part: Some(fp),
            to,
            to_part: Some(tp),
            attrs: None,
        });
    }
    let mut notes = vec![format!(
        "{} Paare direkt verbunden, {} Formstücke gesetzt, {} übersprungen",
        connected.len(),
        fittings_out.len(),
        skipped.len()
    )];
    if untrusted {
        notes.push(
            "Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen"
                .into(),
        );
    }
    Ok(Planned {
        ops,
        result: json!({
            "connected": connected,
            "fittings": fittings_out,
            "skipped": skipped,
        }),
        untrusted: if untrusted {
            vec!["/fittings".into()]
        } else {
            vec![]
        },
        notes,
        next: vec!["network_open_ends".into()],
        ..Default::default()
    })
}
