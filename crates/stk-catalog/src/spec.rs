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
    /// Dienste ausserhalb des Kerns (Worker, Dateizugriff), von der Sitzung gesetzt.
    pub services: Services,
    /// JSON-Pointer (relativ zu `result`) auf Fremdtexte, die der Befehl markiert (K09).
    untrusted: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

/// Ein Hilfsprozess hinter einer schmalen Schnittstelle (A14), z. B. der IFC-Worker. Der Kern
/// kennt nur Methode und JSON; Fehler kommen als Registercodes (`E_WORKER_UNAVAILABLE` …).
pub trait Extension: Send + Sync + std::fmt::Debug {
    fn call(&self, method: &str, params: Value) -> Result<Value, CommandError>;

    /// Wie `call`, mit eigener Frist für lange Läufe (Jobs, C §1.7). Standard: `call`.
    fn call_with_deadline(
        &self,
        method: &str,
        params: Value,
        _deadline: std::time::Duration,
    ) -> Result<Value, CommandError> {
        self.call(method, params)
    }
}

/// Was die Sitzung einem Befehl an Aussenwelt gibt. Leer = kein Zugriff.
#[derive(Debug, Clone, Default)]
pub struct Services {
    /// Freigegebene Ordner zum Lesen (C §6.6 `allowed_read`); zuerst der Projektordner.
    pub read_dirs: Vec<std::path::PathBuf>,
    /// Bürobibliothek `library.stklib` (A25), falls vorhanden.
    pub library: Option<std::path::PathBuf>,
    /// Projekt-ID der geöffneten Datei (`PR-…`), für Herkunftsangaben im Export (A07).
    pub project_id: Option<String>,
    /// Projektname und -nummer aus `project.create` (Plankopf).
    pub project_name: Option<String>,
    pub project_number: Option<String>,
    /// Hilfsprozesse nach Namen (`ifc`, später `occt`).
    pub extensions: std::collections::BTreeMap<String, std::sync::Arc<dyn Extension>>,
}

impl Services {
    pub fn extension(&self, name: &str) -> Option<&std::sync::Arc<dyn Extension>> {
        self.extensions.get(name)
    }

    /// Pfad nur lesen, wenn er in einem freigegebenen Ordner liegt (nach Auflösen von `..` und
    /// Verknüpfungen). Relative Pfade gelten ab dem ersten freigegebenen Ordner.
    pub fn allowed_read(
        &self,
        path: &str,
        field: &str,
    ) -> Result<std::path::PathBuf, CommandError> {
        use crate::ErrorCode;
        let Some(base) = self.read_dirs.first() else {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                "Diese Sitzung hat keinen freigegebenen Ordner zum Lesen",
            )
            .field(field)
            .hint("Die Sitzung mit einem Projekt öffnen (--project); Dateien im Projektordner sind freigegeben."));
        };
        let p = std::path::Path::new(path);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            base.join(p)
        };
        let real = p.canonicalize().map_err(|_| {
            CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("Datei «{path}» gibt es nicht"),
            )
            .field(field)
            .hint("Pfad relativ zum Projektordner angeben.")
        })?;
        let ok = self
            .read_dirs
            .iter()
            .filter_map(|d| d.canonicalize().ok())
            .any(|d| real.starts_with(&d));
        if !ok {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                format!("«{path}» liegt ausserhalb der freigegebenen Ordner"),
            )
            .field(field)
            .hint("Die Datei in den Projektordner kopieren; andere Ordner gibt der Mensch frei."));
        }
        if !real.is_file() {
            return Err(CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("«{path}» ist keine Datei"),
            )
            .field(field));
        }
        Ok(real)
    }

    /// Zielpfad zum Schreiben (Seiteneffekt Datei): Der Ordner muss in einem freigegebenen
    /// Ordner liegen und existieren, die Endung muss `ext` sein (ohne Punkt, Kleinschreibung).
    /// Relative Pfade gelten ab dem ersten freigegebenen Ordner (Projektordner).
    pub fn allowed_write(
        &self,
        path: &str,
        field: &str,
        ext: &str,
    ) -> Result<std::path::PathBuf, CommandError> {
        use crate::ErrorCode;
        let Some(base) = self.read_dirs.first() else {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                "Diese Sitzung hat keinen freigegebenen Ordner",
            )
            .field(field)
            .hint("Die Sitzung mit einem Projekt öffnen (--project); der Projektordner ist freigegeben."));
        };
        let p = std::path::Path::new(path);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            base.join(p)
        };
        let ok_ext = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(ext));
        let Some(name) = p.file_name().filter(|_| ok_ext).map(|n| n.to_owned()) else {
            return Err(CommandError::validation(
                field,
                &format!("Zieldatei muss auf .{ext} enden"),
            ));
        };
        let dir = p.parent().unwrap_or(base).canonicalize().map_err(|_| {
            CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("Ordner für «{path}» gibt es nicht"),
            )
            .field(field)
            .hint("Pfad relativ zum Projektordner angeben; Ordner zuerst anlegen.")
        })?;
        let ok = self
            .read_dirs
            .iter()
            .filter_map(|d| d.canonicalize().ok())
            .any(|d| dir.starts_with(&d));
        if !ok {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                format!("«{path}» liegt ausserhalb der freigegebenen Ordner"),
            )
            .field(field)
            .hint("In den Projektordner exportieren; andere Ordner gibt der Mensch frei."));
        }
        let real = plain_path(dir.join(name));
        if real.is_dir() {
            return Err(CommandError::validation(field, "Ziel ist ein Ordner"));
        }
        Ok(real)
    }
}

impl Context {
    pub fn new(snapshot: Snapshot) -> Self {
        Context {
            snapshot,
            profile: "core".into(),
            common: serde_json::Map::new(),
            services: Services::default(),
            untrusted: Default::default(),
        }
    }

    /// Markiert einen Fremdtext im Ergebnis (Pointer relativ zu `result`, z. B. `/header/author/0`).
    /// Er landet als `/result…` in `untrusted` der Hülle (K09, B-5.5.2).
    pub fn mark_untrusted(&self, pointer: impl Into<String>) {
        if let Ok(mut v) = self.untrusted.lock() {
            v.push(pointer.into());
        }
    }

    /// Neue, leere Markierliste für einen Aufruf (Klone teilen sonst die Liste).
    pub fn reset_untrusted(&mut self) {
        self.untrusted = Default::default();
    }

    /// Bisher markierte Pointer, sortiert und ohne Doppel.
    pub fn untrusted_pointers(&self) -> Vec<String> {
        let mut v = self.untrusted.lock().map(|v| v.clone()).unwrap_or_default();
        v.sort();
        v.dedup();
        v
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

/// Pfad ohne das Windows-Präfix `\\?\` von `canonicalize`: so zeigen ihn Antworten und
/// Explorer an (Laufwerkspfade; UNC-Pfade `\\?\UNC\…` werden zu `\\…`).
fn plain_path(p: std::path::PathBuf) -> std::path::PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return std::path::PathBuf::from(format!(r"\\{rest}"));
    }
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => std::path::PathBuf::from(rest),
        _ => p,
    }
}

#[cfg(test)]
mod plain_path_tests {
    use super::plain_path;
    use std::path::PathBuf;

    #[test]
    fn windows_verbatim_prefix_is_removed() {
        assert_eq!(
            plain_path(PathBuf::from(r"\\?\C:\Users\x\Plan-EG.pdf")),
            PathBuf::from(r"C:\Users\x\Plan-EG.pdf")
        );
        assert_eq!(
            plain_path(PathBuf::from(r"\\?\UNC\srv\share\a.pdf")),
            PathBuf::from(r"\\srv\share\a.pdf")
        );
        assert_eq!(
            plain_path(PathBuf::from("/tmp/a.pdf")),
            PathBuf::from("/tmp/a.pdf")
        );
    }
}
