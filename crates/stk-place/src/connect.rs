//! `connector.connect` (C §6.0.6, Paket 23): zwei Ports verbinden oder an einer Abzweigstelle
//! `<EL>.achse.at[mm=…]` einen Sattel setzen (teilt den Kanal nicht, A23) und von dort zum Port.
//!
//! Zwischen den Ports entsteht höchstens eine gerade, L- oder Z-Verbindung (≤ 2 Bögen in einer
//! Ebene) mit Nippeln nach A13; alles andere ist `E_DOES_NOT_FIT` mit `duct_create_polyline`.
//! Umfang Paket 23 (Übergabenotiz docs/tasks/23): rund, gleicher Durchmesser an beiden Enden,
//! Sattel als Abzweig; T-Stück, Hosenstück und Flexschlauch folgen.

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
use crate::offset::{AnglePolicy, BendData, MIN_PIECE, for_angle};
use crate::polyline::{
    ChainIn, Hull, Kit, Vertex, add3, build_chain, clash, col_m, len3, lib_type, load_kit_for,
    mul3, open_library, size_for_d, sub3, unit3,
};
use crate::scene::{PortAt, Scene, mm_num};

/// Zwei Ports bzw. Abzweigstelle und Port verbinden (Schema C §6.0.6).
#[command(name = "connector.connect", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorConnect {
    pub a: String,
    pub b: String,
    pub fittings: Option<Value>,
    pub fitting: Option<Value>,
}

impl JsonSchema for ConnectorConnect {
    fn schema_name() -> Cow<'static, str> {
        "ConnectorConnect".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // Wortgleich C §6.0.6 (die gemeinsamen Schreibfelder trennt die Sitzung ab).
        json_schema!({
            "type": "object",
            "required": ["a", "b"],
            "properties": {
                "a":        {"$ref": "struktura://schema/place/v1#/$defs/ConnectorRef", "description": "Treiberseite (bleibt liegen)"},
                "b":        {"$ref": "struktura://schema/place/v1#/$defs/ConnectorRef", "description": "Folgerseite"},
                "fittings": {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"},
                "fitting":  {"type": "object", "description": "ausdrücklich gewähltes Formstück aus fitting.select",
                             "properties": {"type": {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                                            "size": {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"}},
                             "additionalProperties": false}
            }
        })
    }
}

impl Execute for ConnectorConnect {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "connector.connect läuft nur über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Planer: Typ und Grösse hängen an den Elementen, deshalb öffnet erst `plan` die Bibliothek.
#[derive(Debug, Default)]
pub struct ConnectorConnectPlanner;

struct Prep {
    library: Option<std::path::PathBuf>,
}

impl ExternalPlanner for ConnectorConnectPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let _: ConnectorConnect = serde_json::from_value(input.clone())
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
            .map_err(|_| CommandError::internal("connector.connect: falsche Vorbereitung"))?;
        let inp: ConnectorConnect = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_connect(&inp, prep.library.as_deref(), ctx)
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

/// Kurz-ID oder interne ID als Text.
fn label(state: &State, id: &EntityId) -> String {
    state
        .entity(id)
        .and_then(|e| e.short_id)
        .map_or_else(|| id.0.to_string(), |s| s.to_string())
}

/// Teilsystem (`part_of`) eines Elements.
fn subsystem_of(state: &State, id: &EntityId) -> Option<EntityId> {
    state
        .relations
        .values()
        .find(|r| r.rtype == "part_of" && r.from == *id)
        .map(|r| r.to)
}

/// Kanaltyp eines Elements, wenn es ein Kanal aus dem Katalog ist.
fn duct_type_of(state: &State, id: &EntityId) -> Option<String> {
    let e = state.entity(id)?;
    if e.category != "duct" {
        return None;
    }
    e.components.get("catalog_item")?.data["type"]
        .as_str()
        .map(str::to_string)
}

/// Lage der Zwischenpunkte zwischen zwei Ports: leer = Ports liegen aufeinander.
fn route_between(
    pa: &PortAt,
    pb: &PortAt,
    kit: &Kit,
    policy: AnglePolicy,
) -> Result<Vec<P3>, CommandError> {
    let d = sub3(pb.position, pa.position);
    let na = unit3(pa.normal);
    let nb = unit3(pb.normal);
    let dist = len3(d);
    let to_polyline = |why: &str| {
        CommandError::new(
            ErrorCode::E_DOES_NOT_FIT,
            format!(
                "{}.{} → {}.{}: {why}",
                pa.owner_label, pa.name, pb.owner_label, pb.name
            ),
        )
        .field("/b")
        .hint("Mehr als eine L- oder Z-Verbindung: den Zug mit duct_create_polyline legen (erster Punkt = Anschluss a, letzter = b).")
        .suggest(
            "duct.create_polyline",
            json!({"route": {"points": [{"connector": format!("{}.{}", pa.owner_label, pa.name)}, {"connector": format!("{}.{}", pb.owner_label, pb.name)}]}}),
        )
    };
    if dist < 1e-5 {
        if dot(na, nb) > -1.0 + 1e-6 {
            return Err(to_polyline(
                "Ports liegen aufeinander, zeigen aber nicht gegeneinander",
            ));
        }
        return Ok(vec![]);
    }
    let anti = dot(na, nb) < -1.0 + 1e-9;
    let along = dot(d, na);
    // Gerade: b liegt auf der Achse von a und zeigt zurück.
    if anti && along > 0.0 && len3(cross(na, d)) / dist < 1e-6 {
        return Ok(vec![]);
    }
    // Z: Achsen parallel, gegeneinander, seitlich versetzt.
    if anti {
        if along <= 0.0 {
            return Err(to_polyline("b liegt hinter a"));
        }
        let w = sub3(d, mul3(na, along));
        let delta = len3(w);
        let bk = kit.bend.as_ref().ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!(
                    "Kein Bogen für {} Ø {}: system.bend fehlt im Typ",
                    kit.type_ref, kit.size
                ),
            )
            .field("/fittings")
        })?;
        let bd = BendData {
            r: bk.r,
            insertion: bk.insertion,
            angles: bk.angles.clone(),
        };
        // Platz für Nippel an female-Ports (A13).
        let nl = kit.nipple.as_ref().map_or(0.0, |n| n.l);
        let alw = |p: &PortAt| if p.gender == "male" { 0.0 } else { nl };
        let extra = alw(pa) + alw(pb) + 2.0 * MIN_PIECE;
        let mut angles: Vec<f64> = match policy {
            AnglePolicy::Flattest => bd.angles.clone(),
            AnglePolicy::Fixed(a) => vec![a],
        };
        angles.sort_by(f64::total_cmp);
        let mut need: Option<f64> = None;
        for a in angles {
            let Some(e) = for_angle(delta, a, &bd) else {
                continue;
            };
            let slack = along - e.run - extra;
            if slack < -1e-9 {
                need = Some(need.map_or(e.run + extra, |n: f64| n.min(e.run + extra)));
                continue;
            }
            let ar = a.to_radians();
            let step = delta / libm::tan(ar);
            let x1 = alw(pa) + MIN_PIECE + slack / 2.0 + e.x1;
            let v1 = add3(pa.position, mul3(na, x1));
            let v2 = add3(add3(pa.position, mul3(na, x1 + step)), w);
            return Ok(vec![v1, v2]);
        }
        return Err(match need {
            Some(n) => to_polyline(&format!(
                "Z-Verbindung braucht {} mm in Laufrichtung, vorhanden sind {} mm",
                mm_num(n),
                mm_num(along)
            )),
            None => to_polyline(&format!(
                "Versatz {} mm ist für eine Z-Verbindung mit diesen Bögen zu klein",
                mm_num(delta)
            )),
        });
    }
    // L: Achsen schneiden sich in einem Punkt vor beiden Ports.
    let c = cross(na, nb);
    if len3(c) > 1e-9 && (dot(d, c) / len3(c)).abs() < 1e-5 {
        let (aa, ab, bb) = (dot(na, na), dot(na, nb), dot(nb, nb));
        let det = aa * (-bb) + ab * ab;
        let (r1, r2) = (dot(d, na), dot(d, nb));
        let t = (r1 * (-bb) + ab * r2) / det;
        let s = (aa * r2 - ab * r1) / det;
        if t > 1e-4 && s > 1e-4 {
            return Ok(vec![add3(pa.position, mul3(na, t))]);
        }
        return Err(to_polyline(
            "der Schnittpunkt der Achsen liegt hinter einem Port",
        ));
    }
    Err(to_polyline(
        "Achsen liegen nicht in einer Ebene (mehr als zwei Bögen nötig)",
    ))
}

#[derive(Debug, Clone)]
struct Saddle {
    type_ref: String,
    size: String,
    d: f64,
    d2: f64,
    h: f64,
    insertion: f64,
    article: Option<String>,
    source: &'static str,
    untrusted: bool,
}

fn load_saddle(
    inp: &ConnectorConnect,
    main_type: &str,
    library: Option<&std::path::Path>,
) -> Result<Saddle, CommandError> {
    let lib = open_library(library)?;
    let pol = inp.fittings.clone().unwrap_or(json!({}));
    let (r, field, source, size) = if let Some(f) = &inp.fitting {
        let t = f["type"]
            .as_str()
            .ok_or_else(|| CommandError::validation("/fitting/type", "Formstücktyp angeben"))?;
        (
            t.to_string(),
            "/fitting/type",
            "ausdrücklich gewählt",
            f.get("size").cloned(),
        )
    } else if let Some(t) = pol["prefer_types"].as_array().and_then(|a| {
        a.iter().filter_map(Value::as_str).find(|t| {
            t.strip_prefix("lib:")
                .and_then(|k| lib.get(k).ok().flatten())
                .is_some_and(|row| row.doc["fitting_kind"] == "saddle")
        })
    }) {
        (t.to_string(), "/fittings/prefer_types", "Vorzugstyp", None)
    } else {
        let mt = lib_type(&lib, main_type, "/a")?;
        let k = mt.doc["system"]["saddle"].as_str().ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!("Kein Sattel für {main_type}: system.saddle fehlt im Typ"),
            )
            .field("/fittings/branch")
            .hint("Sattel mit fitting {\"type\", \"size\"} oder fittings.prefer_types angeben.")
            .suggest("library.search", json!({"query": "sattel"}))
        })?;
        (format!("lib:{k}"), "/a", "Typ des Kanals", None)
    };
    let t = lib_type(&lib, &r, field)?;
    if t.doc["fitting_kind"] != "saddle" {
        return Err(CommandError::validation(
            field,
            &format!(
                "«{r}» ist kein Sattel (fitting_kind {})",
                t.doc["fitting_kind"]
            ),
        ));
    }
    Ok(Saddle {
        type_ref: r,
        size: match size {
            Some(Value::String(s)) => s,
            Some(Value::Object(o)) => o
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        },
        d: 0.0,
        d2: 0.0,
        h: 0.0,
        insertion: 0.0,
        article: None,
        source,
        untrusted: t.trust != "confirmed_by_review",
    })
}

/// Grössenzeile des Sattels auflösen.
fn saddle_row(
    s: &mut Saddle,
    d: f64,
    d2: f64,
    library: Option<&std::path::Path>,
) -> Result<(), CommandError> {
    let lib = open_library(library)?;
    let t = lib_type(&lib, &s.type_ref, "/fitting/type")?;
    if s.size.is_empty() {
        s.size = t.doc["sizes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| {
                col_m(r, "d").is_some_and(|x| (x - d).abs() < 1e-6)
                    && col_m(r, "d2").is_some_and(|x| (x - d2).abs() < 1e-6)
            })
            .and_then(|r| r["key"].as_str().map(str::to_string))
            .ok_or_else(|| {
                CommandError::new(
                    ErrorCode::E_NO_FITTING,
                    format!(
                        "Kein Sattel Ø {} auf Ø {} in {}",
                        mm_num(d2),
                        mm_num(d),
                        s.type_ref
                    ),
                )
                .field("/b")
                .suggest("library.list_sizes", json!({"type": s.type_ref}))
            })?;
    }
    let row = sizes::resolve(&t.doc, &s.type_ref, &s.size)?;
    let need = |c: &str| {
        col_m(&row, c).ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NORM_VALUE_MISSING,
                format!("Spalte «{c}» fehlt für Sattel {}", s.size),
            )
            .field("/fitting/size")
        })
    };
    s.d = need("d")?;
    s.d2 = need("d2")?;
    s.h = need("h")?;
    s.insertion = col_m(&row, "insertion").unwrap_or(0.0);
    s.article = row["article_number"].as_str().map(str::to_string);
    if (s.d - d).abs() > 1e-6 || (s.d2 - d2).abs() > 1e-6 {
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!(
                "Sattel {} passt für Ø {} auf Ø {}, gebraucht ist Ø {} auf Ø {}",
                s.size,
                mm_num(s.d2),
                mm_num(s.d),
                mm_num(d2),
                mm_num(d)
            ),
        )
        .field("/fitting/size"));
    }
    Ok(())
}

/// «EL-0001.achse.at[mm=4000]» → (Objekt, Station in m).
fn station(r: &str) -> Option<(String, f64)> {
    let (obj, rest) = r.split_once(".achse.at[mm=")?;
    let mm: f64 = rest.strip_suffix(']')?.trim().parse().ok()?;
    mm.is_finite().then(|| (obj.to_string(), mm / 1000.0))
}

#[allow(clippy::too_many_lines)]
fn plan_connect(
    inp: &ConnectorConnect,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let state = ctx.state;
    let pol = inp.fittings.clone().unwrap_or(json!({}));
    if pol["terminal_link"] == "flex" {
        return Err(CommandError::validation(
            "/fittings/terminal_link",
            "Flexschlauch (terminal_link: flex) folgt in einem späteren Paket",
        ));
    }
    if inp.b.contains(".achse.at[") {
        return Err(CommandError::validation(
            "/b",
            "Abzweigstelle nur als a (Treiberseite); b ist ein Port",
        ));
    }
    let pb = scene.port(&inp.b, "/b")?;
    if scene.port_taken(&pb) {
        return Err(CommandError::new(
            ErrorCode::E_PORT_INCOMPATIBLE,
            format!("{} ist schon verbunden", inp.b),
        )
        .field("/b")
        .suggest("network.open_ends", json!({})));
    }
    let policy = match pol["offset"].as_str().unwrap_or("flattest") {
        "flattest" => AnglePolicy::Flattest,
        "offset_piece" => {
            return Err(
                CommandError::new(ErrorCode::E_NO_FITTING, "Kein Etagenstück im Katalog")
                    .field("/fittings/offset")
                    .suggest("library.search", json!({"query": "etagenstück"})),
            );
        }
        o => AnglePolicy::Fixed(o.trim_end_matches('°').parse().map_err(|_| {
            CommandError::new(ErrorCode::E_ENUM, format!("offset «{o}» gibt es nicht"))
                .field("/fittings/offset")
        })?),
    };

    let mut ops: Vec<Op> = Vec::new();
    let mut fittings_out: Vec<Value> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut untrusted = false;
    let mut modified_main: Option<String> = None;

    // Treiberseite: Port oder Sattel an der Abzweigstelle.
    let (pa, main_type, sys, is_branch): (PortAt, Option<String>, Option<EntityId>, bool) =
        if let Some((obj, s)) = station(&inp.a) {
            let branch = pol["branch"].as_str().unwrap_or("auto");
            if branch == "tee" || branch == "wye" {
                return Err(CommandError::validation(
                    "/fittings/branch",
                    "T-Stück und Hosenstück teilen den Kanal; sie folgen in einem späteren Paket",
                )
                .hint("Abzweig mit Sattel: fittings.branch «saddle» oder «auto»."));
            }
            let id = stk_core::cmds::resolve(state, &obj, "/a")?;
            let e = state
                .entity(&id)
                .ok_or_else(|| CommandError::internal("Element fehlt"))?;
            let sid: ShortId = e
                .short_id
                .ok_or_else(|| CommandError::validation("/a", "Element ohne Kurz-ID"))?;
            let mt = duct_type_of(state, &id).ok_or_else(|| {
                CommandError::validation(
                    "/a",
                    &format!("Abzweig nur auf einem geraden Kanal, nicht auf «{obj}»"),
                )
            })?;
            let pl = e
                .components
                .get("placement")
                .ok_or_else(|| CommandError::internal("Kanal ohne placement"))?;
            let ax = pl.data["axis"].as_array().cloned().unwrap_or_default();
            let v = |k: usize| -> Option<P3> {
                let a = ax.get(k)?.as_array()?;
                Some([
                    a.first()?.as_f64()? / 1000.0,
                    a.get(1)?.as_f64()? / 1000.0,
                    a.get(2)?.as_f64()? / 1000.0,
                ])
            };
            let (Some(a0), Some(a1)) = (v(0), v(1)) else {
                return Err(CommandError::validation("/a", "Kanal ohne gerade Achse"));
            };
            let len = len3(sub3(a1, a0));
            let u = unit3(sub3(a1, a0));
            let main_kit = load_kit_for(&mt, &e.components["catalog_item"].data["size"], library)?;
            let d = main_kit.d;
            let d2 = pb.d;
            if s - d2 / 2.0 <= 0.0 || s + d2 / 2.0 >= len {
                return Err(CommandError::new(
                    ErrorCode::E_OUT_OF_RANGE,
                    format!(
                        "Abzweig Ø {} bei {} mm passt nicht auf {sid} (Achse 0 … {} mm)",
                        mm_num(d2),
                        mm_num(s),
                        mm_num(len)
                    ),
                )
                .field("/a"));
            }
            let p = add3(a0, mul3(u, s));
            let to_b = sub3(pb.position, p);
            let perp = sub3(to_b, mul3(u, dot(to_b, u)));
            if len3(perp) < 1e-6 {
                return Err(CommandError::new(
                    ErrorCode::E_AMBIGUOUS_REF,
                    "Richtung des Abzweigs ist unklar (b liegt auf der Kanalachse)",
                )
                .field("/b"));
            }
            let n = unit3(perp);
            let mut sd = load_saddle(inp, &mt, library)?;
            saddle_row(&mut sd, d, d2, library)?;
            untrusted |= sd.untrusted || main_kit.untrusted;
            // Neuer Port am Hauptkanal (der Kanal wird nicht geteilt, A23).
            let ports = pl.data["ports"].as_array().cloned().unwrap_or_default();
            let k = ports
                .iter()
                .filter(|p| {
                    p["name"]
                        .as_str()
                        .is_some_and(|n| n.starts_with("port[abzweig_"))
                })
                .count()
                + 1;
            let pname = format!("port[abzweig_{k}]");
            let seat = add3(p, mul3(n, d / 2.0));
            let outlet = add3(p, mul3(n, d / 2.0 + sd.h));
            let mut new_ports = ports.clone();
            new_ports.push(json!({"name": pname, "position": q3(seat), "normal": qn(n), "d": mm_num(d2), "shape": "round",
                "joint": "push", "gender": "neutral", "insertion": 0.0, "station": mm_num(s)}));
            let patch = json!({"ports": new_ports});
            let post = Component::new(pl.v, stk_core::ops::merge_patch(&pl.data, &patch))
                .hash("placement");
            ops.push(Op::Set {
                id,
                key: "placement".into(),
                patch,
                pre: pl.hash("placement"),
                post,
            });
            let sys = subsystem_of(state, &id);
            let fid = (ctx.new_id)();
            let fsid = (ctx.new_short)("EL")?;
            let mut comps = BTreeMap::new();
            comps.insert(
                "catalog_item".into(),
                Component::new(
                    1,
                    json!({"type": sd.type_ref, "size": sd.size, "article": sd.article}),
                ),
            );
            comps.insert(
                "fitting".into(),
                Component::new(1, json!({"kind": "saddle", "params": {"station": mm_num(s), "height": mm_num(sd.h)},
                    "source": {"driven_by": format!("{sid}.{pname}")}})),
            );
            comps.insert(
                "placement".into(),
                Component::new(1, json!({"generator": "gen:sattel_rund", "ports": [
                    {"name": "port[a]", "position": q3(seat), "normal": qn(mul3(n, -1.0)), "d": mm_num(d2), "shape": "round", "joint": "push", "gender": "neutral", "insertion": 0.0},
                    {"name": "port[b]", "position": q3(outlet), "normal": qn(n), "d": mm_num(d2), "shape": "round", "joint": "push", "gender": "male", "insertion": mm_num(sd.insertion)}
                ]})),
            );
            ops.push(Op::Create {
                id: fid,
                short_id: Some(fsid),
                category: "fitting".into(),
                name: None,
                components: comps,
                ref_model: None,
            });
            if let Some(sys) = sys {
                ops.push(Op::Relate {
                    rel_id: (ctx.new_id)(),
                    rtype: "part_of".into(),
                    from: fid,
                    from_part: None,
                    to: sys,
                    to_part: None,
                    attrs: None,
                });
            }
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "connects".into(),
                from: id,
                from_part: Some(pname.clone()),
                to: fid,
                to_part: Some("port[a]".into()),
                attrs: None,
            });
            fittings_out.push(json!({"id": fsid.to_string(), "kind": "saddle",
                "rule": format!("Abzweig Ø {} auf Ø {} → Sattel ({}); Hauptkanal nicht geteilt", mm_num(d2), mm_num(d), sd.source),
                "type": sd.type_ref, "size": sd.size, "article": sd.article, "auto": inp.fitting.is_none()}));
            modified_main = Some(format!("{sid}.{pname}"));
            (
                PortAt {
                    owner: fid,
                    owner_label: fsid.to_string(),
                    name: "port[b]".into(),
                    position: outlet,
                    normal: n,
                    d: d2,
                    gender: "male".into(),
                    insertion: sd.insertion,
                },
                Some(mt),
                sys,
                true,
            )
        } else {
            let pa = scene.port(&inp.a, "/a")?;
            if scene.port_taken(&pa) {
                return Err(CommandError::new(
                    ErrorCode::E_PORT_INCOMPATIBLE,
                    format!("{} ist schon verbunden", inp.a),
                )
                .field("/a")
                .suggest("network.open_ends", json!({})));
            }
            let mt = duct_type_of(state, &pa.owner).or_else(|| duct_type_of(state, &pb.owner));
            let sys = subsystem_of(state, &pa.owner).or_else(|| subsystem_of(state, &pb.owner));
            (pa, mt, sys, false)
        };
    if pa.owner == pb.owner && !is_branch {
        return Err(CommandError::validation(
            "/b",
            "a und b gehören zum selben Element",
        ));
    }
    if (pa.d - pb.d).abs() > 1e-6 {
        return Err(CommandError::new(
            ErrorCode::E_NO_FITTING,
            format!(
                "Ø {} an Ø {}: Reduktionen setzt connector.connect noch nicht",
                mm_num(pa.d),
                mm_num(pb.d)
            ),
        )
        .field("/b")
        .hint("Reduktion mit fitting.insert setzen und dann verbinden.")
        .suggest("fitting.insert", json!({"kind": "reducer"})));
    }
    let sys = sys.ok_or_else(|| {
        CommandError::validation("/a", "Weder a noch b gehört zu einem Teilsystem")
    })?;
    let duct_type = match main_type.or_else(|| {
        pol["prefer_types"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .map(str::to_string)
    }) {
        Some(t) => t,
        None => {
            return Err(CommandError::validation(
                "/fittings/prefer_types",
                "Kanaltyp unklar: weder a noch b ist ein Kanal; Typ in prefer_types angeben",
            ));
        }
    };
    let size = size_for_d(&duct_type, pa.d, library, "/b")?;
    let kit = load_kit_for(&duct_type, &json!(size), library)?;
    untrusted |= kit.untrusted;

    let mids = route_between(&pa, &pb, &kit, policy)?;
    let direct = mids.is_empty() && len3(sub3(pb.position, pa.position)) < 1e-5;
    let mut ids: Vec<(EntityId, ShortId)> = Vec::new();
    let mut connectors_out: Vec<Value> = Vec::new();
    let mut lengths: Vec<Value> = Vec::new();
    let mut segs: Vec<(P3, P3)> = Vec::new();
    if direct {
        // Ports liegen aufeinander: nur male an female (A13), sonst fehlt ein Verbinder.
        let ok = (pa.gender == "male") != (pb.gender == "male")
            && pa.gender != "neutral"
            && pb.gender != "neutral";
        if !ok {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!(
                    "{} und {} liegen aufeinander ({} an {}): kein Platz für einen Verbinder",
                    inp.a, inp.b, pa.gender, pb.gender
                ),
            )
            .field("/b"));
        }
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "connects".into(),
            from: pa.owner,
            from_part: Some(pa.name.clone()),
            to: pb.owner,
            to_part: Some(pb.name.clone()),
            attrs: None,
        });
    } else {
        let mut verts = vec![Vertex {
            p: pa.position,
            port: Some(pa.clone()),
        }];
        verts.extend(mids.iter().map(|p| Vertex { p: *p, port: None }));
        verts.push(Vertex {
            p: pb.position,
            port: Some(pb.clone()),
        });
        let chain = build_chain(
            &ChainIn {
                state,
                kit: &kit,
                verts: &verts,
                sys,
                run_data: json!({"height": null, "lateral": null, "insulation": null, "connect": [inp.a, inp.b]}),
                insulation: Value::Null,
                mode: pol["mode"].as_str().unwrap_or("auto"),
                connectors: pol["connectors"].as_str().unwrap_or("auto"),
                reuse_first: None,
                field: "/b",
            },
            ctx,
        )?;
        ops.extend(chain.ops);
        ids = chain.ids;
        fittings_out.extend(chain.fittings_out);
        connectors_out = chain.connectors_out;
        lengths = chain.lengths;
        segs = chain.segs;
    }

    // Kollision der neuen Stücke (Körper, Montagehülle, Sollabstand).
    let hull = Hull {
        body: kit.d / 2.0,
        ins: 0.0,
        bottom: kit.allowance_bottom,
        side: kit.allowance_side,
    };
    let base = scene.level_base(pa.position[2]).map_or(0.0, |(_, z)| z);
    let mut warnings = Vec::new();
    for ((p, q), (_, esid)) in segs.iter().zip(&ids) {
        for ob in scene.obstacles() {
            if let Some(w) = clash(*p, *q, &hull, &ob, esid, base) {
                warnings.push(w);
            }
        }
    }
    let kind = match mids.len() {
        _ if direct => "direkt",
        0 => "gerade",
        1 => "L",
        _ => "Z",
    };
    let summary = format!(
        "{} → {} ({kind}): +{} Kanäle, +{} Formstücke, +{} Verbinder",
        inp.a,
        label(state, &pb.owner) + "." + &pb.name,
        ids.len(),
        fittings_out.len(),
        connectors_out.len()
    );
    if let Some(m) = &modified_main {
        notes.push(format!(
            "Sattel auf dem Kanal, neuer Port {m}; Kanal nicht geteilt"
        ));
    }
    if untrusted {
        notes.push("Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen".into());
    }
    notes.push(summary);
    Ok(Planned {
        ops,
        result: json!({
            "fittings": fittings_out,
            "elements": ids.iter().map(|(_, s)| s.to_string()).collect::<Vec<_>>(),
            "connectors": connectors_out,
            "ports_open": [],
            "connection": kind,
            "lengths": lengths,
        }),
        untrusted: if untrusted {
            vec!["/fittings".into(), "/connectors".into()]
        } else {
            vec![]
        },
        warnings,
        notes,
        next: vec!["network_open_ends".into(), "part_place".into()],
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> Kit {
        Kit {
            category: "duct".into(),
            type_ref: "lib:t".into(),
            size: "250".into(),
            d: 0.25,
            article: None,
            delivery: Some(3.0),
            allowance_bottom: 0.05,
            allowance_side: 0.03,
            duct_gender: "female".into(),
            joint: "push".into(),
            bend: Some(crate::polyline::BendKit {
                type_ref: "lib:b".into(),
                r: 0.25,
                insertion: 0.04,
                angles: vec![15.0, 30.0, 45.0, 60.0, 90.0],
                article: None,
            }),
            nipple: Some(crate::polyline::NippleKit {
                type_ref: "lib:n".into(),
                l: 0.08,
                insertion: 0.04,
                article: None,
            }),
            untrusted: true,
            notes: vec![],
        }
    }

    fn port(p: P3, n: P3, g: &str) -> PortAt {
        PortAt {
            owner: EntityId(Default::default()),
            owner_label: "EL".into(),
            name: "port[a]".into(),
            position: p,
            normal: n,
            d: 0.25,
            gender: g.into(),
            insertion: 0.0,
        }
    }

    #[test]
    fn straight_l_z_and_skew() {
        let k = kit();
        let a = port([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], "female");
        // gerade
        let b = port([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], "female");
        assert!(
            route_between(&a, &b, &k, AnglePolicy::Flattest)
                .expect("g")
                .is_empty()
        );
        // L
        let b = port([2.0, 2.0, 0.0], [-1.0, 0.0, 0.0], "female");
        let m = route_between(&a, &b, &k, AnglePolicy::Flattest).expect("l");
        assert_eq!(m.len(), 1);
        assert!(len3(sub3(m[0], [0.0, 2.0, 0.0])) < 1e-9);
        // Z: 0,5 m seitlich auf 3 m
        let b = port([0.5, 3.0, 0.0], [0.0, -1.0, 0.0], "female");
        let m = route_between(&a, &b, &k, AnglePolicy::Flattest).expect("z");
        assert_eq!(m.len(), 2);
        let d1 = unit3(sub3(m[1], m[0]));
        let ang = libm::acos(d1[1]).to_degrees();
        assert!((ang - 15.0).abs() < 1e-6, "{ang}");
        // windschief
        let b = port([1.0, 2.0, 1.0], [1.0, 0.0, 0.0], "female");
        let e = route_between(&a, &b, &k, AnglePolicy::Flattest).expect_err("w");
        assert_eq!(e.code, ErrorCode::E_DOES_NOT_FIT);
        // Z zu kurz
        let b = port([0.5, 0.4, 0.0], [0.0, -1.0, 0.0], "female");
        let e = route_between(&a, &b, &k, AnglePolicy::Flattest).expect_err("kurz");
        assert_eq!(e.code, ErrorCode::E_DOES_NOT_FIT);
    }
}
