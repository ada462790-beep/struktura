//! `model.validate` (Paket 45): Datenkonsistenz prüfen, ohne etwas zu ändern.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{checks?}`.
//! Prüfungen (Name → Schwere):
//! - `relations` (Fehler): Beziehung zeigt auf eine fehlende Entität.
//! - `short_ids` (Fehler): Kurz-ID doppelt vergeben.
//! - `connections` (Fehler): Verbindung nennt einen Port, den es nicht gibt; ein Port ist mehrfach
//!   verbunden; verbundene Ports liegen nicht aufeinander (> 0,5 mm), zeigen nicht gegeneinander
//!   oder haben einen anderen Ø.
//! - `systems` (Warnung): Netzelement ohne Teilsystem oder in mehreren Teilsystemen.
//! - `geometry` (Warnung): Katalogelement ohne Platzierung.
//!
//! Nur aus dem Modellstand gerechnet, deterministisch sortiert.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::jobs::ExternalReader;
use stk_model::{Entity, EntityId, Hash, Snapshot, State};

/// Lagetoleranz verbundener Ports in mm (wie `network.rebuild_topology`).
const GAP_MM: f64 = 0.5;

/// Prüfung von `model.validate`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Relations,
    ShortIds,
    Connections,
    Systems,
    Geometry,
}

const ALL: [Check; 5] = [
    Check::Relations,
    Check::ShortIds,
    Check::Connections,
    Check::Systems,
    Check::Geometry,
];

/// Datenkonsistenz prüfen (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "model.validate", level = "lesen", side_effect = "keiner", job = true, milestone = "I1", profiles = ["admin"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelValidate {
    /// Auswahl der Prüfungen; ohne Angabe alle.
    pub checks: Option<Vec<Check>>,
}

impl Execute for ModelValidate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "model.validate läuft über die Sitzung",
        ))
    }
}

/// Leser für `model.validate`.
#[derive(Debug, Default)]
pub struct ValidateReader;

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

fn lbl(st: &State, id: &EntityId) -> String {
    st.entity(id).map(label).unwrap_or_else(|| id.0.to_string())
}

fn ports(e: &Entity) -> Vec<Value> {
    e.components
        .get("placement")
        .and_then(|c| c.data["ports"].as_array().cloned())
        .unwrap_or_default()
}

fn v3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}

fn port<'a>(ps: &'a [Value], name: &str) -> Option<&'a Value> {
    ps.iter().find(|p| p["name"] == name)
}

struct Out(Vec<Value>);

impl Out {
    fn push(&mut self, check: &str, severity: &str, refs: Vec<String>, message: String) {
        self.0
            .push(json!({"check": check, "severity": severity, "refs": refs, "message": message}));
    }
}

fn check_relations(st: &State, out: &mut Out) {
    for r in st.relations.values() {
        for (end, id) in [("from", r.from), ("to", r.to)] {
            if st.entity(&id).is_none() {
                out.push(
                    "relations",
                    "error",
                    vec![lbl(st, if end == "from" { &r.to } else { &r.from })],
                    format!(
                        "Beziehung {} ({end}) zeigt auf fehlende Entität {}",
                        r.rtype, id.0
                    ),
                );
            }
        }
    }
}

fn check_short_ids(st: &State, out: &mut Out) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for e in st.entities.values() {
        if let Some(s) = e.short_id {
            *seen.entry(s.to_string()).or_default() += 1;
        }
    }
    for (s, n) in seen.into_iter().filter(|(_, n)| *n > 1) {
        out.push(
            "short_ids",
            "error",
            vec![s.clone()],
            format!("Kurz-ID {s} ist {n}-mal vergeben"),
        );
    }
}

fn check_connections(st: &State, out: &mut Out) {
    let mut used: BTreeMap<(EntityId, String), usize> = BTreeMap::new();
    for r in st.relations.values().filter(|r| r.rtype == "connects") {
        let (Some(a), Some(b)) = (st.entity(&r.from), st.entity(&r.to)) else {
            continue; // fehlt → Prüfung relations
        };
        let (Some(fp), Some(tp)) = (&r.from_part, &r.to_part) else {
            out.push(
                "connections",
                "error",
                vec![label(a), label(b)],
                format!("Verbindung {} ↔ {} ohne Portangabe", label(a), label(b)),
            );
            continue;
        };
        *used.entry((a.id, fp.clone())).or_default() += 1;
        *used.entry((b.id, tp.clone())).or_default() += 1;
        let (pa, pb) = (ports(a), ports(b));
        let (ra, rb) = (format!("{}.{fp}", label(a)), format!("{}.{tp}", label(b)));
        let (Some(x), Some(y)) = (port(&pa, fp), port(&pb, tp)) else {
            let missing = if port(&pa, fp).is_none() { &ra } else { &rb };
            out.push(
                "connections",
                "error",
                vec![ra.clone(), rb.clone()],
                format!("Verbindung nennt Port {missing}, den es nicht gibt"),
            );
            continue;
        };
        if let (Some(p), Some(q)) = (v3(&x["position"]), v3(&y["position"])) {
            let gap =
                ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            if gap > GAP_MM {
                out.push(
                    "connections",
                    "error",
                    vec![ra.clone(), rb.clone()],
                    format!("{ra} und {rb} liegen {gap:.1} mm auseinander"),
                );
            }
        }
        if let (Some(n), Some(m)) = (v3(&x["normal"]), v3(&y["normal"])) {
            let dot = n[0] * m[0] + n[1] * m[1] + n[2] * m[2];
            if dot > -0.999 {
                out.push(
                    "connections",
                    "error",
                    vec![ra.clone(), rb.clone()],
                    format!("{ra} und {rb} zeigen nicht gegeneinander"),
                );
            }
        }
        if let (Some(d1), Some(d2)) = (x["d"].as_f64(), y["d"].as_f64())
            && (d1 - d2).abs() > GAP_MM
        {
            out.push(
                "connections",
                "error",
                vec![ra.clone(), rb.clone()],
                format!("{ra} (Ø {d1}) und {rb} (Ø {d2}) haben verschiedene Ø"),
            );
        }
    }
    for ((id, p), n) in used.into_iter().filter(|(_, n)| *n > 1) {
        let r = format!("{}.{p}", lbl(st, &id));
        out.push(
            "connections",
            "error",
            vec![r.clone()],
            format!("Port {r} ist {n}-mal verbunden"),
        );
    }
}

fn check_systems(st: &State, out: &mut Out) {
    let mut parents: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
    for r in st.relations.values().filter(|r| r.rtype == "part_of") {
        if st.entity(&r.to).is_some_and(|e| e.category == "subsystem") {
            parents.entry(r.from).or_default().insert(r.to);
        }
    }
    for e in st.entities.values() {
        if e.ref_model.is_some()
            || !e.components.contains_key("catalog_item")
            || ports(e).is_empty()
        {
            continue;
        }
        match parents.get(&e.id).map_or(0, BTreeSet::len) {
            0 => out.push(
                "systems",
                "warning",
                vec![label(e)],
                format!("{} ({}) gehört zu keinem Teilsystem", label(e), e.category),
            ),
            1 => {}
            n => out.push(
                "systems",
                "warning",
                vec![label(e)],
                format!("{} gehört zu {n} Teilsystemen", label(e)),
            ),
        }
    }
}

fn check_geometry(st: &State, out: &mut Out) {
    for e in st.entities.values() {
        if e.ref_model.is_none()
            && e.components.contains_key("catalog_item")
            && !e.components.contains_key("placement")
        {
            out.push(
                "geometry",
                "warning",
                vec![label(e)],
                format!("{} hat einen Katalogtyp, aber keine Platzierung", label(e)),
            );
        }
    }
}

/// Alle Befunde einer Auswahl (für Tests und `proposal.check`).
pub(crate) fn findings(st: &State, checks: &[Check]) -> Vec<Value> {
    let mut out = Out(Vec::new());
    for c in checks {
        match c {
            Check::Relations => check_relations(st, &mut out),
            Check::ShortIds => check_short_ids(st, &mut out),
            Check::Connections => check_connections(st, &mut out),
            Check::Systems => check_systems(st, &mut out),
            Check::Geometry => check_geometry(st, &mut out),
        }
    }
    let mut v = out.0;
    v.sort_by(|a, b| {
        let k = |x: &Value| {
            (
                x["severity"].as_str().map(|s| s != "error"),
                x["check"].to_string(),
                x["refs"].to_string(),
                x["message"].to_string(),
            )
        };
        k(a).cmp(&k(b))
    });
    v.dedup();
    v
}

impl ExternalReader for ValidateReader {
    fn read(
        &self,
        input: Value,
        snap: &Snapshot,
        _: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        _: &Services,
    ) -> Result<Value, CommandError> {
        let inp: ModelValidate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let mut checks: Vec<Check> = inp.checks.unwrap_or_else(|| ALL.to_vec());
        checks.sort();
        checks.dedup();
        if checks.is_empty() {
            return Err(CommandError::validation("/checks", "keine Prüfung gewählt")
                .hint("Feld weglassen = alle Prüfungen"));
        }
        let st: &State = &snap.state;
        let f = findings(st, &checks);
        let errors = f.iter().filter(|x| x["severity"] == "error").count();
        Ok(json!({
            "valid": errors == 0,
            "checks": checks,
            "summary": {"errors": errors, "warnings": f.len() - errors,
                        "entities": st.entities.len(), "relations": st.relations.len()},
            "findings": f,
        }))
    }
}
