//! `duct.create_polyline` (C §6.0.4, Paket 21): Kanalzug rund aus einer Route mit Höhen- und
//! Seitenbezug; Bögen und Nippel setzt die Formstück-Automatik aus dem Katalog (A13, A23).
//!
//! Umfang Paket 21 (Übergabenotiz docs/tasks/21): rund, waagrechte Züge auf einer Höhe, Bögen aus
//! der Winkelreihe des Bogentyps, Nippel zwischen zwei Rohren, Anschluss an einen offenen Port
//! eines eigenen Elements. Kollision und Abstand gegen die Hüllquader der Referenzschicht.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_library::Library;
use stk_library::sizes;
use stk_model::{Component, EntityId, ShortId};

use crate::features::P3;
use crate::scene::{Line2, PortAt, Scene, kote, mm_num, signed_mm};
use crate::snap;

/// Sollabstand Leitung–Decke/Unterzug/Wand: 30 mm (C §6.0.4, bestätigt vom Auftraggeber am
/// 15.12.2026); wird zur Projektregel `clearance_rules`, sobald es sie gibt.
pub const CLEARANCE: f64 = 0.030;
/// Winkel gelten als gleich bis 0,01°.
const ANGLE_TOL: f64 = 0.01;

/// Kanalzug aus `route` anlegen (Schema C §6.0.4).
#[command(name = "duct.create_polyline", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuctCreatePolyline {
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub system: String,
    pub route: Value,
    pub roll: Option<Value>,
    pub insulation: Option<Value>,
    pub fittings: Option<Value>,
    /// Nur `pipe.*` (C §6.0.4); bei Kanälen abgewiesen.
    #[serde(default)]
    pub slope: Option<Value>,
}

impl JsonSchema for DuctCreatePolyline {
    fn schema_name() -> Cow<'static, str> {
        "DuctCreatePolyline".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // Wortgleich C §6.0.4 (ohne `slope`, das nur für pipe.* gilt).
        json_schema!({
            "type": "object",
            "required": ["type", "size", "system", "route"],
            "properties": {
                "type":       {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":       {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "system":     {"$ref": "struktura://schema/ref/entity", "description": "Teilsystem, z. B. 'system:ZUL-1' oder 'SY-0002'"},
                "route":      {"$ref": "struktura://schema/place/v1#/$defs/Route"},
                "roll":       {"$ref": "struktura://schema/place/v1#/$defs/Angle", "description": "nur eckig/flachoval: Drehung um die Achse; 0 = Breite waagrecht (B-4.1 Run.roll)"},
                "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec", "default": null},
                "fittings":   {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for DuctCreatePolyline {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "duct.create_polyline läuft nur über die Sitzung (braucht Bibliothek und Referenzschicht)",
        ))
    }
}

// ───────────────────────────── Katalogdaten ─────────────────────────────

/// Aufgelöste Katalogwerte für einen Zug (in m).
#[derive(Debug, Clone)]
pub(crate) struct Kit {
    /// `duct` oder `pipe` (Kategorie des Katalogtyps und der erzeugten Elemente).
    pub category: String,
    pub type_ref: String,
    pub size: String,
    pub d: f64,
    pub article: Option<String>,
    pub delivery: Option<f64>,
    pub allowance_bottom: f64,
    pub allowance_side: f64,
    pub duct_gender: String,
    /// Verbindungsart der Enden (A13), aus dem Katalog; Standard `push`.
    pub joint: String,
    pub bend: Option<BendKit>,
    pub nipple: Option<NippleKit>,
    pub untrusted: bool,
    /// Typ des Rohrs aus der Bibliothek ist nicht freigegeben (`confirmed_by_review` fehlt).
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct BendKit {
    pub type_ref: String,
    pub r: f64,
    pub insertion: f64,
    pub angles: Vec<f64>,
    pub article: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct NippleKit {
    pub type_ref: String,
    pub l: f64,
    pub insertion: f64,
    pub article: Option<String>,
}

fn size_key(v: &Value) -> Result<(String, bool), CommandError> {
    let (raw, custom) = match v {
        Value::String(s) => (s.clone(), false),
        Value::Object(o) => (
            o.get("key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            o.get("custom") == Some(&json!(true)),
        ),
        _ => {
            return Err(CommandError::validation(
                "/size",
                "Grösse als \"250\" angeben",
            ));
        }
    };
    // A08: «Ø 250», «250 mm» → «250»
    let k = raw
        .trim()
        .trim_start_matches('Ø')
        .trim()
        .trim_end_matches("mm")
        .trim()
        .to_string();
    Ok((k, custom))
}

/// Länge in m aus einem Katalogtext («250 mm»).
pub(crate) fn qm(s: &str) -> Option<f64> {
    stk_library::format::quantity(s)
        .filter(|q| q.dim == stk_foundation::units::Dimension::Length)
        .map(|q| q.si)
}

/// Spalte einer Grössenzeile in m.
pub(crate) fn col_m(row: &Value, col: &str) -> Option<f64> {
    row["values"][col].as_str().and_then(qm)
}

pub(crate) fn lib_type(
    lib: &Library,
    r: &str,
    field: &str,
) -> Result<stk_library::store::TypeRow, CommandError> {
    let key = r
        .strip_prefix("lib:")
        .ok_or_else(|| CommandError::validation(field, "TypeRef beginnt mit «lib:» (C §6.0)"))?;
    lib.get(key)
        .map_err(|e| CommandError::internal(&e.to_string()))?
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_TYPE_NOT_FOUND,
                format!("Katalogtyp «{r}» gibt es nicht"),
            )
            .field(field)
            .suggest(
                "library.search",
                json!({"query": key.rsplit('.').next().unwrap_or(key)}),
            )
        })
}

fn load_kit(input: &DuctCreatePolyline, services: &Services) -> Result<Kit, CommandError> {
    if input.slope.is_some() {
        return Err(CommandError::validation(
            "/slope",
            "Gefälle gibt es nur bei Rohren (pipe.*)",
        ));
    }
    load_kit_for(&input.type_ref, &input.size, services.library.as_deref())
}

/// Bürobibliothek nur lesend öffnen.
pub(crate) fn open_library(library: Option<&std::path::Path>) -> Result<Library, CommandError> {
    let path = library.filter(|p| p.is_file()).ok_or_else(|| {
        CommandError::new(
            ErrorCode::E_TYPE_NOT_FOUND,
            "Keine Bürobibliothek eingerichtet",
        )
        .field("/type")
        .hint("Mit `struktura library import <katalog.json>` einen Katalog importieren.")
    })?;
    Library::open_read(path).map_err(|e| CommandError::internal(&e.to_string()))
}

/// Grössenschlüssel eines Typs mit dem Durchmesser `d` (m).
pub(crate) fn size_for_d(
    type_ref: &str,
    d: f64,
    library: Option<&std::path::Path>,
    field: &str,
) -> Result<String, CommandError> {
    let lib = open_library(library)?;
    let t = lib_type(&lib, type_ref, field)?;
    t.doc["sizes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| col_m(r, "d").is_some_and(|x| (x - d).abs() < 1e-6))
        .and_then(|r| r["key"].as_str().map(str::to_string))
        .ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_SIZE_NOT_IN_SERIES,
                format!("{type_ref} hat keine Grösse Ø {} mm", mm_num(d)),
            )
            .field(field)
            .suggest("library.list_sizes", json!({"type": type_ref}))
        })
}

/// Katalogwerte für Typ und Grösse aus der Bürobibliothek (auch für duct.offset).
pub(crate) fn load_kit_for(
    type_ref: &str,
    size: &Value,
    library: Option<&std::path::Path>,
) -> Result<Kit, CommandError> {
    load_kit_cat(type_ref, size, library, "duct")
}

/// Wie [`load_kit_for`], für Kanäle (`duct`) oder Rohre (`pipe`).
pub(crate) fn load_kit_cat(
    type_ref: &str,
    size: &Value,
    library: Option<&std::path::Path>,
    category: &str,
) -> Result<Kit, CommandError> {
    let lib = open_library(library)?;
    let t = lib_type(&lib, type_ref, "/type")?;
    let doc = &t.doc;
    let (what, query) = if category == "pipe" {
        ("Rohrtyp", "rohr")
    } else {
        ("Kanaltyp", "kanal")
    };
    if doc["category"] != category {
        return Err(CommandError::validation(
            "/type",
            &format!(
                "«{}» ist kein {what} (Kategorie {})",
                type_ref, doc["category"]
            ),
        )
        .suggest(
            "library.search",
            json!({"query": query, "category": category}),
        ));
    }
    if doc["shape"] != "round" {
        return Err(CommandError::validation(
            "/type",
            "Platziert werden nur runde Querschnitte; eckig folgt mit den Generatoren eckig",
        ));
    }
    let (key, custom) = size_key(size)?;
    if custom {
        return Err(CommandError::validation(
            "/size/custom",
            "Sondermasse (custom) sind für duct.create_polyline noch nicht umgesetzt",
        )
        .suggest("library.list_sizes", json!({"type": type_ref})));
    }
    let row = sizes::resolve(doc, type_ref, &key)?;
    let d = col_m(&row, "d").ok_or_else(|| {
        CommandError::new(
            ErrorCode::E_NORM_VALUE_MISSING,
            format!("Durchmesser für «{key}» fehlt im Katalog"),
        )
        .field("/size")
    })?;
    let q = |v: &Value| v.as_str().and_then(qm);
    let duct_gender = doc["ports"][0]["gender"]
        .as_str()
        .unwrap_or("female")
        .to_string();
    let mut notes = Vec::new();
    let untrusted_t = |t: &stk_library::store::TypeRow| t.trust != "confirmed_by_review";
    let mut untrusted = untrusted_t(&t);
    let bend = match doc["system"]["bend"].as_str() {
        Some(k) => {
            let r = format!("lib:{k}");
            let bt = lib_type(&lib, &r, "/fittings/prefer_types")?;
            untrusted |= untrusted_t(&bt);
            let br = sizes::resolve(&bt.doc, &r, &key)?;
            Some(BendKit {
                type_ref: r,
                r: col_m(&br, "r").unwrap_or(d),
                insertion: col_m(&br, "insertion").unwrap_or(0.0),
                angles: bt.doc["angle_mode"]["angles"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_f64).collect())
                    .unwrap_or_default(),
                article: br["article_number"].as_str().map(str::to_string),
            })
        }
        None => {
            notes.push(format!("{} nennt keinen Bogentyp (system.bend)", type_ref));
            None
        }
    };
    let nipple = match doc["system"]["nipple"].as_str() {
        Some(k) => {
            let r = format!("lib:{k}");
            let nt = lib_type(&lib, &r, "/fittings/prefer_types")?;
            untrusted |= untrusted_t(&nt);
            let nr = sizes::resolve(&nt.doc, &r, &key)?;
            Some(NippleKit {
                type_ref: r,
                l: col_m(&nr, "l").unwrap_or(0.0),
                insertion: col_m(&nr, "insertion").unwrap_or(0.0),
                article: nr["article_number"].as_str().map(str::to_string),
            })
        }
        None => None,
    };
    Ok(Kit {
        category: category.to_string(),
        type_ref: type_ref.to_string(),
        size: key,
        d,
        article: row["article_number"].as_str().map(str::to_string),
        delivery: q(&doc["delivery_length"]),
        allowance_bottom: q(&doc["support_allowance"]["bottom"]).unwrap_or(0.0),
        allowance_side: q(&doc["support_allowance"]["side"]).unwrap_or(0.0),
        duct_gender,
        joint: doc["ports"][0]["joint"]
            .as_str()
            .unwrap_or("push")
            .to_string(),
        bend,
        nipple,
        untrusted,
        notes,
    })
}

// ───────────────────────────── Planer ─────────────────────────────

/// Planer: Katalog im Vorbereiten, Geometrie und Ops in `plan`.
#[derive(Debug, Default)]
pub struct DuctPolylinePlanner;

impl ExternalPlanner for DuctPolylinePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: DuctCreatePolyline = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        Ok(Box::new(load_kit(&inp, services)?))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let kit = *prepared
            .downcast::<Kit>()
            .map_err(|_| CommandError::internal("duct.create_polyline: falsche Vorbereitung"))?;
        let inp: DuctCreatePolyline = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan(&inp, &kit, ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

pub(crate) fn sub3(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn add3(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn mul3(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub(crate) fn len3(a: P3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
pub(crate) fn unit3(a: P3) -> P3 {
    mul3(a, 1.0 / len3(a))
}
pub(crate) fn q3(p: P3) -> Value {
    json!([mm_num(p[0]), mm_num(p[1]), mm_num(p[2])])
}
pub(crate) fn qn(n: P3) -> Value {
    let r = |x: f64| (x * 1e9).round() / 1e9 + 0.0;
    json!([r(n[0]), r(n[1]), r(n[2])])
}
pub(crate) fn len_json(m: f64) -> Value {
    json!({"value": mm_num(m), "unit": "mm"})
}

/// Hüllradien (m) für eine Kante: Körper, Dämmung, Montage.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hull {
    pub body: f64,
    pub ins: f64,
    pub bottom: f64,
    pub side: f64,
}

impl Hull {
    /// Abstand der Achse zur gebundenen Kante (positiv nach oben).
    pub(crate) fn edge_shift(
        &self,
        edge: &str,
        envelope: &str,
        field: &str,
    ) -> Result<f64, CommandError> {
        let r_top = match envelope {
            "body" => self.body,
            "insulation" | "mounting" => self.body + self.ins,
            _ => {
                return Err(CommandError::new(
                    ErrorCode::E_ENUM,
                    format!("Hülle «{envelope}» gibt es nicht"),
                )
                .field(field));
            }
        };
        let r_bottom = match envelope {
            "body" => self.body,
            "insulation" => self.body + self.ins,
            _ => self.body + self.ins + self.bottom,
        };
        match edge {
            "top" => Ok(r_top),
            "bottom" => Ok(-r_bottom),
            "axis" => Ok(0.0),
            other => Err(CommandError::new(
                ErrorCode::E_ENUM,
                format!("Kante «{other}» gibt es nicht"),
            )
            .field(field)),
        }
    }
}

/// Eine Ecke der Route nach dem Auflösen.
#[derive(Debug, Clone)]
pub(crate) struct Vertex {
    pub p: P3,
    pub port: Option<PortAt>,
}

#[allow(clippy::too_many_lines)]
pub(crate) fn plan(
    inp: &DuctCreatePolyline,
    kit: &Kit,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let scene = Scene::new(ctx.state, ctx.blobs);
    let mut notes: Vec<String> = kit.notes.clone();
    let mut warnings: Vec<Value> = Vec::new();

    // Teilsystem
    let sys = stk_core::cmds::resolve(ctx.state, &inp.system, "/system")?;
    let sys_e = ctx
        .state
        .entity(&sys)
        .ok_or_else(|| CommandError::internal("Teilsystem fehlt"))?;
    if sys_e.category != "subsystem" {
        return Err(CommandError::validation(
            "/system",
            &format!("«{}» ist kein Teilsystem", inp.system),
        )
        .suggest(
            "system.create_subsystem",
            json!({"system": "AN-0001", "kind": "ZUL", "name": "ZUL-1"}),
        ));
    }
    let sys_label = sys_e.name.clone().unwrap_or_default();
    // Rohre gehören in Rohrnetz-Teilsysteme (VL/RL), Kanäle in Luft-Teilsysteme.
    let kind = sys_e
        .components
        .get("subsystem")
        .and_then(|c| c.data["kind"].as_str())
        .unwrap_or_default()
        .to_string();
    let pipe_kind = matches!(kind.as_str(), "VL" | "RL" | "KON");
    if (kit.category == "pipe") != pipe_kind {
        let (what, need) = if kit.category == "pipe" {
            ("Rohre", "einem Rohrnetz-Teilsystem (VL/RL/KON)")
        } else {
            ("Kanäle", "einem Luft-Teilsystem (ZUL/ABL/AUL/FOL/UML)")
        };
        return Err(CommandError::validation(
            "/system",
            &format!("{what} gehören in {need}; «{sys_label}» ist {kind}"),
        )
        .hint("Passendes Teilsystem mit system.create_subsystem anlegen."));
    }

    // Formstück-Politik
    let pol = inp.fittings.clone().unwrap_or(json!({}));
    let mode = pol["mode"].as_str().unwrap_or("auto");
    let connectors = pol["connectors"].as_str().unwrap_or("auto");
    if let Some(e) = pol.get("elbow") {
        let radius_type = e.get("radius").is_none_or(|r| r == "type");
        let make_type = e.get("make").is_none_or(|m| m == "type" || m == "pressed");
        if !radius_type || !make_type {
            return Err(CommandError::validation(
                "/fittings/elbow",
                "Paket 21 setzt Bögen nur nach Typregel (radius «type», make «type»/«pressed»)",
            ));
        }
    }
    if inp.roll.is_some() {
        notes.push("roll gilt nur für eckige/flachovale Kanäle und wird bei rund ignoriert".into());
    }

    // Dämmung
    let ins = match &inp.insulation {
        None | Some(Value::Null) => 0.0,
        Some(Value::String(s)) if s == "rule" => {
            return Err(CommandError::validation(
                "/insulation",
                "Dämmung nach Regelsatz (insulation_rules) ist noch nicht eingerichtet",
            )
            .hint(
                "Dämmung ausdrücklich angeben: {\"type\": \"lib:…\", \"thickness\": \"30 mm\"}",
            ));
        }
        Some(v) => snap::length(
            v.get("thickness").unwrap_or(&Value::Null),
            "/insulation/thickness",
        )?,
    };
    let hull = Hull {
        body: kit.d / 2.0,
        ins,
        bottom: kit.allowance_bottom,
        side: kit.allowance_side,
    };

    // Höhe des Zugs
    let route = &inp.route;
    let pts = route["points"].as_array().cloned().unwrap_or_default();
    if pts.len() < 2 {
        return Err(CommandError::validation(
            "/route/points",
            "mindestens zwei Punkte angeben",
        ));
    }
    let mut height_note = None;
    let mut binding: Option<(String, String, String)> = None; // (edge, envelope, Satz)
    let axis_z = match route.get("height") {
        Some(h) => {
            let edge = h["edge"].as_str().unwrap_or("axis");
            let envelope = h["envelope"].as_str().unwrap_or("body");
            if envelope == "insulation" && ins == 0.0 {
                return Err(CommandError::validation(
                    "/route/height/envelope",
                    "Hülle «insulation» braucht eine Dämmung (insulation)",
                ));
            }
            let offset = match h.get("offset") {
                Some(o) => snap::length(o, "/route/height/offset")?,
                None => 0.0,
            };
            let (dz, dname, bindable) = scene.datum_z(&h["datum"], "/route/height/datum")?;
            let shift = if dname.contains(".port[") {
                0.0
            } else {
                hull.edge_shift(edge, envelope, "/route/height/edge")?
            };
            let z_edge = dz + offset;
            let kname = match edge {
                "top" => "OK",
                "bottom" => "UK",
                _ => "Achse",
            };
            let satz = format!(
                "{kname} = {} {}",
                dname
                    .replace(".uk", "")
                    .replace(".ok", " OK")
                    .replace(".ffb", " FBOK"),
                signed_mm(offset)
            );
            let satz = if dname.ends_with(".uk") {
                format!(
                    "{kname} = UK {} {}",
                    dname.trim_end_matches(".uk"),
                    signed_mm(offset)
                )
            } else {
                satz
            };
            height_note = Some((satz.clone(), z_edge, bindable));
            binding = Some((edge.to_string(), envelope.to_string(), satz));
            Some(z_edge - shift)
        }
        None => None,
    };

    // Punkte auflösen
    let mut verts: Vec<Vertex> = Vec::new();
    for (i, v) in pts.iter().enumerate() {
        let f = format!("/route/points/{i}");
        if let Some(c) = v
            .get("connector")
            .and_then(Value::as_str)
            .or_else(|| v.as_str().filter(|s| s.contains(".port[")))
        {
            if i != 0 && i != pts.len() - 1 {
                return Err(CommandError::validation(
                    &f,
                    "Anschlüsse nur als erster oder letzter Punkt",
                ));
            }
            let p = scene.port(c, &format!("{f}/connector"))?;
            if scene.port_taken(&p) {
                return Err(CommandError::new(
                    ErrorCode::E_PORT_INCOMPATIBLE,
                    format!("{c} ist schon verbunden"),
                )
                .field(format!("{f}/connector"))
                .suggest("network.open_ends", json!({})));
            }
            if (p.d - kit.d).abs() > 1e-6 {
                return Err(CommandError::new(
                    ErrorCode::E_PORT_INCOMPATIBLE,
                    format!(
                        "{c} hat Ø {} mm, der Zug Ø {} mm",
                        mm_num(p.d),
                        mm_num(kit.d)
                    ),
                )
                .field(format!("{f}/connector"))
                .hint("Reduktion mit fitting.insert setzen oder die Grösse anpassen."));
            }
            verts.push(Vertex {
                p: p.position,
                port: Some(p),
            });
            continue;
        }
        if v.get("point").is_some() && v.get("height").is_some() {
            return Err(CommandError::validation(
                &format!("{f}/height"),
                "Höhenwechsel an einem Punkt (Etagenbogen) folgt mit duct.offset",
            )
            .suggest("duct.offset", json!({})));
        }
        let (p, has_z) = scene.point(v, &f)?;
        let z = match (has_z, axis_z) {
            (_, Some(z)) => z,
            (true, None) => p[2],
            (false, None) => {
                return Err(CommandError::validation(
                    "/route/height",
                    "Zug ohne height: jeder Punkt braucht eine Höhe (Anschluss, xyz oder eigene height)",
                ));
            }
        };
        verts.push(Vertex {
            p: [p[0], p[1], z],
            port: None,
        });
    }
    // Anschlusspunkte müssen auf der Zughöhe liegen (Etagen folgen mit duct.offset); mit Gefälle
    // wird das nach dem Neigen geprüft.
    if let Some(z) = axis_z.filter(|_| inp.slope.is_none()) {
        for (i, v) in verts.iter().enumerate() {
            if v.port.is_some() && (v.p[2] - z).abs() > 5e-4 {
                return Err(CommandError::new(ErrorCode::E_DOES_NOT_FIT, format!("Anschluss liegt auf {}, der Zug auf {} (Achse)", kote(v.p[2]), kote(z)))
                    .field(format!("/route/points/{i}"))
                    .hint("Höhenbezug an den Anschluss binden (datum = Port) oder den Höhenwechsel mit duct.offset lösen.")
                    .suggest("duct.offset", json!({})));
            }
        }
    }

    // Seitenbezug: Segmente parallel zur Bezugslinie verschieben.
    if let Some(lat) = route.get("lateral") {
        let datum = lat["datum"].as_str().ok_or_else(|| {
            CommandError::validation("/route/lateral/datum", "Bezug als Referenz angeben")
        })?;
        let line = scene.lateral_line(datum, "/route/lateral/datum")?;
        let dist = snap::length(
            lat.get("distance").unwrap_or(&Value::Null),
            "/route/lateral/distance",
        )?;
        if dist < 0.0 {
            return Err(CommandError::validation(
                "/route/lateral/distance",
                "Abstand ≥ 0 angeben",
            ));
        }
        let edge = lat["edge"].as_str().unwrap_or("side_near");
        let side_r = hull.body + hull.ins;
        let axis_off = match edge {
            "axis" => dist,
            "side_near" => dist + side_r,
            "side_far" => dist - side_r,
            o => {
                return Err(CommandError::new(
                    ErrorCode::E_ENUM,
                    format!("Kante «{o}» gibt es nicht"),
                )
                .field("/route/lateral/edge"));
            }
        };
        apply_lateral(&mut verts, &line, axis_off)?;
        notes.push(format!(
            "Achse {} mm vor {datum} (gebunden)",
            mm_num(axis_off)
        ));
    }
    // Gefälle (nur pipe.*, C §6.0 SlopeSpec): Höhenbindung gilt am Bezugspunkt, die übrigen
    // Punkte fallen bzw. steigen mit der waagrechten Lauflänge.
    let mut slope_out = Value::Null;
    if let Some(sl) = &inp.slope {
        let (ratio, text) = slope_ratio(sl.get("value").unwrap_or(&Value::Null))?;
        let n = verts.len();
        let anchor = match sl.get("anchor") {
            None => 0,
            Some(Value::String(a)) if a == "start" => 0,
            Some(Value::String(a)) if a == "end" => n - 1,
            Some(a) => {
                let r = a
                    .as_str()
                    .or_else(|| a.get("connector").and_then(Value::as_str))
                    .unwrap_or_default();
                let p = scene.port(r, "/slope/anchor")?;
                match (&verts[0].port, &verts[n - 1].port) {
                    (Some(q), _) if q.owner == p.owner && q.name == p.name => 0,
                    (_, Some(q)) if q.owner == p.owner && q.name == p.name => n - 1,
                    _ => {
                        return Err(CommandError::validation(
                            "/slope/anchor",
                            &format!("{r} ist weder Anfangs- noch Endanschluss des Zugs"),
                        ));
                    }
                }
            }
        };
        let dir = sl
            .get("direction")
            .and_then(Value::as_str)
            .unwrap_or("to_end");
        let sign = match dir {
            "to_end" | "flow" => -1.0,
            "to_start" => 1.0,
            "to_drain_point" => {
                return Err(CommandError::new(
                    ErrorCode::E_ENUM,
                    "Richtung «to_drain_point» braucht Entleerungspunkte; folgt mit pipe.set_slope",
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
        if sl.get("direction").is_none() {
            notes.push(
                "Gefällerichtung ohne Angabe: fallend zum Ende (slope_rules fehlen noch)".into(),
            );
        }
        if dir == "flow" {
            notes.push("Fliessrichtung = Zugrichtung (Anfang → Ende) angenommen".into());
        }
        let mut run = vec![0.0; n];
        for i in 1..n {
            let d = sub3(verts[i].p, verts[i - 1].p);
            run[i] = run[i - 1] + (d[0] * d[0] + d[1] * d[1]).sqrt();
        }
        let z0 = verts[anchor].p[2];
        for i in 0..n {
            let z = z0 + sign * ratio * (run[i] - run[anchor]);
            if let Some(p) = &verts[i].port {
                if (p.position[2] - z).abs() > 5e-4 {
                    return Err(CommandError::new(
                        ErrorCode::E_DOES_NOT_FIT,
                        format!(
                            "Anschluss liegt auf {}, das Gefälle ergibt dort {}",
                            kote(p.position[2]),
                            kote(z)
                        ),
                    )
                    .field(format!("/route/points/{i}"))
                    .hint(
                        "Bezugspunkt (anchor) an diesen Anschluss legen oder das Gefälle anpassen.",
                    ));
                }
            } else {
                verts[i].p[2] = z;
            }
        }
        notes.push(format!(
            "Gefälle {text} {}",
            if sign < 0.0 {
                "fallend zum Ende"
            } else {
                "steigend zum Ende"
            }
        ));
        slope_out = json!({"value": text, "ratio": ratio, "anchor": if anchor == 0 { "start" } else { "end" },
                           "direction": dir, "drop": len_json(ratio * run[n - 1])});
    }
    // Koten in Worten und in `heights` ab FBOK des Geschosses, in dem der Zug liegt
    // (Entscheid Auftraggeber 15.12.2026); ohne Geschoss ab Projektnull.
    let base = scene.level_base(verts[0].p[2]).map_or(0.0, |(_, z)| z);
    if let Some((satz, z_edge, bindable)) = height_note {
        let b = if bindable {
            "gebunden"
        } else {
            "nicht gebunden"
        };
        notes.insert(0, format!("{satz} → {} ({b})", kote(z_edge - base)));
    }

    for w in verts.windows(2) {
        if len3(sub3(w[1].p, w[0].p)) < 1e-4 {
            return Err(CommandError::validation(
                "/route/points",
                "zwei aufeinanderfolgende Punkte fallen zusammen",
            ));
        }
    }

    let chain = build_chain(
        &ChainIn {
            state: ctx.state,
            kit,
            verts: &verts,
            sys,
            run_data: json!({
                "height": route.get("height"),
                "lateral": route.get("lateral"),
                "insulation": inp.insulation.clone().unwrap_or(Value::Null),
                "slope": inp.slope.clone(),
            }),
            insulation: inp.insulation.clone().unwrap_or(Value::Null),
            mode,
            connectors,
            reuse_first: None,
            field: "/route/points",
        },
        ctx,
    )?;
    let Chain {
        ops,
        ids,
        segs,
        fittings_out,
        connectors_out,
        lengths,
        ports_open,
    } = chain;
    let mut heights = Vec::new();
    if let Some((edge, envelope, satz)) = &binding {
        let sh = hull.edge_shift(edge, envelope, "/route/height/edge")?;
        for ((a, _), (_, sid)) in segs.iter().zip(&ids) {
            heights.push(json!({"element": sid.to_string(), "edge": edge, "envelope": envelope, "z": len_json(a[2] + sh - base), "binding": satz}));
        }
    }

    // Kollision und Abstand (A26, F16): Körper, dann Montagehülle, dann Sollabstand.
    let obstacles = scene.obstacles();
    for ((a, b), (_, sid)) in segs.iter().zip(&ids) {
        for ob in &obstacles {
            if let Some(w) = clash(*a, *b, &hull, ob, sid, base) {
                warnings.push(w);
            }
        }
    }

    let untrusted = if kit.untrusted {
        vec!["/fittings".to_string(), "/connectors".to_string()]
    } else {
        vec![]
    };
    if kit.untrusted {
        notes.push("Katalogdaten nicht freigegeben (trust ≠ confirmed_by_review): Artikel und Masse prüfen".into());
    }
    let n_el = segs.len();
    let summary = format!(
        "+{n_el} {} Ø {}, +{} Bögen, +{} Nippel ({sys_label})",
        if kit.category == "pipe" {
            "Rohre"
        } else {
            "Kanäle"
        },
        kit.size,
        fittings_out.len(),
        connectors_out.len()
    );
    notes.push(summary);
    Ok(Planned {
        ops,
        result: json!({
            "elements": ids.iter().map(|(_, s)| s.to_string()).collect::<Vec<_>>(),
            "fittings": fittings_out,
            "connectors": connectors_out,
            "ports_open": ports_open,
            "heights": heights,
            "lengths": lengths,
            "slope": slope_out,
        }),
        untrusted,
        warnings,
        notes,
        next: if kit.category == "pipe" {
            vec![
                "pipe_set_slope".into(),
                "connector_connect".into(),
                "part_place".into(),
            ]
        } else {
            vec![
                "duct_offset".into(),
                "connector_connect".into(),
                "part_place".into(),
            ]
        },
        ..Default::default()
    })
}

/// Gefälle «1 %», «10 ‰» bzw. «0.01» als Verhältnis (0 < s ≤ 0,5).
pub(crate) fn slope_ratio(v: &Value) -> Result<(f64, String), CommandError> {
    let s = v.as_str().map(str::trim).unwrap_or_default();
    let bad = || {
        CommandError::new(ErrorCode::E_UNIT, format!("Gefälle «{s}» nicht lesbar"))
            .field("/slope/value")
            .hint("Gefälle als \"1 %\" oder \"10 ‰\" angeben")
    };
    let (num, k) = if let Some(x) = s.strip_suffix('%') {
        (x, 0.01)
    } else if let Some(x) = s.strip_suffix('‰') {
        (x, 0.001)
    } else {
        return Err(bad());
    };
    let x: f64 = num.trim().replace(',', ".").parse().map_err(|_| bad())?;
    let r = x * k;
    if !(r > 0.0 && r <= 0.5) {
        return Err(CommandError::validation(
            "/slope/value",
            "Gefälle grösser 0 und höchstens 50 %",
        ));
    }
    Ok((r, s.to_string()))
}

/// Eingabe für [`build_chain`]: eine aufgelöste Polylinie (m) mit Formstück-Politik.
pub(crate) struct ChainIn<'a> {
    pub state: &'a stk_model::State,
    pub kit: &'a Kit,
    pub verts: &'a [Vertex],
    pub sys: EntityId,
    pub run_data: Value,
    pub insulation: Value,
    pub mode: &'a str,
    pub connectors: &'a str,
    /// Erstes gerades Stück ist ein vorhandenes Element, das nur gekürzt wird (duct.offset).
    pub reuse_first: Option<(EntityId, ShortId)>,
    /// JSON-Pointer der Punkte für Fehlermeldungen.
    pub field: &'a str,
}

/// Ergebnis von [`build_chain`].
pub(crate) struct Chain {
    pub ops: Vec<Op>,
    pub ids: Vec<(EntityId, ShortId)>,
    pub segs: Vec<(P3, P3)>,
    pub fittings_out: Vec<Value>,
    pub connectors_out: Vec<Value>,
    pub lengths: Vec<Value>,
    pub ports_open: Vec<String>,
}

/// Gerade Stücke, Bögen und Nippel einer Polylinie (in 3D) mit Ports und Beziehungen.
#[allow(clippy::too_many_lines)]
pub(crate) fn build_chain(c: &ChainIn<'_>, ctx: &mut PlanCtx<'_>) -> Result<Chain, CommandError> {
    let kit = c.kit;
    let verts = c.verts;
    let connectors = c.connectors;
    let mode = c.mode;
    let sys = c.sys;
    // Ecken: Bogen oder Nippel (A13, A23)
    let n = verts.len();
    let mut trim_a = vec![0.0; n - 1];
    let mut trim_b = vec![0.0; n - 1];
    let mut ins_a = vec![0.0; n - 1];
    let mut ins_b = vec![0.0; n - 1];
    #[derive(Debug)]
    enum Joint {
        Bend { at: usize, angle: f64 },
        Nipple { at: usize },
    }
    let mut joints: Vec<Joint> = Vec::new();
    let sloped = c.run_data.get("slope").is_some_and(|v| !v.is_null());
    for i in 1..n - 1 {
        let din = unit3(sub3(verts[i].p, verts[i - 1].p));
        let dout = unit3(sub3(verts[i + 1].p, verts[i].p));
        let cosv = (din[0] * dout[0] + din[1] * dout[1] + din[2] * dout[2]).clamp(-1.0, 1.0);
        let mut angle = libm::acos(cosv).to_degrees();
        // Rohr mit Gefälle: Formstück nach dem Winkel im Grundriss wählen. Die Abweichung im Raum
        // (bei Gefälle r etwa r² rad, 2 % → 0,02°) nimmt die Verbindung auf, höchstens 1°.
        if sloped {
            let hin = (din[0] * din[0] + din[1] * din[1]).sqrt();
            let hout = (dout[0] * dout[0] + dout[1] * dout[1]).sqrt();
            if hin > 1e-9 && hout > 1e-9 {
                let c2 = ((din[0] * dout[0] + din[1] * dout[1]) / (hin * hout)).clamp(-1.0, 1.0);
                let plan_angle = libm::acos(c2).to_degrees();
                if (plan_angle - angle).abs() <= 1.0 {
                    angle = plan_angle;
                }
            }
        }
        if angle < ANGLE_TOL {
            let nk = kit
                .nipple
                .as_ref()
                .ok_or_else(|| no_fitting(kit, "Nippel", "system.nipple fehlt im Typ", i))?;
            if connectors == "none" {
                return Err(CommandError::new(
                    ErrorCode::E_PORT_INCOMPATIBLE,
                    "Zwischen zwei Rohren braucht es einen Nippel (connectors: none)",
                )
                .field(format!("{}/{i}", c.field))
                .suggest(
                    "fitting.insert",
                    json!({"type": nk.type_ref, "size": kit.size}),
                ));
            }
            trim_b[i - 1] = nk.l / 2.0;
            trim_a[i] = nk.l / 2.0;
            ins_b[i - 1] = nk.insertion;
            ins_a[i] = nk.insertion;
            joints.push(Joint::Nipple { at: i });
            continue;
        }
        let bk = kit
            .bend
            .as_ref()
            .ok_or_else(|| no_fitting(kit, "Bogen", "system.bend fehlt im Typ", i))?;
        let Some(a) = bk
            .angles
            .iter()
            .copied()
            .find(|a| (a - angle).abs() <= ANGLE_TOL)
        else {
            let mut alt: Vec<f64> = bk.angles.clone();
            alt.sort_by(|x, y| (x - angle).abs().total_cmp(&(y - angle).abs()));
            return Err(CommandError::new(
                ErrorCode::E_NO_FITTING,
                format!("Kein Bogen {:.2}° im Katalog ({})", angle, bk.type_ref),
            )
            .field(format!("{}/{i}", c.field))
            .hint(format!(
                "Verfügbare Winkel: {}; nächstgelegen {}°. Punkt so legen, dass der Winkel passt.",
                bk.angles
                    .iter()
                    .map(|a| format!("{a}°"))
                    .collect::<Vec<_>>()
                    .join(", "),
                alt.first().copied().unwrap_or(90.0)
            ))
            .suggest("library.get", json!({"type": bk.type_ref})));
        };
        if mode == "none" {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!("Richtungswechsel {a}° braucht einen Bogen (mode: none)"),
            )
            .field(format!("{}/{i}", c.field))
            .suggest(
                "fitting.insert",
                json!({"type": bk.type_ref, "size": kit.size}),
            ));
        }
        let t = bk.r * libm::tan(a.to_radians() / 2.0) + bk.insertion;
        trim_b[i - 1] = t;
        trim_a[i] = t;
        ins_b[i - 1] = bk.insertion;
        ins_a[i] = bk.insertion;
        joints.push(Joint::Bend { at: i, angle: a });
    }
    // Anschluss an einen vorhandenen Port: female an female → Nippel (A13).
    let mut end_nipples: Vec<(usize, bool)> = Vec::new(); // (Segment, am Anfang?)
    for (vi, seg, at_start) in [(0usize, 0usize, true), (n - 1, n - 2, false)] {
        let Some(p) = &verts[vi].port else { continue };
        let male = p.gender == "male";
        if male {
            if at_start {
                ins_a[seg] = p.insertion
            } else {
                ins_b[seg] = p.insertion
            }
            continue;
        }
        if kit.duct_gender != "female" || p.gender != "female" {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                format!(
                    "{}.{} ({}) passt nicht an den Zug ({})",
                    p.owner_label, p.name, p.gender, kit.duct_gender
                ),
            )
            .field(format!("{}/{vi}", c.field)));
        }
        let nk = kit
            .nipple
            .as_ref()
            .ok_or_else(|| no_fitting(kit, "Nippel", "system.nipple fehlt im Typ", vi))?;
        if connectors == "none" {
            return Err(CommandError::new(
                ErrorCode::E_PORT_INCOMPATIBLE,
                "Rohr an Rohr braucht einen Nippel (connectors: none)",
            )
            .field(format!("{}/{vi}", c.field))
            .suggest(
                "fitting.insert",
                json!({"type": nk.type_ref, "size": kit.size}),
            ));
        }
        if at_start {
            trim_a[seg] = nk.l;
            ins_a[seg] = nk.insertion
        } else {
            trim_b[seg] = nk.l;
            ins_b[seg] = nk.insertion
        }
        end_nipples.push((seg, at_start));
    }

    // Gerade Stücke
    struct Straight {
        a: P3,
        b: P3,
        axis: f64,
        cut: f64,
    }
    let mut straights = Vec::new();
    for s in 0..n - 1 {
        let (p0, p1) = (verts[s].p, verts[s + 1].p);
        let u = unit3(sub3(p1, p0));
        let l = len3(sub3(p1, p0));
        let axis = l - trim_a[s] - trim_b[s];
        if axis <= 1e-4 {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!(
                    "Strecke {} → {} ist {} mm lang, Formstücke brauchen {} mm",
                    s,
                    s + 1,
                    mm_num(l),
                    mm_num(trim_a[s] + trim_b[s])
                ),
            )
            .field(format!("{}/{}", c.field, s + 1))
            .hint("Punkte weiter auseinander legen."));
        }
        let a = add3(p0, mul3(u, trim_a[s]));
        let b = sub3(p1, mul3(u, trim_b[s]));
        straights.push(Straight {
            a,
            b,
            axis,
            cut: axis + ins_a[s] + ins_b[s],
        });
    }

    // Entitäten
    let mut ops: Vec<Op> = Vec::new();
    let mut ids: Vec<(EntityId, ShortId)> = Vec::new();
    let run_data = c.run_data.clone();
    let port_json = |name: &str, pos: P3, nrm: P3, gender: &str, insertion: f64| {
        json!({
            "name": name, "position": q3(pos), "normal": qn(nrm), "d": mm_num(kit.d), "shape": "round",
            "joint": kit.joint, "gender": gender, "insertion": mm_num(insertion)
        })
    };
    let mut lengths = Vec::new();
    for (si, s) in straights.iter().enumerate() {
        let u = unit3(sub3(s.b, s.a));
        let placement = json!({
            "generator": "gen:kanal_rund",
            "axis": [q3(s.a), q3(s.b)],
            "ports": [port_json("port[a]", s.a, mul3(u, -1.0), &kit.duct_gender, 0.0), port_json("port[b]", s.b, u, &kit.duct_gender, 0.0)]
        });
        if let (0, Some((id, sid))) = (si, c.reuse_first) {
            // Vorhandenes Element kürzen (duct.offset): nur Achse und Ports ändern.
            let comp = c
                .state
                .entity(&id)
                .and_then(|e| e.components.get("placement"))
                .ok_or_else(|| CommandError::internal("Element ohne placement"))?;
            let patch = json!({"axis": placement["axis"], "ports": placement["ports"]});
            let post = Component::new(comp.v, stk_core::ops::merge_patch(&comp.data, &patch))
                .hash("placement");
            ops.push(Op::Set {
                id,
                key: "placement".into(),
                patch,
                pre: comp.hash("placement"),
                post,
            });
            let joints_est = kit
                .delivery
                .filter(|d| *d > 0.0)
                .map_or(0, |d| ((s.cut / d - 1e-9).ceil() as i64 - 1).max(0));
            lengths.push(json!({"element": sid.to_string(), "axis": len_json(s.axis), "cut": len_json(s.cut), "joints_estimated": joints_est}));
            ids.push((id, sid));
            continue;
        }
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("EL")?;
        let mut comps = BTreeMap::new();
        comps.insert(
            "catalog_item".into(),
            Component::new(
                1,
                json!({"type": kit.type_ref, "size": kit.size, "article": kit.article}),
            ),
        );
        comps.insert("run".into(), Component::new(1, run_data.clone()));
        comps.insert("placement".into(), Component::new(1, placement));
        ops.push(Op::Create {
            id,
            short_id: Some(sid),
            category: kit.category.clone(),
            name: None,
            components: comps,
            ref_model: None,
        });
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "part_of".into(),
            from: id,
            from_part: None,
            to: sys,
            to_part: None,
            attrs: None,
        });
        let joints_est = kit
            .delivery
            .filter(|d| *d > 0.0)
            .map_or(0, |d| ((s.cut / d - 1e-9).ceil() as i64 - 1).max(0));
        lengths.push(json!({"element": sid.to_string(), "axis": len_json(s.axis), "cut": len_json(s.cut), "joints_estimated": joints_est}));
        ids.push((id, sid));
    }
    let connect =
        |ops: &mut Vec<Op>, ctx: &mut PlanCtx<'_>, a: EntityId, ap: &str, b: EntityId, bp: &str| {
            ops.push(Op::Relate {
                rel_id: (ctx.new_id)(),
                rtype: "connects".into(),
                from: a,
                from_part: Some(ap.into()),
                to: b,
                to_part: Some(bp.into()),
                attrs: None,
            });
        };
    let mut fittings_out = Vec::new();
    let mut connectors_out = Vec::new();
    let mut fit_ops: Vec<(EntityId, ShortId, &'static str, Value, Value, usize)> = Vec::new();
    for j in &joints {
        match j {
            Joint::Bend { at, angle } => {
                let bk = kit
                    .bend
                    .as_ref()
                    .ok_or_else(|| CommandError::internal("Bogen fehlt"))?;
                let pa = straights[at - 1].b;
                let pb = straights[*at].a;
                let din = unit3(sub3(verts[*at].p, verts[at - 1].p));
                let dout = unit3(sub3(verts[at + 1].p, verts[*at].p));
                let id = (ctx.new_id)();
                let sid = (ctx.new_short)("EL")?;
                let placement = json!({"generator": "gen:bogen_rund", "vertex": q3(verts[*at].p),
                    "ports": [port_json("port[a]", pa, mul3(din, -1.0), "male", bk.insertion), port_json("port[b]", pb, dout, "male", bk.insertion)]});
                let fit = json!({"kind": "bend", "params": {"angle": angle, "radius": mm_num(bk.r)}, "source": {"driven_by": format!("{}.port[b]", ids[at - 1].1)}, "insulation": c.insulation.clone()});
                fittings_out.push(json!({"id": sid.to_string(), "kind": "bend", "angle": format!("{angle}°"), "radius": len_json(bk.r),
                    "rule": format!("Richtungswechsel {angle}° → Bogen R = {}·d (Typregel)", fmt_ratio(bk.r / kit.d)), "type": bk.type_ref, "size": kit.size, "article": bk.article, "auto": true}));
                fit_ops.push((id, sid, "bend", placement, fit, *at));
            }
            Joint::Nipple { at } => {
                let nk = kit
                    .nipple
                    .as_ref()
                    .ok_or_else(|| CommandError::internal("Nippel fehlt"))?;
                let pa = straights[at - 1].b;
                let pb = straights[*at].a;
                let u = unit3(sub3(pb, pa));
                let id = (ctx.new_id)();
                let sid = (ctx.new_short)("EL")?;
                let placement = json!({"generator": "gen:verbinder.nippel", "ports": [port_json("port[a]", pa, mul3(u, -1.0), "male", nk.insertion), port_json("port[b]", pb, u, "male", nk.insertion)]});
                let fit = json!({"kind": "nipple", "params": {"length": mm_num(nk.l)}, "source": {"driven_by": format!("{}.port[b]", ids[at - 1].1)}});
                connectors_out.push(json!({"id": sid.to_string(), "kind": "nipple", "between": [ids[at - 1].1.to_string(), ids[*at].1.to_string()], "article": nk.article}));
                fit_ops.push((id, sid, "nipple", placement, fit, *at));
            }
        }
    }
    for (id, sid, kind, placement, fit, at) in fit_ops {
        let tref = if kind == "bend" {
            kit.bend.as_ref().map(|b| b.type_ref.clone())
        } else {
            kit.nipple.as_ref().map(|b| b.type_ref.clone())
        };
        let art = if kind == "bend" {
            kit.bend.as_ref().and_then(|b| b.article.clone())
        } else {
            kit.nipple.as_ref().and_then(|b| b.article.clone())
        };
        let mut comps = BTreeMap::new();
        comps.insert(
            "catalog_item".into(),
            Component::new(1, json!({"type": tref, "size": kit.size, "article": art})),
        );
        comps.insert("fitting".into(), Component::new(1, fit));
        comps.insert("placement".into(), Component::new(1, placement));
        ops.push(Op::Create {
            id,
            short_id: Some(sid),
            category: "fitting".into(),
            name: None,
            components: comps,
            ref_model: None,
        });
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "part_of".into(),
            from: id,
            from_part: None,
            to: sys,
            to_part: None,
            attrs: None,
        });
        connect(&mut ops, ctx, ids[at - 1].0, "port[b]", id, "port[a]");
        connect(&mut ops, ctx, id, "port[b]", ids[at].0, "port[a]");
    }
    // Nippel am vorhandenen Anschluss
    for (seg, at_start) in end_nipples {
        let nk = kit
            .nipple
            .as_ref()
            .ok_or_else(|| CommandError::internal("Nippel fehlt"))?;
        let vi = if at_start { 0 } else { n - 1 };
        let p = verts[vi]
            .port
            .clone()
            .ok_or_else(|| CommandError::internal("Port fehlt"))?;
        let inner = if at_start {
            straights[seg].a
        } else {
            straights[seg].b
        };
        let u = unit3(sub3(inner, p.position));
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
        comps.insert("fitting".into(), Component::new(1, json!({"kind": "nipple", "params": {"length": mm_num(nk.l)}, "source": {"driven_by": format!("{}.{}", p.owner_label, p.name)}})));
        comps.insert("placement".into(), Component::new(1, json!({"generator": "gen:verbinder.nippel", "ports": [port_json("port[a]", p.position, mul3(u, -1.0), "male", nk.insertion), port_json("port[b]", inner, u, "male", nk.insertion)]})));
        ops.push(Op::Create {
            id,
            short_id: Some(sid),
            category: "fitting".into(),
            name: None,
            components: comps,
            ref_model: None,
        });
        ops.push(Op::Relate {
            rel_id: (ctx.new_id)(),
            rtype: "part_of".into(),
            from: id,
            from_part: None,
            to: sys,
            to_part: None,
            attrs: None,
        });
        connect(&mut ops, ctx, p.owner, &p.name, id, "port[a]");
        let own_port = if at_start { "port[a]" } else { "port[b]" };
        connect(&mut ops, ctx, id, "port[b]", ids[seg].0, own_port);
        connectors_out.push(json!({"id": sid.to_string(), "kind": "nipple", "between": [p.owner_label, ids[seg].1.to_string()], "article": nk.article}));
    }
    // Direkter Anschluss an einen male-Port
    for (vi, seg, at_start) in [(0usize, 0usize, true), (n - 1, n - 2, false)] {
        if let Some(p) = &verts[vi].port
            && p.gender == "male"
        {
            let own_port = if at_start { "port[a]" } else { "port[b]" };
            connect(&mut ops, ctx, p.owner, &p.name, ids[seg].0, own_port);
        }
    }
    let mut ports_open = Vec::new();
    if verts[0].port.is_none() {
        ports_open.push(format!("{}.port[a]", ids[0].1));
    }
    if verts[n - 1].port.is_none() {
        ports_open.push(format!("{}.port[b]", ids[n - 2].1));
    }

    let segs = straights.iter().map(|s| (s.a, s.b)).collect();
    Ok(Chain {
        ops,
        ids,
        segs,
        fittings_out,
        connectors_out,
        lengths,
        ports_open,
    })
}

fn fmt_ratio(x: f64) -> String {
    let v = (x * 100.0).round() / 100.0;
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0');
    let s = if s.ends_with('.') {
        format!("{s}0")
    } else {
        s.to_string()
    };
    s.replace('.', ",")
}

pub(crate) fn no_fitting(kit: &Kit, what: &str, why: &str, i: usize) -> CommandError {
    CommandError::new(
        ErrorCode::E_NO_FITTING,
        format!("Kein {what} für {} Ø {}: {why}", kit.type_ref, kit.size),
    )
    .field(format!("/route/points/{i}"))
    .suggest("library.search", json!({"query": what.to_lowercase()}))
}

/// Verschiebt Segmente parallel zur Bezugslinie auf den Abstand `off` (Seite aus der Lage).
pub(crate) fn apply_lateral(
    verts: &mut [Vertex],
    line: &Line2,
    off: f64,
) -> Result<(), CommandError> {
    let l = (line.dir[0] * line.dir[0] + line.dir[1] * line.dir[1]).sqrt();
    let u = [line.dir[0] / l, line.dir[1] / l];
    let nrm = [-u[1], u[0]];
    let signed = |p: P3| (p[0] - line.p[0]) * nrm[0] + (p[1] - line.p[1]) * nrm[1];
    let n = verts.len();
    // Pro Segment: Verschiebung senkrecht zur Linie (nur parallele Segmente).
    let mut shift: Vec<Option<f64>> = vec![None; n - 1];
    let mut any = false;
    for s in 0..n - 1 {
        let d = sub3(verts[s + 1].p, verts[s].p);
        let dl = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if dl < 1e-9 {
            continue;
        }
        let cross = (d[0] * u[1] - d[1] * u[0]) / dl;
        if cross.abs() > 1e-6 {
            continue;
        }
        let mid = mul3(add3(verts[s].p, verts[s + 1].p), 0.5);
        let cur = signed(mid);
        if cur.abs() < 1e-9 {
            return Err(CommandError::new(
                ErrorCode::E_AMBIGUOUS_REF,
                "Seite zum Bezug ist nicht eindeutig (Zug liegt auf der Bezugslinie)",
            )
            .field("/route/lateral"));
        }
        shift[s] = Some(off * cur.signum() - cur);
        any = true;
    }
    if !any {
        return Err(CommandError::validation(
            "/route/lateral",
            "Kein Abschnitt des Zugs liegt parallel zum Seitenbezug",
        ));
    }
    let mv = |p: P3, k: f64| [p[0] + nrm[0] * k, p[1] + nrm[1] * k, p[2]];
    let orig: Vec<P3> = verts.iter().map(|v| v.p).collect();
    for (i, v) in verts.iter_mut().enumerate() {
        let before = if i > 0 { shift[i - 1] } else { None };
        let after = if i < n - 1 { shift[i] } else { None };
        let k = match (before, after) {
            (Some(a), Some(b)) if (a - b).abs() > 1e-9 => {
                return Err(CommandError::validation(
                    "/route/lateral",
                    "Zwei parallele Abschnitte bräuchten verschiedene Verschiebungen",
                ));
            }
            (Some(a), _) | (_, Some(a)) => a,
            (None, None) => 0.0,
        };
        if k.abs() < 1e-12 {
            continue;
        }
        if v.port.is_some() {
            return Err(CommandError::new(
                ErrorCode::E_DOES_NOT_FIT,
                format!(
                    "Seitenbezug verschiebt den Anschluss um {} mm",
                    mm_num(k.abs())
                ),
            )
            .field("/route/lateral")
            .hint("Seitenbezug weglassen oder den Anschluss als Bezug nehmen."));
        }
        // Ecke zwischen verschobenem und nicht verschobenem Abschnitt: auf dem nicht verschobenen
        // Abschnitt entlanggleiten (Schnitt der Geraden).
        let other = match (before, after) {
            (Some(_), None) if i < n - 1 => Some(orig[i + 1]),
            (None, Some(_)) if i > 0 => Some(orig[i - 1]),
            _ => None,
        };
        match other {
            Some(o) => {
                let d = sub3(orig[i], o);
                let along = d[0] * nrm[0] + d[1] * nrm[1];
                if along.abs() < 1e-12 {
                    return Err(CommandError::validation(
                        "/route/lateral",
                        "Ecke lässt sich nicht verschieben",
                    ));
                }
                let t = k / along;
                v.p = [orig[i][0] + d[0] * t, orig[i][1] + d[1] * t, orig[i][2]];
            }
            None => v.p = mv(orig[i], k),
        }
    }
    Ok(())
}

/// Kollision bzw. Abstand eines geraden Stücks mit einem Hindernis (Hüllquader).
pub(crate) fn clash(
    a: P3,
    b: P3,
    hull: &Hull,
    ob: &crate::scene::Obstacle,
    sid: &ShortId,
    base: f64,
) -> Option<Value> {
    let (ol, oh) = ob.bbox;
    // Hüllquader des Stücks: Körper bzw. Montagehülle.
    let boxes = |r_side: f64, r_top: f64, r_bot: f64| -> (P3, P3) {
        let mut lo = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])];
        let mut hi = [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
        let horiz_x = (b[0] - a[0]).abs() > (b[1] - a[1]).abs();
        // Quer zur Achse um den Seitenradius, in z um oben/unten.
        let (k_side, k_along) = if horiz_x { (1, 0) } else { (0, 1) };
        lo[k_side] -= r_side;
        hi[k_side] += r_side;
        let _ = k_along;
        lo[2] -= r_bot;
        hi[2] += r_top;
        (lo, hi)
    };
    let overlap = |l: P3, h: P3| -> Option<[f64; 3]> {
        let mut o = [0.0; 3];
        for k in 0..3 {
            o[k] = h[k].min(oh[k]) - l[k].max(ol[k]);
            if o[k] <= 1e-6 {
                return None;
            }
        }
        Some(o)
    };
    let what = match ob.category.as_str() {
        "beam" => "Unterzug",
        "slab" => "Decke",
        "wall" => "Wand",
        "roof" => "Dach",
        _ => "Objekt",
    };
    let (bl, bh) = boxes(hull.body, hull.body, hull.body);
    let msg = |env: &str, dz: f64, top: f64, bot: f64| {
        format!(
            "Kanal (OK {}, UK {}) überdeckt {what} {} (Referenz, UK {}) um {} mm ({env})",
            kote(top - base),
            kote(bot - base),
            ob.label,
            kote(ol[2] - base),
            mm_num(dz)
        )
    };
    if let Some(o) = overlap(bl, bh) {
        return Some(
            json!({"code": "W_CLASH", "entities": [sid.to_string(), ob.label], "envelope": "body",
            "message": msg("Körper", o[2], bh[2], bl[2]), "overlap": len_json(o[2])}),
        );
    }
    let r_top = hull.body + hull.ins;
    let (ml, mh) = boxes(
        hull.body + hull.ins + hull.side,
        r_top,
        hull.body + hull.ins + hull.bottom,
    );
    if let Some(o) = overlap(ml, mh) {
        return Some(
            json!({"code": "W_CLASH", "entities": [sid.to_string(), ob.label], "envelope": "mounting",
            "message": msg("Montagehülle", o[2], mh[2], ml[2]), "overlap": len_json(o[2])}),
        );
    }
    // Sollabstand: Montagehülle um CLEARANCE vergrössert.
    let gl = [ml[0] - CLEARANCE, ml[1] - CLEARANCE, ml[2] - CLEARANCE];
    let gh = [mh[0] + CLEARANCE, mh[1] + CLEARANCE, mh[2] + CLEARANCE];
    if overlap(gl, gh).is_some() {
        let gap = [
            ol[0] - mh[0],
            ml[0] - oh[0],
            ol[1] - mh[1],
            ml[1] - oh[1],
            ol[2] - mh[2],
            ml[2] - oh[2],
        ]
        .into_iter()
        .fold(f64::NEG_INFINITY, f64::max);
        return Some(
            json!({"code": "W_CLEARANCE", "entities": [sid.to_string(), ob.label], "envelope": "mounting",
            "message": format!("Abstand Montagehülle zu {what} {} ist {} mm, Soll {} mm", ob.label, mm_num(gap), mm_num(CLEARANCE)),
            "gap": len_json(gap)}),
        );
    }
    None
}

// ───────────────────────────── duct.create (Paket 36) ─────────────────────────────

/// Ein Kanalstück zwischen zwei Punkten bzw. Anschlüssen (C §6.0.4: dasselbe Schema wie
/// `duct.create_polyline` mit genau zwei Punkten).
#[command(name = "duct.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["lueftung_planen", "platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuctCreate {
    #[serde(rename = "type")]
    pub type_ref: String,
    pub size: Value,
    pub system: String,
    pub route: Value,
    pub roll: Option<Value>,
    pub insulation: Option<Value>,
    pub fittings: Option<Value>,
}

impl JsonSchema for DuctCreate {
    fn schema_name() -> Cow<'static, str> {
        "DuctCreate".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // C §6.0.4 mit genau zwei Punkten.
        json_schema!({
            "type": "object",
            "required": ["type", "size", "system", "route"],
            "properties": {
                "type":       {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                "size":       {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
                "system":     {"$ref": "struktura://schema/ref/entity", "description": "Teilsystem, z. B. 'system:ZUL-1' oder 'SY-0002'"},
                "route":      {"$ref": "struktura://schema/place/v1#/$defs/Route", "description": "genau zwei Punkte"},
                "roll":       {"$ref": "struktura://schema/place/v1#/$defs/Angle", "description": "nur eckig/flachoval: Drehung um die Achse; 0 = Breite waagrecht (B-4.1 Run.roll)"},
                "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec", "default": null},
                "fittings":   {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for DuctCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "duct.create läuft nur über die Sitzung (braucht Bibliothek und Referenzschicht)",
        ))
    }
}

impl From<DuctCreate> for DuctCreatePolyline {
    fn from(d: DuctCreate) -> Self {
        Self {
            type_ref: d.type_ref,
            size: d.size,
            system: d.system,
            route: d.route,
            roll: d.roll,
            insulation: d.insulation,
            fittings: d.fittings,
            slope: None,
        }
    }
}

fn two_points(input: &Value) -> Result<DuctCreatePolyline, CommandError> {
    let inp: DuctCreate = serde_json::from_value(input.clone())
        .map_err(|e| CommandError::validation("", &e.to_string()))?;
    let n = inp.route["points"].as_array().map_or(0, Vec::len);
    if n != 2 {
        return Err(CommandError::validation(
            "/route/points",
            &format!("duct.create braucht genau zwei Punkte, nicht {n}"),
        )
        .suggest("duct.create_polyline", json!({})));
    }
    Ok(inp.into())
}

/// Planer für `duct.create`: dieselbe Kette wie der Kanalzug, mit genau zwei Punkten.
#[derive(Debug, Default)]
pub struct DuctCreatePlanner;

impl ExternalPlanner for DuctCreatePlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp = two_points(input)?;
        Ok(Box::new(load_kit(&inp, services)?))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let kit = *prepared
            .downcast::<Kit>()
            .map_err(|_| CommandError::internal("duct.create: falsche Vorbereitung"))?;
        let inp = two_points(&input)?;
        plan(&inp, &kit, ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}
