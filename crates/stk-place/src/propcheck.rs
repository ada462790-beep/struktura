//! Fachprüfung für `proposal.check` (Paket 47). Die Sitzung wendet den Vorschlag im Speicher an
//! und ruft diesen Leser mit dem Ergebnisstand und den berührten Entitäten auf. Geprüft wird
//! nur, was den Vorschlag betrifft: Datenkonsistenz (`model.validate`) und Kollision bzw.
//! Abstand der berührten geraden Kanäle (`check.run` clash/clearance).

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Services};
use stk_core::jobs::ExternalReader;
use stk_model::{EntityId, Hash, Snapshot, State};

use crate::check::geometry;
use crate::validate::{Check, findings};

/// Eingabe der Sitzung (intern, nicht Teil des Befehlsschemas).
#[derive(Debug, Deserialize)]
struct Inspect {
    #[allow(dead_code)]
    proposal: String,
    touched: Vec<String>,
}

/// Leser hinter `proposal.check`.
#[derive(Debug, Default)]
pub struct ProposalCheckReader;

fn risk_of(severity: &str, code: &str) -> &'static str {
    match (severity, code) {
        (_, "CLEARANCE") => "low",
        ("error", _) => "high",
        _ => "medium",
    }
}

impl ExternalReader for ProposalCheckReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        services: &Services,
    ) -> Result<Value, CommandError> {
        let inp: Inspect = serde_json::from_value(input)
            .map_err(|e| CommandError::internal(&format!("proposal.check: {e}")))?;
        let st: &State = &snap.state;
        let ids: BTreeSet<EntityId> = st
            .entities
            .values()
            .filter(|e| inp.touched.contains(&e.id.0.to_string()))
            .map(|e| e.id)
            .collect();
        let labels: BTreeSet<String> = ids
            .iter()
            .filter_map(|i| st.entity(i))
            .filter_map(|e| e.short_id.map(|s| s.to_string()))
            .collect();
        let hits = |refs: &Value| {
            refs.as_array().is_some_and(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .any(|r| labels.contains(r.split_once('.').map_or(r, |(e, _)| e)))
            })
        };
        let mut out = Vec::new();
        let all = [
            Check::Relations,
            Check::ShortIds,
            Check::Connections,
            Check::Systems,
            Check::Geometry,
        ];
        for f in findings(st, &all).into_iter().filter(|f| hits(&f["refs"])) {
            let sev = f["severity"].as_str().unwrap_or("warning");
            out.push(json!({"kind": f["check"], "risk": risk_of(sev, ""), "refs": f["refs"], "message": f["message"]}));
        }
        let own: BTreeSet<EntityId> = ids
            .iter()
            .copied()
            .filter(|i| {
                st.entity(i).is_some_and(|e| {
                    e.ref_model.is_none() && e.components.contains_key("catalog_item")
                })
            })
            .collect();
        let lib = services.library.as_deref();
        for want_clash in [true, false] {
            let (f, _) = geometry(st, &own, lib, blobs, want_clash)?;
            for x in f {
                let code = x["code"].as_str().unwrap_or_default();
                out.push(json!({"kind": code.to_lowercase(), "risk": risk_of(x["severity"].as_str().unwrap_or(""), code),
                                "refs": x["refs"], "message": x["message"]}));
            }
        }
        Ok(
            json!({"checks": ["relations", "short_ids", "connections", "systems", "geometry", "clash", "clearance"],
                  "anomalies": out}),
        )
    }
}
