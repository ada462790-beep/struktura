//! Etagenbogen (A23, `FittingPolicy.offset`, Paket 22): Versatz eines Kanals um `delta` quer zur
//! Laufrichtung mit zwei Bögen gleichen Winkels und einem schrägen Rohrstück dazwischen.
//!
//! Ebene Geometrie in Laufrichtung `x` und Versatzrichtung `w` (m). Die Achse ist eine Polylinie
//! mit den Ecken `V1 = (x1, 0)` und `V2 = (x2, delta)`; an jeder Ecke sitzt ein Bogen mit Radius
//! `r` und Winkel `alpha`. Tangentenlänge je Bogen `t = r·tan(alpha/2)`, Stutzen `insertion`.
//! Zwischen den Bögen liegt ein Rohr mit Achslänge `L12 − 2·t − 2·insertion` (Stutzenspitzen).

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, ShortId};

use crate::features::P3;
use crate::polyline::{
    ChainIn, Hull, Vertex, add3, apply_lateral, build_chain, clash, len_json, len3, load_kit_for,
    mul3, sub3, unit3,
};
use crate::scene::{Scene, kote, signed_mm};
use crate::snap;

/// Kürzestes Rohrstück zwischen zwei Bögen (Achse), solange der Katalog keines nennt: 1 mm.
pub const MIN_PIECE: f64 = 0.001;

/// Wahl des Winkels (C §6.0.1 `FittingPolicy.offset`, ohne `offset_piece`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnglePolicy {
    /// Flachster Winkel der Reihe, der in die verfügbare Länge passt.
    Flattest,
    /// Fester Winkel in Grad.
    Fixed(f64),
}

/// Bogenwerte aus dem Katalog (m, Grad).
#[derive(Debug, Clone)]
pub struct BendData {
    pub r: f64,
    pub insertion: f64,
    pub angles: Vec<f64>,
}

/// Ergebnis: Ecken und Längen in m.
#[derive(Debug, Clone, PartialEq)]
pub struct Etage {
    pub alpha: f64,
    /// Lage der ersten Ecke ab Beginn der verfügbaren Strecke.
    pub x1: f64,
    /// Lage der zweiten Ecke.
    pub x2: f64,
    /// Länge in Laufrichtung von der ersten bis zur letzten Stutzenspitze.
    pub run: f64,
    /// Achslänge des schrägen Rohrs zwischen den Stutzenspitzen.
    pub piece_axis: f64,
}

/// Geometrie für einen Winkel, ohne Prüfung der verfügbaren Länge.
pub fn for_angle(delta: f64, alpha_deg: f64, b: &BendData) -> Option<Etage> {
    let a = alpha_deg.to_radians();
    let (s, c) = (libm::sin(a), libm::cos(a));
    if s <= 0.0 || delta <= 0.0 {
        return None;
    }
    let t = b.r * libm::tan(a / 2.0);
    let l12 = delta / s; // Abstand der Ecken
    let piece_axis = l12 - 2.0 * t - 2.0 * b.insertion;
    if piece_axis < MIN_PIECE - 1e-12 {
        return None;
    }
    // Von der äusseren Stutzenspitze des ersten Bogens bis zur Ecke: t + insertion.
    let lead = t + b.insertion;
    let x1 = lead;
    let x2 = x1 + l12 * c;
    Some(Etage {
        alpha: alpha_deg,
        x1,
        x2,
        run: x2 + lead,
        piece_axis,
    })
}

/// Wählt den Winkel nach `policy` und prüft, dass der Versatz in `avail` passt.
pub fn plan(
    delta: f64,
    avail: f64,
    b: &BendData,
    policy: AnglePolicy,
) -> Result<Etage, CommandError> {
    if delta <= 0.0 {
        return Err(CommandError::validation(
            "/height",
            "Kein Versatz: neue Lage gleich der alten",
        ));
    }
    let mut angles: Vec<f64> = match policy {
        AnglePolicy::Flattest => b.angles.clone(),
        AnglePolicy::Fixed(a) => {
            if !b.angles.iter().any(|x| (x - a).abs() <= 0.01) {
                return Err(CommandError::new(
                    ErrorCode::E_NO_FITTING,
                    format!("Kein Bogen {a}° in der Winkelreihe"),
                )
                .field("/fittings/offset")
                .hint(format!(
                    "Verfügbare Winkel: {}",
                    b.angles
                        .iter()
                        .map(|x| format!("{x}°"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
            vec![a]
        }
    };
    angles.sort_by(f64::total_cmp);
    let mut best_need: Option<f64> = None;
    for a in angles {
        let Some(e) = for_angle(delta, a, b) else {
            continue;
        };
        if e.run <= avail + 1e-9 {
            return Ok(e);
        }
        best_need = Some(best_need.map_or(e.run, |n: f64| n.min(e.run)));
    }
    let need = best_need;
    Err(CommandError::new(
        ErrorCode::E_DOES_NOT_FIT,
        match need {
            Some(n) => format!(
                "Etagenbogen braucht mindestens {} mm Länge, verfügbar sind {} mm",
                crate::scene::mm_num(n),
                crate::scene::mm_num(avail)
            ),
            None => format!(
                "Versatz {} mm ist mit diesen Bögen nicht möglich (Stück zwischen den Bögen zu kurz)",
                crate::scene::mm_num(delta)
            ),
        },
    )
    .field("/fittings/offset")
    .hint("Längeren Abschnitt wählen, steileren Winkel zulassen oder ein Etagenstück aus dem Katalog nehmen.")
    .suggest("library.search", json!({"query": "etagenstück"})))
}

// ───────────────────────────── Befehl duct.offset ─────────────────────────────

/// Kanalabschnitt in Höhe und/oder Seite versetzen (Etagenbögen nach `fittings.offset`).
///
/// Felder freigegeben vom Auftraggeber am 15.12.2026: `element`, `from`/`to` als Achsstationen
/// (`EL-….achse.at[mm=…]`), `height` (HeightSpec), `lateral` (LateralSpec), `fittings`
/// (FittingPolicy, wirksam `offset`).
#[command(name = "duct.offset", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuctOffset {
    pub element: String,
    pub from: String,
    pub to: Option<String>,
    pub height: Option<Value>,
    pub lateral: Option<Value>,
    pub fittings: Option<Value>,
}

impl JsonSchema for DuctOffset {
    fn schema_name() -> Cow<'static, str> {
        "DuctOffset".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "required": ["element", "from"],
            "anyOf": [{"required": ["height"]}, {"required": ["lateral"]}],
            "properties": {
                "element":  {"$ref": "struktura://schema/ref/entity", "description": "gerader Kanal, z. B. 'EL-0001'"},
                "from":     {"type": "string", "pattern": "\\.achse\\.at\\[mm=", "description": "Achsstation, ab der der Kanal in der neuen Lage liegt, z. B. 'EL-0001.achse.at[mm=4000]' (mm ab port[a])"},
                "to":       {"type": "string", "pattern": "\\.achse\\.at\\[mm=", "description": "Achsstation, bis zu der der Kanal in der neuen Lage liegt; ohne to bis zum Ende"},
                "height":   {"$ref": "struktura://schema/place/v1#/$defs/HeightSpec"},
                "lateral":  {"$ref": "struktura://schema/place/v1#/$defs/LateralSpec"},
                "fittings": {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for DuctOffset {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "duct.offset läuft nur über die Sitzung (braucht Bibliothek und Referenzschicht)",
        ))
    }
}

/// Planer: die Bibliothek wird erst im Planen geöffnet, weil Typ und Grösse am Element hängen.
#[derive(Debug, Default)]
pub struct DuctOffsetPlanner;

struct Prep {
    library: Option<std::path::PathBuf>,
}

impl ExternalPlanner for DuctOffsetPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: DuctOffset = serde_json::from_value(input.clone())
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
            .map_err(|_| CommandError::internal("duct.offset: falsche Vorbereitung"))?;
        let inp: DuctOffset = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_offset(&inp, prep.library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

/// «EL-0001.achse.at[mm=4000]» → (Objekt, Station in m).
fn station(r: &str, field: &str) -> Result<(String, f64), CommandError> {
    let bad = || {
        CommandError::validation(
            field,
            &format!("«{r}»: Achsstation als «<EL>.achse.at[mm=…]» angeben"),
        )
    };
    let (obj, rest) = r.split_once(".achse.at[mm=").ok_or_else(bad)?;
    let num = rest.strip_suffix(']').ok_or_else(bad)?;
    let mm: f64 = num.trim().parse().map_err(|_| bad())?;
    if !mm.is_finite() {
        return Err(bad());
    }
    Ok((obj.to_string(), mm / 1000.0))
}

fn v3mm(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()? / 1000.0,
        a.get(1)?.as_f64()? / 1000.0,
        a.get(2)?.as_f64()? / 1000.0,
    ])
}

#[allow(clippy::too_many_lines)]
fn plan_offset(
    inp: &DuctOffset,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    let mut warnings: Vec<Value> = Vec::new();

    // Element
    let id = stk_core::cmds::resolve(state, &inp.element, "/element")?;
    let e = state
        .entity(&id)
        .ok_or_else(|| CommandError::internal("Element fehlt"))?;
    let sid: ShortId = e
        .short_id
        .ok_or_else(|| CommandError::validation("/element", "Element ohne Kurz-ID"))?;
    let placement = e.components.get("placement").map(|c| &c.data);
    let axis = placement.and_then(|p| p["axis"].as_array());
    let (Some(item), Some(axis)) = (e.components.get("catalog_item"), axis) else {
        return Err(CommandError::validation(
            "/element",
            &format!("«{}» ist kein gerader Kanal aus dem Katalog", inp.element),
        ));
    };
    if e.category != "duct" || axis.len() != 2 {
        return Err(CommandError::validation(
            "/element",
            &format!(
                "«{}» ist kein gerader Kanal (Kategorie {})",
                inp.element, e.category
            ),
        ));
    }
    let (Some(a), Some(b)) = (v3mm(&axis[0]), v3mm(&axis[1])) else {
        return Err(CommandError::internal("Achse ohne Koordinaten"));
    };
    let len = len3(sub3(b, a));
    let u = unit3(sub3(b, a));
    if u[2].abs() > 1e-6 {
        return Err(CommandError::validation(
            "/element",
            "duct.offset versetzt vorerst nur waagrechte Kanäle",
        ));
    }
    let type_ref = item.data["type"].as_str().unwrap_or_default().to_string();
    let kit = load_kit_for(&type_ref, &item.data["size"], library)?;
    let mut notes: Vec<String> = kit.notes.clone();
    let run = e
        .components
        .get("run")
        .map_or(json!({}), |c| c.data.clone());
    let insulation = run.get("insulation").cloned().unwrap_or(Value::Null);
    let ins = match &insulation {
        Value::Null => 0.0,
        v => snap::length(v.get("thickness").unwrap_or(&Value::Null), "/element")?,
    };
    let hull = Hull {
        body: kit.d / 2.0,
        ins,
        bottom: kit.allowance_bottom,
        side: kit.allowance_side,
    };
    let sys = state
        .relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == id)
        .map(|r| r.to)
        .ok_or_else(|| {
            CommandError::validation("/element", "Element gehört zu keinem Teilsystem")
        })?;
    let sys_label = state
        .entity(&sys)
        .and_then(|s| s.name.clone())
        .unwrap_or_default();

    // Stationen
    let same = |obj: &str, field: &str| -> Result<(), CommandError> {
        let oid = stk_core::cmds::resolve(state, obj, field)?;
        if oid != id {
            return Err(CommandError::validation(
                field,
                &format!("Station muss auf {} liegen", inp.element),
            ));
        }
        Ok(())
    };
    let (fo, s_from) = station(&inp.from, "/from")?;
    same(&fo, "/from")?;
    let s_to = match &inp.to {
        Some(t) => {
            let (to_o, s) = station(t, "/to")?;
            same(&to_o, "/to")?;
            Some(s)
        }
        None => None,
    };
    let out_of = |s: f64, field: &str| {
        CommandError::new(
            ErrorCode::E_OUT_OF_RANGE,
            format!(
                "Station {} mm liegt nicht auf {} (Achse 0 … {} mm)",
                crate::scene::mm_num(s),
                sid,
                crate::scene::mm_num(len)
            ),
        )
        .field(field)
    };
    if s_from <= 0.0 || s_from >= len {
        return Err(out_of(s_from, "/from"));
    }
    if let Some(t) = s_to {
        if t <= 0.0 || t >= len {
            return Err(out_of(t, "/to"));
        }
        if t <= s_from + 1e-4 {
            return Err(CommandError::validation("/to", "to muss nach from liegen"));
        }
    }

    // Neue Lage: Höhe
    let mut target_z = a[2];
    let mut binding: Option<(String, String, String)> = None;
    if let Some(h) = &inp.height {
        let edge = h["edge"].as_str().unwrap_or("axis");
        let envelope = h["envelope"].as_str().unwrap_or("body");
        if envelope == "insulation" && ins == 0.0 {
            return Err(CommandError::validation(
                "/height/envelope",
                "Hülle «insulation» braucht eine Dämmung",
            ));
        }
        let offset = match h.get("offset") {
            Some(o) => snap::length(o, "/height/offset")?,
            None => 0.0,
        };
        let (dz, dname, _) = scene.datum_z(&h["datum"], "/height/datum")?;
        let shift = if dname.contains(".port[") {
            0.0
        } else {
            hull.edge_shift(edge, envelope, "/height/edge")?
        };
        target_z = dz + offset - shift;
        let kname = match edge {
            "top" => "OK",
            "bottom" => "UK",
            _ => "Achse",
        };
        let dtext = if let Some(o) = dname.strip_suffix(".uk") {
            format!("UK {o}")
        } else if let Some(o) = dname.strip_suffix(".ok") {
            format!("OK {o}")
        } else {
            dname.replace(".ffb", " FBOK")
        };
        let env_txt = match envelope {
            "mounting" => " (Montagehülle)",
            "insulation" => " (Dämmung)",
            _ => "",
        };
        binding = Some((
            edge.to_string(),
            envelope.to_string(),
            format!("{kname}{env_txt} = {dtext} {}", signed_mm(offset)),
        ));
    }
    // Neue Lage: Seite
    let mut lat_shift = [0.0, 0.0, 0.0];
    if let Some(lat) = &inp.lateral {
        let datum = lat["datum"].as_str().ok_or_else(|| {
            CommandError::validation("/lateral/datum", "Bezug als Referenz angeben")
        })?;
        let line = scene.lateral_line(datum, "/lateral/datum")?;
        let dist = snap::length(
            lat.get("distance").unwrap_or(&Value::Null),
            "/lateral/distance",
        )?;
        if dist < 0.0 {
            return Err(CommandError::validation(
                "/lateral/distance",
                "Abstand ≥ 0 angeben",
            ));
        }
        let side_r = hull.body + hull.ins;
        let axis_off = match lat["edge"].as_str().unwrap_or("side_near") {
            "axis" => dist,
            "side_near" => dist + side_r,
            "side_far" => dist - side_r,
            o => {
                return Err(CommandError::new(
                    ErrorCode::E_ENUM,
                    format!("Kante «{o}» gibt es nicht"),
                )
                .field("/lateral/edge"));
            }
        };
        let mut two = vec![Vertex { p: a, port: None }, Vertex { p: b, port: None }];
        apply_lateral(&mut two, &line, axis_off).map_err(|e| {
            let f = e
                .field
                .clone()
                .unwrap_or_default()
                .replace("/route/lateral", "/lateral");
            e.field(f)
        })?;
        lat_shift = sub3(two[0].p, a);
        notes.push(format!(
            "Achse {} mm vor {datum} (gebunden)",
            crate::scene::mm_num(axis_off)
        ));
    }
    let w = [lat_shift[0], lat_shift[1], target_z - a[2]];
    let delta = len3(w);
    if delta < 1e-4 {
        return Err(CommandError::validation(
            if inp.height.is_some() {
                "/height"
            } else {
                "/lateral"
            },
            "Kein Versatz: die neue Lage ist gleich der alten",
        ));
    }

    // Winkel
    let pol = inp.fittings.clone().unwrap_or(json!({}));
    let policy =
        match pol["offset"].as_str().unwrap_or("flattest") {
            "flattest" => AnglePolicy::Flattest,
            "offset_piece" => {
                return Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!("Kein Etagenstück für {} Ø {} im Katalog", kit.type_ref, kit.size),
            )
            .field("/fittings/offset")
            .hint("Etagenbogen aus zwei Bögen nehmen: offset «flattest» oder ein Winkel der Reihe.")
            .suggest("library.search", json!({"query": "etagenstück"})));
            }
            other => {
                let deg = other.trim_end_matches('°').parse::<f64>().map_err(|_| {
                    CommandError::new(ErrorCode::E_ENUM, format!("offset «{other}» gibt es nicht"))
                        .field("/fittings/offset")
                })?;
                AnglePolicy::Fixed(deg)
            }
        };
    let bk = kit.bend.as_ref().ok_or_else(|| {
        CommandError::new(
            ErrorCode::E_NO_FITTING,
            format!(
                "Kein Bogen für {} Ø {}: system.bend fehlt im Typ",
                kit.type_ref, kit.size
            ),
        )
        .field("/fittings/offset")
        .suggest("library.search", json!({"query": "bogen"}))
    })?;
    let bd = BendData {
        r: bk.r,
        insertion: bk.insertion,
        angles: bk.angles.clone(),
    };
    // Verfügbare Länge: vor `from` bzw. nach `to` muss ein Stück Kanal bleiben.
    let avail = match s_to {
        Some(t) => (s_from - MIN_PIECE).min(len - t - MIN_PIECE),
        None => s_from - MIN_PIECE,
    };
    let et = plan(delta, avail, &bd, policy)?;
    let ar = et.alpha.to_radians();
    let lead = et.x1;
    let l12 = delta / libm::sin(ar);
    let step = l12 * libm::cos(ar);
    let at = |s: f64| add3(a, mul3(u, s));
    let shifted = |p: P3| add3(p, w);
    let mut pts: Vec<P3> = vec![a];
    pts.push(at(s_from - lead - step));
    pts.push(shifted(at(s_from - lead)));
    match s_to {
        Some(t) => {
            pts.push(shifted(at(t + lead)));
            pts.push(at(t + lead + step));
            pts.push(b);
        }
        None => pts.push(shifted(b)),
    }
    // Bei 90° fallen Lage-Ecken in Laufrichtung zusammen; das ist gewollt.
    let verts: Vec<Vertex> = pts.iter().map(|p| Vertex { p: *p, port: None }).collect();

    // Bisherige Anschlüsse am Ende
    let port_b_rels: Vec<_> = state
        .relations
        .values()
        .filter(|r| {
            r.rtype == "connects"
                && ((r.from == id && r.from_part.as_deref() == Some("port[b]"))
                    || (r.to == id && r.to_part.as_deref() == Some("port[b]")))
        })
        .cloned()
        .collect();
    if s_to.is_none() && !port_b_rels.is_empty() {
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!("{sid}.port[b] ist verbunden; ohne to würde das Ende verschoben"),
        )
        .field("/to")
        .hint("Mit to angeben, wo der Kanal in die alte Lage zurückkehrt."));
    }

    let chain = build_chain(
        &ChainIn {
            state,
            kit: &kit,
            verts: &verts,
            sys,
            run_data: run.clone(),
            insulation: insulation.clone(),
            mode: pol["mode"].as_str().unwrap_or("auto"),
            connectors: pol["connectors"].as_str().unwrap_or("auto"),
            reuse_first: Some((id, sid)),
            field: "/from",
        },
        ctx,
    )?;
    let mut ops = chain.ops;
    let ids = chain.ids;
    // Laufdaten: verschobenes Stück mit dem neuen Bezug, Schrägstücke ohne Bezug.
    let shifted_idx = 2usize;
    for op in &mut ops {
        if let Op::Create {
            id: cid,
            components,
            ..
        } = op
            && let Some(k) = ids.iter().position(|(i, _)| i == cid)
        {
            let data = if k == shifted_idx {
                json!({"height": inp.height, "lateral": inp.lateral.clone().or_else(|| run.get("lateral").cloned()), "insulation": insulation})
            } else {
                json!({"height": null, "lateral": null, "insulation": insulation})
            };
            let data = if k > shifted_idx && k == ids.len() - 1 && s_to.is_some() {
                run.clone()
            } else {
                data
            };
            components.insert("run".into(), Component::new(1, data));
        }
    }
    // Anschlüsse von port[b] an das neue Endstück hängen.
    let (tail, tail_sid) = ids[ids.len() - 1];
    for r in &port_b_rels {
        ops.push(Op::Unrelate {
            rel_id: r.id,
            pre: r.hash(),
        });
        let (from, from_part, to, to_part) = if r.from == id {
            (tail, r.from_part.clone(), r.to, r.to_part.clone())
        } else {
            (r.from, r.from_part.clone(), tail, r.to_part.clone())
        };
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "connects".into(),
            from,
            from_part,
            to,
            to_part,
            attrs: r.attrs.clone(),
        });
    }

    let base = scene.level_base(a[2]).map_or(0.0, |(_, z)| z);
    let mut heights = Vec::new();
    let (s_a, _) = chain.segs[shifted_idx];
    if let Some((edge, envelope, satz)) = &binding {
        let sh = hull.edge_shift(edge, envelope, "/height/edge")?;
        heights.push(json!({"element": ids[shifted_idx].1.to_string(), "edge": edge, "envelope": envelope, "z": len_json(s_a[2] + sh - base), "binding": satz}));
        notes.insert(
            0,
            format!("{satz} → {} (gebunden)", kote(s_a[2] + sh - base)),
        );
    }
    let obstacles = scene.obstacles();
    for ((p, q), (_, esid)) in chain.segs.iter().zip(&ids) {
        for ob in &obstacles {
            if let Some(wv) = clash(*p, *q, &hull, ob, esid, base) {
                warnings.push(wv);
            }
        }
    }
    let rule = format!(
        "Versatz {} mm → Etagenbogen aus 2 Bögen {}° ({})",
        crate::scene::mm_num(delta),
        et.alpha,
        match policy {
            AnglePolicy::Flattest => "flachster Winkel, der passt",
            AnglePolicy::Fixed(_) => "Winkel vorgegeben",
        }
    );
    let n_etagen = if s_to.is_some() { 2 } else { 1 };
    let summary = format!(
        "{sid} versetzt: +{} Kanäle, +{} Bögen {}° ({sys_label})",
        ids.len() - 1,
        chain.fittings_out.len(),
        et.alpha
    );
    notes.push(rule.clone());
    if kit.untrusted {
        notes.push("Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen".into());
    }
    notes.push(summary);
    let untrusted = if kit.untrusted {
        vec!["/fittings".to_string()]
    } else {
        vec![]
    };
    Ok(Planned {
        ops,
        result: json!({
            "element": sid.to_string(),
            "elements": ids.iter().map(|(_, s)| s.to_string()).collect::<Vec<_>>(),
            "offset": {
                "delta": len_json(delta),
                "angle": format!("{}°", et.alpha),
                "etagen": n_etagen,
                "length_per_etage": len_json(et.run),
                "rule": rule,
            },
            "fittings": chain.fittings_out,
            "connectors": chain.connectors_out,
            "ports_open": if port_b_rels.is_empty() && s_to.is_none() { vec![format!("{tail_sid}.port[b]")] } else { vec![] },
            "heights": heights,
            "lengths": chain.lengths,
        }),
        untrusted,
        warnings,
        notes,
        next: vec!["model_get".into(), "connector_connect".into()],
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bend() -> BendData {
        // Testkatalog rund Ø 250: R = 250 mm, Einstecktiefe 40 mm, Winkel 15…90°.
        BendData {
            r: 0.25,
            insertion: 0.04,
            angles: vec![15.0, 30.0, 45.0, 60.0, 90.0],
        }
    }

    #[test]
    fn rise_and_run_close() {
        let b = bend();
        for a in [15.0, 30.0, 45.0, 60.0, 90.0] {
            let Some(e) = for_angle(0.4, a, &b) else {
                continue;
            };
            let ar = a.to_radians();
            // Ecken liegen auf der Geraden mit Winkel a; Versatz exakt.
            let rise = (e.x2 - e.x1) * libm::tan(ar);
            if a < 90.0 {
                assert!((rise - 0.4).abs() < 1e-9, "{a}: {rise}");
            }
            let t = b.r * libm::tan(ar / 2.0);
            assert!((e.run - (e.x2 - e.x1) - 2.0 * (t + b.insertion)).abs() < 1e-12);
        }
    }

    #[test]
    fn flattest_fits_or_steeper() {
        let b = bend();
        // 400 mm Versatz, viel Platz → 15°.
        let e = plan(0.4, 10.0, &b, AnglePolicy::Flattest).expect("15°");
        assert_eq!(e.alpha, 15.0);
        // wenig Platz → steiler
        let e2 = plan(0.4, e.run - 0.01, &b, AnglePolicy::Flattest).expect("steiler");
        assert!(e2.alpha > 15.0);
        assert!(e2.run <= e.run - 0.01);
    }

    #[test]
    fn too_short_and_too_small() {
        let b = bend();
        let e = plan(0.4, 0.3, &b, AnglePolicy::Flattest).expect_err("kurz");
        assert_eq!(e.code, ErrorCode::E_DOES_NOT_FIT);
        // 10 mm Versatz: bei keinem Winkel bleibt ein Stück zwischen den Bögen.
        let e = plan(0.01, 10.0, &b, AnglePolicy::Flattest).expect_err("klein");
        assert_eq!(e.code, ErrorCode::E_DOES_NOT_FIT);
        let e = plan(0.4, 10.0, &b, AnglePolicy::Fixed(75.0)).expect_err("75");
        assert_eq!(e.code, ErrorCode::E_NO_FITTING);
    }

    #[test]
    fn piece_axis_matches_corner_distance() {
        let b = bend();
        let e = plan(0.4, 10.0, &b, AnglePolicy::Fixed(45.0)).expect("45");
        let l12 = 0.4 / libm::sin(45f64.to_radians());
        let t = 0.25 * libm::tan(22.5f64.to_radians());
        assert!((e.piece_axis - (l12 - 2.0 * t - 0.08)).abs() < 1e-12);
    }
}
