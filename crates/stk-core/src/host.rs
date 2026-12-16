//! Host über den Sitzungen (Paket 63): Projekt anlegen und öffnen, Arbeitssitzungen `ses_…`
//! verwalten (K09, Z40). Der Host gehört zu einem Zugang (Token oder Kommandozeile): Das Projekt
//! hängt am Zugang, nicht an der Sitzung; jede Sitzung trägt nur Kennung, Bezeichnung und Zeiten.
//!
//! `project.create`, `project.open` und `session.open` laufen hier, weil sie vor oder neben einer
//! Sitzung stehen. Alle anderen Befehle gehen an die [`Session`] des offenen Projekts, mit der
//! Sitzungskennung aus `session_id` (ohne Angabe die Standardsitzung des Zugangs).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{Catalog, CommandError, ErrorCode, register};
use stk_foundation::id::{Clock, IdGenerator};

use crate::Actor;
use crate::approver::ApproverPolicy;
use crate::cmds::{ProjectCreate, ProjectOpen, ProjectTemplate, SessionOpen};
use crate::session::{Principal, Session, rank};

/// Z40: Ende nach 8 h ohne Aufruf …
pub const SESSION_IDLE_MS: u64 = 8 * 3_600_000;
/// … spätestens 24 h nach `session.open`.
pub const SESSION_MAX_MS: u64 = 24 * 3_600_000;

/// Befehle, die der Host selbst ausführt.
pub const HOST_COMMANDS: &[&str] = &["project.create", "project.open", "session.open"];

/// Richtet eine frisch geöffnete Sitzung ein (Hilfsprozesse, Planer aus anderen Crates).
pub type Setup<C> = Arc<dyn Fn(&mut Session<C>) + Send + Sync>;

#[derive(Debug, Clone)]
struct SessionMeta {
    label: Option<String>,
    opened_ms: u64,
    last_ms: u64,
}

/// Ein Zugang mit höchstens einem offenen Projekt und beliebig vielen Arbeitssitzungen.
pub struct Host<C: Clock + Clone> {
    session: Option<Session<C>>,
    clock: C,
    seed: u64,
    ids: IdGenerator<C>,
    principal: Principal,
    approver: Option<ApproverPolicy>,
    profiles: Vec<String>,
    setup: Option<Setup<C>>,
    /// Ordner, in denen `project.create` anlegen und `project.open` öffnen darf.
    pub project_dirs: Vec<PathBuf>,
    /// `project.open` erlaubt? Über MCP nur headless (stdio), sonst gehört das Projekt zum Zugang.
    pub may_open: bool,
    default_sid: String,
    sessions: BTreeMap<String, SessionMeta>,
}

impl<C: Clock + Clone> std::fmt::Debug for Host<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field(
                "project",
                &self.session.as_ref().map(|s| s.actor().store().path()),
            )
            .field("sessions", &self.sessions.len())
            .finish()
    }
}

fn host_err(code: ErrorCode, msg: impl Into<String>) -> CommandError {
    CommandError::new(code, msg.into())
}

impl<C: Clock + Clone> Host<C> {
    /// Host ohne offenes Projekt. Die Standardsitzung des Zugangs entsteht sofort.
    pub fn new(
        clock: C,
        seed: u64,
        principal: Principal,
        approver: Option<ApproverPolicy>,
        project_dirs: Vec<PathBuf>,
    ) -> Self {
        let mut ids = IdGenerator::new(clock.clone(), seed ^ 0x5e55_1015);
        let default_sid = format!("ses_{}", ids.next_id().0.simple());
        let mut c = clock.clone();
        let now = c.now_ms();
        let mut sessions = BTreeMap::new();
        sessions.insert(
            default_sid.clone(),
            SessionMeta {
                label: Some("Standardsitzung".into()),
                opened_ms: now,
                last_ms: now,
            },
        );
        Host {
            session: None,
            clock,
            seed,
            ids,
            principal,
            approver,
            profiles: vec!["core".into()],
            setup: None,
            project_dirs,
            may_open: true,
            default_sid,
            sessions,
        }
    }

    /// Host um eine schon geöffnete Sitzung; ihre Kennung wird die Standardsitzung des Zugangs.
    pub fn from_session(session: Session<C>, seed: u64) -> Self {
        let mut h = Host::new(
            session.clock(),
            seed,
            session.principal.clone(),
            session.approver(),
            session.services.read_dirs.clone(),
        );
        h.profiles = session.profiles.clone();
        if let Some(meta) = h.sessions.remove(&h.default_sid) {
            h.default_sid = session.session_id.clone();
            h.sessions.insert(h.default_sid.clone(), meta);
        }
        h.session = Some(session);
        h
    }

    /// Wie [`Host::new`], mit Einrichtung für jede geöffnete Sitzung.
    pub fn with_setup(mut self, setup: Setup<C>) -> Self {
        self.setup = Some(setup);
        self
    }

    /// Profile des Zugangs (K02).
    pub fn set_profiles(&mut self, profiles: Vec<String>) {
        self.profiles = profiles.clone();
        if let Some(s) = &mut self.session {
            s.profiles = profiles;
        }
    }

    /// Zugang (Prinzipal); die Standardsitzung bleibt.
    pub fn set_principal(&mut self, principal: Principal) {
        self.principal = principal.clone();
        if let Some(s) = &mut self.session {
            s.principal = principal;
        }
    }

    /// Kennung der Standardsitzung.
    pub fn default_session(&self) -> &str {
        &self.default_sid
    }

    /// Die Sitzung des offenen Projekts.
    pub fn session(&self) -> Option<&Session<C>> {
        self.session.as_ref()
    }

    /// Die Sitzung des offenen Projekts, veränderbar (Tests, Adapter).
    pub fn session_mut(&mut self) -> Option<&mut Session<C>> {
        self.session.as_mut()
    }

    /// Projekt öffnen, ohne Befehl (Kommandozeile `--project`).
    pub fn open(&mut self, path: &Path) -> Result<(), CommandError> {
        let actor = Actor::open(path).map_err(|e| {
            let code = ErrorCode::from_code(e.code()).unwrap_or(ErrorCode::E_INTERNAL);
            host_err(code, e.to_string()).field("/path")
        })?;
        self.session = None; // alte Sitzung und Dateisperre zuerst freigeben
        let mut s = Session::new(
            actor,
            self.clock.clone(),
            self.seed,
            self.principal.clone(),
            self.approver.clone(),
        );
        s.profiles = self.profiles.clone();
        if let Some(f) = &self.setup {
            f(&mut s);
        }
        self.session = Some(s);
        Ok(())
    }

    /// Ein Befehl über den Host: dieselbe Hülle wie [`Session::call`].
    pub fn call(&mut self, command: &str, input: Value) -> Result<Value, Value> {
        let name = register::find(command)
            .or_else(|| register::from_mcp_name(command))
            .map(|r| r.name.as_str());
        // command.execute auf einen Host-Befehl: auspacken (gleiche Hülle wie der Zielbefehl).
        if matches!(name, Some("command.execute")) {
            let target = input["command"].as_str().unwrap_or_default();
            let tname = register::find(target)
                .or_else(|| register::from_mcp_name(target))
                .map(|r| r.name.as_str());
            if let Some(t) = tname.filter(|t| HOST_COMMANDS.contains(t)) {
                let mut inner = input["input"].clone();
                if let (Value::Object(m), Some(sid)) = (&mut inner, input.get("session_id")) {
                    m.entry("session_id").or_insert_with(|| sid.clone());
                }
                return self.host_command(t, inner).map_err(|mut e| {
                    if e.field.as_deref().is_some_and(|f| !f.starts_with("/input")) {
                        e.field = e.field.map(|f| format!("/input{f}"));
                    }
                    e.envelope()
                });
            }
        }
        if let Some(n) = name.filter(|n| HOST_COMMANDS.contains(n)) {
            return self.host_command(n, input).map_err(|e| e.envelope());
        }
        let sid = self.touch(&input).map_err(|e| e.envelope())?;
        let Some(session) = self.session.as_mut() else {
            return Err(host_err(ErrorCode::E_NOT_FOUND, "Kein Projekt geöffnet")
                .hint("Zuerst ein Projekt öffnen oder anlegen.")
                .suggest("project.open", json!({"path": "projekt.stk"}))
                .suggest(
                    "project.create",
                    json!({"path": "projekt.stk", "name": "Neues Projekt"}),
                )
                .envelope());
        };
        session.session_id = sid.clone();
        session.principal.author.session = Some(sid.clone());
        let mut input = input;
        if let Value::Object(m) = &mut input {
            // Session::call kennt nur ihre eigene Kennung; sie ist gerade gesetzt.
            m.remove("session_id");
        }
        let out = session.call(command, input);
        let label = self.sessions.get(&sid).and_then(|m| m.label.clone());
        let expires = self.expires(&sid);
        out.map(|mut env| {
            if env["command"] == "session.info" {
                env["result"]["label"] = json!(label);
                env["result"]["expires_ms"] = json!(expires);
            }
            env
        })
    }

    /// Ablauf nach Z40 (Millisekunden seit 1970) oder `None` für die Standardsitzung.
    fn expires(&self, sid: &str) -> Option<u64> {
        if sid == self.default_sid {
            return None;
        }
        self.sessions
            .get(sid)
            .map(|m| (m.last_ms + SESSION_IDLE_MS).min(m.opened_ms + SESSION_MAX_MS))
    }

    /// Sitzung aus `session_id` (ohne Angabe die Standardsitzung) prüfen und Zeit nachführen.
    fn touch(&mut self, input: &Value) -> Result<String, CommandError> {
        let now = self.clock.now_ms();
        // Abgelaufene Sitzungen entfernen (Z40); die Standardsitzung läuft nicht ab.
        let dead: Vec<String> = self
            .sessions
            .keys()
            .filter(|k| self.expires(k).is_some_and(|t| now >= t))
            .cloned()
            .collect();
        for k in dead {
            self.sessions.remove(&k);
        }
        let sid = match input.get("session_id").and_then(Value::as_str) {
            None => self.default_sid.clone(),
            Some(s) if self.sessions.contains_key(s) => s.to_string(),
            Some(s) => {
                return Err(host_err(
                    ErrorCode::E_SESSION_EXPIRED,
                    format!("Sitzung «{s}» ist unbekannt oder abgelaufen"),
                )
                .field("/session_id")
                .hint("Neue Sitzung mit session.open öffnen oder ohne session_id arbeiten (Standardsitzung).")
                .suggest(
                    "command.execute",
                    json!({"command": "session.open", "input": {}}),
                ));
            }
        };
        if let Some(m) = self.sessions.get_mut(&sid) {
            m.last_ms = now;
        }
        Ok(sid)
    }

    fn check(&self, name: &str, input: &Value) -> Result<(), CommandError> {
        let entry = Catalog::get(name)
            .ok_or_else(|| CommandError::internal(&format!("{name} nicht registriert")))?;
        if rank(&self.principal.level) < rank(entry.level) {
            return Err(host_err(
                ErrorCode::E_PERMISSION,
                format!(
                    "«{}» braucht Stufe «{}», der Zugang hat «{}»",
                    entry.name, entry.level, self.principal.level
                ),
            ));
        }
        Session::<C>::validate(entry, input)
    }

    fn envelope(&self, command: &str, result: Value, notes: Vec<String>, next: &[&str]) -> Value {
        json!({
            "ok": true, "command": command, "command_version": 1,
            "revision": {"variant": "main",
                         "base": self.session.as_ref().map(|s| s.actor().head()),
                         "after": null},
            "result": result, "warnings": [], "notes": notes, "next": next, "untrusted": []
        })
    }

    fn host_command(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        self.check(name, &input)?;
        if name != "session.open" {
            self.touch(&input)?;
        }
        let mut own = input.clone();
        let apply = input.get("apply").and_then(Value::as_bool) == Some(true);
        if let Value::Object(m) = &mut own {
            for k in stk_catalog::envelope::COMMON_KEYS {
                m.remove(*k);
            }
        }
        let bad = |e: serde_json::Error| CommandError::validation("", &e.to_string());
        match name {
            "project.create" => {
                let inp = ProjectCreate::deserialize(&own).map_err(bad)?;
                self.project_create(inp, apply)
            }
            "project.open" => {
                let inp = ProjectOpen::deserialize(&own).map_err(bad)?;
                self.project_open(inp)
            }
            _ => {
                let inp = SessionOpen::deserialize(&own).map_err(bad)?;
                self.session_open(inp)
            }
        }
    }

    fn services(&self) -> stk_catalog::Services {
        stk_catalog::Services {
            read_dirs: self.project_dirs.clone(),
            ..Default::default()
        }
    }

    fn project_create(&mut self, inp: ProjectCreate, apply: bool) -> Result<Value, CommandError> {
        let path = self.services().allowed_write(&inp.path, "/path", "stk")?;
        if path.exists() {
            return Err(CommandError::validation(
                "/path",
                &format!("«{}» gibt es schon", inp.path),
            )
            .hint("Anderen Dateinamen wählen oder das Projekt mit project.open öffnen.")
            .suggest("project.open", json!({"path": inp.path})));
        }
        let template = inp.template.unwrap_or(ProjectTemplate::Leer);
        let result = json!({
            "path": path.display().to_string(),
            "project": "PR-0001",
            "name": inp.name,
            "number": inp.number,
            "template": template,
            "units": {"length": "mm"},
            "opened": apply,
        });
        if !apply {
            return Ok(self.envelope(
                "project.create",
                result,
                vec!["Nur Bericht; mit \"apply\": true anlegen.".into()],
                &["project_create"],
            ));
        }
        let created_with = concat!("struktura ", env!("CARGO_PKG_VERSION"));
        let actor = Actor::create(&path, "PR-0001", created_with).map_err(|e| {
            host_err(
                ErrorCode::E_EXPORT_FAILED,
                format!("Projekt nicht angelegt: {e}"),
            )
            .field("/path")
        })?;
        let meta = [
            ("project_name", Some(inp.name.clone())),
            ("project_number", inp.number.clone()),
            ("template", Some("leer".to_string())),
            ("units_length", Some("mm".to_string())),
        ];
        for (k, v) in meta {
            if let Some(v) = v {
                actor
                    .store()
                    .sql()
                    .execute(
                        "INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)",
                        [k, v.as_str()],
                    )
                    .map_err(|e| {
                        host_err(ErrorCode::E_EXPORT_FAILED, format!("Projektdaten: {e}"))
                    })?;
            }
        }
        drop(actor);
        self.open(&path)?;
        Ok(self.envelope(
            "project.create",
            result,
            vec![],
            &["level_create", "ifc_import", "system_create"],
        ))
    }

    fn resolve_open(&self, path: &str) -> Result<PathBuf, CommandError> {
        let base = self.project_dirs.first().ok_or_else(|| {
            host_err(
                ErrorCode::E_PERMISSION,
                "Dieser Zugang hat keinen Projektordner",
            )
            .field("/path")
        })?;
        let p = Path::new(path);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            base.join(p)
        };
        let full = p.canonicalize().map_err(|_| {
            host_err(ErrorCode::E_NOT_FOUND, format!("«{path}» gibt es nicht"))
                .field("/path")
                .hint("Pfad relativ zum Projektordner angeben.")
        })?;
        let inside = self
            .project_dirs
            .iter()
            .filter_map(|d| d.canonicalize().ok())
            .any(|d| full.starts_with(d));
        if !inside {
            return Err(host_err(
                ErrorCode::E_PERMISSION,
                format!("«{path}» liegt ausserhalb des Projektordners"),
            )
            .field("/path"));
        }
        Ok(full)
    }

    fn project_open(&mut self, inp: ProjectOpen) -> Result<Value, CommandError> {
        if !self.may_open {
            return Err(host_err(
                ErrorCode::E_PERMISSION,
                "Über diese Verbindung öffnet der Zugang kein anderes Projekt",
            )
            .field("/path")
            .hint("project.open geht nur headless (stdio) oder in der Kommandozeile; das Projekt gehört zum Token."));
        }
        let path = self.resolve_open(&inp.path)?;
        if path.extension().and_then(|e| e.to_str()) != Some("stk") {
            return Err(CommandError::validation(
                "/path",
                "Projektdatei muss auf .stk enden",
            ));
        }
        if self
            .session
            .as_ref()
            .and_then(|s| s.actor().store().path().canonicalize().ok())
            .is_some_and(|p| p == path)
        {
            return Ok(self.envelope(
                "project.open",
                self.project_info(),
                vec!["Projekt war schon offen.".into()],
                &[],
            ));
        }
        self.open(&path)?;
        Ok(self.envelope(
            "project.open",
            self.project_info(),
            vec![],
            &["level_list", "model_query"],
        ))
    }

    fn project_info(&self) -> Value {
        let Some(s) = &self.session else {
            return Value::Null;
        };
        let meta = |k: &str| s.actor().store().meta(k).ok().flatten();
        let snap = s.actor().snapshot();
        let levels = snap
            .state
            .entities
            .values()
            .filter(|e| e.category == "level")
            .count();
        json!({
            "path": s.actor().store().path().display().to_string(),
            "project": meta("project_id"),
            "name": meta("project_name"),
            "number": meta("project_number"),
            "revision": s.actor().head(),
            "entities": snap.state.entities.len(),
            "levels": levels,
            "locked": true,
        })
    }

    fn session_open(&mut self, inp: SessionOpen) -> Result<Value, CommandError> {
        let now = self.clock.now_ms();
        let sid = format!("ses_{}", self.ids.next_id().0.simple());
        self.sessions.insert(
            sid.clone(),
            SessionMeta {
                label: inp.label.clone(),
                opened_ms: now,
                last_ms: now,
            },
        );
        Ok(self.envelope(
            "session.open",
            json!({
                "session_id": sid,
                "label": inp.label,
                "idle_timeout": "8 h",
                "max_lifetime": "24 h",
                "expires_ms": now + SESSION_IDLE_MS,
                "project": self.session.as_ref().and_then(|s| s.actor().store().meta("project_id").ok().flatten()),
            }),
            vec!["session_id bei jedem Aufruf mitgeben; ohne Angabe gilt die Standardsitzung.".into()],
            &["session_info"],
        ))
    }
}
