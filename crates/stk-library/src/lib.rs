//! Bauteilkatalog (A25), Bürobibliothek, Grössenreihen (Paket 15).
//!
//! - [`format`]: Struktura-Katalogformat v0 (`schemas/catalog/v0.json`) und Schema-Lint.
//! - [`store`]: Bürobibliothek `library.stklib` (SQLite, eigenes Schema).
//! - [`import`]: Import mit Abweisung je Typ (Paket 16).
//! - [`sizes`]: Reihe und Raster, `E_SIZE_NOT_IN_SERIES` mit nächstgelegenen Grössen.
//! - [`commands`]: `library.search`, `library.get`, `library.list_sizes`.

pub mod commands;
pub mod format;
pub mod import;
pub mod sizes;
pub mod store;

pub use store::{Library, LibraryError};
