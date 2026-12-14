//! Changeset, History, Model Actor, Sitzung, Policy, Audit.
//!
//! Paket 8: Ops mit Vorbedingungen und Inversen (`ops`), Changeset-Form (`changeset`),
//! Model Actor mit Undo und Replay (`actor`).

pub mod actor;
pub mod changeset;
pub mod ops;

pub use actor::{Actor, CoreError, ReplayReport, replay};
pub use changeset::{Author, AuthorKind, Changeset, Kind};
pub use ops::{ApplyError, Op, Read};
