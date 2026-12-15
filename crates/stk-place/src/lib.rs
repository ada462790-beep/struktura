//! Platzier-Kern (A26/A27): Fang, Hoehenbezug, Formstueck-Automatik, Kollision.
//!
//! Paket 18: Fangmerkmale der Referenzschicht ([`features`]) und `model.snap_points` ([`snap`]).

pub mod connect;
pub mod features;
pub mod fitting;
pub mod offset;
pub mod place;
pub mod polyline;
pub mod scene;
pub mod snap;
pub mod system;

/// Leser für `model.snap_points`, zum Einhängen in `Session::readers`.
pub fn snap_reader() -> std::sync::Arc<dyn stk_core::jobs::ExternalReader> {
    std::sync::Arc::new(snap::SnapReader::default())
}

/// Planer der Platzier- und Systembefehle (Paket 21), zum Einhängen in `Session::planners`.
pub fn planners() -> Vec<(
    &'static str,
    std::sync::Arc<dyn stk_core::jobs::ExternalPlanner>,
)> {
    vec![
        (
            "duct.create_polyline",
            std::sync::Arc::new(polyline::DuctPolylinePlanner),
        ),
        (
            "connector.connect",
            std::sync::Arc::new(connect::ConnectorConnectPlanner),
        ),
        (
            "duct.offset",
            std::sync::Arc::new(offset::DuctOffsetPlanner),
        ),
        ("part.place", std::sync::Arc::new(place::PartPlacePlanner)),
        (
            "fitting.insert",
            std::sync::Arc::new(fitting::FittingInsertPlanner),
        ),
        (
            "system.create",
            std::sync::Arc::new(system::SystemCreatePlanner),
        ),
        (
            "system.create_subsystem",
            std::sync::Arc::new(system::SubsystemCreatePlanner),
        ),
    ]
}
