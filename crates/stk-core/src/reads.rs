//! Lesende Befehle auf einem Stand (Paket 10): `model.summary`, `model.query`, `model.get`,
//! `model.resolve`. Sie laufen auf einem Schnappschuss und blockieren keine Schreiber (B-5.3.1).
//! Eingabefelder: Entwurf in `docs/tasks/10`, freigegeben vom Auftraggeber am 14.12.2026.

use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, command};
use stk_model::{Entity, EntityId, State};

use crate::cmds::resolve;

/// Teile einer Referenz nach C §1.3: Basis (Kurz-ID oder `kategorie:name`) und benannte Teile.
/// `EL-0201.port[b]` → (`EL-0201`, `port[b]`); `level:"3.OG"` → (`level:"3.OG"`, –).
pub fn split_ref(r: &str) -> (String, Option<String>) {
    let mut in_quotes = false;
    let mut in_brackets = 0usize;
    for (i, c) in r.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            '[' if !in_quotes => in_brackets += 1,
            ']' if !in_quotes => in_brackets = in_brackets.saturating_sub(1),
            '.' if !in_quotes && in_brackets == 0 => {
                // Ein Punkt in `kategorie:name` ohne Anführungszeichen gehört zum Teil.
                return (r[..i].to_string(), Some(r[i + 1..].to_string()));
            }
            _ => {}
        }
    }
    (r.to_string(), None)
}

/// Referenz auflösen, auch mit benanntem Teil; liefert Entität und Teil.
pub fn resolve_ref(
    state: &State,
    r: &str,
    field: &str,
) -> Result<(EntityId, Option<String>), CommandError> {
    // Zuerst als Ganzes (Namen mit Punkt ohne Anführungszeichen, z. B. `level:3.OG`).
    if let Ok(id) = resolve(state, r, field) {
        return Ok((id, None));
    }
    let (base, part) = split_ref(r);
    match part {
        Some(p) => resolve(state, &base, field).map(|id| (id, Some(p))),
        None => resolve(state, r, field).map(|id| (id, None)),
    }
}

fn short_or_uuid(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

fn canonical(e: &Entity) -> String {
    match (e.short_id, &e.name) {
        (Some(s), _) => s.to_string(),
        (None, Some(n)) if n.contains(['.', '[', ']', ' ', '"']) => {
            format!("{}:\"{}\"", e.category, n.replace('"', "\\\""))
        }
        (None, Some(n)) => format!("{}:{n}", e.category),
        (None, None) => e.id.0.to_string(),
    }
}

/// Sicht einer Entität für Agenten (B-5.8.1, Stufe 4).
fn entity_view(state: &State, e: &Entity, detailed: bool) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(short_or_uuid(e)));
    m.insert("category".into(), json!(e.category));
    m.insert("name".into(), json!(e.name));
    for (k, c) in &e.components {
        m.insert(k.clone(), c.data.clone());
    }
    let rels: Vec<Value> = state
        .relations
        .values()
        .filter(|r| r.from == e.id)
        .map(|r| {
            json!({"type": r.rtype, "to": state.entity(&r.to).map_or_else(|| r.to.0.to_string(), short_or_uuid)})
        })
        .collect();
    if !rels.is_empty() {
        m.insert("relations".into(), json!(rels));
    }
    if detailed {
        m.insert("uuid".into(), json!(e.id.0.to_string()));
        m.insert(
            "component_versions".into(),
            json!(
                e.components
                    .iter()
                    .map(|(k, c)| (k.clone(), c.v))
                    .collect::<BTreeMap<_, _>>()
            ),
        );
        m.insert(
            "ref_model".into(),
            json!(e.ref_model.map(|r| r.0.to_string())),
        );
    }
    Value::Object(m)
}

/// Ausgabe auf JSON-Pointer beschränken (C §1.4 `fields`); fehlende Pfade entfallen.
fn project(item: &Value, fields: &[String]) -> Result<Value, CommandError> {
    let mut out = json!({});
    for (i, f) in fields.iter().enumerate() {
        if !f.starts_with('/') {
            return Err(CommandError::validation(
                &format!("/fields/{i}"),
                "JSON-Pointer beginnt mit /",
            )
            .hint("z. B. \"/name\" oder \"/level/elevation\""));
        }
        let Some(v) = item.pointer(f) else { continue };
        let mut cur = &mut out;
        let parts: Vec<&str> = f[1..].split('/').collect();
        for (j, p) in parts.iter().enumerate() {
            let key = p.replace("~1", "/").replace("~0", "~");
            let obj = cur
                .as_object_mut()
                .ok_or_else(|| CommandError::internal("fields"))?;
            if j + 1 == parts.len() {
                obj.insert(key, v.clone());
                break;
            }
            cur = obj.entry(key).or_insert_with(|| json!({}));
        }
    }
    Ok(out)
}

fn detailed(ctx: &Context) -> bool {
    ctx.common.get("format").and_then(Value::as_str) == Some("detailed")
}

fn fields(ctx: &Context) -> Option<Vec<String>> {
    ctx.common
        .get("fields")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
}

// ───────────────────────────── model.get ─────────────────────────────

/// Eine oder mehrere Entitäten mit gewählten Komponenten lesen.
#[command(name = "model.get", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelGet {
    /// Referenzen nach C §1.3 (Kurz-ID oder `kategorie:name`).
    #[schemars(length(min = 1, max = 500))]
    pub refs: Vec<String>,
}

impl Execute for ModelGet {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let st = &ctx.snapshot.state;
        let mut items = Vec::new();
        for (i, r) in self.refs.iter().enumerate() {
            let (id, _) = resolve_ref(st, r, &format!("/refs/{i}"))?;
            let e = st
                .entity(&id)
                .ok_or_else(|| CommandError::internal("aufgelöste Entität fehlt"))?;
            let v = entity_view(st, e, detailed(ctx));
            items.push(match &fields(ctx) {
                Some(f) => project(&v, f)?,
                None => v,
            });
        }
        Ok(json!({"items": items}))
    }
}

// ───────────────────────────── model.resolve ─────────────────────────────

/// Referenz prüfen und kanonisch zurückgeben.
#[command(name = "model.resolve", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelResolve {
    #[serde(rename = "ref")]
    #[schemars(length(min = 1))]
    pub reference: String,
}

impl Execute for ModelResolve {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let st = &ctx.snapshot.state;
        let (id, part) = resolve_ref(st, &self.reference, "/ref").map_err(|e| {
            if e.code == ErrorCode::E_NOT_FOUND {
                did_you_mean(st, &self.reference, e)
            } else {
                e
            }
        })?;
        let e = st
            .entity(&id)
            .ok_or_else(|| CommandError::internal("aufgelöste Entität fehlt"))?;
        let base = canonical(e);
        Ok(json!({
            "canonical": match &part { Some(p) => format!("{base}.{p}"), None => base },
            "id": e.id.0.to_string(),
            "short_id": e.short_id.map(|s| s.to_string()),
            "category": e.category,
            "name": e.name,
            "part": part,
        }))
    }
}

/// Ähnliche Kurz-IDs und Namen als Hinweis (C §4: `did_you_mean`).
fn did_you_mean(st: &State, r: &str, err: CommandError) -> CommandError {
    let needle = r.to_lowercase();
    let key = needle.rsplit(':').next().unwrap_or(&needle).to_string();
    let mut cands: Vec<String> = st
        .entities
        .values()
        .filter(|e| {
            let sid = e
                .short_id
                .map(|x| x.to_string().to_lowercase())
                .unwrap_or_default();
            let name = e.name.as_deref().unwrap_or("").to_lowercase();
            !key.is_empty()
                && (sid.contains(&key)
                    || (!name.is_empty() && (name.contains(&key) || key.contains(&name))))
        })
        .map(|e| match (&e.short_id, &e.name) {
            (Some(sid), Some(n)) => format!("{sid} ({}:{n})", e.category),
            _ => canonical(e),
        })
        .take(5)
        .collect();
    cands.sort();
    if cands.is_empty() {
        err.hint("Vorhandene Entitäten mit model_query auflisten.")
            .suggest("model.query", json!({"filter": {}, "limit": 20}))
    } else {
        err.hint(format!("Meintest du: {}?", cands.join(", ")))
    }
}

// ───────────────────────────── model.query ─────────────────────────────

/// Vorfilter (indiziert) nach B-4 «Abfrage».
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryFilter {
    pub category: Option<String>,
    pub ids: Option<Vec<String>>,
    /// Geschoss-Referenz; Zugehörigkeit nur über `contained_in` (A22).
    pub level: Option<String>,
    /// Anlage oder Teilsystem; Zugehörigkeit über `part_of` (A22), auch mittelbar.
    pub system: Option<String>,
    /// Typ; Zuordnung nur über `type_of` (A22).
    #[serde(rename = "type")]
    pub type_ref: Option<String>,
    /// Referenzmodell oder `"own"` für eigene Entitäten (A20).
    pub ref_model: Option<String>,
}

/// Entitäten per JSON-Filter (und ab Paket 14 CEL) suchen, paginiert mit Facetten (C §1.6).
#[command(name = "model.query", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelQuery {
    pub filter: Option<QueryFilter>,
    /// CEL-Nachfilter (B-4); Name `where` nach Entscheid 14.12.2026.
    #[serde(rename = "where")]
    pub where_cel: Option<String>,
}

fn targets(st: &State, from: &EntityId, rtype: &str) -> Vec<EntityId> {
    st.relations
        .values()
        .filter(|r| r.from == *from && r.rtype == rtype)
        .map(|r| r.to)
        .collect()
}

fn part_of_closure(st: &State, e: &EntityId, target: &EntityId) -> bool {
    let mut stack = vec![*e];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(x) = stack.pop() {
        if x == *target {
            return true;
        }
        if seen.insert(x) {
            stack.extend(targets(st, &x, "part_of"));
        }
    }
    false
}

fn level_of(st: &State, e: &Entity) -> Option<String> {
    targets(st, &e.id, "contained_in")
        .into_iter()
        .filter_map(|t| st.entity(&t))
        .find(|t| t.category == "level")
        .map(|t| t.name.clone().unwrap_or_else(|| short_or_uuid(t)))
}

impl Execute for ModelQuery {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let snap = &ctx.snapshot;
        let st = &snap.state;
        let f = self.filter.unwrap_or_default();
        let ids: Option<Vec<EntityId>> = f
            .ids
            .as_ref()
            .map(|v| {
                v.iter()
                    .enumerate()
                    .map(|(i, r)| resolve(st, r, &format!("/filter/ids/{i}")))
                    .collect::<Result<_, _>>()
            })
            .transpose()?;
        let level = f
            .level
            .as_ref()
            .map(|r| resolve(st, &norm_level(r), "/filter/level"))
            .transpose()?;
        let system = f
            .system
            .as_ref()
            .map(|r| resolve(st, r, "/filter/system"))
            .transpose()?;
        let type_id = f
            .type_ref
            .as_ref()
            .map(|r| resolve(st, r, "/filter/type"))
            .transpose()?;
        let ref_model = match f.ref_model.as_deref() {
            None => None,
            Some("own") => Some(None),
            Some(r) => Some(Some(resolve(st, r, "/filter/ref_model")?)),
        };
        let hits: Vec<&Arc<Entity>> = st
            .entities
            .values()
            .filter(|e| f.category.as_ref().is_none_or(|c| &e.category == c))
            .filter(|e| ids.as_ref().is_none_or(|v| v.contains(&e.id)))
            .filter(|e| level.is_none_or(|l| targets(st, &e.id, "contained_in").contains(&l)))
            .filter(|e| system.is_none_or(|s| e.id != s && part_of_closure(st, &e.id, &s)))
            .filter(|e| type_id.is_none_or(|t| targets(st, &e.id, "type_of").contains(&t)))
            .filter(|e| ref_model.is_none_or(|rm| e.ref_model == rm))
            .collect();
        // CEL-Nachfilter (B-4.5): erst kompilieren und prüfen, dann je Entität auswerten.
        let hits = match &self.where_cel {
            None => hits,
            Some(src) => {
                let env = crate::cel::CelEnv::new(st.clone(), crate::cel::resolve_ref);
                let prog = env.compile(src, crate::cel::QUERY_VARS, "/where")?;
                let mut out = Vec::with_capacity(hits.len());
                for e in hits {
                    match env.eval_entity(&prog, e) {
                        Ok(true) => out.push(e),
                        Ok(false) => {}
                        Err(m) => {
                            return Err(CommandError::new(
                                ErrorCode::E_VALIDATION,
                                format!("`where` bei {}: {m}", short_or_uuid(e)),
                            )
                            .field("/where")
                            .hint("Fehlende Komponenten mit has(e.komponente) abfangen oder mit filter.category eingrenzen."));
                        }
                    }
                }
                out
            }
        };
        // Deterministische Reihenfolge: Kategorie, Kurz-ID bzw. UUID.
        let mut hits = hits;
        hits.sort_by_key(|e| (e.category.clone(), e.short_id.map(|s| s.to_string()), e.id));
        let total = hits.len();
        let limit = ctx
            .common
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(50)
            .clamp(1, 500) as usize;
        let offset = match ctx.common.get("cursor").and_then(Value::as_str) {
            None => 0,
            Some(c) => parse_cursor(c, snap.rev)?,
        };
        let fs = fields(ctx);
        let mut facets_cat: BTreeMap<String, usize> = BTreeMap::new();
        let mut facets_level: BTreeMap<String, usize> = BTreeMap::new();
        for e in &hits {
            *facets_cat.entry(e.category.clone()).or_default() += 1;
            if let Some(l) = level_of(st, e) {
                *facets_level.entry(l).or_default() += 1;
            }
        }
        let page: Vec<Value> = hits
            .iter()
            .skip(offset)
            .take(limit)
            .map(|e| {
                let v = entity_view(st, e, detailed(ctx));
                match &fs {
                    Some(fs) => project(&v, fs),
                    None => Ok(v),
                }
            })
            .collect::<Result<_, _>>()?;
        let next =
            (offset + page.len() < total).then(|| format!("c{}-{}", snap.rev, offset + page.len()));
        let hint = next.as_ref().map(|_| {
            "Gekürzt: mit filter.category, filter.level oder fields gezielter fragen oder mit cursor weiterblättern."
        });
        Ok(json!({
            "total": total,
            "returned": page.len(),
            "items": page,
            "next_cursor": next,
            "hint": hint,
            "facets": {"category": facets_cat, "level": facets_level}
        }))
    }
}

fn norm_level(r: &str) -> String {
    if r.contains(':') || r.starts_with("GE-") {
        r.to_string()
    } else {
        format!("level:{r}")
    }
}

fn parse_cursor(c: &str, rev: i64) -> Result<usize, CommandError> {
    let bad = || CommandError::validation("/cursor", "Cursor unbekannt");
    let rest = c.strip_prefix('c').ok_or_else(bad)?;
    let (r, o) = rest.split_once('-').ok_or_else(bad)?;
    let r: i64 = r.parse().map_err(|_| bad())?;
    let o: usize = o.parse().map_err(|_| bad())?;
    if r != rev {
        return Err(CommandError::new(
            ErrorCode::E_CURSOR_STALE,
            format!("Cursor gilt für Stand {r}, aktuell ist Stand {rev}"),
        )
        .field("/cursor")
        .hint("Abfrage ohne cursor neu beginnen."));
    }
    Ok(o)
}

// ───────────────────────────── check.list_findings (Paket 46) ─────────────────────────────

/// Schwere eines Prüfer-Hinweises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    Error,
    Warning,
}

/// Hinweise `HW-…` eines Prüflaufs `PF-…`, seitenweise über `limit`/`cursor` (C §1.4).
/// Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{run?, severity?}`.
#[command(name = "check.list_findings", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckListFindings {
    /// Prüflauf `PF-…`; ohne Angabe der jüngste.
    pub run: Option<String>,
    /// Nur `error` oder nur `warning`.
    pub severity: Option<FindingSeverity>,
}

impl Execute for CheckListFindings {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let snap = &ctx.snapshot;
        let st = &snap.state;
        let lbl = |e: &Entity| {
            e.short_id
                .map(|s| s.to_string())
                .unwrap_or_else(|| e.id.0.to_string())
        };
        let run_entity = match &self.run {
            Some(r) => {
                let id = resolve(st, r, "/run")?;
                st.entity(&id)
                    .filter(|e| e.category == "check_run")
                    .ok_or_else(|| {
                        CommandError::validation("/run", &format!("«{r}» ist kein Prüflauf"))
                    })?
            }
            None => st
                .entities
                .values()
                .filter(|e| e.category == "check_run")
                .max_by_key(|e| e.short_id.map(|s| s.number()))
                .map(AsRef::as_ref)
                .ok_or_else(|| {
                    CommandError::new(ErrorCode::E_NOT_FOUND, "Noch kein Prüflauf".to_string())
                        .suggest("check.run", json!({"checker": "topology"}))
                })?,
        };
        let run = lbl(run_entity);
        let sev = self.severity.map(|s| match s {
            FindingSeverity::Error => "error",
            FindingSeverity::Warning => "warning",
        });
        let mut all: Vec<(u32, Value)> = st
            .entities
            .values()
            .filter(|e| e.category == "finding")
            .filter_map(|e| {
                let d = &e.components.get("finding")?.data;
                (d["run"] == run.as_str() && sev.is_none_or(|s| d["severity"] == s)).then(|| {
                    let mut row = json!({"id": lbl(e)});
                    if let (Value::Object(m), Value::Object(x)) = (&mut row, d.clone()) {
                        m.extend(x);
                    }
                    (e.short_id.map_or(0, |s| s.number()), row)
                })
            })
            .collect();
        all.sort_by_key(|(n, _)| *n);
        let limit = ctx
            .common
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(50)
            .clamp(1, 500) as usize;
        let offset = match ctx.common.get("cursor").and_then(Value::as_str) {
            None => 0,
            Some(c) => parse_cursor(c, snap.rev)?,
        };
        let page: Vec<Value> = all
            .iter()
            .skip(offset)
            .take(limit)
            .map(|(_, v)| v.clone())
            .collect();
        let next = (offset + page.len() < all.len())
            .then(|| format!("c{}-{}", snap.rev, offset + page.len()));
        Ok(json!({
            "run": run,
            "checker": run_entity.components.get("check_run").map(|c| c.data["checker"].clone()),
            "total": all.len(),
            "returned": page.len(),
            "items": page,
            "next_cursor": next,
        }))
    }
}

// ───────────────────────────── model.summary ─────────────────────────────

/// Deterministische Textzusammenfassung je Projekt oder Geschoss (B-5.8.2).
#[command(name = "model.summary", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModelSummary {
    /// `"project"` oder eine Geschoss-Referenz wie `level:3.OG` oder `GE-0003`.
    pub scope: String,
}

/// Höhe in m im Schweizer Format: `±0.00`, `3.70`, `−3.20`.
fn fmt_m(v: f64) -> String {
    if v.abs() < 0.005 {
        "±0.00".into()
    } else if v < 0.0 {
        format!("−{:.2}", -v)
    } else {
        format!("{v:.2}")
    }
}

/// FBOK aller Geschosse (fix oder verkettet ab dem Geschoss darunter, B-9.3.2), nach Reihenfolge.
pub fn level_elevations(st: &State) -> Vec<(&Entity, i64, Option<f64>)> {
    let mut levels: Vec<(&Entity, i64)> = st
        .entities
        .values()
        .map(AsRef::as_ref)
        .filter(|e| e.category == "level")
        .map(|e| {
            let o = e
                .components
                .get("level")
                .and_then(|c| c.data["order"].as_i64())
                .unwrap_or(0);
            (e, o)
        })
        .collect();
    levels.sort_by_key(|(e, o)| (*o, e.id));
    let mut out = Vec::new();
    let mut prev: Option<f64> = None;
    for (e, o) in levels {
        let el = &e
            .components
            .get("level")
            .map(|c| c.data.clone())
            .unwrap_or(Value::Null)["elevation"];
        let fbok = if let Some(f) = el["fix"]["fbok"].as_f64() {
            Some(f)
        } else if let Some(h) = el["chained"]["storey_height"].as_f64() {
            prev.map(|p| p + h)
        } else {
            None
        };
        prev = fbok;
        out.push((e, o, fbok));
    }
    out
}

impl Execute for ModelSummary {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let snap = &ctx.snapshot;
        let st = &snap.state;
        let mut lines = Vec::new();
        let count_by_cat = |pred: &dyn Fn(&Entity) -> bool| {
            let mut m: BTreeMap<&str, usize> = BTreeMap::new();
            for e in st.entities.values().filter(|e| pred(e)) {
                *m.entry(e.category.as_str()).or_default() += 1;
            }
            m.iter()
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if self.scope == "project" {
            lines.push(format!(
                "Projekt: {} Entitäten, {} Beziehungen",
                st.entities.len(),
                st.relations.len()
            ));
            let lv = level_elevations(st);
            if lv.is_empty() {
                lines.push("Geschosse: keine".into());
            } else {
                lines.push(format!(
                    "Geschosse: {}",
                    lv.iter()
                        .map(|(e, _, f)| format!(
                            "{} {} {}",
                            short_or_uuid(e),
                            e.name.as_deref().unwrap_or("?"),
                            f.map_or_else(|| "?".into(), fmt_m)
                        ))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ));
            }
            let c = count_by_cat(&|_| true);
            lines.push(format!(
                "Inhalt: {}",
                if c.is_empty() { "leer".into() } else { c }
            ));
        } else {
            let id = resolve(st, &norm_level(&self.scope), "/scope").map_err(|e| {
                e.hint("scope ist \"project\" oder ein Geschoss, z. B. \"level:3.OG\"")
            })?;
            let e = st
                .entity(&id)
                .ok_or_else(|| CommandError::internal("Geschoss"))?;
            if e.category != "level" {
                return Err(CommandError::validation(
                    "/scope",
                    "scope ist \"project\" oder ein Geschoss",
                ));
            }
            let fbok = level_elevations(st)
                .into_iter()
                .find(|(x, _, _)| x.id == id)
                .and_then(|(_, _, f)| f);
            lines.push(format!(
                "Geschoss {} {}: FBOK {} m",
                short_or_uuid(e),
                e.name.as_deref().unwrap_or("?"),
                fbok.map_or_else(|| "?".into(), fmt_m)
            ));
            let c = count_by_cat(&|x| targets(st, &x.id, "contained_in").contains(&id));
            lines.push(format!(
                "Inhalt: {}",
                if c.is_empty() { "leer".into() } else { c }
            ));
        }
        // Der Stand steht in der letzten Zeile (Prompt-Cache, B-5.8.2).
        lines.push(format!("Stand {}", snap.rev));
        Ok(json!({"text": lines.join("\n")}))
    }
}

// ───────────── Befehle, die die Sitzung beantwortet (Zustand ausserhalb des Modells) ─────────────

fn via_session<T>() -> Result<T, CommandError> {
    Err(CommandError::new(
        ErrorCode::E_INTERNAL,
        "Dieser Befehl läuft nur über die Sitzung (Session::call)",
    ))
}

/// Sitzungskontext (B-5.3.2).
#[command(name = "session.info", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionInfo {}

/// Beliebigen Katalogbefehl per Name ausführen (B-5.5.4).
#[command(name = "command.execute", level = "lesen", side_effect = "wie Zielbefehl", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandExecute {
    /// Kanonischer Befehlsname, z. B. `model.get`.
    #[schemars(length(min = 1))]
    pub command: String,
    /// Eingabe des Zielbefehls.
    pub input: Map<String, Value>,
}

/// Fortschritt eines Jobs (C §1.7).
#[command(name = "job.status", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobStatus {
    #[schemars(regex(pattern = r"^job_"))]
    pub job_id: String,
    #[schemars(range(min = 0, max = 30))]
    pub wait_s: Option<u32>,
}

/// Ergebnis eines abgeschlossenen Jobs (C §1.7).
#[command(name = "job.result", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobResult {
    #[schemars(regex(pattern = r"^job_"))]
    pub job_id: String,
}

/// Verknüpfungen eines Vorschlags.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalLinks {
    pub bcf_topics: Option<Vec<String>>,
}

/// Leeren, benannten Vorschlag öffnen; Folgebefehle mit `proposal_id` bündeln (K11).
#[command(name = "proposal.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposalCreate {
    #[schemars(length(min = 1, max = 200))]
    pub title: String,
    pub scope: Option<String>,
    pub links: Option<ProposalLinks>,
}

/// Status-Filter für `proposal.list`.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Pending,
    AwaitingConfirmation,
    Accepted,
    Rejected,
    Withdrawn,
}

/// Offene und entschiedene Vorschläge.
#[command(name = "proposal.list", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProposalList {
    pub status: Option<ProposalState>,
    /// Prinzipal (Benutzer- bzw. Token-ID).
    pub author: Option<String>,
}

/// Vorschlag mit Diff-Zusammenfassung.
#[command(name = "proposal.show", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProposalShow {
    #[schemars(regex(pattern = r"^VS-[0-9]{4,}$"))]
    pub proposal: String,
}

/// Status eines Vorschlags inkl. `confirmation_id`.
#[command(name = "proposal.status", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProposalStatus {
    #[schemars(regex(pattern = r"^VS-[0-9]{4,}$"))]
    pub proposal: String,
    #[schemars(range(min = 0, max = 30))]
    pub wait_s: Option<u32>,
}

macro_rules! session_only {
    ($($t:ty),*) => {$(
        impl Execute for $t {
            fn execute(self, _: &Context) -> Result<Value, CommandError> {
                via_session()
            }
        }
    )*};
}
session_only!(
    SessionInfo,
    CommandExecute,
    JobStatus,
    JobResult,
    ProposalCreate,
    ProposalList,
    ProposalShow,
    ProposalStatus
);

// ───────────────────────────── level.list ─────────────────────────────

/// Geschosse mit Höhen und Bezügen (Paket 37). Keine Eingabefelder (Claude am 15.12.2026 im
/// Auftrag «alles selber» festgelegt): Ein Projekt hat wenige Geschosse, die Liste ist immer ganz.
#[command(name = "level.list", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["architektur"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelList {}

fn mm(m: f64) -> f64 {
    (m * 1e6).round() / 1e3 + 0.0
}

impl Execute for LevelList {
    fn execute(self, ctx: &Context) -> Result<Value, CommandError> {
        let st = &ctx.snapshot.state;
        let lv = level_elevations(st);
        let mut rows = Vec::new();
        for (k, (e, order, fbok)) in lv.iter().enumerate() {
            let d = e
                .components
                .get("level")
                .map(|c| c.data.clone())
                .unwrap_or(Value::Null);
            let build_up = d["floor_build_up"].as_f64().unwrap_or(0.0);
            let binding = if d["elevation"].get("fix").is_some() {
                "fix"
            } else {
                "chained"
            };
            let next = lv.get(k + 1).and_then(|n| n.2);
            let storey = match (fbok, next) {
                (Some(a), Some(b)) => json!(mm(b - a)),
                _ => Value::Null,
            };
            let named: Vec<Value> = d["named"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|n| {
                    let rel = n["rel_fbok"].as_f64().unwrap_or(0.0);
                    json!({"name": n["name"], "rel_fbok": mm(rel), "z": fbok.map(|f| mm(f + rel))})
                })
                .collect();
            let mut row = json!({
                "id": short_or_uuid(e),
                "name": e.name,
                "order": order,
                "fbok": fbok.map(mm),
                "rbok": fbok.map(|f| mm(f - build_up)),
                "floor_build_up": mm(build_up),
                "binding": binding,
                "storey_height": storey,
                "named": named,
                "kote": fbok.map_or_else(|| "?".into(), fmt_m),
            });
            if let Some(l) = d["long_name"].as_str() {
                row["long_name"] = json!(l);
            }
            if let Some(u) = d["uk_abh"].as_f64() {
                row["uk_abh"] = json!(mm(u));
            }
            rows.push(row);
        }
        Ok(json!({"levels": rows}))
    }
}
