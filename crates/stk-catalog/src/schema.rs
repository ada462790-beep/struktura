//! JSON-Schemas: eingecheckte Schemas unter `schemas/` und die Validierung gegen sie.

use serde_json::{Value, json};

pub const PLACE_V1: &str = include_str!("../../../schemas/place/v1.json");
pub const COMMON_WRITE_V1: &str = include_str!("../../../schemas/common/write/v1.json");
pub const COMMON_READ_V1: &str = include_str!("../../../schemas/common/read/v1.json");
pub const REF_ENTITY: &str = include_str!("../../../schemas/ref/entity.json");

/// Alle eingecheckten Schemas mit ihrer `$id`.
pub fn resources() -> Vec<(String, Value)> {
    [PLACE_V1, COMMON_WRITE_V1, COMMON_READ_V1, REF_ENTITY]
        .iter()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .filter_map(|v| {
            v.get("$id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), v.clone()))
        })
        .collect()
}

/// Ein Verstoss gegen ein Schema: JSON-Pointer und Meldung.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub pointer: String,
    pub message: String,
}

/// Liefert die eingecheckten Schemas an den Validator; andere URIs werden nie geladen.
struct Local(Vec<(String, Value)>);

impl jsonschema::Retrieve for Local {
    fn retrieve(
        &self,
        uri: &jsonschema::Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let u = uri.as_str();
        self.0
            .iter()
            .find(|(id, _)| id == u || id.trim_end_matches('/') == u.trim_end_matches('/'))
            .map(|(_, v)| v.clone())
            .ok_or_else(|| format!("Schema {u} ist nicht eingecheckt").into())
    }
}

/// Validiert `instance` gegen `schema` (Draft 2020-12) mit den eingecheckten Schemas als Ressourcen.
pub fn validate(schema: &Value, instance: &Value) -> Result<(), Vec<Violation>> {
    let validator = jsonschema::draft202012::options()
        .with_retriever(Local(resources()))
        .build(schema)
        .map_err(|e| {
            vec![Violation {
                pointer: String::new(),
                message: format!("Schema ungültig: {e}"),
            }]
        })?;
    let errs: Vec<Violation> = validator
        .iter_errors(instance)
        .map(|e| Violation {
            pointer: e.instance_path().to_string(),
            message: e.to_string(),
        })
        .collect();
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

/// Prüft, dass ein Schema übersetzbar ist.
pub fn compiles(schema: &Value) -> Result<(), String> {
    validate(schema, &json!(null)).or_else(|v| match v.first() {
        Some(x) if x.message.starts_with("Schema") => Err(x.message.clone()),
        _ => Ok(()),
    })
}
