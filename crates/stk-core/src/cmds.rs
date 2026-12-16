//! Schreibende Befehle des Kerns (Paket 9). Sie rechnen Ops auf einem Stand (B-4.10 Schritt 5);
//! gespeichert und übernommen wird ausschliesslich über die [`crate::session::Session`].
//! Eingabefelder: Entwurf in `docs/tasks/09`, freigegeben vom Auftraggeber am 14.12.2026.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, command};
use stk_foundation::units;
use stk_model::{Component, Entity, EntityId, ShortId, State};

use crate::ops::{ApplyError, Op, apply, merge_patch, target_hash};

/// Was ein Befehl zum Planen braucht: Stand, neue IDs und Kurz-IDs.
pub struct PlanCtx<'a> {
    pub state: &'a State,
    pub new_id: &'a mut dyn FnMut() -> EntityId,
    pub new_short: &'a mut dyn FnMut(&str) -> Result<ShortId, CommandError>,
    /// Blobs der Referenzschicht (Meshes), nur für Planer mit
    /// [`crate::jobs::ExternalPlanner::wants_blobs`]; sonst immer `None`.
    pub blobs: &'a dyn Fn(&stk_model::Hash) -> Option<Vec<u8>>,
}

impl std::fmt::Debug for PlanCtx<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlanCtx")
            .field("entities", &self.state.entities.len())
            .finish()
    }
}

/// Ergebnis des Planens.
#[derive(Debug, Clone, Default)]
pub struct Planned {
    pub ops: Vec<Op>,
    pub result: Value,
    /// Inhaltsadressierte Blobs (Meshes, Psets der Referenzschicht, A20), die mit dem Vorschlag
    /// in die Tabelle `blob` gehen. Sie sind kein Teil des Zustands-Hashes.
    pub blobs: Vec<Blob>,
    /// JSON-Pointer (relativ zu `result`) auf Texte aus Fremddateien (K09).
    pub untrusted: Vec<String>,
    /// Warnungen (C §4.1) für die Hülle; blockieren nie.
    pub warnings: Vec<Value>,
    /// Hinweise in Worten für die Hülle (z. B. Höhenbezug als Kote).
    pub notes: Vec<String>,
    /// Empfohlene nächste Befehle (MCP-Namen).
    pub next: Vec<String>,
}

/// Ein Blob für die Tabelle `blob`: Schlüssel ist der BLAKE3-Hash des Inhalts.
#[derive(Debug, Clone)]
pub struct Blob {
    pub hash: stk_model::Hash,
    pub mime: String,
    pub data: Vec<u8>,
}

impl Blob {
    pub fn new(mime: &str, data: Vec<u8>) -> Self {
        Blob {
            hash: stk_model::Hash::of_bytes(&data),
            mime: mime.into(),
            data,
        }
    }
}

/// Ein schreibender Befehl, der Ops plant.
pub trait Plan: Sized {
    fn plan(self, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError>;
}

fn via_session<T>() -> Result<T, CommandError> {
    Err(CommandError::new(
        ErrorCode::E_INTERNAL,
        "Schreibende Befehle laufen nur über die Sitzung (Session::call)",
    ))
}

/// Länge nach A08: Zahl = mm, String mit Einheit; Ergebnis in m, quantisiert nach A17.
pub fn length(v: &Value, field: &str) -> Result<f64, CommandError> {
    let parsed = units::parse_json(v, "mm").map_err(|e| {
        CommandError::new(ErrorCode::E_UNIT, format!("{field}: {e}"))
            .field(field)
            .hint("Länge, z. B. \"3000 mm\" oder 3000 (= mm)")
    })?;
    match parsed {
        units::Value::Scalar(q) if q.dim == units::Dimension::Length => {
            Ok(units::quantize_length(q.si))
        }
        _ => Err(
            CommandError::new(ErrorCode::E_UNIT, format!("{field}: Länge erwartet"))
                .field(field)
                .hint("z. B. \"3000 mm\""),
        ),
    }
}

/// Löst eine Referenz nach C §1.3 auf: Kurz-ID oder `kategorie:name`.
pub fn resolve(state: &State, r: &str, field: &str) -> Result<EntityId, CommandError> {
    // UUID (A07, C §1.3): jede Entität ist auch über ihre interne ID ansprechbar.
    if r.len() == 36
        && let Ok(id) = serde_json::from_value::<EntityId>(json!(r))
        && state.entity(&id).is_some()
    {
        return Ok(id);
    }
    let found: Vec<&Entity> = if let Some((cat, name)) = r.split_once(':') {
        let name = name.trim_matches('"');
        state
            .entities
            .values()
            .map(AsRef::as_ref)
            .filter(|e| e.category == cat && e.name.as_deref() == Some(name))
            .collect()
    } else {
        state
            .entities
            .values()
            .map(AsRef::as_ref)
            .filter(|e| e.short_id.map(|s| s.to_string()).as_deref() == Some(r))
            .collect()
    };
    match found.as_slice() {
        [e] => Ok(e.id),
        [] => Err(
            CommandError::new(ErrorCode::E_NOT_FOUND, format!("«{r}» gibt es nicht"))
                .field(field)
                .suggest("model.resolve", json!({"ref": r})),
        ),
        _ => Err(CommandError::new(
            ErrorCode::E_AMBIGUOUS_REF,
            format!("«{r}» passt auf {} Entitäten", found.len()),
        )
        .field(field)),
    }
}

fn short(state: &State, id: &EntityId) -> String {
    state
        .entity(id)
        .and_then(|e| e.short_id)
        .map(|s| s.to_string())
        .unwrap_or_else(|| id.0.to_string())
}

// ───────────────────────────── level.create ─────────────────────────────

/// Benannte Höhe eines Geschosses (B-9.3.1).
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NamedHeight {
    pub name: String,
    /// Länge relativ FBOK, z. B. "900 mm".
    pub rel_fbok: Value,
}

/// Geschossstapel (B-9.3.2).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    /// Name des untersten Geschosses, z. B. "EG" oder "UG1".
    pub from: String,
    /// Name des obersten Geschosses, z. B. "4.OG".
    pub to: String,
    /// Geschosshöhen von unten nach oben; die letzte gilt für alle weiteren.
    #[schemars(length(min = 1))]
    pub storey_height: Vec<Value>,
}

/// Geschoss(e) anlegen.
#[command(name = "level.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["architektur"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelCreate {
    /// Kurzname, z. B. "3.OG" (ohne `stack`).
    pub name: Option<String>,
    pub long_name: Option<String>,
    /// Reihenfolge: UG1 = -1, EG = 0, 1.OG = 1. Ohne Angabe aus dem Namen abgeleitet.
    pub order: Option<i32>,
    /// FBOK ab Projektnull (Länge). Entweder `fbok` oder `storey_height`.
    pub fbok: Option<Value>,
    /// Geschosshöhe ab dem Geschoss darunter (verkettet).
    pub storey_height: Option<Value>,
    /// Bodenaufbau (Standard 0 mm): RBOK = FBOK − Bodenaufbau.
    pub floor_build_up: Option<Value>,
    /// Standard-UK abgehängte Decke relativ FBOK.
    pub uk_abh: Option<Value>,
    pub named: Option<Vec<NamedHeight>>,
    /// Mehrere Geschosse auf einmal; das unterste braucht `fbok`.
    pub stack: Option<Stack>,
}

impl Execute for LevelCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Reihenfolge aus dem Schweizer Geschossnamen: UGn → −n, EG → 0, n.OG → n, DG → 99.
pub fn order_from_name(name: &str) -> Option<i32> {
    let n = name.trim();
    if n.eq_ignore_ascii_case("EG") {
        return Some(0);
    }
    if let Some(x) = n.strip_prefix("UG") {
        return x.trim().parse::<i32>().ok().or(Some(1)).map(|v| -v);
    }
    if let Some(x) = n.strip_suffix(".OG") {
        return x.trim().parse().ok();
    }
    None
}

fn name_for_order(o: i32) -> String {
    match o {
        0 => "EG".into(),
        o if o < 0 => format!("UG{}", -o),
        o => format!("{o}.OG"),
    }
}

impl Plan for LevelCreate {
    fn plan(self, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError> {
        let build_up = match &self.floor_build_up {
            Some(v) => length(v, "/floor_build_up")?,
            None => 0.0,
        };
        let uk_abh = self
            .uk_abh
            .as_ref()
            .map(|v| length(v, "/uk_abh"))
            .transpose()?;
        let named: Vec<Value> = self
            .named
            .iter()
            .flatten()
            .enumerate()
            .map(|(i, n)| Ok(json!({"name": n.name, "rel_fbok": length(&n.rel_fbok, &format!("/named/{i}/rel_fbok"))?})))
            .collect::<Result<_, CommandError>>()?;

        // (Name, Reihenfolge, Höhenquelle)
        let mut levels: Vec<(String, i32, Value)> = Vec::new();
        if let Some(st) = &self.stack {
            if self.name.is_some() || self.storey_height.is_some() {
                return Err(CommandError::validation(
                    "/stack",
                    "`stack` nicht zusammen mit `name` oder `storey_height`",
                ));
            }
            let fbok = self.fbok.as_ref().ok_or_else(|| {
                CommandError::validation("/fbok", "`stack` braucht `fbok` des untersten Geschosses")
                    .hint("z. B. \"fbok\": \"0 mm\"")
            })?;
            let (Some(a), Some(b)) = (order_from_name(&st.from), order_from_name(&st.to)) else {
                return Err(
                    CommandError::validation("/stack", "Geschossnamen nicht lesbar")
                        .hint("Schreibweise UG1, EG, 1.OG …"),
                );
            };
            if b < a {
                return Err(CommandError::validation(
                    "/stack/to",
                    "`to` liegt unter `from`",
                ));
            }
            for (i, o) in (a..=b).enumerate() {
                let src = if i == 0 {
                    json!({"fix": {"fbok": length(fbok, "/fbok")?}})
                } else {
                    let h = st
                        .storey_height
                        .get(i - 1)
                        .or(st.storey_height.last())
                        .ok_or_else(|| CommandError::validation("/stack/storey_height", "leer"))?;
                    json!({"chained": {"storey_height": length(h, &format!("/stack/storey_height/{}", i - 1))?}})
                };
                levels.push((name_for_order(o), o, src));
            }
        } else {
            let name = self.name.clone().ok_or_else(|| {
                CommandError::validation("/name", "`name` fehlt").hint("z. B. \"name\": \"3.OG\"")
            })?;
            let order = self
                .order
                .or_else(|| order_from_name(&name))
                .ok_or_else(|| {
                    CommandError::validation("/order", "Reihenfolge nicht aus dem Namen ableitbar")
                        .hint("`order` angeben, z. B. 3")
                })?;
            let src = match (&self.fbok, &self.storey_height) {
                (Some(f), None) => json!({"fix": {"fbok": length(f, "/fbok")?}}),
                (None, Some(h)) => {
                    json!({"chained": {"storey_height": length(h, "/storey_height")?}})
                }
                _ => {
                    return Err(CommandError::validation("", "genau eines von `fbok` oder `storey_height` angeben")
                        .hint("FBOK ab Projektnull (fix) oder Geschosshöhe ab dem Geschoss darunter (verkettet)"));
                }
            };
            levels.push((name, order, src));
        }

        let existing: Vec<(&str, i32)> = ctx
            .state
            .entities
            .values()
            .filter(|e| e.category == "level")
            .map(|e| {
                (
                    e.name.as_deref().unwrap_or(""),
                    e.components
                        .get("level")
                        .and_then(|c| c.data["order"].as_i64())
                        .unwrap_or(i64::MIN) as i32,
                )
            })
            .collect();
        let mut ops = Vec::new();
        let mut created = Vec::new();
        for (name, order, src) in levels {
            if existing.iter().any(|(n, o)| *n == name || *o == order) {
                return Err(CommandError::validation(
                    "/name",
                    &format!("Geschoss «{name}» oder Reihenfolge {order} gibt es schon"),
                )
                .suggest("level.list", json!({})));
            }
            let below = existing
                .iter()
                .map(|e| e.1)
                .chain(created.iter().map(|c: &(String, i32)| c.1))
                .any(|o| o < order);
            if src.get("chained").is_some() && !below {
                return Err(CommandError::validation(
                    "/storey_height",
                    &format!("«{name}»: verkettete Höhe braucht ein Geschoss darunter"),
                )
                .hint("`fbok` angeben oder das Geschoss darunter zuerst anlegen"));
            }
            let mut data = json!({"name": name, "order": order, "elevation": src, "floor_build_up": build_up, "named": named});
            if let Some(l) = &self.long_name {
                data["long_name"] = json!(l);
            }
            if let Some(u) = uk_abh {
                data["uk_abh"] = json!(u);
            }
            let mut components = BTreeMap::new();
            components.insert("level".to_string(), Component::new(1, data));
            let sid = (ctx.new_short)("GE")?;
            ops.push(Op::Create {
                id: (ctx.new_id)(),
                short_id: Some(sid),
                category: "level".into(),
                name: Some(name.clone()),
                components,
                ref_model: None,
            });
            created.push((sid.to_string(), order));
        }
        let ids: Vec<&String> = created.iter().map(|c| &c.0).collect();
        Ok(Planned {
            ops,
            result: json!({"levels": ids}),
            blobs: vec![],
            untrusted: vec![],
            ..Default::default()
        })
    }
}

// ───────────────────────────── entity.set ─────────────────────────────

/// Felder/Komponentenwerte ändern.
#[command(name = "entity.set", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntitySet {
    /// Kurz-IDs oder `kategorie:name`.
    #[schemars(length(min = 1, max = 500))]
    pub refs: Vec<String>,
    /// Je Komponente ein JSON Merge Patch (RFC 7396); `null` entfernt ein Feld.
    pub set: Option<BTreeMap<String, Value>>,
    /// Neuer Name (nur für Entitäten mit Namen).
    pub name: Option<String>,
}

impl Execute for EntitySet {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

impl Plan for EntitySet {
    fn plan(self, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError> {
        if self.set.as_ref().is_none_or(BTreeMap::is_empty) && self.name.is_none() {
            return Err(CommandError::validation("/set", "nichts zu ändern")
                .hint("`set` oder `name` angeben"));
        }
        let mut ops = Vec::new();
        let mut state = ctx.state.clone();
        for (i, r) in self.refs.iter().enumerate() {
            let id = resolve(&state, r, &format!("/refs/{i}"))?;
            let mut step = Vec::new();
            if let Some(name) = &self.name {
                let pre =
                    target_hash(&state, &id, "").unwrap_or_else(|| stk_model::Hash::of(&json!({})));
                let patch = json!({"name": name});
                let post = stk_model::Hash::of(&merge_patch(
                    &crate::ops::name_value(&state.entity(&id).and_then(|e| e.name.clone())),
                    &patch,
                ));
                step.push(Op::Set {
                    id,
                    key: String::new(),
                    patch,
                    pre,
                    post,
                });
            }
            for (key, patch) in self.set.iter().flatten() {
                if key.is_empty() || key.starts_with("rel:") {
                    return Err(CommandError::validation(
                        &format!("/set/{key}"),
                        "ungültiger Komponentenschlüssel",
                    ));
                }
                let e = state
                    .entity(&id)
                    .ok_or_else(|| CommandError::internal("Entität verschwunden"))?;
                match e.components.get(key) {
                    Some(c) => {
                        let post = Component::new(c.v, merge_patch(&c.data, patch)).hash(key);
                        step.push(Op::Set {
                            id,
                            key: key.clone(),
                            patch: patch.clone(),
                            pre: c.hash(key),
                            post,
                        });
                    }
                    None => step.push(Op::Add {
                        id,
                        key: key.clone(),
                        v: 1,
                        data: merge_patch(&json!({}), patch),
                    }),
                }
            }
            state = apply(&state, &step)
                .map_err(|e| apply_error(&state, &e))?
                .state;
            ops.extend(step);
        }
        let refs: Vec<String> = self.refs.clone();
        Ok(Planned {
            ops,
            result: json!({"modified": refs}),
            blobs: vec![],
            untrusted: vec![],
            ..Default::default()
        })
    }
}

// ───────────────────────────── entity.delete ─────────────────────────────

/// Entitäten löschen.
#[command(name = "entity.delete", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntityDelete {
    #[schemars(length(min = 1, max = 500))]
    pub refs: Vec<String>,
    /// Nur für Geschosse: `"move_to:GE-…"` hängt enthaltene Elemente um.
    #[schemars(regex(pattern = r"^move_to:"))]
    pub policy: Option<String>,
}

impl Execute for EntityDelete {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

impl Plan for EntityDelete {
    fn plan(self, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError> {
        let mut state = ctx.state.clone();
        let mut ops = Vec::new();
        let mut dependents: Vec<String> = Vec::new();
        let target = match &self.policy {
            Some(p) => Some(resolve(
                &state,
                p.trim_start_matches("move_to:"),
                "/policy",
            )?),
            None => None,
        };
        let ids: Vec<EntityId> = self
            .refs
            .iter()
            .enumerate()
            .map(|(i, r)| resolve(&state, r, &format!("/refs/{i}")))
            .collect::<Result<_, _>>()?;
        for id in &ids {
            let is_level = state.entity(id).is_some_and(|e| e.category == "level");
            let contained: Vec<_> = state
                .incoming(id)
                .filter(|r| r.rtype == "contained_in")
                .cloned()
                .collect();
            if is_level && !contained.is_empty() && target.is_none() {
                return Err(CommandError::validation(
                    "/policy",
                    &format!(
                        "Geschoss {} enthält {} Elemente",
                        short(&state, id),
                        contained.len()
                    ),
                )
                .hint("nur leere Geschosse löschen oder `policy: \"move_to:GE-…\"` angeben"));
            }
            let mut step: Vec<Op> = state
                .relations
                .values()
                .filter(|r| r.from == *id || r.to == *id)
                .map(|r| {
                    if r.to == *id && r.rtype != "contained_in" {
                        dependents.push(short(&state, &r.from));
                    }
                    Op::Unrelate {
                        rel_id: r.id,
                        pre: r.hash(),
                    }
                })
                .collect();
            if let Some(t) = target {
                for r in &contained {
                    step.push(Op::Relate {
                        rel_id: (ctx.new_id)(),
                        rtype: "contained_in".into(),
                        from: r.from,
                        from_part: r.from_part.clone(),
                        to: t,
                        to_part: None,
                        attrs: r.attrs.clone(),
                    });
                }
            }
            let after = apply(&state, &step)
                .map_err(|e| apply_error(&state, &e))?
                .state;
            let e = after
                .entity(id)
                .ok_or_else(|| CommandError::internal("Entität verschwunden"))?;
            step.push(Op::Delete {
                id: *id,
                pre: e.hash(),
                pre_in: after.incoming_hash(id),
            });
            state = apply(&state, &step)
                .map_err(|e| apply_error(&state, &e))?
                .state;
            ops.extend(step);
        }
        dependents.sort();
        dependents.dedup();
        Ok(Planned {
            ops,
            result: json!({"deleted": self.refs, "dependents": dependents}),
            blobs: vec![],
            untrusted: vec![],
            ..Default::default()
        })
    }
}

// ───────────────────────── proposal.accept / withdraw, history.undo ─────────────────────────

/// Vorschlag ganz übernehmen (C §6.5).
#[command(name = "proposal.accept", level = "uebernehmen", side_effect = "Modell", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalAccept {
    #[schemars(regex(pattern = r"^VS-[0-9]{4,}$"))]
    pub proposal: String,
    /// Prüfer nach 3.48a; in Paket 9 nur `topology` ohne Wirkung (Prüfer folgen).
    pub run_checks: Option<Vec<String>>,
}

/// Eigenen offenen Vorschlag zurückziehen.
#[command(name = "proposal.withdraw", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalWithdraw {
    #[schemars(regex(pattern = r"^VS-[0-9]{4,}$"))]
    pub proposal: String,
}

/// Vorschlag gegen den aktuellen Stand prüfen, ohne zu übernehmen; liefert `anomalies[]` mit
/// Risiko (A06). Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt.
#[command(name = "proposal.check", level = "lesen", side_effect = "keiner", job = true, milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalCheck {
    #[schemars(regex(pattern = r"^VS-[0-9]{4,}$"))]
    pub proposal: String,
}

impl Execute for ProposalCheck {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Offenen Vorschlag verwerfen (Geste des Menschen, X18); Begründung Pflicht (C §1.4).
#[command(name = "proposal.reject", level = "uebernehmen", side_effect = "Vorschlag", milestone = "I1", profiles = [], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalReject {
    #[schemars(regex(pattern = r"^VS-[0-9]{4,}$"))]
    pub proposal: String,
    /// Begründung; landet im Audit.
    #[schemars(length(min = 1, max = 500))]
    pub reason: String,
}

/// Offene bzw. alle Bestätigungsanfragen `BS-…` (Posteingang der UI).
#[command(name = "confirmation.list", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = [], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmationList {
    /// Filter; ohne Angabe nur offene (`pending`).
    pub status: Option<ConfirmationState>,
}

/// Zustand einer Bestätigungsanfrage.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConfirmationState {
    Pending,
    Granted,
    Denied,
    Expired,
    All,
}

/// Status einer Bestätigungsanfrage mit Export-Handle.
#[command(name = "confirmation.status", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmationStatus {
    #[schemars(regex(pattern = r"^BS-[0-9]{4,}$"))]
    pub confirmation: String,
    /// Long-Poll in Sekunden (≤ 30); der Kern antwortet sofort (deterministisch, ohne Warten).
    #[schemars(range(min = 0, max = 30))]
    pub wait_s: Option<u32>,
}

/// Bestätigungsanfrage bestätigen; nur Mensch (bzw. signierte Policy headless).
#[command(name = "confirmation.grant", level = "uebernehmen", side_effect = "wie Ziel", milestone = "I1", profiles = [], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmationGrant {
    #[schemars(regex(pattern = r"^BS-[0-9]{4,}$"))]
    pub confirmation: String,
    #[schemars(length(max = 500))]
    pub comment: Option<String>,
}

/// Eigene Stufe, Modus, Policy und Bestätigungsregeln der Sitzung.
#[command(name = "permission.describe", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = [], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PermissionDescribe {}

impl Execute for PermissionDescribe {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Hash-Kette des Audits prüfen (K09).
#[command(name = "audit.verify", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["admin"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditVerify {}

impl Execute for AuditVerify {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Bestätigungsanfrage ablehnen; nur Mensch (bzw. signierte Policy headless).
#[command(name = "confirmation.deny", level = "uebernehmen", side_effect = "Projektdaten", milestone = "I1", profiles = [], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmationDeny {
    #[schemars(regex(pattern = r"^BS-[0-9]{4,}$"))]
    pub confirmation: String,
    /// Begründung für den Agenten; landet im Audit.
    #[schemars(length(min = 1, max = 500))]
    pub comment: String,
}

impl Execute for ConfirmationList {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
impl Execute for ConfirmationStatus {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
impl Execute for ConfirmationGrant {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
impl Execute for ConfirmationDeny {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Letztes eigenes übernommenes Changeset rückgängig machen.
#[command(name = "history.undo", level = "uebernehmen", side_effect = "Modell", milestone = "I1", profiles = ["admin"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryUndo {
    /// ID des eigenen Changesets; für Agenten Pflicht (A05).
    pub changeset: Option<String>,
}

impl Execute for ProposalAccept {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
impl Execute for ProposalWithdraw {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
impl Execute for ProposalReject {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
impl Execute for HistoryUndo {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Fehler beim Anwenden eines Plan-Schritts als Befehlsfehler. Schreibschutz der Referenzschicht
/// (A20) bekommt Kurz-ID, Hinweis und Folgeaufruf, damit ein Agent ohne Raten weiterkommt.
pub(crate) fn apply_error(state: &State, e: &ApplyError) -> CommandError {
    match e {
        ApplyError::ReadOnlyReference { id, .. } => read_only_error(state, id),
        _ => CommandError::new(
            ErrorCode::from_code(e.code()).unwrap_or(ErrorCode::E_INTERNAL),
            e.to_string(),
        ),
    }
}

/// `E_READ_ONLY_REFERENCE` für eine Entität der Referenzschicht (A20).
pub(crate) fn read_only_error(state: &State, id: &EntityId) -> CommandError {
    let label = state
        .entity(id)
        .and_then(|e| e.short_id)
        .map(|s| s.to_string())
        .unwrap_or_else(|| id.0.to_string());
    CommandError::new(
        ErrorCode::E_READ_ONLY_REFERENCE,
        format!(
            "{label} gehört zur Referenzschicht (importiertes Fremdmodell) und ist schreibgeschützt"
        ),
    )
    .field("/refs")
    .hint(
        "Die Referenz ändert nur das Quellmodell und ein Reimport. Eigene Angaben in einer \
         eigenen Entität mit Beziehung refers_to ablegen.",
    )
    .suggest("model.get", json!({"refs": [label]}))
}

/// Vorlage für `project.create`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectTemplate {
    /// Leeres Projekt ohne Geschosse.
    Leer,
}

/// Neues Projekt (.stk) anlegen; läuft über den Host (`crate::host`), nicht über die Sitzung.
#[command(name = "project.create", level = "vorschlagen", side_effect = "Datei", milestone = "I1", profiles = ["architektur", "admin"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectCreate {
    /// Zieldatei `.stk`, relativ zum freigegebenen Projektordner.
    #[schemars(length(min = 1, max = 500))]
    pub path: String,
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    #[schemars(length(max = 50))]
    pub number: Option<String>,
    pub template: Option<ProjectTemplate>,
}

impl Execute for ProjectCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Projektdatei öffnen und sperren; läuft über den Host.
#[command(name = "project.open", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["admin"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectOpen {
    #[schemars(length(min = 1, max = 500))]
    pub path: String,
}

impl Execute for ProjectOpen {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}

/// Neue Arbeitssitzung `ses_…` (K09, Z40); läuft über den Host.
#[command(name = "session.open", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = [], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SessionOpen {
    /// Bezeichnung für Audit und `session.info`, z. B. der Gesprächsabschnitt.
    #[schemars(length(max = 100))]
    pub label: Option<String>,
}

impl Execute for SessionOpen {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        via_session()
    }
}
