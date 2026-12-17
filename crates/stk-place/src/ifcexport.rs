//! `ifc.export` (Paket 49): eigene Elemente als IFC4 (Profil `ch-koordination-ifc4-rv`,
//! B-10.3). Der Kern rechnet alles Fachliche (Klassen, Typen, Ports, Systeme, Körper als
//! Dreiecksnetz); der IFC-Worker schreibt nur die Datei (A14).
//!
//! Felder von Claude am 15.12.2026 im Auftrag «alles selber» festgelegt: `{path, profile?,
//! system?}`. Ohne `apply` liefert der Befehl nur den Bericht; mit `apply` schreibt er die
//! Datei. Für Agenten braucht das Schreiben eine Bestätigung (Z14 d, in der Sitzung geprüft).
//! Referenzobjekte (fremde GlobalIds) werden nie exportiert (A07, A20).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::{Entity, EntityId, Hash, State};

/// Exportprofile ab I1 (B-10.3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
pub enum ExportProfile {
    #[serde(rename = "ch-koordination-ifc4-rv")]
    ChKoordinationIfc4Rv,
    #[serde(rename = "ch-koordination-ifc43")]
    ChKoordinationIfc43,
    #[serde(rename = "revit-uebergabe")]
    RevitUebergabe,
    #[serde(rename = "archicad-uebergabe")]
    ArchicadUebergabe,
}

/// IFC-Export (Felder von Claude festgelegt, 15.12.2026).
#[command(name = "ifc.export", level = "vorschlagen", side_effect = "Datei", job = true, milestone = "I1", profiles = ["lueftung_rechnen", "interop"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IfcExport {
    /// Zieldatei `.ifc`, relativ zum Projektordner.
    pub path: String,
    /// Exportprofil; Standard `ch-koordination-ifc4-rv` (ab I1 das einzige).
    pub profile: Option<ExportProfile>,
    /// Nur dieses Teilsystem bzw. diese Anlage.
    pub system: Option<String>,
}

impl Execute for IfcExport {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal("ifc.export läuft über die Sitzung"))
    }
}

const PROFILE: &str = "ch-koordination-ifc4-rv";
static SEQ: AtomicU64 = AtomicU64::new(0);

/// Planer: Modell im Kern aufbereiten, Datei erst in `commit` über den Worker schreiben.
#[derive(Debug, Default)]
pub struct IfcExportPlanner;

#[derive(Debug)]
struct Prep {
    target: std::path::PathBuf,
    project_id: String,
}

impl ExternalPlanner for IfcExportPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: IfcExport = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if let Some(p) = inp.profile
            && p != ExportProfile::ChKoordinationIfc4Rv
        {
            return Err(CommandError::new(
                ErrorCode::E_ENUM,
                "Dieses Exportprofil folgt ab I2 (B-10.3.2)",
            )
            .field("/profile")
            .hint("ab I2; jetzt verfügbar: ch-koordination-ifc4-rv"));
        }
        let target = services.allowed_write(&inp.path, "/path", "ifc")?;
        Ok(Box::new(Prep {
            target,
            project_id: services
                .project_id
                .clone()
                .unwrap_or_else(|| "PR-0000".into()),
        }))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let prep = *prepared
            .downcast::<Prep>()
            .map_err(|_| CommandError::internal("ifc.export: falsche Vorbereitung"))?;
        let inp: IfcExport = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let model = build_model(ctx.state, &inp, &prep.project_id)?;
        let bytes =
            serde_json::to_vec(&model).map_err(|e| CommandError::internal(&e.to_string()))?;
        let hash = Hash::of_bytes(&bytes).to_hex();
        // Aufbereitetes Modell für `commit` ablegen (der Worker liest es von dort).
        let tmp = tmp_path(&hash);
        std::fs::write(&tmp, &bytes).map_err(|e| CommandError::internal(&e.to_string()))?;
        let mut report = model["report"].clone();
        report["path"] = json!(prep.target.to_string_lossy());
        report["profile"] = json!(PROFILE);
        report["schema"] = json!("IFC4");
        report["model_hash"] = json!(hash);
        // eigener Ablageort je Aufruf: gleiche Modelle in parallelen Sitzungen dürfen sich die
        // Datei nicht teilen (commit löscht sie danach)
        report["tmp"] = json!(tmp.to_string_lossy());
        Ok(Planned {
            ops: vec![],
            result: report,
            notes: vec!["Referenzobjekte (fremde GlobalIds) werden nie exportiert (A07)".into()],
            ..Default::default()
        })
    }

    fn outside_model(&self) -> bool {
        true
    }

    fn commit(
        &self,
        _input: &Value,
        result: &Value,
        services: &Services,
    ) -> Result<Value, CommandError> {
        let tmp = std::path::PathBuf::from(result["tmp"].as_str().unwrap_or_default());
        let target = result["path"].as_str().unwrap_or_default().to_string();
        let worker = services.extension("ifc").ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_WORKER_UNAVAILABLE,
                "Diese Sitzung hat keinen IFC-Worker",
            )
        })?;
        let r = worker.call_with_deadline(
            "export",
            json!({"model": tmp.to_string_lossy(), "out": target}),
            std::time::Duration::from_secs(600),
        );
        let _ = std::fs::remove_file(&tmp);
        let r = r.map_err(|mut e| {
            if e.code != ErrorCode::E_WORKER_UNAVAILABLE {
                e.code = ErrorCode::E_EXPORT_FAILED;
            }
            e
        })?;
        Ok(r)
    }
}

fn tmp_path(hash: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "stk-ifc-export-{}-{}-{}.json",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed),
        &hash[..hash.len().min(16)]
    ))
}

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

type V3 = [f64; 3];

fn v3(v: &Value) -> Option<V3> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V3) -> V3 {
    let n = dot(a, a).sqrt();
    if n < 1e-12 {
        [1.0, 0.0, 0.0]
    } else {
        mul(a, 1.0 / n)
    }
}
fn q(x: f64) -> f64 {
    let v = (x * 100.0).round() / 100.0;
    if v == 0.0 { 0.0 } else { v }
}

/// Schlauch entlang eines Pfads (Punkt, Radius) mit parallel mitgeführtem Rahmen und Deckeln;
/// Dreiecke nach aussen orientiert. Koordinaten in mm.
fn sweep(path: &[(V3, f64)], n: usize) -> (Vec<V3>, Vec<[u32; 3]>) {
    let m = path.len();
    let tangent = |i: usize| {
        if i == 0 {
            unit(sub(path[1].0, path[0].0))
        } else if i == m - 1 {
            unit(sub(path[m - 1].0, path[m - 2].0))
        } else {
            unit(sub(path[i + 1].0, path[i - 1].0))
        }
    };
    let mut verts = Vec::with_capacity(m * n + 2);
    let t0 = tangent(0);
    let mut u = cross(t0, [0.0, 0.0, 1.0]);
    if dot(u, u) < 1e-6 {
        u = cross(t0, [1.0, 0.0, 0.0]);
    }
    let mut u = unit(u);
    for (i, (c, r)) in path.iter().enumerate() {
        let t = tangent(i);
        u = unit(sub(u, mul(t, dot(u, t))));
        let v = cross(t, u);
        for k in 0..n {
            let a = 2.0 * std::f64::consts::PI * k as f64 / n as f64;
            let p = add(*c, add(mul(u, r * libm::cos(a)), mul(v, r * libm::sin(a))));
            verts.push([q(p[0]), q(p[1]), q(p[2])]);
        }
    }
    let mut tris = Vec::new();
    let idx = |i: usize, k: usize| (i * n + k % n) as u32;
    for i in 0..m - 1 {
        for k in 0..n {
            let (a, b, c, d) = (idx(i, k), idx(i, k + 1), idx(i + 1, k + 1), idx(i + 1, k));
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }
    let s = verts.len() as u32;
    let c0 = path[0].0;
    verts.push([q(c0[0]), q(c0[1]), q(c0[2])]);
    let e = verts.len() as u32;
    let c1 = path[m - 1].0;
    verts.push([q(c1[0]), q(c1[1]), q(c1[2])]);
    for k in 0..n {
        tris.push([s, idx(0, k + 1), idx(0, k)]);
        tris.push([e, idx(m - 1, k), idx(m - 1, k + 1)]);
    }
    (verts, tris)
}

struct PortIn {
    name: String,
    pos: V3,
    normal: V3,
    d: f64,
}

fn ports_of(e: &Entity) -> Vec<PortIn> {
    e.components
        .get("placement")
        .and_then(|c| c.data["ports"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| {
            Some(PortIn {
                name: p["name"].as_str()?.to_string(),
                pos: v3(&p["position"])?,
                normal: v3(&p["normal"])?,
                d: p["d"].as_f64().unwrap_or(100.0),
            })
        })
        .collect()
}

/// Körper eines Elements als Liste geschlossener Schalen.
fn shells(e: &Entity, ports: &[PortIn]) -> Vec<Value> {
    let pl = e.components.get("placement").map(|c| &c.data);
    let generator = pl.and_then(|p| p["generator"].as_str()).unwrap_or_default();
    let n_of = |d: f64| stk_geom::generators::segments(d);
    let mut paths: Vec<(Vec<(V3, f64)>, usize)> = Vec::new();
    let axis: Vec<V3> = pl
        .and_then(|p| p["axis"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(v3)
        .collect();
    let dmax = ports.iter().map(|p| p.d).fold(0.0, f64::max).max(1.0);
    if (e.category == "duct" || e.category == "pipe") && axis.len() >= 2 {
        paths.push((axis.iter().map(|p| (*p, dmax / 2.0)).collect(), n_of(dmax)));
    } else if generator == "gen:bogen_rund"
        && ports.len() == 2
        && let Some(vx) = pl.and_then(|p| v3(&p["vertex"]))
    {
        let (a, b) = (ports[0].pos, ports[1].pos);
        let steps = 12;
        let path = (0..=steps)
            .map(|i| {
                let t = i as f64 / steps as f64;
                let p = add(
                    add(mul(a, (1.0 - t) * (1.0 - t)), mul(vx, 2.0 * t * (1.0 - t))),
                    mul(b, t * t),
                );
                (p, dmax / 2.0)
            })
            .collect();
        paths.push((path, n_of(dmax)));
    } else if ports.len() == 2
        && dot(
            sub(ports[1].pos, ports[0].pos),
            sub(ports[1].pos, ports[0].pos),
        ) > 1.0
    {
        paths.push((
            vec![
                (ports[0].pos, ports[0].d / 2.0),
                (ports[1].pos, ports[1].d / 2.0),
            ],
            n_of(dmax),
        ));
    } else if ports.len() >= 2 {
        let c = mul(
            ports.iter().fold([0.0; 3], |s, p| add(s, p.pos)),
            1.0 / ports.len() as f64,
        );
        for p in ports {
            if dot(sub(p.pos, c), sub(p.pos, c)) > 1.0 {
                paths.push((vec![(c, p.d / 2.0), (p.pos, p.d / 2.0)], n_of(p.d)));
            }
        }
    } else if let Some(p) = ports.first() {
        let l = (p.d / 2.0).max(100.0);
        paths.push((
            vec![
                (sub(p.pos, mul(unit(p.normal), l)), p.d / 2.0),
                (p.pos, p.d / 2.0),
            ],
            n_of(p.d),
        ));
    }
    paths
        .iter()
        .map(|(p, n)| {
            let (v, t) = sweep(p, *n);
            json!({"vertices": v, "triangles": t})
        })
        .collect()
}

/// IFC-Klasse und PredefinedType nach B-10.3.3.
fn ifc_class(
    e: &Entity,
    generator: &str,
    piping: bool,
) -> (&'static str, &'static str, Option<String>) {
    match e.category.as_str() {
        "duct" => ("IfcDuctSegment", "RIGIDSEGMENT", None),
        "pipe" => ("IfcPipeSegment", "RIGIDSEGMENT", None),
        "fitting" => {
            let p = match generator {
                "gen:bogen_rund" => "BEND",
                "gen:sattel_rund" | "gen:t_stueck_rund" => "JUNCTION",
                "gen:reduktion_rund" => "TRANSITION",
                "gen:endkappe_rund" => "OBSTRUCTION",
                g if g.starts_with("gen:verbinder") => "CONNECTOR",
                _ => "USERDEFINED",
            };
            let ot = (p == "USERDEFINED").then(|| generator.trim_start_matches("gen:").to_string());
            (
                if piping {
                    "IfcPipeFitting"
                } else {
                    "IfcDuctFitting"
                },
                p,
                ot,
            )
        }
        "terminal" => ("IfcAirTerminal", "DIFFUSER", None),
        "fire_damper" => ("IfcDamper", "FIREDAMPER", None),
        "damper" => ("IfcDamper", "CONTROLDAMPER", None),
        "vav" => ("IfcAirTerminalBox", "VARIABLEFLOWPRESSUREINDEPENDANT", None),
        "silencer" => ("IfcDuctSilencer", "ROUND", None),
        "valve" => ("IfcValve", "REGULATING", None),
        "measuring_point" => ("IfcFlowMeter", "USERDEFINED", Some("Messstelle".into())),
        other => ("IfcFlowController", "USERDEFINED", Some(other.to_string())),
    }
}

/// Teilsystem → (Rohrnetz?, IfcDistributionSystemEnum). Luft = VENTILATION; Wasser/Glykol sagen
/// nicht, ob geheizt oder gekühlt wird → NOTDEFINED (kein geratener Wert).
fn system_kind(st: &State, sub: &EntityId) -> (bool, &'static str) {
    let Some(e) = st.entity(sub) else {
        return (false, "VENTILATION");
    };
    let kind = e
        .components
        .get("subsystem")
        .and_then(|c| c.data["kind"].as_str())
        .unwrap_or_default();
    let medium = st
        .relations
        .values()
        .filter(|r| r.rtype == "part_of" && r.from == *sub)
        .filter_map(|r| st.entity(&r.to))
        .find_map(|p| {
            p.components
                .get("plant")
                .and_then(|c| c.data["medium"].as_str())
        })
        .unwrap_or("air");
    let piping = matches!(kind, "VL" | "RL" | "KON");
    let enum_ = match (kind, medium) {
        ("KON", _) => "DRAINAGE",
        (_, "air") => "VENTILATION",
        (_, "wastewater") => "WASTEWATER",
        (_, "drinking_water") => "DOMESTICCOLDWATER",
        (_, "refrigerant") => "REFRIGERATION",
        _ => "NOTDEFINED",
    };
    (piping, enum_)
}

fn subsystem_of(st: &State, id: &EntityId) -> Option<EntityId> {
    st.relations
        .values()
        .filter(|r| r.rtype == "part_of" && r.from == *id)
        .map(|r| r.to)
        .find(|t| st.entity(t).is_some_and(|e| e.category == "subsystem"))
}

#[allow(clippy::too_many_lines)]
fn build_model(st: &State, inp: &IfcExport, project_id: &str) -> Result<Value, CommandError> {
    // Umfang
    let scope: Option<BTreeSet<EntityId>> = match &inp.system {
        Some(sys) => {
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
            Some(
                st.relations
                    .values()
                    .filter(|r| r.rtype == "part_of" && subs.contains(&r.to))
                    .map(|r| r.from)
                    .collect(),
            )
        }
        None => None,
    };
    // Geschosse
    let levels = stk_core::reads::level_elevations(st);
    let storeys: Vec<Value> = levels
        .iter()
        .map(|(e, _, f)| {
            json!({"uuid": e.id.0.to_string(), "name": e.name.clone().unwrap_or_else(|| label(e)),
                                "elevation": q(f.unwrap_or(0.0) * 1000.0)})
        })
        .collect();
    let storey_of = |z: f64| -> Option<String> {
        levels
            .iter()
            .filter(|(_, _, f)| f.is_some_and(|f| f * 1000.0 <= z + 1e-3))
            .max_by(|a, b| a.2.unwrap_or(0.0).total_cmp(&b.2.unwrap_or(0.0)))
            .or_else(|| levels.first())
            .map(|(e, _, _)| e.id.0.to_string())
    };
    let mut elements = Vec::new();
    let mut types: BTreeMap<String, Value> = BTreeMap::new();
    let mut systems: BTreeMap<EntityId, Vec<String>> = BTreeMap::new();
    let mut port_count = 0usize;
    let mut skipped_ref = 0usize;
    let mut skipped_geom: Vec<String> = Vec::new();
    let mut exported: BTreeSet<EntityId> = BTreeSet::new();
    for e in st.entities.values() {
        if e.ref_model.is_some() {
            if e.components.contains_key("catalog_item") || e.components.contains_key("placement") {
                skipped_ref += 1;
            }
            continue;
        }
        let Some(item) = e.components.get("catalog_item") else {
            continue;
        };
        if scope.as_ref().is_some_and(|s| !s.contains(&e.id)) {
            continue;
        }
        let ports = ports_of(e);
        let generator = e
            .components
            .get("placement")
            .and_then(|c| c.data["generator"].as_str())
            .unwrap_or_default()
            .to_string();
        let geom = shells(e, &ports);
        if geom.is_empty() {
            skipped_geom.push(label(e));
            continue;
        }
        let sub = subsystem_of(st, &e.id);
        let (sub_piping, system_type) = sub.map_or((false, "VENTILATION"), |x| system_kind(st, &x));
        let piping = sub_piping || e.category == "pipe";
        let (class, pt, ot) = ifc_class(e, &generator, piping);
        let zmid = ports.iter().map(|p| p.pos[2]).sum::<f64>() / ports.len().max(1) as f64;
        let type_key = item.data["type"]
            .as_str()
            .unwrap_or_default()
            .trim_start_matches("lib:")
            .to_string();
        let article = item.data["article"].clone();
        // IfcFlowController hat keinen instanziierbaren Typ (IfcFlowControllerType ist abstrakt).
        let type_id = (class != "IfcFlowController").then(|| format!("{class}|{type_key}"));
        if let Some(tid) = &type_id {
            types.entry(tid.clone()).or_insert_with(|| {
                json!({"key": type_key, "entity_class": class, "class": format!("{class}Type"),
                       "predefined_type": pt, "name": type_key})
            });
        }
        if let Some(sys) = sub {
            systems.entry(sys).or_default().push(e.id.0.to_string());
        }
        port_count += ports.len();
        exported.insert(e.id);
        elements.push(json!({
            "uuid": e.id.0.to_string(),
            "name": label(e),
            "class": class,
            "predefined_type": pt,
            "object_type": ot,
            "storey": storey_of(zmid),
            "type": type_id,
            "article": article,
            "size": item.data["size"],
            "port_type": if piping { "PIPE" } else { "DUCT" },
            "system_type": system_type,
            "shells": geom,
            "ports": ports.iter().map(|p| json!({"name": p.name,
                "position": [q(p.pos[0]), q(p.pos[1]), q(p.pos[2])],
                "normal": [q(p.normal[0]), q(p.normal[1]), q(p.normal[2])], "d": q(p.d)})).collect::<Vec<_>>(),
            "psets": {"STK_Herkunft": {"Kennung": label(e), "ProjectId": project_id, "Katalogtyp": item.data["type"]}},
        }));
    }
    // Verbindungen zwischen exportierten Elementen
    let mut connections: Vec<Value> = st
        .relations
        .values()
        .filter(|r| r.rtype == "connects" && exported.contains(&r.from) && exported.contains(&r.to))
        .filter_map(|r| {
            Some(json!([
                r.from.0.to_string(),
                r.from_part.clone()?,
                r.to.0.to_string(),
                r.to_part.clone()?
            ]))
        })
        .collect();
    connections.sort_by_key(ToString::to_string);
    let systems: Vec<Value> = systems
        .into_iter()
        .filter_map(|(sid, mut els)| {
            let e = st.entity(&sid)?;
            els.sort();
            Some(json!({"uuid": sid.0.to_string(), "name": e.name.clone().unwrap_or_else(|| label(e)),
                        "kennung": label(e), "system_type": system_kind(st, &sid).1, "elements": els}))
        })
        .collect();
    let types: Vec<Value> = types
        .into_iter()
        .map(|(k, mut v)| {
            v["id"] = json!(k);
            v
        })
        .collect();
    let mut entries = Vec::new();
    if skipped_ref > 0 {
        entries.push(json!({"code": "referenz_nicht_exportiert", "level": "info", "count": skipped_ref, "sample": []}));
    }
    if !skipped_geom.is_empty() {
        entries.push(
            json!({"code": "ohne_geometrie", "level": "warning", "count": skipped_geom.len(),
                            "sample": skipped_geom.iter().take(5).collect::<Vec<_>>()}),
        );
    }
    let state_hash = st.state_hash().to_hex();
    Ok(json!({
        "format": "struktura-ifc-export", "format_version": 1,
        "schema": "IFC4", "profile": PROFILE, "profile_version": 1,
        "project": {"id": project_id, "name": project_id},
        "state": &state_hash[..16],
        "storeys": storeys,
        "types": types,
        "elements": elements,
        "systems": systems,
        "connections": connections,
        "report": {
            "elements": exported.len(), "types": 0, "systems": 0,
            "ports": port_count, "connections": 0, "state": &state_hash[..16],
            "report": {"entries": entries}
        }
    }))
    .map(|mut m| {
        m["report"]["systems"] = json!(m["systems"].as_array().map_or(0, Vec::len));
        m["report"]["connections"] = json!(m["connections"].as_array().map_or(0, Vec::len));
        m["report"]["types"] = json!(m["types"].as_array().map_or(0, Vec::len));
        m
    })
}
