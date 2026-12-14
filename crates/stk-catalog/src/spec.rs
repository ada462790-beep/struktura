//! Was ein Befehl ist: Register-Konstanten (vom Makro), Ausführung und Registrierung.

use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use stk_model::Snapshot;

use crate::envelope::CommandError;

/// Von `#[command]` erzeugt; die Werte stimmen mit `register/commands.toml` überein.
pub trait CommandSpec {
    const NAME: &'static str;
    const VERSION: u32;
    const PURPOSE: &'static str;
    const LEVEL: &'static str;
    const SIDE_EFFECT: &'static str;
    const JOB: bool;
    const MILESTONE: &'static str;
    const PROFILES: &'static [&'static str];
    const DOC: Option<&'static str>;
    type Output: Serialize + JsonSchema;
}

/// Die Fachlogik eines Befehls. Adapter (MCP, CLI, UI) rufen nie direkt hierher, sondern über
/// [`crate::run`], damit Validierung und Envelope überall gleich sind.
pub trait Execute: CommandSpec + Sized {
    fn execute(self, ctx: &Context) -> Result<Self::Output, CommandError>;
}

/// Ausführungskontext: unveränderlicher Stand und Sitzungsangaben.
#[derive(Debug, Clone)]
pub struct Context {
    pub snapshot: Snapshot,
    /// Werkzeugprofil des Zugangs (C §5), bestimmt `mcp_name` in Suchtreffern.
    pub profile: String,
    /// Gemeinsame Parameter des Aufrufs (C §1.4: `fields`, `format`, `limit`, `cursor` …).
    /// Der Kern behandelt sie; Befehle lesen sie hier statt aus der eigenen Eingabe.
    pub common: serde_json::Map<String, Value>,
}

impl Context {
    pub fn new(snapshot: Snapshot) -> Self {
        Context {
            snapshot,
            profile: "core".into(),
            common: serde_json::Map::new(),
        }
    }

    /// Kontext ohne Modell (leerer Stand 0), z. B. für Katalogbefehle in der CLI.
    pub fn empty() -> Self {
        Context::new(Snapshot::default())
    }
}

/// Ein registrierter, implementierter Befehl (über `inventory` gesammelt).
#[derive(Debug)]
pub struct CommandEntry {
    pub name: &'static str,
    pub version: u32,
    pub purpose: &'static str,
    pub level: &'static str,
    pub side_effect: &'static str,
    pub job: bool,
    pub milestone: &'static str,
    pub profiles: &'static [&'static str],
    pub doc: Option<&'static str>,
    pub input_schema: fn() -> Value,
    pub output_schema: fn() -> Value,
    pub exec: fn(&Context, Value) -> Result<Value, CommandError>,
}

inventory::collect!(CommandEntry);

impl CommandEntry {
    pub const fn of<T: Execute + DeserializeOwned + JsonSchema>() -> Self {
        CommandEntry {
            name: T::NAME,
            version: T::VERSION,
            purpose: T::PURPOSE,
            level: T::LEVEL,
            side_effect: T::SIDE_EFFECT,
            job: T::JOB,
            milestone: T::MILESTONE,
            profiles: T::PROFILES,
            doc: T::DOC,
            input_schema: input_schema::<T>,
            output_schema: output_schema::<T>,
            exec: exec::<T>,
        }
    }

    /// Lesende Befehle bekommen `ReadCommon`, alle anderen `WriteCommon` (C §1.4).
    pub fn common_schema_id(&self) -> &'static str {
        if self.side_effect == "keiner" {
            "struktura://schema/common/read/v1"
        } else {
            "struktura://schema/common/write/v1"
        }
    }
}

/// Eingabeschema im Stil von C §6.0: eigene Felder + `allOf` Common, `unevaluatedProperties: false`.
fn input_schema<T: Execute + JsonSchema>() -> Value {
    let mut v = serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null);
    if let Value::Object(m) = &mut v {
        m.remove("additionalProperties");
        m.insert(
            "$id".into(),
            json!(format!(
                "struktura://command/{}/v{}/input",
                T::NAME,
                T::VERSION
            )),
        );
        let common = if T::SIDE_EFFECT == "keiner" {
            "struktura://schema/common/read/v1"
        } else {
            "struktura://schema/common/write/v1"
        };
        m.insert("allOf".into(), json!([{"$ref": common}]));
        m.insert("unevaluatedProperties".into(), json!(false));
    }
    v
}

fn output_schema<T: Execute>() -> Value {
    let mut v = serde_json::to_value(schemars::schema_for!(T::Output)).unwrap_or(Value::Null);
    if let Value::Object(m) = &mut v {
        m.insert(
            "$id".into(),
            json!(format!(
                "struktura://command/{}/v{}/output",
                T::NAME,
                T::VERSION
            )),
        );
    }
    v
}

/// Nach der Schema-Validierung: Common-Felder abtrennen, Eingabe lesen, ausführen.
fn exec<T: Execute + DeserializeOwned>(ctx: &Context, input: Value) -> Result<Value, CommandError> {
    let mut own = input;
    if let Value::Object(m) = &mut own {
        for k in crate::envelope::COMMON_KEYS {
            m.remove(*k);
        }
    }
    let cmd: T =
        serde_json::from_value(own).map_err(|e| CommandError::validation("", &e.to_string()))?;
    let out = cmd.execute(ctx)?;
    serde_json::to_value(out).map_err(|e| CommandError::internal(&e.to_string()))
}
