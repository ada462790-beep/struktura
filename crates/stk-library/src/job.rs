//! Befehl `library.import` (A25, Paket 16): Katalog im Format v0 in die Bürobibliothek. Ohne
//! `apply` nur der Bericht (was importiert, was mit Grund abgewiesen würde); mit `apply` schreibt
//! der Befehl (Entscheid Auftraggeber 15.12.2026). Kein Changeset: die Bibliothek liegt ausserhalb
//! der `.stk`.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Hash;

use crate::import::{Rejected, partition};
use crate::store::Library;

/// Importiert einen Katalog (Format v0) in die Bürobibliothek; Herstellerdaten bleiben `untrusted`.
#[command(name = "library.import", level = "verwalten", side_effect = "Modell", job = true, milestone = "I1", profiles = ["admin"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryImport {
    /// Katalogdatei (JSON, Format v0) in einem freigegebenen Ordner.
    #[schemars(length(min = 1, max = 4096))]
    pub path: String,
}

impl Execute for LibraryImport {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::new(
            ErrorCode::E_INTERNAL,
            "library.import läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Gelesener Katalog mit Bericht.
struct Read {
    report: Value,
}

fn no_library() -> CommandError {
    CommandError::new(ErrorCode::E_NOT_FOUND, "Keine Bürobibliothek eingerichtet")
        .hint("STK_LIBRARY auf den Ort der Bürobibliothek setzen.")
}

fn read(
    input: &Value,
    services: &Services,
) -> Result<(Value, String, std::path::PathBuf), CommandError> {
    let inp: LibraryImport = serde_json::from_value(input.clone())
        .map_err(|e| CommandError::validation("", &e.to_string()))?;
    let path = services.allowed_read(&inp.path, "/path")?;
    let bytes = std::fs::read(&path).map_err(|e| {
        CommandError::new(
            ErrorCode::E_IMPORT_FAILED,
            format!("Datei nicht lesbar: {e}"),
        )
        .field("/path")
    })?;
    let hash = format!("b3:{}", Hash::of_bytes(&bytes).to_hex());
    let doc: Value = serde_json::from_slice(&bytes).map_err(|e| {
        CommandError::new(ErrorCode::E_IMPORT_FAILED, format!("Kein JSON: {e}"))
            .field("/path")
            .hint("Kataloge liegen im Struktura-Katalogformat v0 (JSON) vor; CSV ist noch nicht beschrieben.")
    })?;
    Ok((doc, hash, path))
}

fn rejected_json(r: &[Rejected]) -> Value {
    serde_json::to_value(r).unwrap_or(Value::Null)
}

/// Planer: liest und prüft im Job-Thread; schreibt nur in `commit`.
#[derive(Debug, Default)]
pub struct LibraryImportPlanner;

impl ExternalPlanner for LibraryImportPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        progress: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        progress.set("lesen", 0, None);
        let (doc, hash, path) = read(input, services)?;
        let lib_path = services.library.as_ref().ok_or_else(no_library)?;
        let cat = doc["catalog"]["key"].as_str().unwrap_or("").to_string();
        let known = if lib_path.is_file() {
            Library::open_read(lib_path)
                .and_then(|l| l.type_keys_except(&cat))
                .map_err(|e| CommandError::internal(&e.to_string()))?
        } else {
            Default::default()
        };
        progress.set("prüfen", 0, None);
        let (accepted, rejected) =
            partition(&doc, Some(&path), &known).map_err(|f| {
                let first = f
                    .first()
                    .map(|x| format!("{}: {}", x.pointer, x.message))
                    .unwrap_or_default();
                CommandError::new(
                ErrorCode::E_IMPORT_FAILED,
                format!("Katalog als Ganzes abgewiesen ({} Befunde), zuerst {first}", f.len()),
            )
            .field("/path")
            .hint("Kopf des Katalogs (catalog, format, format_version) nach Format v0 korrigieren.")
            })?;
        let arts = |t: &Value| t["sizes"].as_array().map_or(0, Vec::len).max(1);
        let imported: Vec<Value> = accepted["types"]
            .as_array()
            .map(|a| a.iter().filter_map(|t| t.get("key").cloned()).collect())
            .unwrap_or_default();
        let articles: usize = accepted["types"]
            .as_array()
            .map_or(0, |a| a.iter().map(arts).sum());
        let report = json!({
            "catalog": cat,
            "source_hash": hash,
            "trust": doc["catalog"]["trust"],
            "imported": imported,
            "articles": articles,
            "rejected": rejected_json(&rejected),
            "articles_rejected": rejected.iter().map(|r| r.articles).sum::<usize>(),
        });
        Ok(Box::new(Read { report }))
    }

    fn plan(
        &self,
        _input: Value,
        prepared: Prepared,
        _ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let r = prepared
            .downcast::<Read>()
            .map_err(|_| CommandError::internal("library.import: falsche Vorbereitung"))?;
        Ok(Planned {
            ops: vec![],
            result: r.report,
            blobs: vec![],
            untrusted: vec!["/catalog".into(), "/imported".into(), "/rejected".into()],
            ..Default::default()
        })
    }

    fn outside_model(&self) -> bool {
        true
    }

    fn commit(
        &self,
        input: &Value,
        result: &Value,
        services: &Services,
    ) -> Result<Value, CommandError> {
        let (doc, hash, path) = read(input, services)?;
        if result["source_hash"].as_str() != Some(hash.as_str()) {
            return Err(CommandError::new(
                ErrorCode::E_IMPORT_FAILED,
                "Die Katalogdatei hat sich seit der Prüfung geändert",
            )
            .field("/path")
            .hint("library.import ohne apply erneut aufrufen und den neuen Bericht prüfen."));
        }
        let lib_path = services.library.as_ref().ok_or_else(no_library)?;
        let mut lib = Library::create_or_open(lib_path)
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        let rep = lib.import_partial(&doc, Some(&path)).map_err(|e| {
            CommandError::new(ErrorCode::E_IMPORT_FAILED, e.to_string()).field("/path")
        })?;
        Ok(
            json!({"library_hash": format!("b3:{}", rep.hash), "types": rep.imported.len(), "articles": rep.articles}),
        )
    }
}
