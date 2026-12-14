//! `catalog.search` und `catalog.describe` (C §3, B-5.5.4).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::catalog::Catalog;
use crate::command;
use crate::envelope::CommandError;
use crate::errors::ErrorCode;
use crate::register;
use crate::spec::{Context, Execute};

/// Befehle per Volltext suchen.
#[command(name = "catalog.search", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = SearchOutput)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CatalogSearch {
    /// Suchtext auf Deutsch, z. B. «Kanal entlang Achse platzieren».
    #[schemars(length(min = 1, max = 300))]
    pub query: String,
    /// Höchstens so viele Treffer (Standard 10).
    #[serde(default)]
    #[schemars(range(min = 1, max = 50))]
    pub top_k: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchOutput {
    pub hits: Vec<SearchHit>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchHit {
    pub command: String,
    /// Toolname, wenn der Befehl im Profil gelistet ist; sonst `null` (dann `command_execute`).
    pub mcp_name: Option<String>,
    pub summary: String,
    pub level: String,
    pub effect: String,
    pub milestone: String,
    pub implemented: bool,
    /// Eingabeschema, falls der Befehl implementiert ist.
    pub input_schema: Option<Value>,
}

impl Execute for CatalogSearch {
    fn execute(self, ctx: &Context) -> Result<SearchOutput, CommandError> {
        let k = self.top_k.unwrap_or(10) as usize;
        let hits = Catalog::search(&self.query, k)
            .into_iter()
            .map(|(e, _)| {
                let imp = Catalog::get(&e.name);
                SearchHit {
                    command: e.name.clone(),
                    mcp_name: register::in_profile(e, &ctx.profile)
                        .then(|| register::mcp_name(&e.name)),
                    summary: e.purpose.clone(),
                    level: e.level.clone(),
                    effect: e.side_effect.clone(),
                    milestone: e.milestone.clone(),
                    implemented: imp.is_some(),
                    input_schema: imp.map(|i| (i.input_schema)()),
                }
            })
            .collect();
        Ok(SearchOutput { hits })
    }
}

/// Vollständige Beschreibung eines Befehls.
#[command(name = "catalog.describe", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CatalogDescribe {
    /// Befehlsname (`duct.create_polyline`) oder MCP-Toolname (`duct_create_polyline`).
    #[schemars(length(min = 1, max = 100))]
    pub command: String,
}

impl Execute for CatalogDescribe {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let name = register::find(&self.command)
            .or_else(|| register::from_mcp_name(&self.command))
            .map(|e| e.name.clone())
            .ok_or_else(|| {
                let similar: Vec<String> =
                    Catalog::search(&self.command.replace(['.', '_'], " "), 3)
                        .into_iter()
                        .map(|(e, _)| e.name.clone())
                        .collect();
                let mut err = CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("Befehl «{}» gibt es nicht", self.command),
                )
                .field("/command")
                .hint(if similar.is_empty() {
                    "Mit catalog_search nach dem Zweck suchen.".to_string()
                } else {
                    format!("Ähnlich: {}", similar.join(", "))
                });
                for s in similar.iter().take(2) {
                    err = err.suggest("catalog.describe", json!({"command": s}));
                }
                err.suggest("catalog.search", json!({"query": self.command}))
            })?;
        Catalog::describe(&name, &ctx.profile)
            .ok_or_else(|| CommandError::internal("Registereintrag verschwunden"))
    }
}
