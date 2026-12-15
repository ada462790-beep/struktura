//! `check.run` und `check.list_findings` (Paket 46): Prüflauf `PF-…` mit Hinweisen `HW-…`
//! (C 3.48, Untertabelle 3.48a). Ab I1 laufen die Prüfer `topology`, `clash` und `clearance`;
//! die übrigen Werte antworten mit `E_ENUM` und dem Meilenstein im Hinweis.
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt:
//! `check.run {checker, system?, refs?}`; `check.list_findings` liegt im Kern (`stk_core::reads`).
//! Der Prüflauf ist ein Vorschlag wie ein CalcRun (Z14): Lauf und Hinweise werden Entitäten
//! (`check_run`, `finding`), das Modell selbst ändert sich nicht.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Component, Entity, EntityId, Hash, State};

use crate::align::straight_any;
use crate::polyline::clash;
use crate::scene::Scene;
use crate::validate::{Check, findings as validate_findings};

/// Prüfer nach C 3.48a.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Checker {
    Topology,
    Rules,
    Ids,
    Clash,
    Clearance,
    Fire,
    Plausibility,
    Assumptions,
    Geometry,
    CastIn,
    #[serde(rename = "acoustics_382_5")]
    Acoustics3825,
}

/// Prüflauf starten (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "check.run", level = "vorschlagen", side_effect = "Vorschlag", job = true, milestone = "I1", profiles = ["core"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckRun {
    /// Prüfer (C 3.48a); ab I1: `topology`, `clash`, `clearance`.
    pub checker: Checker,
    /// Nur Elemente dieses Teilsystems bzw. dieser Anlage.
    pub system: Option<String>,
    /// Nur diese Elemente.
    pub refs: Option<Vec<String>>,
}

impl Execute for CheckRun {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal("check.run läuft über die Sitzung"))
    }
}

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

/// Planer: Bibliothekspfad (Hüllen der Kanäle) im Vorbereiten.
#[derive(Debug, Default)]
pub struct CheckRunPlanner;

impl ExternalPlanner for CheckRunPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: CheckRun = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if !matches!(
            inp.checker,
            Checker::Topology | Checker::Clash | Checker::Clearance
        ) {
            let name = serde_json::to_value(inp.checker)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            return Err(CommandError::new(
                ErrorCode::E_ENUM,
                format!("Prüfer «{name}» folgt ab I2 (C 3.48a)"),
            )
            .field("/checker")
            .hint("ab I2; jetzt verfügbar: topology, clash, clearance"));
        }
        Ok(Box::new(services.library.clone()))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let library = *prepared
            .downcast::<Option<std::path::PathBuf>>()
            .map_err(|_| CommandError::internal("check.run: falsche Vorbereitung"))?;
        let inp: CheckRun = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        plan_check(&inp, library.as_deref(), ctx)
    }

    fn wants_blobs(&self) -> bool {
        true
    }
}

/// Elemente im Umfang: eigene Elemente mit Katalogtyp (keine Referenzschicht).
fn scope(st: &State, inp: &CheckRun) -> Result<BTreeSet<EntityId>, CommandError> {
    let own = |e: &Entity| e.ref_model.is_none() && e.components.contains_key("catalog_item");
    if let Some(refs) = &inp.refs {
        let mut s = BTreeSet::new();
        for (k, r) in refs.iter().enumerate() {
            let id = stk_core::cmds::resolve(st, r, &format!("/refs/{k}"))?;
            s.insert(id);
        }
        return Ok(s);
    }
    if let Some(sys) = &inp.system {
        let sid = stk_core::cmds::resolve(st, sys, "/system")?;
        let cat = st
            .entity(&sid)
            .map(|e| e.category.clone())
            .unwrap_or_default();
        if !matches!(cat.as_str(), "subsystem" | "system") {
            return Err(CommandError::validation(
                "/system",
                &format!("«{sys}» ist kein Teilsystem und keine Anlage ({cat})"),
            ));
        }
        let subs: BTreeSet<EntityId> = std::iter::once(sid)
            .chain(
                st.relations
                    .values()
                    .filter(|r| r.rtype == "part_of" && r.to == sid)
                    .map(|r| r.from),
            )
            .collect();
        return Ok(st
            .relations
            .values()
            .filter(|r| r.rtype == "part_of" && subs.contains(&r.to))
            .map(|r| r.from)
            .filter(|id| st.entity(id).is_some_and(own))
            .collect());
    }
    Ok(st
        .entities
        .values()
        .filter(|e| own(e))
        .map(|e| e.id)
        .collect())
}

fn finding(code: &str, severity: &str, refs: Vec<String>, message: String, extra: Value) -> Value {
    let mut f = json!({"code": code, "severity": severity, "refs": refs, "message": message});
    if let (Value::Object(m), Value::Object(x)) = (&mut f, extra) {
        m.extend(x);
    }
    f
}

fn topology(st: &State, ids: &BTreeSet<EntityId>) -> Vec<Value> {
    let labels: BTreeSet<String> = ids.iter().filter_map(|i| st.entity(i)).map(label).collect();
    let touches = |refs: &Value| {
        refs.as_array().is_some_and(|a| {
            a.iter().filter_map(Value::as_str).any(|r| {
                let el = r.split_once('.').map_or(r, |(e, _)| e);
                labels.contains(el)
            })
        })
    };
    let mut out: Vec<Value> =
        validate_findings(st, &[Check::Relations, Check::Connections, Check::Systems])
            .into_iter()
            .filter(|f| touches(&f["refs"]))
            .map(|f| {
                let code = match f["check"].as_str() {
                    Some("relations") => "TOPO_RELATION",
                    Some("connections") => "TOPO_CONNECTION",
                    _ => "TOPO_SYSTEM",
                };
                finding(
                    code,
                    f["severity"].as_str().unwrap_or("warning"),
                    serde_json::from_value(f["refs"].clone()).unwrap_or_default(),
                    f["message"].as_str().unwrap_or_default().to_string(),
                    json!({}),
                )
            })
            .collect();
    // Offene Enden
    let mut taken: BTreeSet<(EntityId, String)> = BTreeSet::new();
    for r in st.relations.values().filter(|r| r.rtype == "connects") {
        if let (Some(f), Some(t)) = (&r.from_part, &r.to_part) {
            taken.insert((r.from, f.clone()));
            taken.insert((r.to, t.clone()));
        }
    }
    for id in ids {
        let Some(e) = st.entity(id) else { continue };
        let ports = e
            .components
            .get("placement")
            .and_then(|c| c.data["ports"].as_array().cloned())
            .unwrap_or_default();
        for p in ports {
            let name = p["name"].as_str().unwrap_or_default().to_string();
            if !taken.contains(&(e.id, name.clone())) {
                let r = format!("{}.{name}", label(e));
                out.push(finding(
                    "TOPO_OPEN_END",
                    "warning",
                    vec![r.clone()],
                    format!("Offenes Ende {r} (Ø {})", p["d"]),
                    json!({"position": p["position"]}),
                ));
            }
        }
    }
    out
}

/// Kollisionen bzw. Abstände der geraden Kanäle gegen die Referenzschicht und untereinander.
pub(crate) fn geometry(
    st: &State,
    ids: &BTreeSet<EntityId>,
    library: Option<&std::path::Path>,
    blobs: &dyn Fn(&Hash) -> Option<Vec<u8>>,
    want_clash: bool,
) -> Result<(Vec<Value>, usize), CommandError> {
    let scene = Scene::new(st, blobs);
    let obstacles = scene.obstacles();
    let mut out = Vec::new();
    let mut straights = Vec::new();
    for id in ids {
        let Some(e) = st.entity(id) else { continue };
        let Some(sid) = e.short_id else { continue };
        let Some(s) = straight_any(st, id, library, false)? else {
            continue;
        };
        let base = scene.level_base(s.a[2].min(s.b[2])).map_or(0.0, |(_, z)| z);
        for ob in &obstacles {
            if let Some(w) = clash(s.a, s.b, &s.hull, ob, &sid, base) {
                let is_clash = w["code"] == "W_CLASH";
                if is_clash != want_clash {
                    continue;
                }
                let (code, sev) = match (is_clash, w["envelope"].as_str()) {
                    (true, Some("body")) => ("CLASH_BODY", "error"),
                    (true, _) => ("CLASH_MOUNTING", "warning"),
                    _ => ("CLEARANCE", "warning"),
                };
                let mut extra = json!({"envelope": w["envelope"]});
                for k in ["overlap", "gap"] {
                    if !w[k].is_null() {
                        extra[k] = w[k].clone();
                    }
                }
                out.push(finding(
                    code,
                    sev,
                    serde_json::from_value(w["entities"].clone()).unwrap_or_default(),
                    w["message"].as_str().unwrap_or_default().to_string(),
                    extra,
                ));
            }
        }
        straights.push((e.id, sid, s));
    }
    // Eigene Kanäle untereinander (Körper), ohne direkte Nachbarn über höchstens ein Formstück.
    if want_clash {
        let mut nb: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
        for r in st.relations.values().filter(|r| r.rtype == "connects") {
            nb.entry(r.from).or_default().insert(r.to);
            nb.entry(r.to).or_default().insert(r.from);
        }
        let near = |a: &EntityId, b: &EntityId| {
            let na = nb.get(a).cloned().unwrap_or_default();
            na.contains(b) || na.iter().any(|m| nb.get(m).is_some_and(|x| x.contains(b)))
        };
        let bbox = |s: &crate::align::Straight| {
            let r = s.hull.body;
            let lo = [
                s.a[0].min(s.b[0]) - r,
                s.a[1].min(s.b[1]) - r,
                s.a[2].min(s.b[2]) - r,
            ];
            let hi = [
                s.a[0].max(s.b[0]) + r,
                s.a[1].max(s.b[1]) + r,
                s.a[2].max(s.b[2]) + r,
            ];
            (lo, hi)
        };
        for (i, (ia, sa, a)) in straights.iter().enumerate() {
            for (ib, sb, b) in straights.iter().skip(i + 1) {
                if near(ia, ib) {
                    continue;
                }
                let ((al, ah), (bl, bh)) = (bbox(a), bbox(b));
                let ov: Vec<f64> = (0..3)
                    .map(|k| ah[k].min(bh[k]) - al[k].max(bl[k]))
                    .collect();
                if ov.iter().all(|o| *o > 1e-6) {
                    out.push(finding(
                        "CLASH_BODY",
                        "error",
                        vec![sa.to_string(), sb.to_string()],
                        format!("Kanal {sa} überschneidet Kanal {sb} (Körper)"),
                        json!({"envelope": "body"}),
                    ));
                }
            }
        }
    }
    Ok((out, straights.len()))
}

fn plan_check(
    inp: &CheckRun,
    library: Option<&std::path::Path>,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let st = ctx.state;
    let ids = scope(st, inp)?;
    let mut notes = Vec::new();
    let mut found = match inp.checker {
        Checker::Topology => topology(st, &ids),
        Checker::Clash | Checker::Clearance => {
            let (f, n) = geometry(st, &ids, library, ctx.blobs, inp.checker == Checker::Clash)?;
            if n < ids.len() {
                notes.push(format!(
                    "{} von {} Elementen geprüft (gerade Kanäle; Formstücke und Bauteile folgen)",
                    n,
                    ids.len()
                ));
            }
            f
        }
        _ => return Err(CommandError::internal("Prüfer nicht verfügbar")),
    };
    found.sort_by(|a, b| {
        let k = |x: &Value| {
            (
                x["severity"] != "error",
                x["code"].to_string(),
                x["refs"].to_string(),
                x["message"].to_string(),
            )
        };
        k(a).cmp(&k(b))
    });
    found.dedup();
    let errors = found.iter().filter(|f| f["severity"] == "error").count();
    let checker = serde_json::to_value(inp.checker).unwrap_or(Value::Null);
    let pf = (ctx.new_short)("PF")?;
    let mut ops = Vec::new();
    let mut comps = BTreeMap::new();
    comps.insert(
        "check_run".to_string(),
        Component::new(1, json!({
            "checker": checker,
            "scope": {"system": inp.system, "refs": inp.refs, "elements": ids.len()},
            "summary": {"findings": found.len(), "errors": errors, "warnings": found.len() - errors},
        })),
    );
    ops.push(Op::Create {
        id: (ctx.new_id)(),
        short_id: Some(pf),
        category: "check_run".into(),
        name: None,
        components: comps,
        ref_model: None,
    });
    let mut rows = Vec::new();
    for f in &found {
        let hw = (ctx.new_short)("HW")?;
        let mut data = f.clone();
        data["run"] = json!(pf.to_string());
        data["status"] = json!("open");
        let mut comps = BTreeMap::new();
        comps.insert("finding".to_string(), Component::new(1, data.clone()));
        ops.push(Op::Create {
            id: (ctx.new_id)(),
            short_id: Some(hw),
            category: "finding".into(),
            name: None,
            components: comps,
            ref_model: None,
        });
        let mut row = json!({"id": hw.to_string()});
        if let (Value::Object(m), Value::Object(x)) = (&mut row, data) {
            m.extend(x);
        }
        rows.push(row);
    }
    let shown: Vec<Value> = rows.iter().take(50).cloned().collect();
    if rows.len() > 50 {
        notes.push(format!(
            "{} Hinweise, erste 50 gezeigt; alle mit check.list_findings",
            rows.len()
        ));
    }
    Ok(Planned {
        ops,
        result: json!({"run": pf.to_string(), "checker": checker, "elements": ids.len(),
                       "summary": {"findings": rows.len(), "errors": errors, "warnings": rows.len() - errors},
                       "findings": shown}),
        notes,
        next: vec!["check_list_findings".into()],
        ..Default::default()
    })
}
