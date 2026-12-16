//! IFC-Mapping und Worker-Protokoll.
//!
//! Paket 12: Supervisor für den IFC-Worker ([`worker`]) und `ifc.inspect` ([`inspect`]).
//! Paket 73: Herstellerbauteil-IFC → Katalogformat v0 ([`catalog`]).
//! IfcOpenShell läuft nur im Worker-Prozess (A14); diese Crate spricht mit ihm über JSON-Lines.

pub mod catalog;
pub mod import;
pub mod inspect;
pub mod worker;

pub use worker::{IfcWorker, WorkerConfig};

/// Name, unter dem der Worker in [`stk_catalog::Services::extensions`] steht.
pub const EXTENSION: &str = "ifc";

/// Supervisor mit Konfiguration aus der Umgebung, bereit zum Einhängen in eine Sitzung.
pub fn extension_from_env() -> std::sync::Arc<dyn stk_catalog::Extension> {
    std::sync::Arc::new(IfcWorker::new(WorkerConfig::from_env()))
}

/// Planer für `ifc.import`, zum Einhängen in `Session::planners`.
pub fn import_planner() -> std::sync::Arc<dyn stk_core::jobs::ExternalPlanner> {
    std::sync::Arc::new(import::IfcImportPlanner)
}

/// Herstellerbauteil-IFCs über den Worker lesen und in einen Katalog (Format v0) umwandeln.
pub fn catalog_from_ifc(
    files: &[&std::path::Path],
    opt: &catalog::Options,
) -> Result<catalog::Converted, String> {
    use stk_catalog::Extension;
    let worker = IfcWorker::new(WorkerConfig::from_env());
    let mut sources = Vec::new();
    for f in files {
        let res = worker
            .call("products", serde_json::json!({"path": f.to_string_lossy()}))
            .map_err(|e| format!("{}: {}", f.display(), e.message))?;
        let name = f.file_name().map_or_else(
            || f.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        sources.push((name, res));
    }
    worker.shutdown();
    Ok(catalog::to_catalog(&sources, opt))
}
