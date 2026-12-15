//! `ifc.inspect`: IFC-Datei lesen ohne Import (Schema, Statistik, Geschosse, Psets).
//!
//! Eingabe wie `ifc.import` (C §6.6) nur `path`; Ausgabe übernimmt die Felder `header`, `counts`,
//! `levels` und `unit_scale` aus dem Ausgabeschema von `ifc.import` und ergänzt `psets` und
//! `georef` (freigegeben vom Auftraggeber am 14.12.2026, `docs/tasks/12`).

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, command};

use crate::EXTENSION;

/// IFC-Datei lesen ohne Import (Schema, Statistik, Geschosse, Psets).
#[command(name = "ifc.inspect", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["interop"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct IfcInspect {
    /// Pfad in einem freigegebenen Projektordner (relativ zum Projektordner oder absolut).
    #[schemars(length(min = 1, max = 4096))]
    pub path: String,
}

/// Pointer (relativ zu `result`) auf Texte aus der Datei (K09).
fn untrusted_pointers(r: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for k in ["application", "preprocessor", "timestamp", "file_name"] {
        if r["header"][k].is_string() {
            out.push(format!("/header/{k}"));
        }
    }
    for k in ["author", "organization", "view_definitions"] {
        if let Some(a) = r["header"][k].as_array() {
            out.extend((0..a.len()).map(|i| format!("/header/{k}/{i}")));
        }
    }
    if let Some(a) = r["levels"].as_array() {
        for (i, l) in a.iter().enumerate() {
            if l["ifc_name"].is_string() {
                out.push(format!("/levels/{i}/ifc_name"));
            }
        }
    }
    if let Some(a) = r["psets"].as_array() {
        out.extend((0..a.len()).map(|i| format!("/psets/{i}/name")));
    }
    if r["georef"]["crs"].is_string() {
        out.push("/georef/crs".into());
    }
    out
}

impl Execute for IfcInspect {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let path = ctx.services.allowed_read(&self.path, "/path")?;
        let retry = json!({"command": "ifc.inspect", "input": {"path": self.path}});
        let Some(worker) = ctx.services.extension(EXTENSION) else {
            return Err(CommandError::new(
                ErrorCode::E_WORKER_UNAVAILABLE,
                "Diese Sitzung hat keinen IFC-Worker",
            )
            .hint("Struktura mit installiertem IFC-Worker starten (workers/stk-ifcd)."));
        };
        let result = worker
            .call("inspect", json!({"path": path.to_string_lossy()}))
            .map_err(|e| match e.code {
                ErrorCode::E_IMPORT_FAILED => e
                    .field("/path")
                    .hint("Ist es eine IFC-Datei (STEP, .ifc)? `ifc.validate` prüft genauer."),
                ErrorCode::E_WORKER_UNAVAILABLE => e.suggest(
                    retry["command"].as_str().unwrap_or_default(),
                    retry["input"].clone(),
                ),
                _ => e,
            })?;
        for p in untrusted_pointers(&result) {
            ctx.mark_untrusted(p);
        }
        Ok(result)
    }
}
