//! `ref_model.map_levels` (Paket 58): Referenz-Geschosse eigenen Geschossen zuordnen.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `ref_model`, `mode?` (`auto`, `by_name`,
//! `by_elevation`, `keep`), `pairs?` [{`ifc_level`, `level`}]. Die Zuordnung steht am
//! Referenzmodell (Komponente `ref_model`, Feld `levels`), wie sie `ifc.import` anlegt; Fang und
//! Geschossfilter lesen sie dort (A20: die Referenzentitäten selbst bleiben unverändert).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, command};
use stk_model::{Component, Entity, State};

use crate::cmds::{Plan, PlanCtx, Planned, resolve};
use crate::ops::{Op, merge_patch};

/// Automatische Zuordnung vor den Paaren.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MapMode {
    /// Erst nach Name, sonst nach Höhe.
    Auto,
    ByName,
    ByElevation,
    /// Bisherige Zuordnung behalten, nur die Paare ändern.
    #[default]
    Keep,
}

/// Eine Zuordnung.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelPair {
    /// IFC-Geschoss: Name in der Datei oder GlobalId.
    #[schemars(length(min = 1))]
    pub ifc_level: String,
    /// Eigenes Geschoss (z. B. `level:3.OG` oder `GS-0003`); `null` hebt die Zuordnung auf.
    pub level: Option<String>,
}

/// Referenz-Geschosse eigenen Geschossen zuordnen.
#[command(name = "ref_model.map_levels", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["interop"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefModelMapLevels {
    /// Referenzmodell, z. B. `ref_model:arch_v7`.
    #[schemars(length(min = 1))]
    pub ref_model: String,
    /// Automatik vor den Paaren; ohne Angabe `keep` (mit Paaren) bzw. `auto` (ohne Paare).
    pub mode: Option<MapMode>,
    /// Einzelne Zuordnungen; sie gelten nach der Automatik.
    #[schemars(length(max = 200))]
    pub pairs: Option<Vec<LevelPair>>,
}

impl Execute for RefModelMapLevels {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::new(
            ErrorCode::E_INTERNAL,
            "ref_model.map_levels läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Ein IFC-Geschoss des Referenzmodells.
struct Storey<'a> {
    global_id: String,
    name: Option<String>,
    elevation_mm: Option<f64>,
    _e: &'a Entity,
}

fn storeys<'a>(st: &'a State, rm: &stk_model::EntityId) -> Vec<Storey<'a>> {
    let mut v: Vec<Storey<'a>> = st
        .entities
        .values()
        .map(AsRef::as_ref)
        .filter(|e| e.ref_model.as_ref() == Some(rm))
        .filter_map(|e| {
            let p = &e.components.get("provenance")?.data;
            if p["ifc_class"] != "IfcBuildingStorey" {
                return None;
            }
            Some(Storey {
                global_id: p["global_id"].as_str()?.to_string(),
                name: p["ifc_name"].as_str().map(str::to_string),
                elevation_mm: p["elevation"]
                    .as_str()
                    .and_then(|s| s.strip_suffix(" mm"))
                    .and_then(|s| s.trim().parse().ok()),
                _e: e,
            })
        })
        .collect();
    v.sort_by(|a, b| {
        a.elevation_mm
            .unwrap_or(0.0)
            .total_cmp(&b.elevation_mm.unwrap_or(0.0))
            .then(a.global_id.cmp(&b.global_id))
    });
    v
}

fn short(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

impl Plan for RefModelMapLevels {
    fn plan(self, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError> {
        let st = ctx.state;
        let id = resolve(st, &self.ref_model, "/ref_model")?;
        let e = st
            .entity(&id)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        if e.category != "ref_model" {
            return Err(CommandError::validation(
                "/ref_model",
                &format!("«{}» ist kein Referenzmodell", self.ref_model),
            )
            .suggest("model.query", json!({"filter": {"category": "ref_model"}})));
        }
        let comp = e
            .components
            .get("ref_model")
            .ok_or_else(|| CommandError::internal("ref_model ohne Komponente"))?;
        let storeys = storeys(st, &id);
        if storeys.is_empty() {
            return Err(CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("«{}» hat keine IFC-Geschosse", self.ref_model),
            )
            .field("/ref_model"));
        }
        let mut map: BTreeMap<String, Option<String>> = BTreeMap::new();
        for l in comp.data["levels"].as_array().into_iter().flatten() {
            if let Some(g) = l["global_id"].as_str() {
                map.insert(g.to_string(), l["mapped_to"].as_str().map(str::to_string));
            }
        }
        let before = map.clone();
        let pairs = self.pairs.unwrap_or_default();
        let mode = self.mode.unwrap_or(if pairs.is_empty() {
            MapMode::Auto
        } else {
            MapMode::Keep
        });
        let own = crate::reads::level_elevations(st);
        if mode != MapMode::Keep {
            for s in &storeys {
                let by_name = || {
                    own.iter()
                        .find(|(l, _, _)| l.name.is_some() && l.name == s.name)
                        .map(|(l, _, _)| short(l))
                };
                let by_elev = || {
                    let z = s.elevation_mm? / 1000.0;
                    own.iter()
                        .find(|(_, _, f)| f.is_some_and(|f| (f - z).abs() < 0.0005))
                        .map(|(l, _, _)| short(l))
                };
                let m = match mode {
                    MapMode::ByName => by_name(),
                    MapMode::ByElevation => by_elev(),
                    _ => by_name().or_else(by_elev),
                };
                map.insert(s.global_id.clone(), m);
            }
        }
        for (i, p) in pairs.iter().enumerate() {
            let field = format!("/pairs/{i}/ifc_level");
            let hits: Vec<&Storey> = storeys
                .iter()
                .filter(|s| s.global_id == p.ifc_level || s.name.as_deref() == Some(&p.ifc_level))
                .collect();
            let s = match hits.as_slice() {
                [s] => s,
                [] => {
                    return Err(CommandError::new(
                        ErrorCode::E_NOT_FOUND,
                        format!(
                            "IFC-Geschoss «{}» gibt es in «{}» nicht",
                            p.ifc_level, self.ref_model
                        ),
                    )
                    .field(&field)
                    .hint(format!(
                        "Vorhanden: {}",
                        storeys
                            .iter()
                            .map(|s| s.name.clone().unwrap_or_else(|| s.global_id.clone()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                    .suggest("ifc.inspect", json!({"path": comp.data["source"]})));
                }
                many => {
                    return Err(CommandError::new(
                        ErrorCode::E_AMBIGUOUS_REF,
                        format!(
                            "IFC-Geschoss «{}» gibt es {}-mal; GlobalId angeben",
                            p.ifc_level,
                            many.len()
                        ),
                    )
                    .field(&field)
                    .hint(format!(
                        "GlobalIds: {}",
                        many.iter()
                            .map(|s| s.global_id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
            };
            let target = match &p.level {
                None => None,
                Some(r) => {
                    let lf = format!("/pairs/{i}/level");
                    let lid = resolve(st, r, &lf)?;
                    let l = st
                        .entity(&lid)
                        .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
                    if l.category != "level" {
                        return Err(CommandError::validation(
                            &lf,
                            &format!("«{r}» ist kein Geschoss"),
                        )
                        .suggest("level.list", json!({})));
                    }
                    Some(short(l))
                }
            };
            map.insert(s.global_id.clone(), target);
        }
        let table: Vec<Value> = storeys
            .iter()
            .map(|s| json!({"global_id": s.global_id, "mapped_to": map.get(&s.global_id).cloned().flatten()}))
            .collect();
        let name_of = |sid: &str| {
            own.iter()
                .find(|(l, _, _)| short(l) == sid)
                .and_then(|(l, _, _)| l.name.clone())
        };
        let levels: Vec<Value> = storeys
            .iter()
            .map(|s| {
                let m = map.get(&s.global_id).cloned().flatten();
                json!({
                    "global_id": s.global_id,
                    "ifc_name": s.name,
                    "elevation": s.elevation_mm.map(|v| json!({"value": v, "unit": "mm"})),
                    "mapped_to": m,
                    "level_name": m.as_deref().and_then(name_of),
                })
            })
            .collect();
        let changed = storeys
            .iter()
            .filter(|s| {
                before.get(&s.global_id).cloned().flatten()
                    != map.get(&s.global_id).cloned().flatten()
            })
            .count();
        let unmapped = levels.iter().filter(|l| l["mapped_to"].is_null()).count();
        let mut notes = Vec::new();
        if unmapped > 0 {
            notes.push(format!("{unmapped} IFC-Geschoss(e) ohne Zuordnung: Ihre Objekte erscheinen in keinem Geschossfilter."));
        }
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for l in &levels {
            if let Some(m) = l["mapped_to"].as_str() {
                *seen.entry(m).or_default() += 1;
            }
        }
        for (m, n) in seen.iter().filter(|(_, n)| **n > 1) {
            notes.push(format!("{n} IFC-Geschosse zeigen auf {m}."));
        }
        let patch = json!({"levels": table});
        let mut ops = Vec::new();
        if changed > 0 {
            let post = Component::new(comp.v, merge_patch(&comp.data, &patch)).hash("ref_model");
            ops.push(Op::Set {
                id,
                key: "ref_model".into(),
                patch,
                pre: comp.hash("ref_model"),
                post,
            });
        }
        let untrusted = (0..levels.len())
            .map(|i| format!("/levels/{i}/ifc_name"))
            .collect();
        Ok(Planned {
            ops,
            result: json!({
                "ref_model": e.name,
                "mode": serde_json::to_value(mode).unwrap_or(Value::Null),
                "levels": levels,
                "changed": changed,
                "unmapped": unmapped,
                "notes": notes,
            }),
            blobs: vec![],
            untrusted,
            ..Default::default()
        })
    }
}

impl serde::Serialize for MapMode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match self {
            MapMode::Auto => "auto",
            MapMode::ByName => "by_name",
            MapMode::ByElevation => "by_elevation",
            MapMode::Keep => "keep",
        })
    }
}
