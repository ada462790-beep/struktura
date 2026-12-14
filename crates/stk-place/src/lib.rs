//! Platzier-Kern (A26/A27): Fang, Hoehenbezug, Formstueck-Automatik, Kollision.
//!
//! Paket 18: Fangmerkmale der Referenzschicht ([`features`]) und `model.snap_points` ([`snap`]).

pub mod features;
pub mod snap;

/// Leser für `model.snap_points`, zum Einhängen in `Session::readers`.
pub fn snap_reader() -> std::sync::Arc<dyn stk_core::jobs::ExternalReader> {
    std::sync::Arc::new(snap::SnapReader::default())
}
