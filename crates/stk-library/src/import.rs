//! Katalog-Import mit Abweisung je Typ (Paket 16, Katalog-Spike): Jeder Typ eines Katalogs wird
//! entweder importiert oder mit Grund abgewiesen. Nur Befunde ausserhalb von `/types/<i>`
//! (Kopf, Format) weisen den ganzen Katalog ab.

use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::format::{self, Finding};
use crate::store::{Library, LibraryError};

/// Ein abgewiesener Typ: Stelle im Katalog, Schlüssel (falls lesbar) und Gründe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rejected {
    pub index: usize,
    pub key: Option<String>,
    pub articles: usize,
    pub reasons: Vec<Reason>,
}

/// Ein Grund: JSON-Pointer im Originalkatalog und Meldung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reason {
    pub pointer: String,
    pub message: String,
}

/// Ergebnis eines Imports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    pub catalog: String,
    pub hash: String,
    pub imported: Vec<String>,
    pub articles: usize,
    pub rejected: Vec<Rejected>,
    pub articles_rejected: usize,
}

/// Artikel eines Typs: Zeilen der Grössenliste (bei Raster die Ausnahmen bzw. mindestens 1).
fn articles(t: &Value) -> usize {
    t["sizes"].as_array().map_or(0, Vec::len).max(1)
}

/// `/types/<i>/rest` → (i, "/rest").
fn type_index(pointer: &str) -> Option<(usize, &str)> {
    let rest = pointer.strip_prefix("/types/")?;
    let cut = rest.find('/').unwrap_or(rest.len());
    let i = rest[..cut].parse().ok()?;
    Some((i, &rest[cut..]))
}

/// Teilt die Typen in importierbare und abgewiesene. `Err` mit den Befunden, wenn der Katalog
/// als Ganzes nicht lesbar ist.
pub fn partition(
    doc: &Value,
    path: Option<&Path>,
    known: &std::collections::BTreeSet<String>,
) -> Result<(Value, Vec<Rejected>), Vec<Finding>> {
    let Some(all) = doc.get("types").and_then(Value::as_array) else {
        return Err(format::lint(doc, path, known));
    };
    // Stellen der verbleibenden Typen im Original.
    let mut live: Vec<usize> = (0..all.len()).collect();
    let mut rejected: Vec<Rejected> = Vec::new();
    loop {
        let mut d = doc.clone();
        d["types"] = Value::Array(live.iter().map(|&i| all[i].clone()).collect());
        let findings = format::lint(&d, path, known);
        if findings.is_empty() {
            rejected.sort_by_key(|r| r.index);
            return Ok((d, rejected));
        }
        let mut hit: std::collections::BTreeMap<usize, Vec<Reason>> = Default::default();
        let mut whole = Vec::new();
        for f in findings {
            match type_index(&f.pointer).filter(|(i, _)| *i < live.len()) {
                Some((i, tail)) => hit.entry(live[i]).or_default().push(Reason {
                    pointer: format!("/types/{}{tail}", live[i]),
                    message: f.message,
                }),
                None => whole.push(f),
            }
        }
        if !whole.is_empty() || hit.is_empty() {
            return Err(whole);
        }
        for (orig, reasons) in hit {
            let t = &all[orig];
            rejected.push(Rejected {
                index: orig,
                key: t.get("key").and_then(Value::as_str).map(str::to_string),
                articles: articles(t),
                reasons,
            });
            live.retain(|&i| i != orig);
        }
    }
}

impl Library {
    /// Importiert einen Katalog Typ für Typ: Typen mit Befunden werden mit Grund abgewiesen, die
    /// übrigen ersetzen den Katalog in der Bibliothek. Befunde am Kopf weisen alles ab.
    pub fn import_partial(
        &mut self,
        doc: &Value,
        path: Option<&Path>,
    ) -> Result<ImportReport, LibraryError> {
        let cat = doc["catalog"]["key"].as_str().unwrap_or("").to_string();
        let known = self.type_keys_except(&cat)?;
        let (accepted, rejected) = partition(doc, path, &known).map_err(LibraryError::Lint)?;
        let imported: Vec<String> = accepted["types"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| t["key"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let articles_ok = accepted["types"]
            .as_array()
            .map_or(0, |a| a.iter().map(articles).sum());
        let (_, _, hash) = self.write_catalog(&accepted)?;
        Ok(ImportReport {
            catalog: cat,
            hash,
            imported,
            articles: articles_ok,
            articles_rejected: rejected.iter().map(|r| r.articles).sum(),
            rejected,
        })
    }
}

impl ImportReport {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!(null))
    }
}

#[cfg(test)]
mod tests {
    use super::type_index;

    #[test]
    fn pointer_split() {
        assert_eq!(type_index("/types/3/sizes/0"), Some((3, "/sizes/0")));
        assert_eq!(type_index("/types/12"), Some((12, "")));
        assert_eq!(type_index("/catalog/key"), None);
        assert_eq!(type_index("/types/x/key"), None);
    }
}
