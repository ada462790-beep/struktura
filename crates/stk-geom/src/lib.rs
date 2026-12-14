//! Geometrie-Fassade, Generatoren, Ports (A12 Schicht 1, A13).
//!
//! Paket 17: Generatoren für Kanal rund mit Verbindern. Jeder Generator liefert Ports, Achse und
//! Körper synchron aus Katalogmassen (A12, A25). Längen in Metern (SI), Winkel in Grad an der
//! Schnittstelle. Transzendente Funktionen nur über `libm` (B-12, Determinismus).

pub mod body;
pub mod connect;
pub mod generators;
pub mod port;

pub use body::Body;
pub use connect::{ConnectorKind, PortMismatch, connector_for, mate, port_table};
pub use generators::{Part, bend_round, connector_round, duct_round, reducer_round};
pub use port::{Gender, Joint, Port, Shape};

/// Lagegenauigkeit verbundener Ports (Z42): 0,01 mm.
pub const PORT_TOLERANCE: f64 = 1e-5;
/// Sehnenfehler der Tessellierung rund (Körper, nicht Ports): 0,5 mm.
pub const CHORD_TOLERANCE: f64 = 5e-4;
