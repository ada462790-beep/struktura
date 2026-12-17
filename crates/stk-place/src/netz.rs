//! Netz lesen (Paket 26): `network.open_ends` und `connector.list`.
//!
//! Felder vom Auftraggeber am 15.12.2026 freigegeben (C nennt keine):
//! `network.open_ends {system?, level?}`, `connector.list {refs, status?: all | open | connected}`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Entity, EntityId, Hash, Snapshot, State};

use crate::scene::kote;

/// Offene Enden des Netzes (Ports ohne Verbindung).
#[command(name = "network.open_ends", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["lueftung_rechnen", "platzieren"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkOpenEnds {
    /// Nur dieses Teilsystem (`SY-…`, `subsystem:ZUL-1`) oder diese Anlage (`AN-…`).
    pub system: Option<String>,
    /// Nur Ports in diesem Geschoss (`level:3.OG`, Kurz-ID); Zuordnung über die Höhe (FBOK).
    pub level: Option<String>,
}

/// Status eines Ports für `connector.list`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PortStatus {
    All,
    Open,
    Connected,
}

/// Ports einer oder mehrerer Entitäten mit Lage und Status.
#[command(name = "connector.list", level = "lesen", side_effect = "keiner", milestone = "I1", profiles = ["platzieren"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectorList {
    /// Entitäten (Kurz-ID, `kategorie:name` oder UUID), mindestens eine.
    #[schemars(length(min = 1))]
    pub refs: Vec<String>,
    /// Filter: alle (Standard), nur offene oder nur verbundene Ports.
    pub status: Option<PortStatus>,
}

impl Execute for NetworkOpenEnds {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "network.open_ends läuft über die Sitzung (braucht das Modell)",
        ))
    }
}

impl Execute for ConnectorList {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "connector.list läuft über die Sitzung (braucht das Modell)",
        ))
    }
}

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

fn parent(st: &State, id: &EntityId) -> Option<EntityId> {
    crate::place::subsystem_of(st, id)
}

/// Gegenport je (Entität, Port): «EL-0002.port[a]».
fn connections(st: &State) -> BTreeMap<(EntityId, String), String> {
    let mut m = BTreeMap::new();
    let lbl = |id: &EntityId| st.entity(id).map(label).unwrap_or_default();
    for r in st.relations.values().filter(|r| r.rtype == "connects") {
        if let (Some(fp), Some(tp)) = (&r.from_part, &r.to_part) {
            m.insert((r.from, fp.clone()), format!("{}.{tp}", lbl(&r.to)));
            m.insert((r.to, tp.clone()), format!("{}.{fp}", lbl(&r.from)));
        }
    }
    m
}

/// Ein Port als Antwortzeile.
fn port_row(
    st: &State,
    e: &Entity,
    p: &Value,
    conn: &BTreeMap<(EntityId, String), String>,
) -> Value {
    let name = p["name"].as_str().unwrap_or_default();
    let z_m = p["position"][2].as_f64().unwrap_or(0.0) / 1000.0;
    let lvl = level_of(st, z_m);
    let sys = parent(st, &e.id);
    let plant = sys.and_then(|s| parent(st, &s));
    let medium = plant
        .and_then(|a| st.entity(&a))
        .and_then(|a| a.components.get("plant"))
        .map(|c| c.data["medium"].clone())
        .unwrap_or(Value::Null);
    let to = conn.get(&(e.id, name.to_string()));
    json!({
        "port": format!("{}.{name}", label(e)),
        "element": label(e),
        "category": e.category,
        "shape": p["shape"],
        "d": p["d"],
        "joint": p["joint"],
        "gender": p["gender"],
        "medium": medium,
        "position": p["position"],
        "normal": p["normal"],
        "level": lvl.as_ref().map(|l| l.0.clone()),
        "kote": lvl.as_ref().map(|l| kote(z_m - l.1)),
        "system": sys.and_then(|s| st.entity(&s)).map(label),
        "status": if to.is_some() { "connected" } else { "open" },
        "connected_to": to,
    })
}

/// Geschoss einer Höhe (m): das höchste mit FBOK ≤ z (Name, FBOK).
fn level_of(st: &State, z: f64) -> Option<(String, f64)> {
    stk_core::reads::level_elevations(st)
        .into_iter()
        .filter_map(|(e, _, f)| Some((e.name.clone().unwrap_or_else(|| label(e)), f?)))
        .filter(|(_, f)| *f <= z + 1e-6)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn ports(e: &Entity) -> Vec<Value> {
    e.components
        .get("placement")
        .and_then(|c| c.data["ports"].as_array().cloned())
        .unwrap_or_default()
}

/// Sortierschlüssel: Kurz-ID, dann Portname (deterministisch, A17).
fn sorted(mut v: Vec<Value>) -> Vec<Value> {
    v.sort_by(|a, b| a["port"].as_str().cmp(&b["port"].as_str()));
    v
}

/// Leser für `network.open_ends`.
#[derive(Debug, Default)]
pub struct OpenEndsReader;

impl ExternalReader for OpenEndsReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        _: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: NetworkOpenEnds = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st: &State = &snap.state;
        let sys = match &inp.system {
            Some(r) => {
                let id = stk_core::cmds::resolve(st, r, "/system")?;
                let cat = st
                    .entity(&id)
                    .map(|e| e.category.clone())
                    .unwrap_or_default();
                if !matches!(cat.as_str(), "subsystem" | "system") {
                    return Err(CommandError::validation(
                        "/system",
                        &format!("«{r}» ist kein Teilsystem und keine Anlage ({cat})"),
                    )
                    .suggest("model.query", json!({"where": "category == 'subsystem'"})));
                }
                Some(id)
            }
            None => None,
        };
        let level = match &inp.level {
            Some(r) => {
                let id = stk_core::cmds::resolve(st, r, "/level")?;
                let e = st
                    .entity(&id)
                    .filter(|e| e.category == "level")
                    .ok_or_else(|| {
                        CommandError::validation("/level", &format!("«{r}» ist kein Geschoss"))
                            .suggest("level.list", json!({}))
                    })?;
                Some(e.name.clone().unwrap_or_else(|| label(e)))
            }
            None => None,
        };
        let conn = connections(st);
        let mut rows = Vec::new();
        let mut unassigned = 0usize;
        for e in st.entities.values().filter(|e| e.ref_model.is_none()) {
            let ps = ports(e);
            if ps.is_empty() {
                continue;
            }
            let my_sys = parent(st, &e.id);
            if let Some(s) = sys {
                let my_plant = my_sys.and_then(|x| parent(st, &x));
                if my_sys != Some(s) && my_plant != Some(s) {
                    continue;
                }
            }
            for p in &ps {
                let name = p["name"].as_str().unwrap_or_default().to_string();
                if conn.contains_key(&(e.id, name)) {
                    continue;
                }
                let row = port_row(st, e, p, &conn);
                if let Some(l) = &level
                    && row["level"].as_str() != Some(l)
                {
                    continue;
                }
                if my_sys.is_none() {
                    unassigned += 1;
                }
                rows.push(row);
            }
        }
        let rows = sorted(rows);
        let mut notes = Vec::new();
        if unassigned > 0 {
            notes.push(format!(
                "{unassigned} offene Ports an Elementen ohne Teilsystem"
            ));
        }
        Ok(json!({
            "count": rows.len(),
            "open_ends": rows,
            "notes": notes,
        }))
    }
}

/// Leser für `connector.list`.
#[derive(Debug, Default)]
pub struct ConnectorListReader;

impl ExternalReader for ConnectorListReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        _: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ConnectorList = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if inp.refs.is_empty() {
            return Err(CommandError::validation(
                "/refs",
                "Mindestens eine Entität angeben",
            ));
        }
        let st: &State = &snap.state;
        let want = inp.status.unwrap_or(PortStatus::All);
        let conn = connections(st);
        let mut items = Vec::new();
        for (i, r) in inp.refs.iter().enumerate() {
            let field = format!("/refs/{i}");
            let id = stk_core::cmds::resolve(st, r, &field)?;
            let e = st
                .entity(&id)
                .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
            let ps = ports(e);
            if ps.is_empty() {
                return Err(CommandError::new(
                    ErrorCode::E_NOT_FOUND,
                    format!("«{r}» hat keine Anschlüsse"),
                )
                .field(&field)
                .suggest("model.get", json!({"refs": [r]})));
            }
            for p in &ps {
                let row = port_row(st, e, p, &conn);
                let keep = match want {
                    PortStatus::All => true,
                    PortStatus::Open => row["status"] == "open",
                    PortStatus::Connected => row["status"] == "connected",
                };
                if keep {
                    items.push(row);
                }
            }
        }
        Ok(json!({"count": items.len(), "items": items}))
    }
}
