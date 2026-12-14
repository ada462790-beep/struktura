//! Sitzung: der einzige Weg, auf dem Befehle das Modell ändern (B-4.10). Mensch (CLI/UI) und
//! Agent (MCP) rufen dieselbe Funktion [`Session::call`] auf.
//!
//! Ablauf eines schreibenden Befehls: Schema → Stufe → Idempotenz → Ops planen (auf dem Kopf bzw.
//! über dem offenen Vorschlag) → `dry_run` endet hier → Vorschlag speichern (`VS-…`) → bei
//! `apply: true` übernehmen (Policy Z14, Test-Approver B-12.11).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};
use stk_catalog::{Catalog, CommandError, Context, ErrorCode, register, schema};
use stk_foundation::id::{Clock, EntityId, IdGenerator, ShortId};
use stk_model::{Hash, State};

use crate::actor::{Actor, CoreError};
use crate::approver::ApproverPolicy;
use crate::changeset::{Author, AuthorKind, Changeset, Kind};
use crate::cmds::{self, Plan, PlanCtx, Planned};
use crate::ops::{self, Op};

/// Stufen nach C §1.8, aufsteigend.
pub const LEVELS: [&str; 4] = ["lesen", "vorschlagen", "uebernehmen", "verwalten"];

fn rank(level: &str) -> usize {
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

/// Gültigkeit eines Idempotenz-Schlüssels (Z13): 24 h.
const IDEMPOTENCY_MS: u64 = 24 * 3600 * 1000;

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
        let ids = IdGenerator::new(clock.clone(), seed);
        Session {
            actor,
            clock,
            ids,
            principal,
            approver,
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
        self.call_inner(command, input).map_err(|e| e.envelope())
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
        if entry.side_effect == "keiner" {
            let ctx = Context::new(self.actor.snapshot());
            return stk_catalog::run(entry, &ctx, input).map_err(|env| {
                serde_json::from_value::<Value>(env["error"].clone())
                    .ok()
                    .and_then(|e| {
                        e["code"]
                            .as_str()
                            .and_then(ErrorCode::from_code)
                            .map(|c| (c, e))
                    })
                    .map(|(c, e)| CommandError::new(c, e["message"].as_str().unwrap_or("")))
                    .unwrap_or_else(|| CommandError::internal("Lesebefehl"))
            });
        }
        // Schritt 2: Schema.
        if let Err(v) = schema::validate(&(entry.input_schema)(), &input) {
            let first = v.into_iter().next().unwrap_or(schema::Violation {
                pointer: String::new(),
                message: "ungültig".into(),
            });
            return Err(CommandError::validation(&first.pointer, &first.message)
                .suggest("catalog.describe", json!({"command": entry.name})));
        }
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
            "proposal.accept" => self.proposal_accept(&input)?,
            "proposal.withdraw" => self.proposal_withdraw(&input)?,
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
        // Kurz-IDs: Zähler aus der Datei, lokal weitergezählt; reserviert wird nur beim Speichern.
        let mut next: BTreeMap<String, u32> = BTreeMap::new();
        let mut used: Vec<(String, u32)> = Vec::new();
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
            other => return Err(CommandError::internal(&format!("kein Planer für {other}"))),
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
        let (planned, _) = self.plan(name, own.clone(), &overlay, !dry_run)?;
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
                "result": planned.result, "diff": diff, "warnings": [], "notes": [], "next": [], "untrusted": []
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
            "result": planned.result, "diff": diff, "warnings": [], "notes": [], "next": ["proposal_accept"], "untrusted": []
        });
        if apply {
            let acc = self.accept(&sid)?;
            env["proposal"] = acc["proposal"].clone();
            env["revision"]["after"] = acc["revision"]["after"].clone();
            env["next"] = json!(["history_undo"]);
        }
        Ok(env)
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
