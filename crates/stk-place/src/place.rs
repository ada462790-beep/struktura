//! `part.place` (C §6.0.5, Paket 24): Bauteil aus dem Katalog setzen – in einen Kanal einsetzen
//! (`insert_into`, teilt den Kanal), an einen offenen Port stecken (`connector`) oder frei an einen
//! Punkt mit Höhe und optionalem Host (`point`).
//!
//! Umfang Paket 24 (Übergabenotiz docs/tasks/24): runde Ports, Verbinder nach A13 (direkt bzw.
//! Nippel), Lage der Ports aus der Port-Schablone des Katalogtyps (A25). `install_reference`,
//! Dämmung und die Live-Kollision des Bauteilkörpers folgen.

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
use stk_model::{Component, EntityId, ShortId, State};

use crate::features::P3;
use crate::polyline::{
    Kit, add3, col_m, len3, lib_type, load_kit_for, mul3, open_library, qm, sub3, unit3,
};
use crate::scene::{PortAt, Scene, kote, mm_num, signed_mm};
use crate::snap;

/// Bauteil setzen (Schema C §6.0.5).
#[command(name = "part.place", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartPlace {
    pub category: String,
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub system: Option<String>,
    pub placement: Value,
    pub design: Option<BTreeMap<String, Value>>,
    pub insulation: Option<Value>,
    pub fittings: Option<Value>,
}

impl JsonSchema for PartPlace {
    fn schema_name() -> Cow<'static, str> {
        "PartPlace".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // Wortgleich C §6.0.5 (die gemeinsamen Schreibfelder trennt die Sitzung ab).
        json_schema!({
            "type": "object",
            "required": ["category", "type", "size", "placement"],
            "properties": {
                "category":  {"enum": ["terminal", "damper", "fire_damper", "vav", "silencer", "valve", "measuring_point", "other"]},
                "type":      {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":      {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "system":    {"$ref": "struktura://schema/ref/entity"},
                "placement": {"$ref": "struktura://schema/place/v1#/$defs/Placement"},
                "design":    {"type": "object", "description": "Auslegungswerte, z. B. {\"flow\": \"125 m3/h\"} (Normvolumenstrom, F10)",
                              "additionalProperties": {"type": ["string", "number"]}},
                "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec"},
                "fittings":  {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for PartPlace {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "part.place läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Port-Schablone eines Katalogtyps, aufgelöst für eine Grösse (lokal, m).
#[derive(Debug, Clone)]
pub(crate) struct PortTpl {
    pub name: String,
    pub pos: P3,
    pub dir: P3,
    pub d: f64,
    pub gender: String,
    pub insertion: f64,
    pub joint: String,
}

/// Katalogdaten des Bauteils.
#[derive(Debug, Clone)]
pub(crate) struct PartKit {
    pub type_ref: String,
    pub size: String,
    pub category: String,
    pub article: Option<String>,
    pub ports: Vec<PortTpl>,
    /// Bauhöhe (Spalte `h`), wenn vorhanden.
    pub h: Option<f64>,
    pub untrusted: bool,
}

struct Prep {
    part: PartKit,
    library: Option<std::path::PathBuf>,
}

/// Wert einer Port-Schablone: Grösse mit Einheit oder Spalte × Faktor + Zuschlag (A25).
pub(crate) fn val_m(v: &Value, row: &Value) -> Option<f64> {
    match v {
        Value::String(s) => qm(s),
        Value::Number(n) => n.as_f64().map(|x| x / 1000.0),
        Value::Object(o) => {
            let c = col_m(row, o.get("column")?.as_str()?)?;
            let f = o.get("factor").and_then(Value::as_f64).unwrap_or(1.0);
            let add = o
                .get("add")
                .and_then(Value::as_str)
                .and_then(qm)
                .unwrap_or(0.0);
            Some(c * f + add)
        }
        _ => None,
    }
}

fn load_part(inp: &PartPlace, library: Option<&std::path::Path>) -> Result<PartKit, CommandError> {
    load_part_kit(&inp.category, &inp.type_ref, &inp.size, library)
}

/// Katalogdaten eines Bauteils für Kategorie, Typ und Grösse (auch für `part.update`).
pub(crate) fn load_part_kit(
    category: &str,
    type_ref: &str,
    size: &Value,
    library: Option<&std::path::Path>,
) -> Result<PartKit, CommandError> {
    struct In<'a> {
        category: &'a str,
        type_ref: &'a str,
        size: &'a Value,
    }
    let inp = In {
        category,
        type_ref,
        size,
    };
    let lib = open_library(library)?;
    let t = lib_type(&lib, inp.type_ref, "/type")?;
    let doc = &t.doc;
    let cat = doc["category"].as_str().unwrap_or_default().to_string();
    let fits = match inp.category {
        "terminal" => cat == "terminal",
        "damper" | "fire_damper" | "vav" => cat == "damper",
        "valve" | "measuring_point" => cat == "valve" || cat == "damper",
        "silencer" | "other" => !matches!(cat.as_str(), "duct" | "pipe" | "fitting" | "connector"),
        // nur über ahu.place (part.place lässt die Kategorie im Schema nicht zu)
        "equipment" => cat == "equipment",
        _ => false,
    };
    if !fits {
        return Err(CommandError::validation(
            "/category",
            &format!(
                "«{}» ist ein Katalogtyp der Kategorie {cat}, nicht {}",
                inp.type_ref, inp.category
            ),
        )
        .suggest("library.search", json!({"category": inp.category})));
    }
    let key = match inp.size {
        Value::String(s) => s.clone(),
        Value::Object(o) => {
            if o.get("custom").and_then(Value::as_bool) == Some(true) {
                return Err(CommandError::validation(
                    "/size/custom",
                    "Sondermasse (custom) sind für part.place noch nicht umgesetzt",
                ));
            }
            o.get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        }
        _ => return Err(CommandError::validation("/size", "Grösse angeben")),
    };
    let row = sizes::resolve(doc, inp.type_ref, &key)?;
    let ports = port_templates(doc, &row, inp.type_ref)?;
    if ports.is_empty() {
        return Err(CommandError::validation("/type", "Katalogtyp ohne Ports"));
    }
    Ok(PartKit {
        type_ref: inp.type_ref.to_string(),
        size: key,
        category: inp.category.to_string(),
        article: row["article_number"].as_str().map(str::to_string),
        ports,
        h: col_m(&row, "h"),
        untrusted: t.trust != "confirmed_by_review",
    })
}

/// Port-Schablonen eines Typs für eine Grössenzeile (lokal, m; nur runde Ports).
pub(crate) fn port_templates(
    doc: &Value,
    row: &Value,
    type_ref: &str,
) -> Result<Vec<PortTpl>, CommandError> {
    let row = row.clone();
    let inp_type = type_ref;
    let mut ports = Vec::new();
    for p in doc["ports"].as_array().into_iter().flatten() {
        let name = p["name"].as_str().unwrap_or_default().to_string();
        let pos: Option<Vec<f64>> = p["frame"]["position"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| val_m(v, &row)).collect());
        let dir: Option<Vec<f64>> = p["frame"]["direction"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_f64).collect());
        let d = p["dimension"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|v| val_m(v, &row));
        let (Some(pos), Some(dir), Some(d)) = (pos, dir, d) else {
            return Err(CommandError::new(
                ErrorCode::E_NORM_VALUE_MISSING,
                format!("{}: Port-Schablone {name} ist unvollständig", inp_type),
            )
            .field("/type"));
        };
        if pos.len() != 3 || dir.len() != 3 {
            return Err(CommandError::new(
                ErrorCode::E_NORM_VALUE_MISSING,
                format!("{}: Lage von {name} unvollständig", inp_type),
            )
            .field("/type"));
        }
        if p["shape"] != "round" {
            return Err(CommandError::validation(
                "/type",
                "Paket 24 setzt nur Bauteile mit runden Ports",
            ));
        }
        ports.push(PortTpl {
            name,
            pos: [pos[0], pos[1], pos[2]],
            dir: unit3([dir[0], dir[1], dir[2]]),
            d,
            gender: p["gender"].as_str().unwrap_or("neutral").to_string(),
            insertion: p
                .get("insertion")
                .and_then(|v| val_m(v, &row))
                .unwrap_or(0.0),
            joint: p["joint"].as_str().unwrap_or("push").to_string(),
        });
    }
    Ok(ports)
}

/// Planer: Bauteiltyp im Vorbereiten, Kanaltyp (für Verbinder) erst im Planen.
#[derive(Debug, Default)]
pub struct PartPlacePlanner;

impl ExternalPlanner for PartPlacePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: PartPlace = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(Prep {
            part: load_part(&inp, services.library.as_deref())?,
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
            .map_err(|_| CommandError::internal("part.place: falsche Vorbereitung"))?;
        let inp: PartPlace = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_place(&inp, &prep.part, prep.library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn q3(p: P3) -> Value {
    json!([mm_num(p[0]), mm_num(p[1]), mm_num(p[2])])
}

fn qn(n: P3) -> Value {
    let r = |x: f64| (x * 1e9).round() / 1e9 + 0.0;
    json!([r(n[0]), r(n[1]), r(n[2])])
}

/// Drehung als Spalten (Bilder der lokalen x, y, z).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub x: P3,
    pub y: P3,
    pub z: P3,
    pub t: P3,
}

impl Frame {
    pub(crate) fn rot(&self, v: P3) -> P3 {
        add3(
            add3(mul3(self.x, v[0]), mul3(self.y, v[1])),
            mul3(self.z, v[2]),
        )
    }
    pub(crate) fn apply(&self, v: P3) -> P3 {
        add3(self.rot(v), self.t)
    }
}

/// Orthonormales Dreibein aus Haupt- und Nebenrichtung.
pub(crate) fn triad(f: P3, s: P3) -> (P3, P3, P3) {
    let f = unit3(f);
    let s = unit3(sub3(s, mul3(f, dot(s, f))));
    (f, s, cross(f, s))
}

/// Drehung, die die lokale Richtung `fl` auf `fw` legt; lokal z bzw. x zeigt so weit wie
/// möglich nach Welt-`up`, danach um `fw` gedreht um `roll` (Grad).
pub(crate) fn align(fl: P3, fw: P3, up: P3, roll: f64) -> Frame {
    let pick = |f: P3, a: P3, b: P3| {
        if len3(cross(unit3(f), a)) > 1e-6 {
            a
        } else {
            b
        }
    };
    let sl = pick(fl, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let sw0 = pick(fw, up, [1.0, 0.0, 0.0]);
    let (f1, s1, t1) = triad(fl, sl);
    let (f2, s2a, t2a) = triad(fw, sw0);
    let (c, s) = (libm::cos(roll.to_radians()), libm::sin(roll.to_radians()));
    let s2 = add3(mul3(s2a, c), mul3(t2a, s));
    let t2 = cross(f2, s2);
    // R = W · Lᵀ, Spalten = Bilder der Einheitsvektoren
    let col = |e: P3| {
        let (a, b, cc) = (dot(e, f1), dot(e, s1), dot(e, t1));
        add3(add3(mul3(f2, a), mul3(s2, b)), mul3(t2, cc))
    };
    Frame {
        x: col([1.0, 0.0, 0.0]),
        y: col([0.0, 1.0, 0.0]),
        z: col([0.0, 0.0, 1.0]),
        t: [0.0; 3],
    }
}

pub(crate) fn angle_deg(v: Option<&Value>, field: &str) -> Result<f64, CommandError> {
    match v {
        None => Ok(0.0),
        Some(Value::Number(n)) => Ok(n.as_f64().unwrap_or(0.0)),
        Some(Value::String(s)) => s.trim().trim_end_matches('°').trim().parse().map_err(|_| {
            CommandError::new(ErrorCode::E_UNIT, format!("Winkel «{s}» unklar")).field(field)
        }),
        Some(_) => Err(CommandError::validation(
            field,
            "Winkel als Zahl oder \"90°\"",
        )),
    }
}

pub(crate) fn subsystem_of(state: &State, id: &EntityId) -> Option<EntityId> {
    state
        .relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == *id)
        .map(|r| r.to)
}

fn prefix(category: &str) -> &'static str {
    // R11: Luftdurchlass DL, Brandschutzklappe BK, Volumenstromregler VR, Schalldämpfer SD,
    // sonst Armatur AR (Regel-/Absperrklappe, Ventil, Messstelle, andere Inline-Bauteile).
    match category {
        "terminal" => "DL",
        "fire_damper" => "BK",
        "vav" => "VR",
        "silencer" => "SD",
        "equipment" => "GR",
        _ => "AR",
    }
}

/// Bauteil-Entität mit Ports in Weltlage.
struct Placed {
    id: EntityId,
    sid: ShortId,
    ports: Vec<PortAt>,
}

#[allow(clippy::too_many_lines)]
pub(crate) fn plan_place(
    inp: &PartPlace,
    part: &PartKit,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    let pl = &inp.placement;
    if !matches!(inp.insulation, None | Some(Value::Null)) {
        return Err(CommandError::validation(
            "/insulation",
            "Dämmung an Bauteilen folgt in einem späteren Paket",
        ));
    }
    let connectors_none =
        inp.fittings.as_ref().and_then(|f| f["connectors"].as_str()) == Some("none");
    let explicit_sys = match &inp.system {
        Some(r) => {
            let id = stk_core::cmds::resolve(state, r, "/system")?;
            let e = state
                .entity(&id)
                .ok_or_else(|| CommandError::internal("Teilsystem fehlt"))?;
            if e.category != "subsystem" {
                return Err(CommandError::validation(
                    "/system",
                    &format!("«{r}» ist kein Teilsystem"),
                ));
            }
            Some(id)
        }
        None => None,
    };
    let mut ops: Vec<Op> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut connectors_out: Vec<Value> = Vec::new();
    let mut elements_out: Vec<String> = Vec::new();
    let mut modified: Vec<String> = Vec::new();

    let make_part = |ops: &mut Vec<Op>,
                     ctx: &mut PlanCtx<'_>,
                     fr: &Frame,
                     extra: Value,
                     sys: Option<EntityId>|
     -> Result<Placed, CommandError> {
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)(prefix(&part.category))?;
        let ports: Vec<PortAt> = part
            .ports
            .iter()
            .map(|p| PortAt {
                owner: id,
                owner_label: sid.to_string(),
                name: p.name.clone(),
                position: fr.apply(p.pos),
                normal: unit3(fr.rot(p.dir)),
                d: p.d,
                gender: p.gender.clone(),
                insertion: p.insertion,
            })
            .collect();
        let pj: Vec<Value> = ports
            .iter()
            .zip(&part.ports)
            .map(|(w, t)| {
                json!({"name": w.name, "position": q3(w.position), "normal": qn(w.normal), "d": mm_num(w.d),
                       "shape": "round", "joint": t.joint, "gender": w.gender, "insertion": mm_num(w.insertion)})
            })
            .collect();
        let mut placement = json!({
            "generator": "gen:bauteil",
            "origin": q3(fr.t),
            "axes": {"x": qn(fr.x), "z": qn(fr.z)},
            "ports": pj,
        });
        if let (Value::Object(m), Value::Object(e)) = (&mut placement, extra) {
            m.extend(e);
        }
        let mut comps = BTreeMap::new();
        comps.insert(
            "catalog_item".into(),
            Component::new(
                1,
                json!({"type": part.type_ref, "size": part.size, "article": part.article}),
            ),
        );
        comps.insert("placement".into(), Component::new(1, placement));
        if let Some(d) = &inp.design {
            comps.insert("design".into(), Component::new(1, json!(d)));
        }
        ops.push(Op::Create {
            id,
            short_id: Some(sid),
            category: part.category.clone(),
            name: None,
            components: comps,
            ref_model: None,
        });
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
        Ok(Placed { id, sid, ports })
    };
    let connect = |ops: &mut Vec<Op>, ctx: &mut PlanCtx<'_>, a: &PortAt, b: &PortAt| {
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "connects".into(),
            from: a.owner,
            from_part: Some(a.name.clone()),
            to: b.owner,
            to_part: Some(b.name.clone()),
            attrs: None,
        });
    };
    // Nippel zwischen zwei female-Ports a → b (a bleibt, b liegt um l weiter).
    let nipple = |ops: &mut Vec<Op>,
                  ctx: &mut PlanCtx<'_>,
                  kit: &Kit,
                  a: &PortAt,
                  b_pos: P3,
                  sys: Option<EntityId>|
     -> Result<(EntityId, ShortId), CommandError> {
        let nk = kit.nipple.as_ref().ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!(
                    "Kein Nippel für {} Ø {}: system.nipple fehlt im Typ",
                    kit.type_ref, kit.size
                ),
            )
            .field("/placement")
            .suggest("library.search", json!({"query": "nippel"}))
        })?;
        let u = unit3(sub3(b_pos, a.position));
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("EL")?;
        let mut comps = BTreeMap::new();
        comps.insert(
            "catalog_item".into(),
            Component::new(
                1,
                json!({"type": nk.type_ref, "size": kit.size, "article": nk.article}),
            ),
        );
        comps.insert(
            "fitting".into(),
            Component::new(1, json!({"kind": "nipple", "params": {"length": mm_num(nk.l)}, "source": {"driven_by": format!("{}.{}", a.owner_label, a.name)}})),
        );
        let pj = |name: &str, pos: P3, n: P3| json!({"name": name, "position": q3(pos), "normal": qn(n), "d": mm_num(kit.d), "shape": "round", "joint": "push", "gender": "male", "insertion": mm_num(nk.insertion)});
        comps.insert(
            "placement".into(),
            Component::new(1, json!({"generator": "gen:verbinder.nippel", "ports": [pj("port[a]", a.position, mul3(u, -1.0)), pj("port[b]", b_pos, u)]})),
        );
        ops.push(Op::Create {
            id,
            short_id: Some(sid),
            category: "fitting".into(),
            name: None,
            components: comps,
            ref_model: None,
        });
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
            from: a.owner,
            from_part: Some(a.name.clone()),
            to: id,
            to_part: Some("port[a]".into()),
            attrs: None,
        });
        Ok((id, sid))
    };
    let joint_kind = |a: &PortAt, b: &PortAt, field: &str| -> Result<bool, CommandError> {
        // true = Nippel nötig, false = direkt (A13)
        if (a.d - b.d).abs() > 1e-6 {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!(
                    "{}.{} hat Ø {} mm, {}.{} Ø {} mm",
                    a.owner_label,
                    a.name,
                    mm_num(a.d),
                    b.owner_label,
                    b.name,
                    mm_num(b.d)
                ),
            )
            .field(field)
            .hint("Grösse des Bauteils an den Kanal anpassen oder eine Reduktion setzen.")
            .suggest("library.list_sizes", json!({"type": part.type_ref})));
        }
        match (a.gender.as_str(), b.gender.as_str()) {
            ("male", "female") | ("female", "male") => Ok(false),
            ("female", "female") => {
                if connectors_none {
                    Err(CommandError::new(
                        ErrorCode::E_PORT_INCOMPATIBLE,
                        "female an female braucht einen Nippel (connectors: none)",
                    )
                    .field(field))
                } else {
                    Ok(true)
                }
            }
            (x, y) => Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!("{x} an {y}: Muffe bzw. Flanschpaar gibt es im Katalog noch nicht"),
            )
            .field(field)
            .suggest("library.search", json!({"query": "muffe"}))),
        }
    };

    let mode;
    let placed: Placed;
    if let Some(ins) = pl.get("insert_into") {
        mode = "insert_into";
        // ── In einen geraden Kanal einsetzen: Kanal teilen ──
        let er = ins["element"].as_str().unwrap_or_default();
        let id = stk_core::cmds::resolve(state, er, "/placement/insert_into/element")?;
        let e = state
            .entity(&id)
            .ok_or_else(|| CommandError::internal("Element fehlt"))?;
        let esid: ShortId = e.short_id.ok_or_else(|| {
            CommandError::validation("/placement/insert_into/element", "Element ohne Kurz-ID")
        })?;
        let ax = e
            .components
            .get("placement")
            .and_then(|c| c.data["axis"].as_array().cloned())
            .unwrap_or_default();
        let item = e.components.get("catalog_item");
        if e.category != "duct" || ax.len() != 2 || item.is_none() {
            return Err(CommandError::validation(
                "/placement/insert_into/element",
                &format!("«{er}» ist kein gerader Kanal"),
            ));
        }
        let v = |k: usize| -> Option<P3> {
            let a = ax.get(k)?.as_array()?;
            Some([
                a.first()?.as_f64()? / 1000.0,
                a.get(1)?.as_f64()? / 1000.0,
                a.get(2)?.as_f64()? / 1000.0,
            ])
        };
        let (Some(a0), Some(a1)) = (v(0), v(1)) else {
            return Err(CommandError::internal("Achse ohne Koordinaten"));
        };
        let len = len3(sub3(a1, a0));
        let u = unit3(sub3(a1, a0));
        let item = item.map(|c| c.data.clone()).unwrap_or_default();
        let dtype = item["type"].as_str().unwrap_or_default().to_string();
        let kit = load_kit_for(&dtype, &item["size"], library)?;
        // Station aus `at`
        let at = &ins["at"];
        let field_at = "/placement/insert_into/at";
        let s = if let Some(r) = at.as_str() {
            let (obj, rest) = r.split_once(".achse.at[mm=").ok_or_else(|| {
                CommandError::validation(
                    field_at,
                    "Stelle als «<EL>.achse.at[mm=…]» oder {\"along\": \"<EL>.achse\", …}",
                )
            })?;
            if stk_core::cmds::resolve(state, obj, field_at)? != id {
                return Err(CommandError::validation(
                    field_at,
                    &format!("Stelle muss auf {er} liegen"),
                ));
            }
            rest.strip_suffix(']')
                .and_then(|x| x.trim().parse::<f64>().ok())
                .ok_or_else(|| CommandError::validation(field_at, "Station in mm angeben"))?
                / 1000.0
        } else if let Some(line) = at.get("along").and_then(Value::as_str) {
            let obj = line.strip_suffix(".achse").ok_or_else(|| {
                CommandError::validation(&format!("{field_at}/along"), "Linie als «<EL>.achse»")
            })?;
            if stk_core::cmds::resolve(state, obj, &format!("{field_at}/along"))? != id {
                return Err(CommandError::validation(
                    &format!("{field_at}/along"),
                    &format!("Linie muss {er}.achse sein"),
                ));
            }
            let dist = snap::length(
                at.get("distance").unwrap_or(&Value::Null),
                &format!("{field_at}/distance"),
            )?;
            match at.get("from").and_then(Value::as_str).unwrap_or("start") {
                "start" => dist,
                "end" => len - dist,
                o => {
                    return Err(CommandError::new(
                        ErrorCode::E_ENUM,
                        format!("from «{o}»: start oder end"),
                    )
                    .field(format!("{field_at}/from")));
                }
            }
        } else {
            let (p, _) = scene.point(at, field_at)?;
            dot(sub3(p, a0), u)
        };
        if part.ports.len() < 2 {
            return Err(CommandError::validation(
                "/type",
                "insert_into braucht ein Bauteil mit zwei Ports (port[a], port[b])",
            ));
        }
        let (ta, tb) = (&part.ports[0], &part.ports[1]);
        let el = sub3(tb.pos, ta.pos);
        let lp = len3(el);
        let anchor_local = match ins["anchor"].as_str().unwrap_or("center") {
            "center" => mul3(add3(ta.pos, tb.pos), 0.5),
            "port_a" => ta.pos,
            "port_b" => tb.pos,
            "install_reference" => {
                return Err(CommandError::validation(
                    "/placement/insert_into/anchor",
                    "anchor «install_reference» folgt mit den Brandschutzklappen",
                ));
            }
            o => {
                return Err(CommandError::new(
                    ErrorCode::E_ENUM,
                    format!("anchor «{o}» gibt es nicht"),
                )
                .field("/placement/insert_into/anchor"));
            }
        };
        let roll = angle_deg(pl.get("roll"), "/placement/roll")?;
        let mut fr = align(el, u, [0.0, 0.0, 1.0], roll);
        let p_at = add3(a0, mul3(u, s));
        fr.t = sub3(p_at, fr.rot(anchor_local));
        let wa = fr.apply(ta.pos);
        let wb = fr.apply(tb.pos);
        let sa = dot(sub3(wa, a0), u);
        let sb = dot(sub3(wb, a0), u);
        let duct_port = |name: &str, pos: P3, n: P3| PortAt {
            owner: id,
            owner_label: esid.to_string(),
            name: name.into(),
            position: pos,
            normal: n,
            d: kit.d,
            gender: kit.duct_gender.clone(),
            insertion: 0.0,
        };
        let pa_probe = PortAt {
            owner: id,
            owner_label: String::new(),
            name: ta.name.clone(),
            position: wa,
            normal: mul3(u, -1.0),
            d: ta.d,
            gender: ta.gender.clone(),
            insertion: ta.insertion,
        };
        let need_a = joint_kind(
            &duct_port("port[b]", wa, u),
            &pa_probe,
            "/placement/insert_into",
        )?;
        let pb_probe = PortAt {
            name: tb.name.clone(),
            position: wb,
            normal: u,
            d: tb.d,
            gender: tb.gender.clone(),
            insertion: tb.insertion,
            ..pa_probe.clone()
        };
        let need_b = joint_kind(
            &duct_port("port[a]", wb, mul3(u, -1.0)),
            &pb_probe,
            "/placement/insert_into",
        )?;
        let nl = kit.nipple.as_ref().map_or(0.0, |n| n.l);
        let end_a = sa - if need_a { nl } else { 0.0 };
        let start_b = sb + if need_b { nl } else { 0.0 };
        if end_a <= 1e-4 || start_b >= len - 1e-4 {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!(
                    "{} (Baulänge {} mm) passt bei {} mm nicht in {esid} (Achse {} mm)",
                    part.type_ref,
                    mm_num(lp),
                    mm_num(s),
                    mm_num(len)
                ),
            )
            .field(field_at)
            .hint("Stelle weiter von den Enden weg legen."));
        }
        let sys = explicit_sys.or_else(|| subsystem_of(state, &id));
        // Kanal kürzen (Kopf) und Rest als neues Element (Schwanz)
        let pc = e
            .components
            .get("placement")
            .ok_or_else(|| CommandError::internal("placement fehlt"))?;
        let pa_end = add3(a0, mul3(u, end_a));
        let pb_start = add3(a0, mul3(u, start_b));
        let ports_old = pc.data["ports"].as_array().cloned().unwrap_or_default();
        if ports_old.iter().any(|p| {
            p["station"]
                .as_f64()
                .is_some_and(|st| st / 1000.0 > end_a - 1e-6)
        }) {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!(
                    "Auf {esid} sitzt hinter der Stelle ein Abzweig; Teilen über Abzweige folgt"
                ),
            )
            .field(field_at));
        }
        let port_json = |name: &str, pos: P3, n: P3| json!({"name": name, "position": q3(pos), "normal": qn(n), "d": mm_num(kit.d), "shape": "round", "joint": "push", "gender": kit.duct_gender, "insertion": 0.0});
        let mut head_ports: Vec<Value> = ports_old
            .iter()
            .filter(|p| p["name"] != "port[b]")
            .cloned()
            .collect();
        head_ports.push(port_json("port[b]", pa_end, u));
        let patch = json!({"axis": [q3(a0), q3(pa_end)], "ports": head_ports});
        let post =
            Component::new(pc.v, stk_core::ops::merge_patch(&pc.data, &patch)).hash("placement");
        ops.push(Op::Set {
            id,
            key: "placement".into(),
            patch,
            pre: pc.hash("placement"),
            post,
        });
        modified.push(esid.to_string());
        let tid = (ctx.new_id)();
        let tsid = (ctx.new_short)("EL")?;
        let mut comps = BTreeMap::new();
        comps.insert("catalog_item".into(), Component::new(1, item.clone()));
        if let Some(r) = e.components.get("run") {
            comps.insert("run".into(), Component::new(1, r.data.clone()));
        }
        comps.insert(
            "placement".into(),
            Component::new(1, json!({"generator": pc.data["generator"], "axis": [q3(pb_start), q3(a1)],
                "ports": [port_json("port[a]", pb_start, mul3(u, -1.0)), port_json("port[b]", a1, u)]})),
        );
        ops.push(Op::Create {
            id: tid,
            short_id: Some(tsid),
            category: "duct".into(),
            name: None,
            components: comps,
            ref_model: None,
        });
        if let Some(sy) = subsystem_of(state, &id) {
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "part_of".into(),
                from: tid,
                from_part: None,
                to: sy,
                to_part: None,
                attrs: None,
            });
        }
        // Verbindungen am alten Ende an den Schwanz hängen
        for r in state.relations.values().filter(|r| {
            r.rtype == "connects"
                && ((r.from == id && r.from_part.as_deref() == Some("port[b]"))
                    || (r.to == id && r.to_part.as_deref() == Some("port[b]")))
        }) {
            ops.push(Op::Unrelate {
                rel_id: r.id,
                pre: r.hash(),
            });
            let (from, to) = if r.from == id {
                (tid, r.to)
            } else {
                (r.from, tid)
            };
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "connects".into(),
                from,
                from_part: r.from_part.clone(),
                to,
                to_part: r.to_part.clone(),
                attrs: r.attrs.clone(),
            });
        }
        placed = make_part(
            &mut ops,
            ctx,
            &fr,
            json!({"insert_into": {"element": esid.to_string(), "station": mm_num(s), "anchor": ins["anchor"].as_str().unwrap_or("center")}}),
            sys,
        )?;
        let head_b = duct_port("port[b]", pa_end, u);
        let tail_a = PortAt {
            owner: tid,
            owner_label: tsid.to_string(),
            ..duct_port("port[a]", pb_start, mul3(u, -1.0))
        };
        let (pp_a, pp_b) = (&placed.ports[0], &placed.ports[1]);
        if need_a {
            let (nid, nsid) = nipple(&mut ops, ctx, &kit, &head_b, pp_a.position, sys)?;
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "connects".into(),
                from: nid,
                from_part: Some("port[b]".into()),
                to: placed.id,
                to_part: Some(pp_a.name.clone()),
                attrs: None,
            });
            connectors_out.push(json!({"id": nsid.to_string(), "kind": "nipple", "between": [esid.to_string(), placed.sid.to_string()], "article": kit.nipple.as_ref().and_then(|n| n.article.clone())}));
        } else {
            connect(&mut ops, ctx, &head_b, pp_a);
        }
        if need_b {
            let (nid, nsid) = nipple(&mut ops, ctx, &kit, pp_b, pb_start, sys)?;
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "connects".into(),
                from: nid,
                from_part: Some("port[b]".into()),
                to: tid,
                to_part: Some("port[a]".into()),
                attrs: None,
            });
            connectors_out.push(json!({"id": nsid.to_string(), "kind": "nipple", "between": [placed.sid.to_string(), tsid.to_string()], "article": kit.nipple.as_ref().and_then(|n| n.article.clone())}));
        } else {
            connect(&mut ops, ctx, pp_b, &tail_a);
        }
        elements_out.push(tsid.to_string());
        notes.push(format!(
            "{} in {esid} bei {} mm eingesetzt; {esid} gekürzt, Rest als {tsid}",
            placed.sid,
            mm_num(s)
        ));
    } else if let Some(c) = pl.get("connector").and_then(Value::as_str) {
        mode = "connector";
        // ── An einen offenen Port stecken ──
        let target = scene.port(c, "/placement/connector")?;
        if scene.port_taken(&target) {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!("{c} ist schon verbunden"),
            )
            .field("/placement/connector")
            .suggest("network.open_ends", json!({})));
        }
        let ta = &part.ports[0];
        let probe = PortAt {
            owner: target.owner,
            owner_label: String::new(),
            name: ta.name.clone(),
            position: target.position,
            normal: mul3(target.normal, -1.0),
            d: ta.d,
            gender: ta.gender.clone(),
            insertion: ta.insertion,
        };
        let need = joint_kind(&target, &probe, "/placement/connector")?;
        let sys = explicit_sys.or_else(|| subsystem_of(state, &target.owner));
        let kit = if need {
            let dt = state
                .entity(&target.owner)
                .and_then(|e| e.components.get("catalog_item"))
                .and_then(|c| c.data["type"].as_str().map(str::to_string))
                .ok_or_else(|| CommandError::internal("Port ohne Katalogtyp"))?;
            let size = crate::polyline::size_for_d(&dt, target.d, library, "/placement/connector")?;
            Some(load_kit_for(&dt, &json!(size), library)?)
        } else {
            None
        };
        let nl = kit
            .as_ref()
            .and_then(|k| k.nipple.as_ref())
            .map_or(0.0, |n| n.l);
        let seat = add3(target.position, mul3(unit3(target.normal), nl));
        let rot = angle_deg(pl.get("rotation"), "/placement/rotation")?;
        let mut fr = align(ta.dir, mul3(target.normal, -1.0), [0.0, 0.0, 1.0], rot);
        fr.t = sub3(seat, fr.rot(ta.pos));
        placed = make_part(&mut ops, ctx, &fr, json!({"connector": c}), sys)?;
        let pp = &placed.ports[0];
        if let Some(kit) = &kit {
            let (nid, nsid) = nipple(&mut ops, ctx, kit, &target, pp.position, sys)?;
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "connects".into(),
                from: nid,
                from_part: Some("port[b]".into()),
                to: placed.id,
                to_part: Some(pp.name.clone()),
                attrs: None,
            });
            connectors_out.push(json!({"id": nsid.to_string(), "kind": "nipple", "between": [target.owner_label, placed.sid.to_string()], "article": kit.nipple.as_ref().and_then(|n| n.article.clone())}));
        } else {
            connect(&mut ops, ctx, &target, pp);
        }
        notes.push(format!("{} an {c} gesteckt", placed.sid));
    } else if let Some(pt) = pl.get("point") {
        mode = "point";
        // ── Frei an einen Punkt, Höhe über HeightSpec, optional in einen Host ──
        let (p, has_z) = scene.point(pt, "/placement/point")?;
        let z = match pl.get("height") {
            Some(h) => {
                let edge = h["edge"].as_str().unwrap_or("bottom");
                let off = match h.get("offset") {
                    Some(o) => snap::length(o, "/placement/height/offset")?,
                    None => 0.0,
                };
                let (dz, dname, _) = scene.datum_z(&h["datum"], "/placement/height/datum")?;
                let ze = dz + off;
                let origin_z = match edge {
                    "bottom" => ze,
                    "top" | "axis" => {
                        let hh = part.h.ok_or_else(|| {
                            CommandError::validation(
                                "/placement/height/edge",
                                &format!(
                                    "{} hat keine Bauhöhe (Spalte h); Kante «bottom» verwenden",
                                    part.type_ref
                                ),
                            )
                        })?;
                        if edge == "top" {
                            ze - hh
                        } else {
                            ze - hh / 2.0
                        }
                    }
                    o => {
                        return Err(CommandError::new(
                            ErrorCode::E_ENUM,
                            format!("Kante «{o}» gibt es nicht"),
                        )
                        .field("/placement/height/edge"));
                    }
                };
                let kname = match edge {
                    "top" => "OK",
                    "bottom" => "UK",
                    _ => "Achse",
                };
                let base = scene.level_base(ze).map_or(0.0, |(_, b)| b);
                notes.push(format!(
                    "{kname} = {} {} → {} (gebunden)",
                    dname
                        .replace(".uk", " UK")
                        .replace(".ok", " OK")
                        .replace(".ffb", " FBOK"),
                    signed_mm(off),
                    kote(ze - base)
                ));
                origin_z
            }
            None if has_z => p[2],
            None => {
                return Err(CommandError::validation(
                    "/placement/height",
                    "Höhe angeben (height) oder Punkt mit z (xyz)",
                ));
            }
        };
        let rot = angle_deg(pl.get("rotation"), "/placement/rotation")?;
        let (c, s) = (libm::cos(rot.to_radians()), libm::sin(rot.to_radians()));
        let fr = Frame {
            x: [c, s, 0.0],
            y: [-s, c, 0.0],
            z: [0.0, 0.0, 1.0],
            t: [p[0], p[1], z],
        };
        // Host als Feld vom Typ EntityId (A20: auch Objekte der Referenzschicht hosten; eine
        // Beziehung mit Quelle in der Referenzschicht wäre schreibgeschützt).
        let host = match pl.get("host").and_then(Value::as_str) {
            Some(h) => Some((
                stk_core::cmds::resolve(state, h, "/placement/host")?,
                h.to_string(),
            )),
            None => None,
        };
        placed = make_part(
            &mut ops,
            ctx,
            &fr,
            json!({"point": pt, "height": pl.get("height"), "host": host.as_ref().map(|(id, _)| json!(id))}),
            explicit_sys,
        )?;
        if let Some((_, h)) = &host {
            notes.push(format!("Host {h} (Feld placement.host, A20)"));
        }
        if explicit_sys.is_none() {
            notes.push("Ohne system: Bauteil gehört noch zu keinem Teilsystem".into());
        }
    } else {
        return Err(CommandError::validation(
            "/placement",
            "Lage als point, connector oder insert_into angeben",
        ));
    }

    let ports_open: Vec<String> = placed
        .ports
        .iter()
        .enumerate()
        .filter(|(k, _)| match mode {
            "insert_into" => *k > 1,
            "connector" => *k > 0,
            _ => true,
        })
        .map(|(_, p)| format!("{}.{}", placed.sid, p.name))
        .collect();
    let summary = format!(
        "+1 {} {} {} ({}), +{} Verbinder{}",
        part.category,
        part.type_ref,
        part.size,
        placed.sid,
        connectors_out.len(),
        if modified.is_empty() {
            String::new()
        } else {
            format!(", {} geteilt", modified.join(", "))
        }
    );
    if part.untrusted {
        notes.push("Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen".into());
    }
    notes.push(summary);
    Ok(Planned {
        ops,
        result: json!({
            "id": placed.sid.to_string(),
            "placement": mode,
            "elements": elements_out,
            "connectors": connectors_out,
            "ports": placed.ports.iter().map(|p| json!({"name": format!("{}.{}", placed.sid, p.name), "position": q3(p.position), "normal": qn(p.normal), "d": mm_num(p.d)})).collect::<Vec<_>>(),
            "ports_open": ports_open,
        }),
        untrusted: if part.untrusted {
            vec!["/connectors".into()]
        } else {
            vec![]
        },
        notes,
        next: vec!["connector_connect".into(), "network_open_ends".into()],
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_maps_direction_and_keeps_up() {
        // lokal x → Welt y, z bleibt oben
        let f = align([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.0);
        assert!(len3(sub3(f.rot([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0])) < 1e-12);
        assert!(len3(sub3(f.rot([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0])) < 1e-12);
        // lokal z (Stutzen oben) → Welt z (Port zeigt nach unten, Bauteil hängt darunter)
        let f = align([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], 0.0);
        assert!(len3(sub3(f.rot([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0])) < 1e-12);
        // Drehung um die Hauptrichtung
        let f = align([1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0);
        assert!(len3(sub3(f.rot([0.0, 0.0, 1.0]), [0.0, -1.0, 0.0])) < 1e-12);
    }

    #[test]
    fn value_refs() {
        let row = json!({"values": {"l": "300 mm", "h": "250 mm"}});
        assert_eq!(val_m(&json!("40 mm"), &row), Some(0.04));
        assert_eq!(val_m(&json!({"column": "l"}), &row), Some(0.3));
        let v = val_m(&json!({"column": "l", "factor": 0.5, "add": "10 mm"}), &row).expect("v");
        assert!((v - 0.16).abs() < 1e-12);
        assert_eq!(val_m(&json!({"column": "x"}), &row), None);
    }
}
