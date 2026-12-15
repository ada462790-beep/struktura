//! Befehlskatalog (A02, A28): Register, `#[command]`, Envelope (K03), Fehler-Envelope (K04),
//! `catalog.search`/`catalog.describe`, Export `catalog.json` und Kontrakttest-Generator.
//!
//! Ein Befehl ohne Registereintrag übersetzt nicht:
//!
//! ```compile_fail
//! use schemars::JsonSchema;
//! use serde::Deserialize;
//! use stk_catalog::{CommandError, Context, Execute, command};
//!
//! #[command(name = "duct.fly", level = "lesen", side_effect = "keiner", milestone = "I1",
//!           profiles = ["core"], output = u32)]
//! #[derive(Deserialize, JsonSchema)]
//! pub struct Fly {}
//!
//! impl Execute for Fly {
//!     fn execute(self, _: &Context) -> Result<u32, CommandError> { Ok(0) }
//! }
//! ```
//!
//! Ebenso, wenn Stufe, Seiteneffekt, Meilenstein oder Profile vom Register abweichen:
//!
//! ```compile_fail
//! use schemars::JsonSchema;
//! use serde::Deserialize;
//! use stk_catalog::{CommandError, Context, Execute, command};
//!
//! #[command(name = "catalog.search", level = "verwalten", side_effect = "keiner", milestone = "I1",
//!           profiles = ["core"], output = u32)]
//! #[derive(Deserialize, JsonSchema)]
//! pub struct Fake {}
//!
//! impl Execute for Fake {
//!     fn execute(self, _: &Context) -> Result<u32, CommandError> { Ok(0) }
//! }
//! ```

extern crate self as stk_catalog;

pub mod catalog;
pub mod commands;
pub mod contract;
pub mod envelope;
pub mod errors;
pub mod examples;
pub mod mcp;
pub mod register;
pub mod schema;
pub mod spec;

pub use catalog::Catalog;
pub use envelope::{CommandError, run};
pub use errors::{ErrorCode, WarningCode};
pub use inventory;
pub use spec::{CommandEntry, CommandSpec, Context, Execute, Extension, Services};
pub use stk_catalog_macros::command;
