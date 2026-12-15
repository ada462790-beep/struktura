//! Antwort-Hülle (C §1.5, K03) und Fehler-Envelope (K04). Gleich für MCP, CLI und UI.

use serde::Serialize;
use serde_json::{Value, json};

use crate::errors::ErrorCode;
use crate::schema;
use crate::spec::{CommandEntry, Context};

/// Parameter aus `ReadCommon`/`WriteCommon` (C §1.4), die der Kern statt des Befehls behandelt.
pub const COMMON_KEYS: &[&str] = &[
    "session_id",
    "proposal_id",
    "dry_run",
    "idempotency_key",
    "base_revision",
    "reason",
    "apply",
    "variant",
    "at_revision",
    "fields",
    "format",
    "limit",
    "cursor",
];

/// Fehler eines Befehls nach K04. Codes nur aus dem Register.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandError {
    #[serde(serialize_with = "ser_code")]
    pub code: ErrorCode,
    pub message: String,
    pub field: Option<String>,
    pub hint: Option<String>,
    pub retryable: bool,
    pub suggested_calls: Vec<Value>,
}

fn ser_code<S: serde::Serializer>(c: &ErrorCode, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(c.code())
}

impl CommandError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        CommandError {
            code,
            message: message.into(),
            field: None,
            hint: None,
            retryable: code.retryable(),
            suggested_calls: vec![],
        }
    }

    pub fn field(mut self, pointer: impl Into<String>) -> Self {
        self.field = Some(pointer.into());
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Vorgeschlagener Folgeaufruf `{command, input}` mit Befehlsnamen (C §6.5, Beispiel).
    pub fn suggest(mut self, command: &str, input: Value) -> Self {
        self.suggested_calls
            .push(json!({"command": command, "input": input}));
        self
    }

    pub fn validation(pointer: &str, message: &str) -> Self {
        CommandError::new(
            ErrorCode::E_VALIDATION,
            format!("Eingabe ungültig: {message}"),
        )
        .field(pointer)
    }

    pub fn internal(message: &str) -> Self {
        CommandError::new(ErrorCode::E_INTERNAL, format!("Interner Fehler: {message}"))
    }

    /// Rückweg aus einem Fehler-Envelope (K04), ohne Verlust von `field`, `hint` und
    /// `suggested_calls`. `None`, wenn der Code nicht im Register steht.
    pub fn from_envelope(env: &Value) -> Option<Self> {
        let e = &env["error"];
        let code = ErrorCode::from_code(e["code"].as_str()?)?;
        Some(CommandError {
            code,
            message: e["message"].as_str().unwrap_or("").to_string(),
            field: e["field"].as_str().map(str::to_string),
            hint: e["hint"].as_str().map(str::to_string),
            retryable: e["retryable"].as_bool().unwrap_or(code.retryable()),
            suggested_calls: e["suggested_calls"].as_array().cloned().unwrap_or_default(),
        })
    }

    /// `{"ok": false, "error": {...}}`
    pub fn envelope(&self) -> Value {
        json!({"ok": false, "error": self})
    }
}

/// Führt einen Befehl über den einzigen Weg aus: Schema prüfen, ausführen, Hülle bilden.
/// Liefert die Hülle; bei Fehlern das Fehler-Envelope (MCP: `isError: true`).
pub fn run(entry: &CommandEntry, ctx: &Context, input: Value) -> Result<Value, Value> {
    if let Err(v) = schema::validate(&(entry.input_schema)(), &input) {
        let first = v.first().cloned().unwrap_or(schema::Violation {
            pointer: String::new(),
            message: "ungültig".into(),
        });
        let err = CommandError::validation(&first.pointer, &first.message)
            .hint(format!(
                "Gültige Beispiele liefert catalog_describe für «{}».",
                entry.name
            ))
            .suggest("catalog.describe", json!({"command": entry.name}));
        return Err(err.envelope());
    }
    let mut ctx = ctx.clone();
    ctx.reset_untrusted();
    if let Value::Object(m) = &input {
        for k in COMMON_KEYS {
            if let Some(v) = m.get(*k) {
                ctx.common.insert((*k).to_string(), v.clone());
            }
        }
    }
    let ctx = &ctx;
    let result = (entry.exec)(ctx, input).map_err(|e| e.envelope())?;
    let untrusted: Vec<String> = ctx
        .untrusted_pointers()
        .into_iter()
        .map(|p| format!("/result{p}"))
        .collect();
    Ok(json!({
        "ok": true,
        "command": entry.name,
        "command_version": entry.version,
        "revision": {"variant": "main", "base": ctx.snapshot.rev, "after": null},
        "result": result,
        "warnings": [],
        "notes": [],
        "next": [],
        "untrusted": untrusted
    }))
}

/// Einzeilige Zusammenfassung für den `content`-Block (K03).
pub fn summary_line(envelope: &Value) -> String {
    if envelope["ok"] == json!(true) {
        format!(
            "{} ok (Stand {})",
            envelope["command"].as_str().unwrap_or("?"),
            envelope["revision"]["base"]
        )
    } else {
        format!(
            "Fehler {}: {}",
            envelope["error"]["code"].as_str().unwrap_or("?"),
            envelope["error"]["message"].as_str().unwrap_or("")
        )
    }
}
