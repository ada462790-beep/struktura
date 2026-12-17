//! `fitting.insert` (C §6.0.7, Paket 25): ein Formstück oder einen Verbinder aus dem Katalog
//! gezielt an einen Treiberport setzen (DrivenBy, A23).
//!
//! Umfang Paket 25 (Übergabenotiz docs/tasks/25): `placement.connector`, Arten `bend` (Winkel aus
//! der Reihe, Richtung über `orientation`), `nipple`, `reduction`, `end_cap`; runde Ports.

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
use stk_model::Component;

use crate::features::{P3, cross, dot};
use crate::place::{Frame, PortTpl, align, angle_deg, port_templates, subsystem_of};
use crate::polyline::{add3, col_m, len3, lib_type, mul3, open_library, q3, qn, sub3, unit3};
use crate::scene::{Scene, mm_num};

/// Formstück gezielt einfügen (Schema C §6.0.7).
#[command(name = "fitting.insert", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["lueftung_planen", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FittingInsert {
    pub kind: String,
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub params: Option<BTreeMap<String, Value>>,
    pub placement: Value,
    pub orientation: Option<Value>,
    pub insulation: Option<Value>,
}

impl JsonSchema for FittingInsert {
    fn schema_name() -> Cow<'static, str> {
        "FittingInsert".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // Wortgleich C §6.0.7 (die gemeinsamen Schreibfelder trennt die Sitzung ab).
        json_schema!({
            "type": "object",
            "required": ["kind", "type", "size", "placement"],
            "properties": {
                "kind":      {"enum": ["bend", "offset", "offset_piece", "tee", "saddle", "wye", "cross", "reduction", "transition",
                                       "nipple", "coupling", "end_cap", "access_door", "joint_adapter", "flex"]},
                "type":      {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":      {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "params":    {"type": "object", "description": "innerhalb der Katalogvarianten: angle, radius, segments, length, eccentric_side; bei angle_mode continuous jeder Winkel im Herstellerbereich",
                              "additionalProperties": {"type": ["string", "number", "boolean"]}},
                "placement": {"$ref": "struktura://schema/place/v1#/$defs/Placement",
                              "description": "connector = Treiberport (DrivenBy, A23); point = freie Platzierung mit Ausrichtung"},
                "orientation": {"type": "object", "additionalProperties": false,
                                "properties": {"outlet_towards": {"$ref": "struktura://schema/place/v1#/$defs/PointRef"},
                                               "rotation": {"$ref": "struktura://schema/place/v1#/$defs/Angle"}}},
                "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec"}
            }
        })
    }
}

impl Execute for FittingInsert {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "fitting.insert läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Katalogdaten des Formstücks.
#[derive(Debug, Clone)]
pub(crate) struct FitKit {
    pub type_ref: String,
    pub size: String,
    pub article: Option<String>,
    pub ports: Vec<PortTpl>,
    /// Bogen: Radius, Einstecktiefe, Winkelreihe.
    pub bend: Option<(f64, f64, Vec<f64>)>,
    pub untrusted: bool,
}

/// Katalogdaten eines Formstücks der Art `kind` (Befehlsart) für Typ und Grösse.
pub(crate) fn fit_kit(
    kind: &str,
    type_ref: &str,
    size: &str,
    library: Option<&std::path::Path>,
) -> Result<FitKit, CommandError> {
    load_fit(
        &FittingInsert {
            kind: kind.into(),
            type_ref: type_ref.into(),
            size: Value::String(size.into()),
            params: None,
            placement: Value::Null,
            orientation: None,
            insulation: None,
        },
        library,
    )
}

/// Art im Befehl ↔ `fitting_kind` im Katalog.
fn catalog_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "bend" => Some("bend"),
        "nipple" => Some("nipple"),
        "reduction" => Some("reducer"),
        "end_cap" => Some("end_cap"),
        _ => None,
    }
}

fn load_fit(
    inp: &FittingInsert,
    library: Option<&std::path::Path>,
) -> Result<FitKit, CommandError> {
    let Some(ck) = catalog_kind(&inp.kind) else {
        return Err(CommandError::validation(
            "/kind",
            &format!(
                "Art «{}» setzt fitting.insert noch nicht; umgesetzt sind bend, nipple, reduction, end_cap",
                inp.kind
            ),
        )
        .hint("Abzweige mit connector.connect (Sattel), Etagen mit duct.offset."));
    };
    let lib = open_library(library)?;
    let t = lib_type(&lib, &inp.type_ref, "/type")?;
    let doc = &t.doc;
    if doc["fitting_kind"] != ck {
        return Err(CommandError::validation(
            "/type",
            &format!(
                "«{}» ist kein Formstück der Art {} (fitting_kind {})",
                inp.type_ref, inp.kind, doc["fitting_kind"]
            ),
        )
        .suggest("library.search", json!({"query": inp.kind})));
    }
    let key = match &inp.size {
        Value::String(s) => s.clone(),
        Value::Object(o) => o
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => return Err(CommandError::validation("/size", "Grösse angeben")),
    };
    let row = sizes::resolve(doc, &inp.type_ref, &key)?;
    let bend = (ck == "bend").then(|| {
        let d = col_m(&row, "d").unwrap_or(0.0);
        (
            col_m(&row, "r").unwrap_or(d),
            col_m(&row, "insertion").unwrap_or(0.0),
            doc["angle_mode"]["angles"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default(),
        )
    });
    if ck == "bend" && doc["angle_mode"]["mode"] != "series" {
        return Err(CommandError::validation(
            "/type",
            "Bögen mit stetigem Winkel (angle_mode continuous) folgen mit den eckigen Formstücken",
        ));
    }
    Ok(FitKit {
        type_ref: inp.type_ref.clone(),
        size: key,
        article: row["article_number"].as_str().map(str::to_string),
        ports: port_templates(doc, &row, &inp.type_ref)?,
        bend,
        untrusted: t.trust != "confirmed_by_review",
    })
}

struct Prep {
    fit: FitKit,
}

/// Planer: Katalog im Vorbereiten, Lage in `plan`.
#[derive(Debug, Default)]
pub struct FittingInsertPlanner;

impl ExternalPlanner for FittingInsertPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: FittingInsert = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(Prep {
            fit: load_fit(&inp, services.library.as_deref())?,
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
            .map_err(|_| CommandError::internal("fitting.insert: falsche Vorbereitung"))?;
        let inp: FittingInsert = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_insert(&inp, &prep.fit, ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

fn num_param(p: Option<&Value>, unit_len: bool, field: &str) -> Result<Option<f64>, CommandError> {
    match p {
        None => Ok(None),
        Some(v) if unit_len => crate::snap::length(v, field).map(Some),
        Some(v) => angle_deg(Some(v), field).map(Some),
    }
}

#[allow(clippy::too_many_lines)]
fn plan_insert(
    inp: &FittingInsert,
    fit: &FitKit,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    if !matches!(inp.insulation, None | Some(Value::Null)) {
        return Err(CommandError::validation(
            "/insulation",
            "Dämmung an Formstücken folgt in einem späteren Paket",
        ));
    }
    let Some(c) = inp.placement.get("connector").and_then(Value::as_str) else {
        return Err(CommandError::validation(
            "/placement",
            "fitting.insert setzt vorerst nur an einen Treiberport (placement.connector)",
        )
        .hint("Formstück in einen Kanal: part.place mit insert_into; frei im Raum folgt."));
    };
    let drv = scene.port(c, "/placement/connector")?;
    if scene.port_taken(&drv) {
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!("{c} ist schon verbunden"),
        )
        .field("/placement/connector")
        .suggest("network.open_ends", json!({})));
    }
    let ta = fit
        .ports
        .first()
        .ok_or_else(|| CommandError::validation("/type", "Katalogtyp ohne Ports"))?;
    if (ta.d - drv.d).abs() > 1e-6 {
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!(
                "{c} hat Ø {} mm, {} {} beginnt mit Ø {} mm",
                mm_num(drv.d),
                fit.type_ref,
                fit.size,
                mm_num(ta.d)
            ),
        )
        .field("/size")
        .suggest("library.list_sizes", json!({"type": fit.type_ref})));
    }
    match (drv.gender.as_str(), ta.gender.as_str()) {
        ("female", "male") | ("male", "female") => {}
        (x, y) => {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!("{c} ({x}) und {} ({y}) lassen sich nicht direkt stecken", fit.type_ref),
            )
            .field("/placement/connector")
            .hint(if x == "male" {
                "Zwischen zwei male-Enden gehört eine Muffe; zuerst ein Rohr oder eine Muffe setzen."
            } else {
                "Zwischen zwei female-Enden gehört ein Nippel (kind nipple)."
            }));
        }
    }
    let n = unit3(drv.normal);
    let params = inp.params.clone().unwrap_or_default();
    let orient = inp.orientation.clone().unwrap_or(json!({}));

    // Richtung quer zur Treiberachse: zum Zielpunkt bzw. zur Linie, sonst Drehung.
    let side = |field: &str| -> Result<Option<P3>, CommandError> {
        let Some(t) = orient.get("outlet_towards") else {
            return Ok(None);
        };
        let target = if let Some(r) = t.as_str().filter(|r| r.starts_with("grid:")) {
            let l = scene.lateral_line(r, field)?;
            // Fusspunkt auf der Achse (Grundriss)
            let u = unit3([l.dir[0], l.dir[1], 0.0]);
            let q = sub3(
                [drv.position[0], drv.position[1], 0.0],
                [l.p[0], l.p[1], 0.0],
            );
            let f = add3([l.p[0], l.p[1], 0.0], mul3(u, dot(q, u)));
            [f[0], f[1], drv.position[2]]
        } else {
            let (p, has_z) = scene.point(t, field)?;
            [p[0], p[1], if has_z { p[2] } else { drv.position[2] }]
        };
        let v = sub3(target, drv.position);
        let perp = sub3(v, mul3(n, dot(v, n)));
        if len3(perp) < 1e-6 {
            return Err(CommandError::new(
                ErrorCode::E_AMBIGUOUS_REF,
                "Zielpunkt liegt auf der Achse des Anschlusses; Richtung unklar",
            )
            .field(field));
        }
        Ok(Some(unit3(perp)))
    };
    let rot = angle_deg(orient.get("rotation"), "/orientation/rotation")?;

    let id = (ctx.new_id)();
    let sid = (ctx.new_short)("EL")?;
    let mut fitting_params = json!({});
    let mut rule;
    let mut angle_out = Value::Null;
    let world_ports: Vec<(String, P3, P3, f64, String, f64, String)>;
    let generator;
    let mut extra_placement = json!({});
    if let Some((r, ins, angles)) = &fit.bend {
        // ── Bogen: Winkel aus der Reihe, Ebene über outlet_towards bzw. rotation ──
        let a = num_param(params.get("angle"), false, "/params/angle")?.ok_or_else(|| {
            CommandError::validation("/params/angle", "Bogenwinkel angeben, z. B. \"45°\"")
        })?;
        if let Some(rr) = num_param(params.get("radius"), true, "/params/radius")?
            && (rr - r).abs() > 1e-6
        {
            return Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!(
                    "{} hat Radius {} mm, nicht {} mm",
                    fit.type_ref,
                    mm_num(*r),
                    mm_num(rr)
                ),
            )
            .field("/params/radius"));
        }
        let Some(a) = angles.iter().copied().find(|x| (x - a).abs() <= 0.01) else {
            let mut alt = angles.clone();
            alt.sort_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs()));
            let near: Vec<String> = alt.iter().take(2).map(|x| format!("{x}°")).collect();
            return Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!("Kein Bogen {a}° in {} (Winkelreihe)", fit.type_ref),
            )
            .field("/params/angle")
            .hint(format!(
                "Verfügbare Winkel: {}; nächstgelegen {}. Oder den Winkel auf einen Reihenwert fangen.",
                angles.iter().map(|x| format!("{x}°")).collect::<Vec<_>>().join(", "),
                near.join(" bzw. ")
            ))
            .suggest("library.get", json!({"type": fit.type_ref})));
        };
        let m = match side("/orientation/outlet_towards")? {
            Some(m) => m,
            None => {
                // Bezug: Welt-z quer zur Achse (bei senkrechter Achse Welt-x), gedreht um n.
                let up = if len3(cross(n, [0.0, 0.0, 1.0])) > 1e-6 {
                    [0.0, 0.0, 1.0]
                } else {
                    [1.0, 0.0, 0.0]
                };
                let s0 = unit3(sub3(up, mul3(n, dot(up, n))));
                let t0 = cross(n, s0);
                let (c, s) = (libm::cos(rot.to_radians()), libm::sin(rot.to_radians()));
                add3(mul3(s0, c), mul3(t0, s))
            }
        };
        let ar = a.to_radians();
        let t = r * libm::tan(ar / 2.0) + ins;
        let vertex = add3(drv.position, mul3(n, t));
        let dout = add3(mul3(n, libm::cos(ar)), mul3(m, libm::sin(ar)));
        let pb = add3(vertex, mul3(dout, t));
        world_ports = vec![
            (
                "port[a]".into(),
                drv.position,
                mul3(n, -1.0),
                ta.d,
                "male".into(),
                *ins,
                ta.joint.clone(),
            ),
            (
                "port[b]".into(),
                pb,
                unit3(dout),
                ta.d,
                "male".into(),
                *ins,
                ta.joint.clone(),
            ),
        ];
        fitting_params = json!({"angle": a, "radius": mm_num(*r)});
        angle_out = json!(format!("{a}°"));
        rule = format!("Bogen {a}° gezielt gesetzt (Winkelreihe des Typs)");
        generator = "gen:bogen_rund";
        extra_placement = json!({"vertex": q3(vertex)});
    } else {
        // ── Übrige Arten: Port-Schablone, port[a] gegen den Treiberport ──
        let mut fr: Frame = align(ta.dir, mul3(n, -1.0), [0.0, 0.0, 1.0], rot);
        fr.t = sub3(drv.position, fr.rot(ta.pos));
        world_ports = fit
            .ports
            .iter()
            .map(|p| {
                (
                    p.name.clone(),
                    fr.apply(p.pos),
                    unit3(fr.rot(p.dir)),
                    p.d,
                    p.gender.clone(),
                    p.insertion,
                    p.joint.clone(),
                )
            })
            .collect();
        rule = match inp.kind.as_str() {
            "reduction" => format!(
                "Reduktion Ø {} → Ø {} gezielt gesetzt",
                mm_num(ta.d),
                mm_num(world_ports.get(1).map_or(ta.d, |p| p.3))
            ),
            "end_cap" => "Endkappe gezielt gesetzt".into(),
            _ => "Nippel gezielt gesetzt".into(),
        };
        generator = match inp.kind.as_str() {
            "reduction" => "gen:reduktion_rund",
            "end_cap" => "gen:endkappe_rund",
            _ => "gen:verbinder.nippel",
        };
    }
    let sys = subsystem_of(state, &drv.owner);
    let mut comps = BTreeMap::new();
    comps.insert(
        "catalog_item".into(),
        Component::new(
            1,
            json!({"type": fit.type_ref, "size": fit.size, "article": fit.article}),
        ),
    );
    comps.insert(
        "fitting".into(),
        Component::new(
            1,
            json!({"kind": inp.kind, "params": fitting_params, "source": {"driven_by": format!("{}.{}", drv.owner_label, drv.name)}}),
        ),
    );
    let pj: Vec<Value> = world_ports
        .iter()
        .map(|(name, pos, nrm, d, g, ins, joint)| {
            json!({"name": name, "position": q3(*pos), "normal": qn(*nrm), "d": mm_num(*d), "shape": "round",
                   "joint": joint, "gender": g, "insertion": mm_num(*ins)})
        })
        .collect();
    comps.insert(
        "placement".into(),
        Component::new(1, {
            let mut v = json!({"generator": generator, "ports": pj});
            if let (Value::Object(m), Value::Object(e)) = (&mut v, extra_placement) {
                m.extend(e);
            }
            v
        }),
    );
    let mut ops = vec![Op::Create {
        id,
        short_id: Some(sid),
        category: "fitting".into(),
        name: None,
        components: comps,
        ref_model: None,
    }];
    if let Some(s) = sys {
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
    ops.push(Op::Relate {
        rel_id: (ctx.new_id)(),
        rtype: "connects".into(),
        from: drv.owner,
        from_part: Some(drv.name.clone()),
        to: id,
        to_part: Some("port[a]".into()),
        attrs: None,
    });
    let ports_open: Vec<String> = world_ports
        .iter()
        .skip(1)
        .map(|p| format!("{sid}.{}", p.0))
        .collect();
    if fit.untrusted {
        rule.push_str(" – Katalogdaten nicht freigegeben");
    }
    let mut notes = vec![format!(
        "+1 Formstück {} {} an {c} ({sid})",
        fit.type_ref, fit.size
    )];
    if fit.untrusted {
        notes.push("Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen".into());
    }
    Ok(Planned {
        ops,
        result: json!({
            "fittings": [{"id": sid.to_string(), "kind": inp.kind, "angle": angle_out, "rule": rule,
                          "type": fit.type_ref, "size": fit.size, "article": fit.article, "auto": false}],
            "ports": world_ports.iter().map(|p| json!({"name": format!("{sid}.{}", p.0), "position": q3(p.1), "normal": qn(p.2), "d": mm_num(p.3)})).collect::<Vec<_>>(),
            "ports_open": ports_open,
        }),
        untrusted: if fit.untrusted {
            vec!["/fittings".into()]
        } else {
            vec![]
        },
        notes,
        next: vec!["duct_create_polyline".into(), "connector_connect".into()],
        ..Default::default()
    })
}
