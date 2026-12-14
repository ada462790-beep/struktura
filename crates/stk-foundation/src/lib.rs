//! Grundlagen für alle Struktura-Crates.
//!
//! - [`id`]: Entitäts-IDs (UUIDv7, deterministisch mit injiziertem Takt), Kurz-IDs (A07), IFC-GlobalId.
//! - [`units`]: Einheiten-Parser und Formatierung nach A08 (intern SI, an der Schnittstelle mit Einheit).
//! - [`canon`]: kanonisches JSON und BLAKE3-Hash für alles, was gehasht wird (A17).
//!
//! Dieses Crate kennt keine anderen Struktura-Crates (Layer-Regel D-2).

pub mod canon;
pub mod id;
pub mod units;
