//! `fitting.select` (Paket 31): passende Formstücktypen und -grössen aus dem Katalog für einen Port
//! bzw. eine Anschlusssituation zweier Ports (A13).
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben: `{a, b?, kind?, fittings?}`.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Hash, Snapshot};

use crate::features::dot;
use crate::place::{PortTpl, port_templates};
use crate::polyline::{len3, open_library, sub3};
use crate::scene::{PortAt, Scene, mm_num};

const KINDS: [&str; 15] = [
    "bend",
    "offset",
    "offset_piece",
    "tee",
    "saddle",
    "wye",
    "cross",
    "reduction",
    "transition",
    "nipple",
    "coupling",
    "end_cap",
    "access_door",
    "joint_adapter",
    "flex",
];

/// Passende Formstücke aus dem Katalog suchen.
#[command(name = "fitting.select", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FittingSelect {
    pub a: String,
    pub b: Option<String>,
    pub kind: Option<String>,
    pub fittings: Option<Value>,
}

impl JsonSchema for FittingSelect {
    fn schema_name() -> Cow<'static, str> {
        "FittingSelect".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let r = json!({"$ref": "struktura://schema/place/v1#/$defs/ConnectorRef"});
        json_schema!({
            "type": "object", "additionalProperties": false, "required": ["a"],
            "properties": {
                "a": r, "b": r,
                "kind": {"enum": KINDS},
                "fittings": {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
            }
        })
    }
}

impl Execute for FittingSelect {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "fitting.select läuft über die Sitzung (braucht Bibliothek und Modell)",
        ))
    }
}

/// Katalogart ↔ Befehlsart (C §6.0.7).
fn cmd_kind(catalog: &str) -> Option<&'static str> {
    Some(match catalog {
        "bend" => "bend",
        "reducer" => "reduction",
        "end_cap" => "end_cap",
        "nipple" => "nipple",
        "socket" => "coupling",
        "saddle" => "saddle",
        "tee" => "tee",
        "wye" => "wye",
        "cross" => "cross",
        "transition" => "transition",
        _ => return None,
    })
}

fn mates(x: &str, y: &str) -> bool {
    matches!((x, y), ("male", "female") | ("female", "male"))
}

fn port_only(r: &str, field: &str) -> Result<(), CommandError> {
    if !r.contains(".port[") {
        return Err(CommandError::validation(
            field,
            "Hier nur Ports «<Kurz-ID>.port[<name>]»",
        ));
    }
    Ok(())
}

/// Leser für `fitting.select`.
#[derive(Debug, Default)]
pub struct FittingSelectReader;

impl ExternalReader for FittingSelectReader {
    #[allow(clippy::too_many_lines)]
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        services: &Services,
    ) -> Result<Value, CommandError> {
        let inp: FittingSelect = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        port_only(&inp.a, "/a")?;
        if let Some(b) = &inp.b {
            port_only(b, "/b")?;
        }
        let scene = Scene::new(&snap.state, blobs);
        let a = scene.port(&inp.a, "/a")?;
        let b: Option<PortAt> = match &inp.b {
            Some(r) => Some(scene.port(r, "/b")?),
            None => None,
        };
        if let Some(b) = &b
            && b.owner == a.owner
            && b.name == a.name
        {
            return Err(CommandError::validation("/b", "a und b sind derselbe Port"));
        }
        let prefer: Vec<String> = inp
            .fittings
            .as_ref()
            .and_then(|f| f["prefer_types"].as_array())
            .map(|v| {
                v.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        // Lage zwischen a und b: Winkel der Richtungsänderung, Abstand
        let situation = b.as_ref().map(|b| {
            let turn = libm::acos((-dot(a.normal, b.normal)).clamp(-1.0, 1.0)).to_degrees();
            let gap = len3(sub3(b.position, a.position));
            (turn, gap)
        });
        let lib = open_library(services.library.as_deref())?;
        let mut types = lib
            .types()
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        types.sort_by(|x, y| x.key.cmp(&y.key));
        let mut out = Vec::new();
        for t in &types {
            let Some(kind) = t.doc["fitting_kind"].as_str().and_then(cmd_kind) else {
                continue;
            };
            if inp.kind.as_deref().is_some_and(|k| k != kind) {
                continue;
            }
            let type_ref = format!("lib:{}", t.key);
            if !prefer.is_empty() && !prefer.contains(&type_ref) {
                continue;
            }
            if t.doc["shape"] != "round" {
                continue;
            }
            for row in t.doc["sizes"].as_array().into_iter().flatten() {
                let Ok(tp) = port_templates(&t.doc, row, &type_ref) else {
                    continue;
                };
                // Port, der an a steckt (Ø gleich, Steckende passt bzw. neutral beim Sattel)
                let fits = |p: &PortTpl, q: &PortAt| {
                    (p.d - q.d).abs() < 1e-6 && (mates(&p.gender, &q.gender) || kind == "saddle")
                };
                let Some(ia) = tp.iter().position(|p| fits(p, &a)) else {
                    continue;
                };
                let mut joint_b = Value::Null;
                if let Some(b) = &b {
                    // ein anderer Port muss an b passen (Endkappe hat keinen)
                    let Some(ib) = tp
                        .iter()
                        .enumerate()
                        .position(|(i, p)| i != ia && fits(p, b))
                    else {
                        continue;
                    };
                    joint_b = json!(tp[ib].name);
                }
                let mut c = json!({
                    "kind": kind,
                    "type": type_ref,
                    "size": row["key"],
                    "article": row["article_number"],
                    "port_to_a": tp[ia].name,
                    "port_to_b": joint_b,
                    "trust": t.trust,
                });
                if kind == "bend" {
                    let angles: Vec<f64> = t.doc["angle_mode"]["angles"]
                        .as_array()
                        .map(|v| v.iter().filter_map(Value::as_f64).collect())
                        .unwrap_or_default();
                    c["angles"] = json!(angles);
                    if let Some((turn, _)) = situation {
                        let near = angles
                            .iter()
                            .copied()
                            .min_by(|x, y| (x - turn).abs().total_cmp(&(y - turn).abs()));
                        c["angle_needed"] = json!(format!("{}°", (turn * 100.0).round() / 100.0));
                        c["exact"] = json!(near.is_some_and(|n| (n - turn).abs() <= 0.01));
                    }
                }
                out.push(c);
            }
        }
        let mut notes = Vec::new();
        if let Some((turn, gap)) = situation {
            notes.push(format!(
                "a → b: Richtungsänderung {}°, Abstand {} mm",
                (turn * 100.0).round() / 100.0,
                mm_num(gap)
            ));
        }
        if out.is_empty() {
            notes.push(
                "Kein passendes Formstück im Katalog (Ø, Steckende); Muffen gibt es noch nicht"
                    .into(),
            );
        }
        let next = if out.is_empty() {
            vec!["library_search"]
        } else {
            vec!["fitting_insert", "connector_connect"]
        };
        Ok(json!({"count": out.len(), "candidates": out, "notes": notes, "next": next}))
    }
}
