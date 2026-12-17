//! `duct.resize` (Paket 30): Querschnitt eines geraden Kanals aus der Grössenreihe ändern; an
//! verbundenen Enden mit anderem Ø setzt der Befehl eine Reduktion aus dem Katalog.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{element, size, scope?: element | run,
//! fittings?}`. Umfang Paket 30 (Übergabenotiz docs/tasks/30): `scope: element`, runde
//! konzentrische Reduktionen, Kanalende female.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_library::sizes;
use stk_model::{Component, EntityId, ShortId};

use crate::features::{P3, dot};
use crate::place::{port_templates, subsystem_of};
use crate::polyline::{
    len_json, len3, lib_type, load_kit_cat, mul3, open_library, q3, qn, sub3, unit3,
};
use crate::scene::{PortAt, Scene, mm_num};

/// Kanal umdimensionieren (Felder freigegeben 15.12.2026).
#[command(name = "duct.resize", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["lueftung_planen", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuctResize {
    pub element: String,
    pub size: Value,
    pub scope: Option<String>,
    pub fittings: Option<Value>,
}

impl JsonSchema for DuctResize {
    fn schema_name() -> Cow<'static, str> {
        "DuctResize".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["element", "size"],
            "properties": {
                "element":  {"$ref": "struktura://schema/place/v1#/$defs/Ref"},
                "size":     {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "scope":    {"enum": ["element", "run"], "default": "element",
                             "description": "element = nur dieses Stück; run = ganzer Zug gleicher Grösse"},
                "fittings": {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for DuctResize {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "duct.resize läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Bibliothekspfad im Vorbereiten, alles Weitere in `plan`.
#[derive(Debug, Default)]
pub struct DuctResizePlanner;

impl ExternalPlanner for DuctResizePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: DuctResize = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if inp.scope.as_deref().unwrap_or("element") != "element" {
            return Err(CommandError::validation(
                "/scope",
                "scope «run» (ganzer Zug mit Bögen und Nippeln) folgt; vorerst je Stück umdimensionieren",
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
            .map_err(|_| CommandError::internal("duct.resize: falsche Vorbereitung"))?;
        let inp: DuctResize = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_resize(&inp, library.as_deref(), ctx, "duct")
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

/// Reduktion aus dem Katalog: Typ, Grösse, Länge zwischen den Ports, Einstecktiefen.
pub(crate) struct Reducer {
    pub type_ref: String,
    pub size: String,
    pub article: Option<String>,
    pub l: f64,
    /// (Ø, Einstecktiefe, Steckende) der Ports a und b.
    pub ports: [(f64, f64, String); 2],
    pub untrusted: bool,
}

/// Erste passende Reduktion: Grösse `big/small`, Port mit Ø `other_d` steckt nach A13 direkt an
/// den Nachbarn (`other_gender`), der andere direkt in den Kanal (`duct_gender`). Liefert ausserdem,
/// ob es die Grösse gab, aber nur mit unpassenden Steckenden.
#[allow(clippy::too_many_arguments)]
pub(crate) fn find_reducer(
    big: &str,
    small: &str,
    other_d: f64,
    other_gender: &str,
    duct_gender: &str,
    prefer: &[String],
    library: Option<&std::path::Path>,
) -> Result<(Option<(Reducer, usize)>, bool), CommandError> {
    let mates = |x: &str, y: &str| matches!((x, y), ("male", "female") | ("female", "male"));
    let mut size_seen = false;
    let lib = open_library(library)?;
    let key = format!("{big}/{small}");
    let mut cands: Vec<stk_library::store::TypeRow> = Vec::new();
    for p in prefer {
        let t = lib_type(&lib, p, "/fittings/prefer_types")?;
        if t.doc["fitting_kind"] == "reducer" {
            cands.push(t);
        }
    }
    if cands.is_empty() {
        let mut all: Vec<_> = lib
            .types()
            .map_err(|e| CommandError::internal(&e.to_string()))?
            .into_iter()
            .filter(|t| t.doc["fitting_kind"] == "reducer" && t.doc["shape"] == "round")
            .collect();
        all.sort_by(|a, b| a.key.cmp(&b.key));
        cands = all;
    }
    for t in cands {
        let type_ref = format!("lib:{}", t.key);
        let Ok(row) = sizes::resolve(&t.doc, &type_ref, &key) else {
            continue;
        };
        let tp = port_templates(&t.doc, &row, &type_ref)?;
        let (Some(pa), Some(pb)) = (tp.first(), tp.get(1)) else {
            continue;
        };
        // konzentrisch und gerade: Ports auf einer Achse, Richtungen gegenläufig
        let ax = sub3(pb.pos, pa.pos);
        let l = len3(ax);
        if l < 1e-6 || dot(pa.dir, pb.dir) > -0.9999 || dot(unit3(ax), pb.dir) < 0.9999 {
            continue;
        }
        size_seen = true;
        let ix_n = if (pa.d - other_d).abs() < 1e-6 { 0 } else { 1 };
        let (gn, ge) = if ix_n == 0 {
            (&pa.gender, &pb.gender)
        } else {
            (&pb.gender, &pa.gender)
        };
        if !mates(gn, other_gender) || !mates(ge, duct_gender) {
            continue;
        }
        return Ok((
            Some((
                Reducer {
                    type_ref,
                    size: key,
                    article: row["article_number"].as_str().map(str::to_string),
                    l,
                    ports: [
                        (pa.d, pa.insertion, pa.gender.clone()),
                        (pb.d, pb.insertion, pb.gender.clone()),
                    ],
                    untrusted: t.trust != "confirmed_by_review",
                },
                ix_n,
            )),
            size_seen,
        ));
    }
    Ok((None, size_seen))
}

#[allow(clippy::too_many_lines)]
pub(crate) fn plan_resize(
    inp: &DuctResize,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
    cat: &str,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    let pol = inp.fittings.clone().unwrap_or(json!({}));
    let mode = pol["mode"].as_str().unwrap_or("auto");
    let prefer: Vec<String> = pol["prefer_types"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let id = stk_core::cmds::resolve(state, &inp.element, "/element")?;
    let e = state
        .entity(&id)
        .ok_or_else(|| CommandError::internal("Element fehlt"))?;
    let sid: ShortId = e
        .short_id
        .ok_or_else(|| CommandError::validation("/element", "Element ohne Kurz-ID"))?;
    let item = e.components.get("catalog_item").map(|c| c.data.clone());
    let axis_ok = e
        .components
        .get("placement")
        .and_then(|c| c.data["axis"].as_array().map(Vec::len))
        == Some(2);
    let Some(item) = item.filter(|_| e.category == cat && axis_ok) else {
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
    };
    let type_ref = item["type"].as_str().unwrap_or_default().to_string();
    let old = load_kit_cat(&type_ref, &item["size"], library, cat)?;
    let new = load_kit_cat(&type_ref, &inp.size, library, cat).map_err(|mut er| {
        if er.field.as_deref() == Some("/type") && er.code == ErrorCode::E_SIZE_NOT_IN_SERIES {
            er.field = Some("/size".into());
        }
        er
    })?;
    if (new.d - old.d).abs() < 1e-6 {
        return Err(CommandError::validation(
            "/size",
            &format!("{sid} hat schon Ø {}", new.size),
        ));
    }
    let pa = scene.port(&format!("{sid}.port[a]"), "/element")?;
    let pb = scene.port(&format!("{sid}.port[b]"), "/element")?;
    let mut ends: [(PortAt, P3); 2] = [(pa.clone(), pa.position), (pb.clone(), pb.position)];

    let mut ops: Vec<Op> = Vec::new();
    let mut fittings_out = Vec::new();
    let mut notes: Vec<String> = new.notes.clone();
    let mut untrusted = new.untrusted;
    let sys = subsystem_of(state, &id);
    let mut relinks: Vec<(EntityId, String, EntityId, String)> = Vec::new();
    for (end, new_pos) in &mut ends {
        let rel = state.relations.values().find(|r| {
            r.rtype == "connects"
                && ((r.from == id && r.from_part.as_deref() == Some(&end.name))
                    || (r.to == id && r.to_part.as_deref() == Some(&end.name)))
        });
        let Some(r) = rel else { continue };
        let (oid, oname) = if r.from == id {
            (r.to, r.to_part.clone().unwrap_or_default())
        } else {
            (r.from, r.from_part.clone().unwrap_or_default())
        };
        let olbl = state
            .entity(&oid)
            .and_then(|o| o.short_id)
            .map(|s| s.to_string())
            .unwrap_or_default();
        let other = scene.port(&format!("{olbl}.{oname}"), "/element")?;
        if (other.d - new.d).abs() < 1e-6 {
            continue; // Nachbar hat schon den neuen Ø
        }
        if mode == "none" {
            return Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!(
                    "{sid}.{} hängt an {olbl}.{oname} (Ø {}); ohne Formstücke (mode none) geht das nicht",
                    end.name,
                    mm_num(other.d)
                ),
            )
            .field("/fittings/mode"));
        }
        let (big, small) = if old.d > new.d {
            (old.size.clone(), new.size.clone())
        } else {
            (new.size.clone(), old.size.clone())
        };
        let (found, size_seen) = find_reducer(
            &big,
            &small,
            other.d,
            &other.gender,
            &new.duct_gender,
            &prefer,
            library,
        )?;
        let Some((red, ix_n)) = found else {
            let why = if size_seen {
                format!(
                    "Reduktion {big}/{small} gibt es nur mit Steckenden, die an {olbl}.{oname} ({}) eine Muffe bräuchten; Muffen gibt es im Katalog noch nicht",
                    other.gender
                )
            } else {
                format!("Keine Reduktion {big}/{small} im Katalog")
            };
            return Err(CommandError::new(ErrorCode::E_NO_FITTING, why)
                .field("/size")
                .suggest("library.search", json!({"query": "reduktion"})));
        };
        let ix_e = 1 - ix_n;
        untrusted |= red.untrusted;
        // Lage: Port zum Nachbarn am alten Ende, Kanal um die Baulänge kürzer.
        let n = unit3(end.normal);
        let p_n = end.position;
        let p_e = sub3(p_n, mul3(n, red.l));
        *new_pos = p_e;
        let rid = (ctx.new_id)();
        let rsid = (ctx.new_short)("EL")?;
        let names = ["port[a]", "port[b]"];
        let pos = |i: usize| if i == ix_n { p_n } else { p_e };
        let nrm = |i: usize| if i == ix_n { n } else { mul3(n, -1.0) };
        let pj: Vec<Value> = (0..2)
            .map(|i| {
                json!({"name": names[i], "position": q3(pos(i)), "normal": qn(nrm(i)), "d": mm_num(red.ports[i].0),
                       "shape": "round", "joint": "push", "gender": red.ports[i].2, "insertion": mm_num(red.ports[i].1)})
            })
            .collect();
        let mut comps = BTreeMap::new();
        comps.insert(
            "catalog_item".into(),
            Component::new(
                1,
                json!({"type": red.type_ref, "size": red.size, "article": red.article}),
            ),
        );
        comps.insert(
            "fitting".into(),
            Component::new(
                1,
                json!({"kind": "reduction", "params": {"length": mm_num(red.l)}, "source": {"driven_by": format!("{olbl}.{oname}")}}),
            ),
        );
        comps.insert(
            "placement".into(),
            Component::new(1, json!({"generator": "gen:reduktion_rund", "ports": pj})),
        );
        ops.push(Op::Create {
            id: rid,
            short_id: Some(rsid),
            category: "fitting".into(),
            name: None,
            components: comps,
            ref_model: None,
        });
        if let Some(s) = sys {
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "part_of".into(),
                from: rid,
                from_part: None,
                to: s,
                to_part: None,
                attrs: None,
            });
        }
        ops.push(Op::Unrelate {
            rel_id: r.id,
            pre: r.hash(),
        });
        relinks.push((oid, oname.clone(), rid, names[ix_n].to_string()));
        relinks.push((rid, names[ix_e].to_string(), id, end.name.clone()));
        fittings_out.push(json!({"id": rsid.to_string(), "kind": "reduction", "type": red.type_ref, "size": red.size,
            "article": red.article, "at": format!("{olbl}.{oname}"),
            "rule": format!("Ø {} → Ø {} am verbundenen Ende → Reduktion", mm_num(other.d), mm_num(new.d)), "auto": true}));
    }
    for (from, fp, to, tp) in relinks {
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
    let (a, b) = (ends[0].1, ends[1].1);
    let rest = len3(sub3(b, a));
    if rest < 0.001 || dot(sub3(b, a), sub3(pb.position, pa.position)) <= 0.0 {
        return Err(CommandError::new(
            ErrorCode::E_DOES_NOT_FIT,
            format!(
                "{sid} ist zu kurz für die Reduktionen (Achse {} mm)",
                mm_num(len3(sub3(pb.position, pa.position)))
            ),
        )
        .field("/size"));
    }
    // Kanal: Grösse, Achse, Ports
    let u = unit3(sub3(b, a));
    let pjd = |name: &str, p: P3, nrm: P3| {
        json!({"name": name, "position": q3(p), "normal": qn(nrm), "d": mm_num(new.d), "shape": "round",
               "joint": new.joint, "gender": new.duct_gender, "insertion": 0.0})
    };
    let pc = e
        .components
        .get("placement")
        .ok_or_else(|| CommandError::internal("placement fehlt"))?;
    let patch = json!({"axis": [q3(a), q3(b)], "ports": [pjd("port[a]", a, mul3(u, -1.0)), pjd("port[b]", b, u)]});
    ops.push(Op::Set {
        id,
        key: "placement".into(),
        post: Component::new(pc.v, stk_core::ops::merge_patch(&pc.data, &patch)).hash("placement"),
        pre: pc.hash("placement"),
        patch,
    });
    let ci = e
        .components
        .get("catalog_item")
        .ok_or_else(|| CommandError::internal("catalog_item fehlt"))?;
    let patch = json!({"size": new.size, "article": new.article});
    ops.push(Op::Set {
        id,
        key: "catalog_item".into(),
        post: Component::new(ci.v, stk_core::ops::merge_patch(&ci.data, &patch))
            .hash("catalog_item"),
        pre: ci.hash("catalog_item"),
        patch,
    });
    notes.push(format!(
        "{sid}: Ø {} → Ø {}, +{} Reduktionen",
        old.size,
        new.size,
        fittings_out.len()
    ));
    if untrusted {
        notes.push(
            "Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen"
                .into(),
        );
    }
    Ok(Planned {
        ops,
        result: json!({
            "element": sid.to_string(),
            "size": new.size,
            "fittings": fittings_out,
            "lengths": [{"element": sid.to_string(), "axis": len_json(rest)}],
        }),
        untrusted: if untrusted {
            vec!["/fittings".into()]
        } else {
            vec![]
        },
        notes,
        next: vec!["network_open_ends".into(), "calc_run".into()],
        ..Default::default()
    })
}
