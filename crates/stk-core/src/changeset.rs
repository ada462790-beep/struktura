//! Changeset in Speicher- und Transportform (B-4.9), ohne `diff`/`warnings`/`effects`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use stk_model::EntityId;

use crate::ops::{Op, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Gesture,
    Proposal,
    Import,
    Calc,
    Merge,
    Undo,
    Redo,
    Migration,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorKind {
    Human,
    Agent,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Author {
    pub kind: AuthorKind,
    /// Benutzer- bzw. Token-ID; zugleich der Prinzipal des Undo-Stapels.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Changeset {
    pub changeset_id: EntityId,
    pub kind: Kind,
    pub base_revision: i64,
    pub author: Author,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Aufgerufene Befehle mit Eingaben (für Audit und Rebase), JSON-Liste.
    #[serde(default)]
    pub commands: Value,
    pub ops: Vec<Op>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<Read>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo_of: Option<EntityId>,
}

impl Changeset {
    /// Kurzname für den Audit-Eintrag.
    pub fn command_label(&self) -> String {
        self.commands
            .as_array()
            .and_then(|a| a.first())
            .and_then(|c| c.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!(
                    "changeset.{}",
                    serde_json::to_value(self.kind)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_default()
                )
            })
    }
}
