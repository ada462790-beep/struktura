//! Der Katalog: Register (alle Befehle) plus die implementierten Befehle mit Schemas.

use serde_json::{Value, json};

use crate::examples;
use crate::register::{self, RegisterEntry};
use crate::spec::CommandEntry;

#[derive(Debug, Clone, Copy, Default)]
pub struct Catalog;

impl Catalog {
    /// Implementierte Befehle, nach Name sortiert (deterministisch).
    pub fn implemented() -> Vec<&'static CommandEntry> {
        let mut v: Vec<&'static CommandEntry> =
            inventory::iter::<CommandEntry>.into_iter().collect();
        v.sort_by_key(|e| e.name);
        v
    }

    pub fn get(name: &str) -> Option<&'static CommandEntry> {
        inventory::iter::<CommandEntry>
            .into_iter()
            .find(|e| e.name == name)
    }

    /// Volltextsuche über Name und Zweck aller Registereinträge (auch nicht implementierter).
    /// Ein Wort trifft, wenn es Teil eines Worts im Namen oder Zweck ist (deutsche Komposita).
    pub fn search(query: &str, limit: usize) -> Vec<(&'static RegisterEntry, u32)> {
        let words: Vec<String> = tokens(query)
            .into_iter()
            .filter(|w| w.chars().count() >= 3)
            .collect();
        let mut hits: Vec<(&'static RegisterEntry, u32)> = register::entries()
            .iter()
            .filter_map(|e| {
                let name = e.name.to_lowercase();
                let purpose = tokens(&e.purpose);
                let score: u32 = words
                    .iter()
                    .map(|w| {
                        let stem = stem(w);
                        let in_name = name.contains(stem);
                        let in_purpose = purpose.iter().any(|p| p.contains(stem));
                        3 * u32::from(in_name) + u32::from(in_purpose)
                    })
                    .sum();
                (score > 0).then_some((e, score))
            })
            .collect();
        hits.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.name.cmp(&b.0.name)));
        hits.truncate(limit);
        hits
    }

    /// Vollständige Beschreibung (Register + Schemas + Beispiele), `None` bei unbekanntem Namen.
    pub fn describe(name: &str, profile: &str) -> Option<Value> {
        let reg = register::find(name)?;
        let imp = Catalog::get(name);
        let examples: Vec<Value> = imp
            .and_then(|e| e.doc)
            .and_then(|d| examples::parse(d).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|x| json!({"input": x.input, "output": x.output}))
            .collect();
        Some(json!({
            "command": reg.name,
            "mcp_name": register::in_profile(reg, profile).then(|| register::mcp_name(&reg.name)),
            "purpose": reg.purpose,
            "level": reg.level,
            "side_effect": reg.side_effect,
            "job": reg.job,
            "milestone": reg.milestone,
            "profiles": reg.profiles,
            "implemented": imp.is_some(),
            "version": imp.map(|e| e.version),
            "input_schema": imp.map(|e| (e.input_schema)()),
            "output_schema": imp.map(|e| (e.output_schema)()),
            "examples": examples,
        }))
    }

    /// Export `catalog.json`: alle Registereinträge, implementierte mit Schemas und Beispielen.
    pub fn export() -> Value {
        let commands: Vec<Value> = register::entries()
            .iter()
            .filter_map(|e| Catalog::describe(&e.name, "core"))
            .map(|mut d| {
                if let Value::Object(m) = &mut d {
                    m.remove("mcp_name");
                    m.insert(
                        "mcp_name".into(),
                        json!(register::mcp_name(m["command"].as_str().unwrap_or(""))),
                    );
                }
                d
            })
            .collect();
        json!({
            "$schema": "struktura://schema/catalog/v1",
            "format": 1,
            "count": commands.len(),
            "implemented": Catalog::implemented().len(),
            "commands": commands
        })
    }
}

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Sehr einfache Stammbildung für Deutsch: häufige Endungen weg, mindestens 4 Zeichen bleiben.
fn stem(w: &str) -> &str {
    for suf in ["ungen", "en", "er", "es", "e", "n", "s"] {
        if let Some(s) = w.strip_suffix(suf)
            && s.chars().count() >= 4
        {
            return s;
        }
    }
    w
}
