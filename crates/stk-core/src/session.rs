//! Sitzung: der einzige Weg, auf dem Befehle das Modell ändern (B-4.10). Mensch (CLI/UI) und
//! Agent (MCP) rufen dieselbe Funktion [`Session::call`] auf.
//!
//! Ablauf eines schreibenden Befehls: Schema → Stufe → Idempotenz → Ops planen (auf dem Kopf bzw.
//! über dem offenen Vorschlag) → `dry_run` endet hier → Vorschlag speichern (`VS-…`) → bei
//! `apply: true` übernehmen (Policy Z14, Test-Approver B-12.11).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};
use stk_catalog::{Catalog, CommandEntry, CommandError, Context, ErrorCode, register, schema};
use stk_foundation::id::{Clock, EntityId, IdGenerator, ShortId};
use stk_model::{Hash, Snapshot, State};

use crate::actor::{Actor, CoreError};
use crate::approver::ApproverPolicy;
use crate::changeset::{Author, AuthorKind, Changeset, Kind};
use crate::cmds::{self, Plan, PlanCtx, Planned};
use crate::jobs::{ExternalPlanner, ExternalReader, Job, Poll, Prepared, ProgressHandle};
use crate::ops::{self, Op};

/// Stufen nach C §1.8, aufsteigend.
pub const LEVELS: [&str; 4] = ["lesen", "vorschlagen", "uebernehmen", "verwalten"];

pub(crate) fn rank(level: &str) -> usize {
    LEVELS.iter().position(|l| *l == level).unwrap_or(0)
}

/// Arbeitsmodus eines Agenten (K07): im Modus Vorschlagen braucht jede Übernahme in die
/// Hauptlinie eine Bestätigung (Z14 a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Vorschlagen,
    Ausfuehren,
}

/// Wer arbeitet: Autor, Stufe, Modus.
#[derive(Debug, Clone)]
pub struct Principal {
    pub author: Author,
    pub level: String,
    pub mode: Mode,
}

impl Principal {
    pub fn human(id: &str) -> Self {
        Principal {
            author: Author {
                kind: AuthorKind::Human,
                id: id.into(),
                session: None,
            },
            level: "verwalten".into(),
            mode: Mode::Ausfuehren,
        }
    }

    pub fn agent(id: &str, level: &str) -> Self {
        Principal {
            author: Author {
                kind: AuthorKind::Agent,
                id: id.into(),
                session: None,
            },
            level: level.into(),
            mode: Mode::Vorschlagen,
        }
    }
}

/// Gültigkeit einer Bestätigungsanfrage (Z41): 24 h.
const CONFIRMATION_MS: u64 = 24 * 3600 * 1000;

/// Gültigkeit eines Idempotenz-Schlüssels (Z13): 24 h.
const IDEMPOTENCY_MS: u64 = 24 * 3600 * 1000;

/// Lesende Befehle, deren Antwort Zustand der Sitzung oder der Vorschläge braucht.
const SESSION_READS: &[&str] = &[
    "session.info",
    "job.status",
    "job.result",
    "proposal.list",
    "proposal.show",
    "proposal.status",
    "proposal.check",
    "confirmation.list",
    "confirmation.status",
    "audit.verify",
    "permission.describe",
];

/// Referenzentitäten sind schreibgeschützt (A20): nur `ifc.import` und `ref_model.*` ändern sie.
/// Beziehungen mit einem Ende in der Referenzschicht gehören zur eigenen Seite und sind erlaubt.
fn read_only_guard(state: &State, ops: &[Op]) -> Result<(), CommandError> {
    for op in ops {
        let id = match op {
            Op::Delete { id, .. }
            | Op::Set { id, .. }
            | Op::Add { id, .. }
            | Op::Remove { id, .. } => id,
            _ => continue,
        };
        if state.entity(id).is_some_and(|e| e.ref_model.is_some()) {
            return Err(cmds::read_only_error(state, id));
        }
    }
    Ok(())
}

/// Titel eines Vorschlags: aus `proposal.create`, sonst der erste Befehl.
fn proposal_title(commands: &Value) -> String {
    let first = &commands[0];
    if first["name"] == json!("proposal.create") {
        first["input"]["title"].as_str().unwrap_or("").to_string()
    } else {
        first["name"].as_str().unwrap_or("").to_string()
    }
}

/// Zeitstempel als RFC 3339 (UTC) aus Millisekunden seit 1970 (nur Metadaten).
pub fn rfc3339(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Tage → Datum (Algorithmus nach Howard Hinnant, «civil_from_days»).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Eine Arbeitssitzung über einer geöffneten Projektdatei.
pub struct Session<C: Clock + Clone> {
    actor: Actor,
    clock: C,
    ids: IdGenerator<C>,
    pub principal: Principal,
    approver: Option<ApproverPolicy>,
    /// Arbeitssitzung `ses_…` (K09, C §1.8); steht im Audit jedes Changesets.
    pub session_id: String,
    /// Profile des Zugangs (K02), für `session.info` und `catalog.search`.
    pub profiles: Vec<String>,
    /// Aussenwelt für Befehle: freigegebene Ordner (Standard: Projektordner) und Hilfsprozesse.
    pub services: stk_catalog::Services,
    /// Planer für Befehle aus anderen Crates (z. B. `ifc.import`), nach Befehlsname.
    pub planners: BTreeMap<String, std::sync::Arc<dyn ExternalPlanner>>,
    /// Lesebefehle aus anderen Crates mit Zugriff auf Blobs (z. B. `model.snap_points`).
    pub readers: BTreeMap<String, std::sync::Arc<dyn ExternalReader>>,
    jobs: BTreeMap<String, Job>,
    prepared: Option<Prepared>,
    /// Zuletzt ausgestellte Bestätigungsanfrage (`BS-…`, Gründe) für die Fehler-Hülle.
    last_confirmation: Option<(String, Vec<String>)>,
}

impl<C: Clock + Clone> std::fmt::Debug for Session<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("head", &self.actor.head())
            .field("principal", &self.principal.author.id)
            .finish()
    }
}

fn core_err(e: CoreError) -> CommandError {
    let code = ErrorCode::from_code(e.code()).unwrap_or(ErrorCode::E_INTERNAL);
    let mut err = CommandError::new(code, e.to_string());
    if code == ErrorCode::E_PROPOSAL_CONFLICT {
        err = err.hint("Jemand hat die betroffenen Elemente inzwischen geändert; Vorschlag auf dem neuen Stand neu erstellen.");
    }
    err
}

impl<C: Clock + Clone> Session<C> {
    pub fn new(
        actor: Actor,
        clock: C,
        seed: u64,
        principal: Principal,
        approver: Option<ApproverPolicy>,
    ) -> Self {
        let mut ids = IdGenerator::new(clock.clone(), seed);
        let session_id = format!("ses_{}", ids.next_id().0.simple());
        let mut principal = principal;
        principal.author.session = Some(session_id.clone());
        let services = stk_catalog::Services {
            read_dirs: actor
                .store()
                .path()
                .parent()
                .map(|p| {
                    if p.as_os_str().is_empty() {
                        Path::new(".")
                    } else {
                        p
                    }
                })
                .map(Path::to_path_buf)
                .into_iter()
                .collect(),
            project_id: actor
                .store()
                .sql()
                .query_row("SELECT value FROM meta WHERE key = 'project_id'", [], |r| {
                    r.get::<_, String>(0)
                })
                .ok(),
            project_name: actor.store().meta("project_name").ok().flatten(),
            project_number: actor.store().meta("project_number").ok().flatten(),
            ..Default::default()
        };
        Session {
            actor,
            clock,
            ids,
            principal,
            approver,
            session_id,
            profiles: vec!["core".into()],
            services,
            planners: BTreeMap::new(),
            readers: BTreeMap::new(),
            jobs: BTreeMap::new(),
            prepared: None,
            last_confirmation: None,
        }
    }

    pub fn create(
        path: &Path,
        project_id: &str,
        clock: C,
        seed: u64,
        principal: Principal,
    ) -> Result<Self, CoreError> {
        Ok(Session::new(
            Actor::create(path, project_id, "struktura")?,
            clock,
            seed,
            principal,
            None,
        ))
    }

    /// Uhr der Sitzung (für den Host, der weitere Sitzungen öffnet).
    pub fn clock(&self) -> C {
        self.clock.clone()
    }

    /// Approver-Policy der Sitzung (für den Host).
    pub(crate) fn approver(&self) -> Option<ApproverPolicy> {
        self.approver.clone()
    }

    pub fn actor(&self) -> &Actor {
        &self.actor
    }

    pub fn into_actor(self) -> Actor {
        self.actor
    }

    pub fn state_hash(&self) -> Hash {
        self.actor.snapshot().state.state_hash()
    }

    fn now(&mut self) -> (u64, String) {
        let ms = self.clock.now_ms();
        (ms, rfc3339(ms))
    }

    /// Führt einen Befehl aus. `Ok` = Hülle (C §1.5), `Err` = Fehler-Envelope (K04).
    pub fn call(&mut self, command: &str, input: Value) -> Result<Value, Value> {
        self.last_confirmation = None;
        self.call_inner(command, input).map_err(|e| {
            let mut env = e.envelope();
            // C §1.5: bestätigungspflichtige Antworten tragen `confirmation_id` und Gründe.
            if let Some((id, reasons)) = self.last_confirmation.take()
                && matches!(
                    e.code,
                    ErrorCode::E_CONFIRMATION_REQUIRED | ErrorCode::E_UNTRUSTED_CONTEXT
                )
            {
                env["confirmation_id"] = json!(id);
                env["confirmation_reasons"] = json!(reasons);
            }
            env
        })
    }

    fn call_inner(&mut self, command: &str, input: Value) -> Result<Value, CommandError> {
        let reg = register::find(command)
            .or_else(|| register::from_mcp_name(command))
            .ok_or_else(|| {
                CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("Befehl «{command}» gibt es nicht"),
                )
                .suggest("catalog.search", json!({"query": command}))
            })?;
        let entry = Catalog::get(&reg.name).ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!(
                    "«{}» ist registriert, aber noch nicht implementiert (Meilenstein {})",
                    reg.name, reg.milestone
                ),
            )
        })?;
        // Schritt 3: Stufe (C §1.8).
        if rank(&self.principal.level) < rank(entry.level) {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                format!(
                    "«{}» braucht Stufe «{}», die Sitzung hat «{}»",
                    entry.name, entry.level, self.principal.level
                ),
            )
            .hint(
                "Den Menschen bitten, die Änderung zu übernehmen, oder einen Vorschlag erstellen.",
            ));
        }
        if let Some(sid) = input.get("session_id").and_then(Value::as_str)
            && sid != self.session_id
        {
            return Err(CommandError::new(
                ErrorCode::E_SESSION_EXPIRED,
                format!("Sitzung «{sid}» ist unbekannt oder abgelaufen"),
            )
            .field("/session_id")
            .hint("Ohne session_id gilt die Sitzung dieser Verbindung (session_info)."));
        }
        if entry.side_effect == "keiner"
            && let Some(r) = input.get("at_revision").and_then(Value::as_i64)
            && r != self.actor.head()
        {
            return Err(CommandError::new(
                ErrorCode::E_VALIDATION,
                format!("Historisches Lesen (at_revision {r}) ist noch nicht verfügbar"),
            )
            .field("/at_revision")
            .hint("Ohne at_revision lesen (aktueller Stand)."));
        }
        if entry.name == "command.execute" {
            Self::validate(entry, &input)?;
            return self.command_execute(&input);
        }
        if SESSION_READS.contains(&entry.name) {
            Self::validate(entry, &input)?;
            return self.session_read(entry.name, &input);
        }
        if let Some(reader) = self.readers.get(entry.name).cloned() {
            Self::validate(entry, &input)?;
            let snap = self.actor.snapshot();
            let actor = &self.actor;
            let blobs = |h: &Hash| actor.blob(h).ok().flatten();
            let mut own = input.clone();
            if let Value::Object(m) = &mut own {
                for k in stk_catalog::envelope::COMMON_KEYS {
                    m.remove(*k);
                }
            }
            let result = reader.read(own, &snap, &blobs, &self.services)?;
            return Ok(json!({
                "ok": true, "command": entry.name, "command_version": entry.version,
                "revision": {"variant": "main", "base": snap.rev, "after": null},
                "result": result, "warnings": [], "notes": [], "next": [], "untrusted": []
            }));
        }
        if entry.side_effect == "keiner" {
            let mut ctx = Context::new(self.actor.snapshot());
            ctx.profile = self
                .profiles
                .first()
                .cloned()
                .unwrap_or_else(|| "core".into());
            ctx.services = self.services.clone();
            return stk_catalog::run(entry, &ctx, input).map_err(|env| {
                CommandError::from_envelope(&env).unwrap_or_else(|| {
                    CommandError::internal("Lesebefehl ohne gültigen Fehlercode")
                })
            });
        }
        // Schritt 2: Schema.
        Self::validate(entry, &input)?;
        // Schritt 3: Idempotenz (Z13).
        let key = input
            .get("idempotency_key")
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut fingerprint = input.clone();
        if let Value::Object(m) = &mut fingerprint {
            m.remove("idempotency_key");
        }
        let input_hash = Hash::of(&json!({"command": entry.name, "input": fingerprint}));
        if let Some(k) = &key
            && let Some(stored) = self.idempotent_lookup(k, &input_hash)?
        {
            let mut env = stored;
            env["replayed"] = json!(true);
            return Ok(env);
        }
        let env = match entry.name {
            n if self.planners.contains_key(n) => self.start_job(n, entry.version, input)?,
            "proposal.accept" => self.proposal_accept(&input)?,
            "proposal.withdraw" => self.proposal_withdraw(&input)?,
            "proposal.reject" => self.proposal_reject(&input)?,
            "confirmation.grant" => self.confirmation_grant(&input)?,
            "confirmation.deny" => self.confirmation_deny(&input)?,
            "proposal.create" => self.proposal_create(&input)?,
            "history.undo" => self.history_undo(&input)?,
            _ => self.write_command(entry.name, entry.version, input)?,
        };
        if let Some(k) = key
            && env.get("dry_run") != Some(&json!(true))
        {
            self.idempotent_store(&k, &input_hash, &env)?;
        }
        Ok(env)
    }

    /// `command.execute` (B-5.5.4): Validierung, Stufe, Policy, Bestätigung und Audit sind die
    /// des Zielbefehls; die Hülle ist die des Zielbefehls.
    fn command_execute(&mut self, input: &Value) -> Result<Value, CommandError> {
        let target = input["command"].as_str().unwrap_or_default().to_string();
        if target == "command.execute" || target == "command_execute" {
            return Err(CommandError::validation(
                "/command",
                "command.execute ruft sich nicht selbst auf",
            ));
        }
        let mut inner = input["input"].clone();
        if let (Value::Object(m), Some(sid)) = (&mut inner, input.get("session_id")) {
            m.entry("session_id").or_insert_with(|| sid.clone());
        }
        self.call_inner(&target, inner).map_err(|mut e| {
            if e.field.as_deref().is_some_and(|f| !f.starts_with("/input")) {
                e.field = e.field.map(|f| format!("/input{f}"));
            }
            e
        })
    }

    fn proposal_row(&self, sid: &str, field: &str) -> Result<crate::actor::Proposal, CommandError> {
        self.actor.proposal(sid).map_err(core_err)?.ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("Vorschlag {sid} gibt es nicht"),
            )
            .field(field)
            .suggest("proposal.list", json!({}))
        })
    }

    fn counts(ops: &[Op]) -> Value {
        let created = ops
            .iter()
            .filter(|o| matches!(o, Op::Create { .. }))
            .count();
        let deleted = ops
            .iter()
            .filter(|o| matches!(o, Op::Delete { .. }))
            .count();
        let mut modified: Vec<EntityId> = ops
            .iter()
            .filter(|o| !matches!(o, Op::Create { .. } | Op::Delete { .. }))
            .filter_map(op_entity)
            .collect();
        modified.sort();
        modified.dedup();
        json!({"created": created, "modified": modified.len(), "deleted": deleted})
    }

    fn read_env(&self, command: &str, result: Value) -> Value {
        json!({
            "ok": true, "command": command, "command_version": 1,
            "revision": {"variant": "main", "base": self.actor.head(), "after": null},
            "result": result, "warnings": [], "notes": [], "next": [], "untrusted": []
        })
    }

    fn session_read(&mut self, name: &str, input: &Value) -> Result<Value, CommandError> {
        let result = match name {
            "session.info" => json!({
                "session_id": self.session_id,
                "project": self.actor.store().sql()
                    .query_row("SELECT value FROM meta WHERE key = 'project_id'", [], |r| r.get::<_, String>(0))
                    .ok(),
                "revision": self.actor.head(),
                "principal": self.principal.author.id,
                "level": self.principal.level,
                "mode": match self.principal.mode { Mode::Vorschlagen => "vorschlagen", Mode::Ausfuehren => "ausfuehren" },
                "profile": self.profiles,
                "catalog_version": stk_catalog::mcp::catalog_version(),
                "tainted": false,
                "taint_sources": [],
            }),
            "job.status" | "job.result"
                if self
                    .jobs
                    .contains_key(input["job_id"].as_str().unwrap_or_default()) =>
            {
                let id = input["job_id"].as_str().unwrap_or_default().to_string();
                let wait =
                    std::time::Duration::from_secs(input["wait_s"].as_u64().unwrap_or(0).min(30));
                self.drive_job(
                    &id,
                    if name == "job.status" {
                        wait
                    } else {
                        std::time::Duration::ZERO
                    },
                );
                let job = &self.jobs[&id];
                return match (name, &job.outcome) {
                    ("job.status", None) => Ok(job.running_envelope(&id)),
                    ("job.status", Some(o)) => Ok(
                        json!({"ok": true, "status": if o.is_ok() { "done" } else { "failed" }, "job_id": id}),
                    ),
                    (_, None) => Err(CommandError::new(
                        ErrorCode::E_JOB_RUNNING,
                        format!("Job «{id}» läuft noch"),
                    )
                    .hint("job_status mit wait_s abwarten, dann job_result.")
                    .suggest("job.status", json!({"job_id": id, "wait_s": 30}))),
                    (_, Some(Ok(env))) => Ok(env.clone()),
                    (_, Some(Err(env))) => {
                        Err(CommandError::from_envelope(env).unwrap_or_else(|| {
                            CommandError::new(ErrorCode::E_JOB_FAILED, "Job fehlgeschlagen")
                        }))
                    }
                };
            }
            "job.status" | "job.result" => {
                let id = input["job_id"].as_str().unwrap_or_default();
                return Err(CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("Job «{id}» gibt es nicht"),
                )
                .field("/job_id")
                .hint("Job-Handles nennt die Antwort eines Befehls mit «Job ja» unter job_id."));
            }
            "proposal.show" => {
                let sid = input["proposal"].as_str().unwrap_or_default();
                let p = self.proposal_row(sid, "/proposal")?;
                json!({
                    "id": p.short_id,
                    "title": proposal_title(&p.changeset.commands),
                    "status": p.state,
                    "author": p.changeset.author.id,
                    "author_kind": p.changeset.author.kind,
                    "base_revision": p.changeset.base_revision,
                    "revision_after": p.revision,
                    "reason": p.changeset.reason,
                    "commands": p.changeset.commands,
                    "diff": Self::counts(&p.changeset.ops),
                    "ops": p.changeset.ops.len(),
                    "confirmation_id": null,
                    "confirmation_reasons": [],
                })
            }
            "proposal.check" => self.proposal_check(input)?,
            "confirmation.list" => self.confirmation_list(input)?,
            "audit.verify" => self.audit_verify()?,
            "permission.describe" => self.permission_describe(),
            "confirmation.status" => {
                let sid = input["confirmation"].as_str().unwrap_or_default();
                let c = self.confirmation_row(sid)?;
                let (now, _) = self.now();
                Self::confirmation_json(&c, now)
            }
            "proposal.status" => {
                let sid = input["proposal"].as_str().unwrap_or_default();
                let p = self.proposal_row(sid, "/proposal")?;
                json!({"proposal": p.short_id, "status": p.state, "confirmation_id": null, "revision_after": p.revision})
            }
            "proposal.list" => {
                let status = input.get("status").and_then(Value::as_str);
                let author = input.get("author").and_then(Value::as_str);
                let sids: Vec<String> = {
                    let mut st = self
                        .actor
                        .store()
                        .sql()
                        .prepare("SELECT short_id FROM changeset WHERE short_id IS NOT NULL ORDER BY short_id")
                        .map_err(|e| CommandError::internal(&e.to_string()))?;
                    st.query_map([], |r| r.get(0))
                        .and_then(|it| it.collect())
                        .map_err(|e| CommandError::internal(&e.to_string()))?
                };
                let mut items = Vec::new();
                for sid in sids {
                    let p = self.proposal_row(&sid, "")?;
                    if status.is_some_and(|s| s != p.state)
                        || author.is_some_and(|a| a != p.changeset.author.id)
                    {
                        continue;
                    }
                    let c = Self::counts(&p.changeset.ops);
                    items.push(json!({
                        "id": p.short_id, "title": proposal_title(&p.changeset.commands),
                        "author": p.changeset.author.id, "status": p.state,
                        "created": c["created"], "modified": c["modified"], "deleted": c["deleted"],
                    }));
                }
                let total = items.len();
                let head = self.actor.head();
                let limit = input
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(50)
                    .clamp(1, 500) as usize;
                let offset = match input.get("cursor").and_then(Value::as_str) {
                    None => 0,
                    Some(c) => c
                        .strip_prefix(&format!("p{head}-"))
                        .and_then(|o| o.parse::<usize>().ok())
                        .ok_or_else(|| {
                            CommandError::new(
                                ErrorCode::E_CURSOR_STALE,
                                "Cursor gilt nicht für den aktuellen Stand",
                            )
                            .field("/cursor")
                            .hint("Liste ohne cursor neu abfragen.")
                        })?,
                };
                let page: Vec<Value> = items.into_iter().skip(offset).take(limit).collect();
                let next = (offset + page.len() < total)
                    .then(|| format!("p{head}-{}", offset + page.len()));
                json!({"total": total, "returned": page.len(), "items": page, "next_cursor": next})
            }
            other => {
                return Err(CommandError::internal(&format!(
                    "keine Sitzungsantwort für {other}"
                )));
            }
        };
        Ok(self.read_env(name, result))
    }

    /// Leeren, benannten Vorschlag öffnen (K11: zuerst `proposal_create`, dann `proposal_id`).
    fn proposal_create(&mut self, input: &Value) -> Result<Value, CommandError> {
        let mut own = input.clone();
        if let Value::Object(m) = &mut own {
            for k in stk_catalog::envelope::COMMON_KEYS {
                m.remove(*k);
            }
        }
        let head = self.actor.head();
        if input.get("dry_run") == Some(&json!(true)) {
            return Ok(json!({
                "ok": true, "dry_run": true, "command": "proposal.create", "command_version": 1,
                "revision": {"variant": "main", "base": head, "after": null},
                "proposal": null, "result": {"title": own["title"]},
                "diff": {"created": 0, "modified": 0, "deleted": 0, "summary": "leerer Vorschlag"},
                "warnings": [], "notes": [], "next": [], "untrusted": []
            }));
        }
        if input.get("apply") == Some(&json!(true)) {
            return Err(CommandError::validation(
                "/apply",
                "ein leerer Vorschlag wird nicht übernommen",
            )
            .hint("Befehle mit proposal_id anfügen, dann proposal_accept."));
        }
        let (_, at) = self.now();
        let sid = self.actor.next_short_id("VS", true).map_err(core_err)?;
        let cs = Changeset {
            changeset_id: self.ids.next_id(),
            kind: Kind::Proposal,
            base_revision: head,
            author: self.principal.author.clone(),
            reason: input
                .get("reason")
                .and_then(Value::as_str)
                .map(str::to_string),
            commands: json!([{"name": "proposal.create", "version": 1, "input": own}]),
            ops: vec![],
            reads: vec![],
            undo_of: None,
        };
        self.actor
            .store_proposal(&cs, &sid, &at)
            .map_err(core_err)?;
        Ok(json!({
            "ok": true, "command": "proposal.create", "command_version": 1,
            "revision": {"variant": "main", "base": head, "after": null},
            "proposal": {"id": sid.to_string(), "status": "pending", "requires_confirmation": false, "confirmation_id": null, "confirmation_reasons": []},
            "result": {"proposal": sid.to_string(), "title": own["title"]},
            "diff": {"created": 0, "modified": 0, "deleted": 0, "summary": "leerer Vorschlag"},
            "warnings": [], "notes": [], "next": [], "untrusted": []
        }))
    }

    pub(crate) fn validate(entry: &CommandEntry, input: &Value) -> Result<(), CommandError> {
        if let Err(v) = schema::validate(&(entry.input_schema)(), input) {
            let first = v.into_iter().next().unwrap_or(schema::Violation {
                pointer: String::new(),
                message: "ungültig".into(),
            });
            return Err(CommandError::validation(&first.pointer, &first.message)
                .hint(format!(
                    "Gültige Beispiele liefert catalog_describe für «{}».",
                    entry.name
                ))
                .suggest("catalog.describe", json!({"command": entry.name})));
        }
        Ok(())
    }

    fn idempotent_lookup(
        &mut self,
        key: &str,
        input_hash: &Hash,
    ) -> Result<Option<Value>, CommandError> {
        let (now, _) = self.now();
        let row: Option<(Vec<u8>, String, String)> = self
            .actor
            .store()
            .sql()
            .query_row(
                "SELECT input_hash, response, expires_at FROM idempotency WHERE principal = ?1 AND key = ?2",
                rusqlite::params![self.principal.author.id, key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok();
        let Some((h, resp, exp)) = row else {
            return Ok(None);
        };
        if exp.parse::<u64>().unwrap_or(0) < now {
            return Ok(None);
        }
        if h != input_hash.0 {
            return Err(CommandError::new(
                ErrorCode::E_IDEMPOTENCY_REUSED,
                format!("Schlüssel «{key}» wurde mit einer anderen Eingabe verwendet"),
            )
            .field("/idempotency_key")
            .hint("Für eine neue Änderung einen neuen Schlüssel wählen."));
        }
        serde_json::from_str(&resp)
            .map(Some)
            .map_err(|e| CommandError::internal(&e.to_string()))
    }

    fn idempotent_store(
        &mut self,
        key: &str,
        input_hash: &Hash,
        env: &Value,
    ) -> Result<(), CommandError> {
        let (now, _) = self.now();
        let (p, k, h, r, e) = (
            self.principal.author.id.clone(),
            key.to_string(),
            input_hash.0.to_vec(),
            env.to_string(),
            (now + IDEMPOTENCY_MS).to_string(),
        );
        self.actor
            .store_mut()
            .write(|tx| {
                tx.sql()
                    .execute(
                        "INSERT OR REPLACE INTO idempotency(principal, key, input_hash, response, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                        rusqlite::params![p, k, h, r, e],
                    )
                    .map_err(stk_store::StoreError::Sql)?;
                Ok(())
            })
            .map_err(|e| core_err(CoreError::Store(e)))
    }

    fn plan(
        &mut self,
        name: &str,
        own: Value,
        state: &State,
        reserve: bool,
    ) -> Result<(Planned, Vec<(String, u32)>), CommandError> {
        let external = self.planners.get(name).cloned();
        let prepared = if external.is_some() {
            Some(self.prepared.take().ok_or_else(|| {
                CommandError::internal(&format!("{name}: keine vorbereiteten Daten"))
            })?)
        } else {
            None
        };
        // Kurz-IDs: Zähler aus der Datei, lokal weitergezählt; reserviert wird nur beim Speichern.
        let mut next: BTreeMap<String, u32> = BTreeMap::new();
        let mut used: Vec<(String, u32)> = Vec::new();
        let mut loaded: BTreeMap<Hash, Vec<u8>> = BTreeMap::new();
        if external.as_ref().is_some_and(|p| p.wants_blobs()) {
            for e in state.entities.values() {
                // Netze der Referenzschicht (`ref_geometry`) und eigener Wände (`geometry`).
                if let Some(h) = e
                    .components
                    .get("ref_geometry")
                    .or_else(|| e.components.get("geometry"))
                    .and_then(|c| serde_json::from_value::<Hash>(c.data["mesh"].clone()).ok())
                    && !loaded.contains_key(&h)
                    && let Some(d) = self.actor.blob(&h).map_err(core_err)?
                {
                    loaded.insert(h, d);
                }
                // Linien von Unterlagen (`dxf.import`), für Pläne
                if let Some(h) = e
                    .components
                    .get("underlay")
                    .and_then(|c| serde_json::from_value::<Hash>(c.data["lines"].clone()).ok())
                    && !loaded.contains_key(&h)
                    && let Some(d) = self.actor.blob(&h).map_err(core_err)?
                {
                    loaded.insert(h, d);
                }
            }
        }
        let blobs = |h: &Hash| loaded.get(h).cloned();
        let actor = &mut self.actor;
        let ids = &mut self.ids;
        let mut new_id = || ids.next_id();
        let mut new_short = |prefix: &str| -> Result<ShortId, CommandError> {
            let n = match next.get(prefix) {
                Some(n) => *n,
                None => actor
                    .next_short_id(prefix, false)
                    .map_err(core_err)?
                    .number(),
            };
            next.insert(prefix.to_string(), n + 1);
            used.push((prefix.to_string(), n));
            ShortId::new(prefix, n).map_err(|e| CommandError::internal(&e.to_string()))
        };
        let mut ctx = PlanCtx {
            state,
            new_id: &mut new_id,
            new_short: &mut new_short,
            blobs: &blobs,
        };
        let de = |e: serde_json::Error| CommandError::validation("", &e.to_string());
        let planned = match name {
            "level.create" => serde_json::from_value::<cmds::LevelCreate>(own)
                .map_err(de)?
                .plan(&mut ctx)?,
            "entity.set" => serde_json::from_value::<cmds::EntitySet>(own)
                .map_err(de)?
                .plan(&mut ctx)?,
            "entity.delete" => serde_json::from_value::<cmds::EntityDelete>(own)
                .map_err(de)?
                .plan(&mut ctx)?,
            "ref_model.align" => serde_json::from_value::<crate::align::RefModelAlign>(own)
                .map_err(de)?
                .plan(&mut ctx)?,
            "ref_model.map_levels" => {
                serde_json::from_value::<crate::maplevels::RefModelMapLevels>(own)
                    .map_err(de)?
                    .plan(&mut ctx)?
            }
            other => match (external, prepared) {
                (Some(p), Some(data)) => p.plan(own, data, &mut ctx)?,
                _ => return Err(CommandError::internal(&format!("kein Planer für {other}"))),
            },
        };
        if reserve {
            for (prefix, n) in &used {
                // Zähler fortschreiben bis über die verwendete Nummer.
                while self
                    .actor
                    .next_short_id(prefix, false)
                    .map_err(core_err)?
                    .number()
                    <= *n
                {
                    self.actor.next_short_id(prefix, true).map_err(core_err)?;
                }
            }
        }
        Ok((planned, used))
    }

    fn write_command(
        &mut self,
        name: &str,
        version: u32,
        input: Value,
    ) -> Result<Value, CommandError> {
        let dry_run = input.get("dry_run") == Some(&json!(true));
        let apply = input.get("apply") == Some(&json!(true));
        let proposal_id = input
            .get("proposal_id")
            .and_then(Value::as_str)
            .map(str::to_string);
        let reason = input
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut own = input.clone();
        if let Value::Object(m) = &mut own {
            for k in stk_catalog::envelope::COMMON_KEYS {
                m.remove(*k);
            }
        }
        let snap = self.actor.snapshot();
        // Optimistische Sperre (C §1.4): Basis älter als Kopf und berührte Entitäten seither geändert.
        let base = input.get("base_revision").and_then(Value::as_i64);
        // Overlay: über dem offenen Vorschlag weiterplanen (B-4.10 Schritt 4).
        let existing = match &proposal_id {
            Some(p) => {
                let pr = self.actor.proposal(p).map_err(core_err)?.ok_or_else(|| {
                    CommandError::new(
                        ErrorCode::E_NOT_FOUND,
                        format!("Vorschlag {p} gibt es nicht"),
                    )
                    .field("/proposal_id")
                })?;
                if pr.state != "pending" {
                    return Err(CommandError::new(
                        ErrorCode::E_PROPOSAL_CLOSED,
                        format!("Vorschlag {p} ist {}", pr.state),
                    )
                    .field("/proposal_id"));
                }
                if pr.changeset.author.id != self.principal.author.id {
                    return Err(CommandError::new(
                        ErrorCode::E_PERMISSION,
                        format!("Vorschlag {p} gehört {}", pr.changeset.author.id),
                    ));
                }
                Some(pr)
            }
            None => None,
        };
        let overlay = match &existing {
            Some(p) => {
                ops::apply(&snap.state, &p.changeset.ops)
                    .map_err(|e| core_err(CoreError::Apply(e)))?
                    .state
            }
            None => (*snap.state).clone(),
        };
        let (mut planned, _) = self.plan(name, own.clone(), &overlay, !dry_run)?;
        if let Some(p) = self.planners.get(name).cloned()
            && p.outside_model()
        {
            return self.outside_model(
                name,
                version,
                &own,
                planned,
                &*p,
                apply && !dry_run,
                snap.rev,
            );
        }
        if !(name == "ifc.import" || name.starts_with("ref_model.")) {
            read_only_guard(&overlay, &planned.ops)?;
        }
        if !dry_run {
            self.actor
                .store_blobs(&std::mem::take(&mut planned.blobs))
                .map_err(core_err)?;
        }
        if let Some(b) = base
            && b < snap.rev
        {
            self.check_stale(b, &planned.ops)?;
        }
        // Schritt 5–8: anwenden auf das Overlay, Diff bilden.
        let applied =
            ops::apply(&overlay, &planned.ops).map_err(|e| core_err(CoreError::Apply(e)))?;
        let diff = diff_of(&planned.ops, &applied.state, &overlay);
        let command = json!({"name": name, "version": version, "input": own});
        if dry_run {
            return Ok(json!({
                "ok": true, "dry_run": true, "command": name, "command_version": version,
                "revision": {"variant": "main", "base": snap.rev, "after": null},
                "proposal": proposal_id.map(|p| json!({"id": p, "status": "pending"})),
                "untrusted": planned.untrusted.iter().map(|p| json!({"path": format!("/result{p}"), "source": name})).collect::<Vec<_>>(),
                "result": planned.result, "diff": diff, "warnings": planned.warnings, "notes": planned.notes, "next": planned.next
            }));
        }
        let (_, at) = self.now();
        let (sid, status) = match existing {
            Some(mut p) => {
                p.changeset.ops.extend(planned.ops);
                if let Value::Array(a) = &mut p.changeset.commands {
                    a.push(command);
                }
                self.actor.update_proposal(&p.changeset).map_err(core_err)?;
                (p.short_id, "pending".to_string())
            }
            None => {
                let sid = self.actor.next_short_id("VS", true).map_err(core_err)?;
                let cs = Changeset {
                    changeset_id: self.ids.next_id(),
                    kind: Kind::Proposal,
                    base_revision: snap.rev,
                    author: self.principal.author.clone(),
                    reason: reason.clone(),
                    commands: json!([command]),
                    ops: planned.ops,
                    reads: vec![],
                    undo_of: None,
                };
                self.actor
                    .store_proposal(&cs, &sid, &at)
                    .map_err(core_err)?;
                (sid.to_string(), "pending".to_string())
            }
        };
        let mut env = json!({
            "ok": true, "command": name, "command_version": version,
            "revision": {"variant": "main", "base": snap.rev, "after": null},
            "proposal": {"id": sid, "status": status, "requires_confirmation": false, "confirmation_id": null, "confirmation_reasons": []},
            "result": planned.result, "diff": diff, "warnings": planned.warnings, "notes": planned.notes,
            "next": std::iter::once("proposal_accept".to_string()).chain(planned.next).collect::<Vec<_>>(),
            "untrusted": planned.untrusted.iter().map(|p| json!({"path": format!("/result{p}"), "source": name})).collect::<Vec<_>>()
        });
        if apply {
            let acc = self.accept(&sid)?;
            env["proposal"] = acc["proposal"].clone();
            env["revision"]["after"] = acc["revision"]["after"].clone();
            env["next"] = json!(["history_undo"]);
        }
        Ok(env)
    }

    /// Befehl mit Seiteneffekt ausserhalb des Modells (z. B. `library.import`, A25): kein
    /// Changeset, kein Vorschlag; ohne `apply` nur der Bericht.
    #[allow(clippy::too_many_arguments)]
    fn outside_model(
        &mut self,
        name: &str,
        version: u32,
        own: &Value,
        planned: Planned,
        planner: &dyn ExternalPlanner,
        commit: bool,
        rev: i64,
    ) -> Result<Value, CommandError> {
        if !planned.ops.is_empty() {
            return Err(CommandError::internal(&format!(
                "{name}: Befehl ausserhalb des Modells hat Ops"
            )));
        }
        let mut result = planned.result;
        // Z14 (d): Befehle mit Seiteneffekt Datei brauchen für Agenten eine Bestätigung; headless
        // darf eine Policy sie bestätigen (Grund `file_export`, K07).
        if commit
            && self.principal.author.kind == AuthorKind::Agent
            && Catalog::get(name).is_some_and(|e| e.side_effect == "Datei")
        {
            let (_, at) = self.now();
            let confirmed = matches!(
                self.approver
                    .as_ref()
                    .map(|a| a.decide(&["file_export"], &[], 0, None, &at)),
                Some(crate::approver::Decision::Confirm(_))
            );
            if !confirmed {
                let bs = self.request_confirmation(name, own, &["file_export"])?;
                return Err(CommandError::new(
                    ErrorCode::E_CONFIRMATION_REQUIRED,
                    format!("{name} schreibt eine Datei; ein Mensch bestätigt das in Struktura (Z14 d, Anfrage {bs})"),
                )
                .hint("Der Mensch bestätigt im Posteingang (confirmation.grant); danach schreibt der Kern die Datei mit genau diesen Parametern. Status mit confirmation_status abfragen.")
                .suggest("confirmation.status", json!({"confirmation": bs, "wait_s": 30})));
            }
        }
        let applied = if commit {
            result["applied"] = planner.commit(own, &result, &self.services)?;
            true
        } else {
            false
        };
        let tool = name.replace('.', "_");
        Ok(json!({
            "ok": true, "command": name, "command_version": version,
            "revision": {"variant": "main", "base": rev, "after": null},
            "proposal": null,
            "result": result, "diff": [], "warnings": [],
            "notes": if applied { json!([]) } else { json!(["Nur Bericht; mit \"apply\": true schreiben."]) },
            "next": if applied { json!([]) } else { json!([tool]) },
            "untrusted": planned.untrusted.iter().map(|p| json!({"path": format!("/result{p}"), "source": name})).collect::<Vec<_>>()
        }))
    }

    /// Befehl mit «Job ja» und externem Planer (C §1.7): vorbereiten im Thread, höchstens 5 s
    /// warten, sonst Job-Handle.
    fn start_job(&mut self, name: &str, version: u32, input: Value) -> Result<Value, CommandError> {
        let planner = self
            .planners
            .get(name)
            .cloned()
            .ok_or_else(|| CommandError::internal(&format!("kein Planer für {name}")))?;
        let mut own = input.clone();
        if let Value::Object(m) = &mut own {
            for k in stk_catalog::envelope::COMMON_KEYS {
                m.remove(*k);
            }
        }
        let services = self.services.clone();
        let progress = ProgressHandle::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let p2 = progress.clone();
        std::thread::Builder::new()
            .name(format!("job {name}"))
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    planner.prepare(&own, &services, &p2)
                }))
                .unwrap_or_else(|_| {
                    Err(CommandError::new(
                        ErrorCode::E_JOB_FAILED,
                        "Job abgebrochen (Panik)",
                    ))
                });
                let _ = tx.send(r);
            })
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        let job_id = format!("job_{}", self.ids.next_id().0.simple());
        self.jobs.insert(
            job_id.clone(),
            Job {
                command: name.into(),
                version,
                input,
                rx: Some(rx),
                progress,
                outcome: None,
            },
        );
        self.drive_job(&job_id, crate::jobs::SYNC_WAIT);
        let job = &self.jobs[&job_id];
        match &job.outcome {
            None => Ok(job.running_envelope(&job_id)),
            Some(Ok(env)) => Ok(env.clone()),
            Some(Err(env)) => Err(CommandError::from_envelope(env).unwrap_or_else(|| {
                CommandError::new(ErrorCode::E_JOB_FAILED, "Job fehlgeschlagen")
            })),
        }
    }

    /// Wartet höchstens `wait` auf den Job und schliesst ihn ab (Vorschlag), wenn er fertig ist.
    fn drive_job(&mut self, job_id: &str, wait: std::time::Duration) {
        let Some(job) = self.jobs.get_mut(job_id) else {
            return;
        };
        if job.outcome.is_some() {
            return;
        }
        let ready = match job.poll(wait) {
            Poll::Running => return,
            Poll::Ready(r) => r,
        };
        let (command, version, input) = (job.command.clone(), job.version, job.input.clone());
        let outcome = match ready {
            Err(e) => Err(e),
            Ok(data) => {
                self.prepared = Some(data);
                let r = self.write_command(&command, version, input);
                self.prepared = None;
                r
            }
        };
        if let Some(job) = self.jobs.get_mut(job_id) {
            job.outcome = Some(outcome.map_err(|e| e.envelope()));
        }
    }

    fn check_stale(&self, base: i64, ops: &[Op]) -> Result<(), CommandError> {
        let touched: Vec<EntityId> = ops.iter().filter_map(op_entity).collect();
        let mut st = self
            .actor
            .store()
            .sql()
            .prepare("SELECT DISTINCT t.entity FROM changeset_touch t JOIN changeset c ON c.id = t.changeset WHERE c.rev > ?1")
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        let changed: Vec<Vec<u8>> = st
            .query_map([base], |r| r.get(0))
            .and_then(|it| it.collect())
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        if touched
            .iter()
            .any(|t| changed.iter().any(|c| c[..] == t.0.as_bytes()[..]))
        {
            return Err(CommandError::new(
                ErrorCode::E_STALE_REVISION,
                format!("Stand {base} ist veraltet, betroffene Elemente wurden seither geändert"),
            )
            .field("/base_revision")
            .hint("Aktuellen Stand lesen und den Befehl mit neuer base_revision wiederholen."));
        }
        Ok(())
    }

    fn proposal_accept(&mut self, input: &Value) -> Result<Value, CommandError> {
        let p = input["proposal"].as_str().unwrap_or_default().to_string();
        self.accept(&p)
    }

    /// Übernahme mit Bestätigungsregel Z14 und Test-Approver (B-12.11).
    fn accept(&mut self, sid: &str) -> Result<Value, CommandError> {
        let pr = self.actor.proposal(sid).map_err(core_err)?.ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("Vorschlag {sid} gibt es nicht"),
            )
            .field("/proposal")
        })?;
        if pr.state != "pending" && pr.state != "awaiting_confirmation" {
            return Err(CommandError::new(
                ErrorCode::E_PROPOSAL_CLOSED,
                format!("Vorschlag {sid} ist {}", pr.state),
            )
            .field("/proposal"));
        }
        let deletions = pr
            .changeset
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Delete { .. }))
            .count();
        let is_agent = self.principal.author.kind == AuthorKind::Agent;
        let mut reasons = Vec::new();
        if is_agent && self.principal.mode == Mode::Vorschlagen {
            reasons.push("accept_in_mode_vorschlagen");
        }
        if is_agent && deletions > 20 {
            reasons.push("deletions_over_20");
        }
        let mut decided_by = self.principal.author.id.clone();
        if !reasons.is_empty() {
            let (_, at) = self.now();
            let snap = self.actor.snapshot();
            let categories: Vec<String> = pr
                .changeset
                .ops
                .iter()
                .filter_map(op_entity)
                .filter_map(|id| snap.state.entity(&id).map(|e| e.category.clone()))
                .chain(pr.changeset.ops.iter().filter_map(|o| match o {
                    Op::Create { category, .. } => Some(category.clone()),
                    _ => None,
                }))
                .collect();
            match self.approver.as_ref().map(|a| {
                a.decide(
                    &reasons,
                    &categories,
                    deletions,
                    pr.changeset.reason.as_deref(),
                    &at,
                )
            }) {
                Some(crate::approver::Decision::Confirm(by)) => decided_by = by,
                Some(crate::approver::Decision::Reject(comment)) => {
                    self.actor
                        .close_proposal(sid, "rejected", "policy", &at)
                        .map_err(core_err)?;
                    return Err(CommandError::new(
                        ErrorCode::E_CONFIRMATION_REJECTED,
                        format!("Vorschlag {sid} abgelehnt: {comment}"),
                    ));
                }
                _ => {
                    return Err(CommandError::new(
                        ErrorCode::E_CONFIRMATION_REQUIRED,
                        format!("Vorschlag {sid} wartet auf Bestätigung in Struktura ({}).", reasons.join(", ")),
                    )
                    .hint("Der Mensch bestätigt im Review-Panel. Status mit proposal_status abfragen.")
                    .suggest("proposal.status", json!({"proposal": sid, "wait_s": 30})));
                }
            }
        }
        let (_, at) = self.now();
        let rev = self
            .actor
            .accept_proposal(sid, &decided_by, &at)
            .map_err(core_err)?;
        Ok(json!({
            "ok": true, "command": "proposal.accept", "command_version": 1,
            "revision": {"variant": "main", "base": rev - 1, "after": rev},
            "proposal": {"id": sid, "status": "accepted"},
            "result": {"proposal": sid, "status": "accepted", "revision_after": rev, "decided_by": decided_by,
                       "undo": {"command": "history.undo", "input": {"changeset": pr.changeset.changeset_id.0.to_string()}}},
            "warnings": [], "notes": [], "next": ["history_undo"], "untrusted": []
        }))
    }

    fn proposal_withdraw(&mut self, input: &Value) -> Result<Value, CommandError> {
        let sid = input["proposal"].as_str().unwrap_or_default().to_string();
        let pr = self
            .actor
            .proposal(&sid)
            .map_err(core_err)?
            .ok_or_else(|| {
                CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("Vorschlag {sid} gibt es nicht"),
                )
                .field("/proposal")
            })?;
        if pr.changeset.author.id != self.principal.author.id {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                format!(
                    "Vorschlag {sid} gehört {}; nur eigene zurückziehen",
                    pr.changeset.author.id
                ),
            )
            .hint("Fremde Vorschläge verwirft ein Mensch mit proposal.reject."));
        }
        if pr.state != "pending" && pr.state != "awaiting_confirmation" {
            return Err(CommandError::new(
                ErrorCode::E_PROPOSAL_CLOSED,
                format!("Vorschlag {sid} ist {}", pr.state),
            )
            .field("/proposal"));
        }
        let (_, at) = self.now();
        let by = self.principal.author.id.clone();
        self.actor
            .close_proposal(&sid, "withdrawn", &by, &at)
            .map_err(core_err)?;
        let head = self.actor.head();
        Ok(json!({
            "ok": true, "command": "proposal.withdraw", "command_version": 1,
            "revision": {"variant": "main", "base": head, "after": null},
            "proposal": {"id": sid, "status": "withdrawn"},
            "result": {"proposal": sid, "status": "withdrawn"},
            "warnings": [], "notes": [], "next": [], "untrusted": []
        }))
    }

    /// `proposal.check`: Ops des Vorschlags auf den aktuellen Stand anwenden (nur im Speicher),
    /// Kern-Auffälligkeiten bestimmen und die Fachprüfung (Leser `proposal.check`, z. B. aus
    /// `stk-place`) auf dem Ergebnis laufen lassen.
    fn proposal_check(&mut self, input: &Value) -> Result<Value, CommandError> {
        let sid = input["proposal"].as_str().unwrap_or_default().to_string();
        let p = self.proposal_row(&sid, "/proposal")?;
        let snap = self.actor.snapshot();
        let mut anomalies: Vec<Value> = Vec::new();
        let anomaly = |kind: &str, risk: &str, refs: Vec<String>, message: String| json!({"kind": kind, "risk": risk, "refs": refs, "message": message});
        if p.state != "pending" && p.state != "awaiting_confirmation" {
            return Err(CommandError::new(
                ErrorCode::E_PROPOSAL_CLOSED,
                format!("Vorschlag {sid} ist {}", p.state),
            )
            .field("/proposal"));
        }
        let ops = &p.changeset.ops;
        if p.changeset.base_revision != snap.rev {
            anomalies.push(anomaly(
                "stale_base",
                "low",
                vec![],
                format!(
                    "Vorschlag auf Stand {}, aktuell ist Stand {}; geprüft gegen den aktuellen Stand",
                    p.changeset.base_revision, snap.rev
                ),
            ));
        }
        if let Err(e) = read_only_guard(&snap.state, ops) {
            anomalies.push(anomaly(
                "read_only_reference",
                "high",
                vec![],
                e.message.clone(),
            ));
        }
        let label = |st: &State, id: &EntityId| {
            st.entity(id)
                .and_then(|e| e.short_id)
                .map_or_else(|| id.0.to_string(), |s| s.to_string())
        };
        let created: BTreeSet<EntityId> = ops
            .iter()
            .filter_map(|o| match o {
                Op::Create { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        for o in ops {
            if let Op::Delete { id, .. } = o
                && !created.contains(id)
            {
                anomalies.push(anomaly(
                    "deletion",
                    "medium",
                    vec![label(&snap.state, id)],
                    format!("Löscht bestehende Entität {}", label(&snap.state, id)),
                ));
            }
        }
        let applied = match crate::ops::apply(&snap.state, ops) {
            Ok(a) => Some(a),
            Err(e) => {
                anomalies.push(anomaly(
                    "conflict",
                    "high",
                    vec![],
                    format!("Vorschlag lässt sich auf den aktuellen Stand nicht anwenden: {e}"),
                ));
                None
            }
        };
        let mut checked = json!([]);
        if let Some(a) = applied
            && let Some(reader) = self.readers.get("proposal.check").cloned()
        {
            let touched: BTreeSet<String> = a
                .touched
                .iter()
                .filter(|(id, _)| a.state.entity(id).is_some())
                .map(|(id, _)| id.0.to_string())
                .collect();
            let post = Snapshot {
                rev: snap.rev,
                state: std::sync::Arc::new(a.state),
            };
            let actor = &self.actor;
            let blobs = |h: &Hash| actor.blob(h).ok().flatten();
            let r = reader.read(
                json!({"proposal": sid, "touched": touched}),
                &post,
                &blobs,
                &self.services,
            )?;
            if let Some(x) = r["anomalies"].as_array() {
                anomalies.extend(x.iter().cloned());
            }
            checked = r["checks"].clone();
        }
        let rank = |v: &Value| match v["risk"].as_str() {
            Some("high") => 0,
            Some("medium") => 1,
            _ => 2,
        };
        anomalies.sort_by(|a, b| {
            (rank(a), a["kind"].to_string(), a["refs"].to_string()).cmp(&(
                rank(b),
                b["kind"].to_string(),
                b["refs"].to_string(),
            ))
        });
        let max = anomalies.first().map_or("none", |a| match rank(a) {
            0 => "high",
            1 => "medium",
            _ => "low",
        });
        Ok(json!({
            "proposal": sid,
            "base_revision": p.changeset.base_revision,
            "checked_against": snap.rev,
            "ops": ops.len(),
            "checks": checked,
            "risk": max,
            "anomalies": anomalies,
        }))
    }

    fn proposal_reject(&mut self, input: &Value) -> Result<Value, CommandError> {
        let sid = input["proposal"].as_str().unwrap_or_default().to_string();
        let reason = input["reason"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        if reason.is_empty() {
            return Err(CommandError::validation(
                "/reason",
                "Begründung fehlt; sie landet im Audit",
            ));
        }
        if self.principal.author.kind == AuthorKind::Agent {
            return Err(CommandError::new(
                ErrorCode::E_PERMISSION,
                format!("Vorschlag {sid} verwirft ein Mensch in der UI (X18)"),
            )
            .hint("Eigene Vorschläge zieht ein Agent mit proposal.withdraw zurück.")
            .suggest("proposal.withdraw", json!({"proposal": sid})));
        }
        let pr = self
            .actor
            .proposal(&sid)
            .map_err(core_err)?
            .ok_or_else(|| {
                CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("Vorschlag {sid} gibt es nicht"),
                )
                .field("/proposal")
            })?;
        if pr.state != "pending" && pr.state != "awaiting_confirmation" {
            return Err(CommandError::new(
                ErrorCode::E_PROPOSAL_CLOSED,
                format!("Vorschlag {sid} ist {}", pr.state),
            )
            .field("/proposal"));
        }
        let (_, at) = self.now();
        let by = self.principal.author.id.clone();
        self.actor
            .close_proposal_with(&sid, "rejected", &by, &at, Some(&reason))
            .map_err(core_err)?;
        let head = self.actor.head();
        Ok(json!({
            "ok": true, "command": "proposal.reject", "command_version": 1,
            "revision": {"variant": "main", "base": head, "after": null},
            "proposal": {"id": sid, "status": "rejected"},
            "result": {"proposal": sid, "status": "rejected", "author": pr.changeset.author.id, "reason": reason},
            "warnings": [], "notes": [], "next": [], "untrusted": []
        }))
    }

    /// Bestätigungsanfrage `BS-…` für einen Befehl mit den gebundenen Parametern ausstellen
    /// (C §1.8). Die Anfrage gilt Z41 (24 h).
    fn request_confirmation(
        &mut self,
        command: &str,
        own: &Value,
        reasons: &[&str],
    ) -> Result<String, CommandError> {
        let sid = self.actor.next_short_id("BS", true).map_err(core_err)?;
        let (ms, at) = self.now();
        let params_hash = Hash::of(&json!({"command": command, "input": own})).to_hex();
        let c = crate::actor::Confirmation {
            short_id: sid.to_string(),
            target: command.to_string(),
            data: json!({
                "kind": "export", "command": command, "input": own, "params_hash": params_hash,
                "reasons": reasons, "expires_ms": ms + CONFIRMATION_MS, "expires_at": rfc3339(ms + CONFIRMATION_MS),
            }),
            author: self.principal.author.id.clone(),
            created_at: at,
            status: "pending".into(),
        };
        let id = self.ids.next_id();
        let session = self.session_id.clone();
        self.actor
            .store_confirmation(id, &c, Some(&session))
            .map_err(core_err)?;
        self.last_confirmation = Some((
            c.short_id.clone(),
            reasons.iter().map(|r| (*r).to_string()).collect(),
        ));
        Ok(c.short_id)
    }

    fn confirmation_row(&self, sid: &str) -> Result<crate::actor::Confirmation, CommandError> {
        self.actor
            .confirmation(sid)
            .map_err(core_err)?
            .ok_or_else(|| {
                CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("Bestätigungsanfrage {sid} gibt es nicht"),
                )
                .field("/confirmation")
                .suggest("confirmation.list", json!({}))
            })
    }

    /// Status mit Ablauf (Z41): offene Anfragen nach Fristende gelten als `expired`.
    fn effective_status(c: &crate::actor::Confirmation, now: u64) -> String {
        if c.status == "pending" && c.data["expires_ms"].as_u64().is_some_and(|e| now > e) {
            "expired".into()
        } else {
            c.status.clone()
        }
    }

    fn confirmation_json(c: &crate::actor::Confirmation, now: u64) -> Value {
        json!({
            "confirmation": c.short_id,
            "kind": c.data["kind"],
            "command": c.target,
            "status": Self::effective_status(c, now),
            "reasons": c.data["reasons"],
            "input": c.data["input"],
            "requested_by": c.author,
            "created_at": c.created_at,
            "expires_at": c.data["expires_at"],
            "decided_by": c.data.get("decided_by").cloned().unwrap_or(Value::Null),
            "comment": c.data.get("comment").cloned().unwrap_or(Value::Null),
            "export": c.data.get("export").cloned().unwrap_or(Value::Null),
        })
    }

    /// Stufe, Modus, Policy und die Bestätigungsregeln, wie die Sitzung sie anwendet (Z14, K07).
    fn permission_describe(&self) -> Value {
        let agent = self.principal.author.kind == AuthorKind::Agent;
        let rank = rank(&self.principal.level);
        let vorschlagen = self.principal.mode == Mode::Vorschlagen;
        let policy = self.approver.as_ref().map(|a| {
            json!({
                "policy_id": a.policy_id,
                "valid_until": a.valid_until,
                "confirms": a.confirm.reasons,
                "only_entity_kinds": a.confirm.only_entity_kinds,
                "max_deletions": a.confirm.max_deletions,
            })
        });
        let covered = |r: &str| {
            self.approver
                .as_ref()
                .is_some_and(|a| a.confirm.reasons.iter().any(|x| x == r))
        };
        let rule = |reason: &str, text: &str, applies: bool| json!({"reason": reason, "rule": text, "applies": applies, "policy_confirms": applies && covered(reason)});
        json!({
            "principal": self.principal.author.id,
            "kind": if agent { "agent" } else { "human" },
            "level": self.principal.level,
            "allowed_levels": LEVELS[..=rank],
            "mode": if vorschlagen { "vorschlagen" } else { "ausfuehren" },
            "writes": "proposal",
            "apply_needs_confirmation": agent && vorschlagen,
            "profile": self.profiles,
            "approver_policy": policy,
            "confirmation_rules": [
                rule("accept_in_mode_vorschlagen", "Ein Agent im Modus vorschlagen übernimmt einen Vorschlag nur mit Bestätigung durch einen Menschen.", agent && vorschlagen),
                rule("deletions_over_20", "Übernahmen eines Agenten mit mehr als 20 Löschungen brauchen eine Bestätigung.", agent),
                rule("file_export", "Befehle mit Seiteneffekt Datei (z. B. ifc.export) brauchen für Agenten eine Bestätigungsanfrage BS-….", agent),
            ],
            "decides_confirmations": !agent,
            "tainted": false,
        })
    }

    /// Hash-Kette des Audits prüfen. Ein Bruch ist ein Befund, kein Fehler des Befehls.
    fn audit_verify(&self) -> Result<Value, CommandError> {
        let store = self.actor.store();
        let total: i64 = store
            .sql()
            .query_row("SELECT count(*) FROM audit", [], |r| r.get(0))
            .map_err(|e| {
                CommandError::new(ErrorCode::E_INTERNAL, format!("Audit nicht lesbar: {e}"))
            })?;
        match store.verify_audit() {
            Ok(n) => Ok(json!({"intact": true, "entries": n, "checked": n, "broken_at": null})),
            Err(stk_store::StoreError::AuditBroken(seq)) => Ok(json!({
                "intact": false,
                "entries": total,
                "checked": seq - 1,
                "broken_at": seq,
                "hint": format!("Eintrag {seq} passt nicht zur Kette: Das Audit wurde ausserhalb von Struktura verändert. Projektdatei aus einer Sicherung prüfen."),
            })),
            Err(e) => Err(CommandError::new(
                ErrorCode::E_INTERNAL,
                format!("Audit nicht prüfbar: {e}"),
            )),
        }
    }

    fn confirmation_list(&mut self, input: &Value) -> Result<Value, CommandError> {
        let (now, _) = self.now();
        let want = input
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("pending");
        let items: Vec<Value> = self
            .actor
            .confirmations()
            .map_err(core_err)?
            .iter()
            .filter(|c| want == "all" || Self::effective_status(c, now) == want)
            .map(|c| Self::confirmation_json(c, now))
            .collect();
        Ok(json!({"status": want, "count": items.len(), "items": items}))
    }

    /// Nur Mensch (X18); headless entscheidet die Policy schon bei der Anfrage (K07).
    fn human_only(&self, command: &str) -> Result<(), CommandError> {
        if self.principal.author.kind == AuthorKind::Agent {
            return Err(CommandError::new(
                ErrorCode::E_UI_ONLY,
                format!("{command} entscheidet ein Mensch in Struktura"),
            )
            .hint("Status mit confirmation_status abfragen und warten."));
        }
        Ok(())
    }

    /// Offene, nicht abgelaufene Anfrage zum Entscheiden laden.
    fn open_confirmation(&mut self, sid: &str) -> Result<crate::actor::Confirmation, CommandError> {
        let mut c = self.confirmation_row(sid)?;
        let (now, _) = self.now();
        match Self::effective_status(&c, now).as_str() {
            "pending" => Ok(c),
            "expired" => {
                let (_, at) = self.now();
                c.status = "expired".into();
                self.actor
                    .decide_confirmation(&c, "system", &at, "confirmation.expire")
                    .map_err(core_err)?;
                Err(CommandError::new(
                    ErrorCode::E_CONFIRMATION_EXPIRED,
                    format!("Bestätigungsanfrage {sid} ist abgelaufen (Z41: 24 h)"),
                )
                .field("/confirmation")
                .hint("Der Agent stellt den Befehl neu; das erzeugt eine neue Anfrage."))
            }
            other => Err(CommandError::validation(
                "/confirmation",
                &format!("Bestätigungsanfrage {sid} ist schon {other}"),
            )),
        }
    }

    fn confirmation_grant(&mut self, input: &Value) -> Result<Value, CommandError> {
        self.human_only("confirmation.grant")?;
        let sid = input["confirmation"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let mut c = self.open_confirmation(&sid)?;
        // Bindung an die Parameter (C §1.8): gespeicherte Eingabe muss zum Hash passen.
        let params = c.data["input"].clone();
        let hash = Hash::of(&json!({"command": c.target, "input": params})).to_hex();
        if c.data["params_hash"].as_str() != Some(hash.as_str()) {
            return Err(CommandError::internal(&format!(
                "Bestätigungsanfrage {sid}: Parameter passen nicht zum gebundenen Hash"
            )));
        }
        let mut run = params;
        run["apply"] = json!(true);
        let export = match self.call_inner(&c.target.clone(), run) {
            Ok(env) => {
                json!({"state": "done", "result": env["result"].get("applied").cloned().unwrap_or(Value::Null)})
            }
            Err(e) => {
                json!({"state": "failed", "error": {"code": e.code.code(), "message": e.message}})
            }
        };
        let (_, at) = self.now();
        let by = self.principal.author.id.clone();
        c.status = "granted".into();
        c.data["decided_by"] = json!(by);
        c.data["decided_at"] = json!(at);
        c.data["comment"] = input.get("comment").cloned().unwrap_or(Value::Null);
        c.data["export"] = export;
        self.actor
            .decide_confirmation(&c, &by, &at, "confirmation.grant")
            .map_err(core_err)?;
        let head = self.actor.head();
        Ok(json!({
            "ok": true, "command": "confirmation.grant", "command_version": 1,
            "revision": {"variant": "main", "base": head, "after": null},
            "result": Self::confirmation_json(&c, 0),
            "warnings": [], "notes": [], "next": [], "untrusted": []
        }))
    }

    fn confirmation_deny(&mut self, input: &Value) -> Result<Value, CommandError> {
        self.human_only("confirmation.deny")?;
        let sid = input["confirmation"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let comment = input["comment"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        if comment.is_empty() {
            return Err(CommandError::validation(
                "/comment",
                "Begründung fehlt; der Agent braucht sie, um weiterzukommen",
            ));
        }
        let mut c = self.open_confirmation(&sid)?;
        let (_, at) = self.now();
        let by = self.principal.author.id.clone();
        c.status = "denied".into();
        c.data["decided_by"] = json!(by);
        c.data["decided_at"] = json!(at);
        c.data["comment"] = json!(comment);
        self.actor
            .decide_confirmation(&c, &by, &at, "confirmation.deny")
            .map_err(core_err)?;
        let head = self.actor.head();
        Ok(json!({
            "ok": true, "command": "confirmation.deny", "command_version": 1,
            "revision": {"variant": "main", "base": head, "after": null},
            "result": Self::confirmation_json(&c, 0),
            "warnings": [], "notes": [], "next": [], "untrusted": []
        }))
    }

    fn history_undo(&mut self, input: &Value) -> Result<Value, CommandError> {
        let target = match input.get("changeset").and_then(Value::as_str) {
            Some(s) => Some(
                uuid::Uuid::parse_str(s)
                    .map(EntityId)
                    .map_err(|e| CommandError::validation("/changeset", &e.to_string()))?,
            ),
            None if self.principal.author.kind == AuthorKind::Agent => {
                return Err(CommandError::validation(
                    "/changeset",
                    "Agenten nennen das eigene Changeset ausdrücklich (A05)",
                )
                .hint("Die ID steht in der Antwort von proposal_accept unter result.undo."));
            }
            None => None,
        };
        let (_, at) = self.now();
        let new_id = self.ids.next_id();
        let author = self.principal.author.clone();
        let rev = self
            .actor
            .undo(&author, target, new_id, &at)
            .map_err(core_err)?;
        Ok(json!({
            "ok": true, "command": "history.undo", "command_version": 1,
            "revision": {"variant": "main", "base": rev - 1, "after": rev},
            "result": {"changeset": new_id.0.to_string(), "revision_after": rev},
            "warnings": [], "notes": [], "next": [], "untrusted": []
        }))
    }
}

fn op_entity(o: &Op) -> Option<EntityId> {
    match o {
        Op::Create { id, .. }
        | Op::Delete { id, .. }
        | Op::Set { id, .. }
        | Op::Add { id, .. }
        | Op::Remove { id, .. } => Some(*id),
        Op::Relate { from, .. } => Some(*from),
        Op::Unrelate { .. } => None,
    }
}

/// Diff-Zusammenfassung (C §1.5): Zählung plus ein Satz.
fn diff_of(ops: &[Op], after: &State, before: &State) -> Value {
    let created: Vec<&Op> = ops
        .iter()
        .filter(|o| matches!(o, Op::Create { .. }))
        .collect();
    let deleted = ops
        .iter()
        .filter(|o| matches!(o, Op::Delete { .. }))
        .count();
    let mut modified: Vec<EntityId> = ops
        .iter()
        .filter_map(|o| match o {
            Op::Set { id, .. } | Op::Add { id, .. } | Op::Remove { id, .. } => Some(*id),
            _ => None,
        })
        .filter(|id| before.entities.contains_key(id) && after.entities.contains_key(id))
        .collect();
    modified.sort();
    modified.dedup();
    let mut parts = Vec::new();
    let mut by_cat: BTreeMap<&str, usize> = BTreeMap::new();
    for o in &created {
        if let Op::Create { category, .. } = o {
            *by_cat.entry(category.as_str()).or_default() += 1;
        }
    }
    for (c, n) in by_cat {
        parts.push(format!("+{n} {c}"));
    }
    if !modified.is_empty() {
        parts.push(format!("{} geändert", modified.len()));
    }
    if deleted > 0 {
        parts.push(format!("−{deleted} gelöscht"));
    }
    json!({"created": created.len(), "modified": modified.len(), "deleted": deleted, "summary": parts.join(", ")})
}
