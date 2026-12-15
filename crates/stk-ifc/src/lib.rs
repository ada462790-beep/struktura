//! IFC-Mapping und Worker-Protokoll.
//!
//! Paket 12: Supervisor für den IFC-Worker ([`worker`]) und `ifc.inspect` ([`inspect`]).
//! IfcOpenShell läuft nur im Worker-Prozess (A14); diese Crate spricht mit ihm über JSON-Lines.

pub mod inspect;
pub mod worker;

pub use worker::{IfcWorker, WorkerConfig};

/// Name, unter dem der Worker in [`stk_catalog::Services::extensions`] steht.
pub const EXTENSION: &str = "ifc";

/// Supervisor mit Konfiguration aus der Umgebung, bereit zum Einhängen in eine Sitzung.
pub fn extension_from_env() -> std::sync::Arc<dyn stk_catalog::Extension> {
    std::sync::Arc::new(IfcWorker::new(WorkerConfig::from_env()))
}
