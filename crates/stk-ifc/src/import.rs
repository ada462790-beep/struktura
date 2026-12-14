//! `ifc.import` im Modus `reference` (C §6.6, A20): je IFC-Objekt eine schreibgeschützte
//! Referenzentität mit `provenance`, Meshes und Psets als inhaltsadressierte Blobs.
//!
//! Der Worker liest und trianguliert (A14); Abbildung auf Kategorien und Kurz-IDs (R11),
//! abgeleitete UUIDs, Geschosszuordnung und das Changeset entstehen hier, im Rust-Kern.

use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::cmds::{Blob, PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_core::ops::Op;
use stk_model::{Component, EntityId, Hash, State};

use crate::EXTENSION;

/// Modus des Imports.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportMode {
    /// Nur lesend, IFC-GlobalIds bleiben.
    #[default]
    Reference,
    /// Eigene Entitäten mit neuer GlobalId.
    Native,
}

/// Fachbereich des Modells.
#[derive(Debug, Clone, Copy, Deserialize, serde::Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Discipline {
    Architecture,
    Structure,
    Hvac,
    Plumbing,
    Electrical,
    Other,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LevelMapping {
    #[default]
    Auto,
    ByName,
    ByElevation,
    None,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Georef {
    #[default]
    FromFile,
    Project,
    None,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportOptions {
    #[serde(default)]
    pub level_mapping: LevelMapping,
    pub include_classes: Option<Vec<String>>,
    pub exclude_classes: Option<Vec<String>>,
    #[serde(default)]
    pub georef: Georef,
}

/// Importiert eine IFC-Datei als Referenzmodell (Standard) oder als eigene Entitäten.
#[command(name = "ifc.import", level = "vorschlagen", side_effect = "Vorschlag", job = true, milestone = "I1", profiles = ["lueftung_rechnen", "interop"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IfcImport {
    /// Pfad in einem freigegebenen Projektordner.
    #[schemars(length(min = 1, max = 4096))]
    pub path: String,
    /// reference: nur lesend, IFC-GlobalIds bleiben; native: eigene Entitäten mit neuer GlobalId.
    #[serde(default)]
    pub mode: ImportMode,
    pub discipline: Option<Discipline>,
    pub options: Option<ImportOptions>,
}

impl Execute for IfcImport {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::new(
            ErrorCode::E_INTERNAL,
            "ifc.import läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Ein Objekt aus der Worker-Ausgabe.
#[derive(Debug, Clone, Deserialize)]
pub struct IfcObject {
    pub global_id: String,
    pub ifc_class: String,
    pub name: Option<String>,
    pub predefined_type: Option<String>,
    pub storey: Option<String>,
    #[serde(default)]
    pub psets: Value,
    pub mesh: Option<Mesh>,
    pub elevation: Option<String>,
    pub grid_axes: Option<Vec<GridAxis>>,
}

/// Dreiecksnetz in Weltkoordinaten der Datei: Ecken in 0,01 mm (A17).
#[derive(Debug, Clone, Deserialize)]
pub struct Mesh {
    pub v: Vec<i64>,
    pub f: Vec<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GridAxis {
    pub tag: Option<String>,
    pub start: Vec<i64>,
    pub end: Vec<i64>,
}

/// Was `prepare` liefert.
#[derive(Debug)]
pub struct ImportData {
    pub summary: Value,
    pub objects: Vec<IfcObject>,
    pub source_hash: Hash,
    pub name: String,
}

/// Kategorie und Kurz-ID-Präfix (R11) je IFC-Klasse. Ohne Präfix: `ifc_object` ohne Namen
/// (Ansprache über Abfrage oder UUID; der IFC-Name steht in `provenance`).
pub fn category_of(
    ifc_class: &str,
    predefined: Option<&str>,
) -> (&'static str, Option<&'static str>) {
    match ifc_class {
        "IfcWall" | "IfcWallStandardCase" | "IfcWallElementedCase" | "IfcCurtainWall" => {
            ("wall", Some("WD"))
        }
        "IfcSlab" | "IfcSlabStandardCase" | "IfcSlabElementedCase"
            if predefined == Some("ROOF") =>
        {
            ("roof", Some("DA"))
        }
        "IfcSlab" | "IfcSlabStandardCase" | "IfcSlabElementedCase" => ("slab", Some("DE")),
        "IfcRoof" => ("roof", Some("DA")),
        "IfcColumn" | "IfcColumnStandardCase" => ("column", Some("ST")),
        "IfcBeam" | "IfcBeamStandardCase" => ("beam", Some("TR")),
        "IfcStair" | "IfcStairFlight" => ("stair", Some("TP")),
        "IfcOpeningElement" | "IfcOpeningStandardCase" => ("opening", Some("OE")),
        "IfcDoor" | "IfcDoorStandardCase" => ("door", Some("TU")),
        "IfcWindow" | "IfcWindowStandardCase" => ("window", Some("FE")),
        "IfcCovering" if predefined == Some("CEILING") => ("suspended_ceiling", Some("AD")),
        "IfcSpace" => ("space", Some("RM")),
        _ => ("ifc_object", None),
    }
}

/// UUID der Referenzentität aus Referenzmodell-ID und GlobalId (A20): stabil beim Reimport.
pub fn derived_id(ref_model: &EntityId, global_id: &str) -> EntityId {
    let mut buf = Vec::with_capacity(48);
    buf.extend_from_slice(b"stk-ref/");
    buf.extend_from_slice(ref_model.0.as_bytes());
    buf.extend_from_slice(global_id.as_bytes());
    let h = Hash::of_bytes(&buf);
    let mut b = [0u8; 16];
    b.copy_from_slice(&h.0[..16]);
    EntityId(uuid::Builder::from_custom_bytes(b).into_uuid())
}

/// Mesh als Blob: `STKMESH1`, Anzahl Ecken und Dreiecke (u32 LE), Ecken (i64 LE, 0,01 mm),
/// Indizes (u32 LE).
pub fn mesh_blob(m: &Mesh) -> Blob {
    let mut d = Vec::with_capacity(16 + m.v.len() * 8 + m.f.len() * 4);
    d.extend_from_slice(b"STKMESH1");
    d.extend_from_slice(&((m.v.len() / 3) as u32).to_le_bytes());
    d.extend_from_slice(&((m.f.len() / 3) as u32).to_le_bytes());
    for x in &m.v {
        d.extend_from_slice(&x.to_le_bytes());
    }
    for i in &m.f {
        d.extend_from_slice(&i.to_le_bytes());
    }
    Blob::new("application/x-stk-mesh", d)
}

/// Ecken in 0,01 mm und Dreiecke eines Mesh-Blobs.
pub type MeshData = (Vec<[i64; 3]>, Vec<[u32; 3]>);

/// Liest einen Mesh-Blob zurück (Ecken in 0,01 mm, Dreiecke).
pub fn mesh_from_blob(d: &[u8]) -> Option<MeshData> {
    if d.len() < 16 || &d[..8] != b"STKMESH1" {
        return None;
    }
    let nv = u32::from_le_bytes(d[8..12].try_into().ok()?) as usize;
    let nt = u32::from_le_bytes(d[12..16].try_into().ok()?) as usize;
    if d.len() != 16 + nv * 24 + nt * 12 {
        return None;
    }
    let mut v = Vec::with_capacity(nv);
    let mut o = 16;
    for _ in 0..nv {
        let mut p = [0i64; 3];
        for c in &mut p {
            *c = i64::from_le_bytes(d[o..o + 8].try_into().ok()?);
            o += 8;
        }
        v.push(p);
    }
    let mut t = Vec::with_capacity(nt);
    for _ in 0..nt {
        let mut p = [0u32; 3];
        for c in &mut p {
            *c = u32::from_le_bytes(d[o..o + 4].try_into().ok()?);
            o += 4;
        }
        t.push(p);
    }
    Some((v, t))
}

/// Länge in 0,01 mm als String nach A08.
fn mm(v: i64) -> String {
    let s = format!("{:.2}", v as f64 / 100.0);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s} mm")
}

fn bbox(m: &Mesh) -> Option<Value> {
    if m.v.len() < 3 {
        return None;
    }
    let mut lo = [i64::MAX; 3];
    let mut hi = [i64::MIN; 3];
    for p in m.v.chunks_exact(3) {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    Some(json!({"min": lo.map(mm), "max": hi.map(mm)}))
}

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Frist für den Worker-Lauf eines Imports (Z03: 150 MB < 90 s; Reserve für langsame Rechner).
fn import_deadline() -> Duration {
    std::env::var("STK_IFCD_IMPORT_DEADLINE_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .map_or(Duration::from_secs(600), Duration::from_secs)
}

/// Planer für `ifc.import`, eingehängt in `Session::planners`.
#[derive(Debug, Default)]
pub struct IfcImportPlanner;

impl ExternalPlanner for IfcImportPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        progress: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: IfcImport = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if inp.mode == ImportMode::Native {
            return Err(CommandError::validation(
                "/mode",
                "mode «native» ist noch nicht gebaut; Referenzimport mit mode «reference»",
            )
            .hint("Ohne mode importieren (Standard reference)."));
        }
        let path = services.allowed_read(&inp.path, "/path")?;
        let worker = services.extension(EXTENSION).ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_WORKER_UNAVAILABLE,
                "Diese Sitzung hat keinen IFC-Worker",
            )
        })?;
        progress.set("hash", 0, None);
        let bytes = std::fs::read(&path).map_err(|e| {
            CommandError::new(
                ErrorCode::E_IMPORT_FAILED,
                format!("Datei nicht lesbar: {e}"),
            )
            .field("/path")
        })?;
        let source_hash = Hash::of_bytes(&bytes);
        drop(bytes);
        let out: PathBuf = std::env::temp_dir().join(format!(
            "stk-ifc-import-{}-{}-{}.jsonl",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed),
            &source_hash.to_hex()[..12]
        ));
        progress.set("parse", 0, None);
        let opts = inp.options.clone().unwrap_or_default();
        let summary = worker.call_with_deadline(
            "import",
            json!({
                "path": path.to_string_lossy(),
                "out": out.to_string_lossy(),
                "include_classes": opts.include_classes,
                "exclude_classes": opts.exclude_classes,
            }),
            import_deadline(),
        );
        let read = summary.and_then(|summary| {
            let total = summary["objects"].as_u64();
            progress.set("read", 0, total);
            let f = std::fs::File::open(&out).map_err(|e| {
                CommandError::new(ErrorCode::E_IMPORT_FAILED, format!("Worker-Ausgabe: {e}"))
            })?;
            let mut objects = Vec::new();
            for (i, line) in std::io::BufReader::new(f).lines().enumerate() {
                let line =
                    line.map_err(|e| CommandError::new(ErrorCode::E_IMPORT_FAILED, e.to_string()))?;
                let o: IfcObject = serde_json::from_str(&line).map_err(|e| {
                    CommandError::new(
                        ErrorCode::E_IMPORT_FAILED,
                        format!("Worker-Ausgabe Zeile {}: {e}", i + 1),
                    )
                })?;
                objects.push(o);
                if i % 1000 == 0 {
                    progress.set("read", i as u64, total);
                }
            }
            Ok((summary, objects))
        });
        let _ = std::fs::remove_file(&out);
        let (summary, mut objects) = read?;
        objects.sort_by(|a, b| a.global_id.cmp(&b.global_id));
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "ifc".into());
        progress.set("plan", 0, Some(objects.len() as u64));
        Ok(Box::new(ImportData {
            summary,
            objects,
            source_hash,
            name,
        }))
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: IfcImport = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let data = prepared
            .downcast::<ImportData>()
            .map_err(|_| CommandError::internal("ifc.import: falsche vorbereitete Daten"))?;
        plan_reference(&inp, *data, ctx)
    }
}

fn level_map(
    st: &State,
    mapping: LevelMapping,
    ifc_name: Option<&str>,
    elevation_mm: Option<f64>,
) -> Option<String> {
    let own = stk_core::reads::level_elevations(st);
    let by_name = || {
        own.iter()
            .find(|(e, _, _)| e.name.as_deref().is_some_and(|n| Some(n) == ifc_name))
            .and_then(|(e, _, _)| e.short_id.map(|s| s.to_string()))
    };
    let by_elev = || {
        let z = elevation_mm? / 1000.0;
        own.iter()
            .find(|(_, _, f)| f.is_some_and(|f| (f - z).abs() < 0.0005))
            .and_then(|(e, _, _)| e.short_id.map(|s| s.to_string()))
    };
    match mapping {
        LevelMapping::None => None,
        LevelMapping::ByName => by_name(),
        LevelMapping::ByElevation => by_elev(),
        LevelMapping::Auto => by_name().or_else(by_elev),
    }
}

fn parse_mm(s: Option<&str>) -> Option<f64> {
    s?.strip_suffix(" mm")?.parse().ok()
}

fn plan_reference(
    inp: &IfcImport,
    data: ImportData,
    ctx: &mut PlanCtx<'_>,
) -> Result<Planned, CommandError> {
    let st = ctx.state;
    if st
        .entities
        .values()
        .any(|e| e.category == "ref_model" && e.name.as_deref() == Some(&data.name))
    {
        return Err(CommandError::validation(
            "/path",
            &format!("Referenzmodell «{}» gibt es schon", data.name),
        )
        .hint("Eine neue Fassung lädt ref_model.reload (I2); sonst die Datei umbenennen."));
    }
    let opts = inp.options.clone().unwrap_or_default();
    let s = &data.summary;
    let rm_id = (ctx.new_id)();
    let mut ops = Vec::with_capacity(data.objects.len() + 1);
    let mut blobs: BTreeMap<Hash, Blob> = BTreeMap::new();

    // Geschosse: Zuordnung zu eigenen Geschossen nach level_mapping.
    let mut levels = Vec::new();
    let mut level_table = Vec::new();
    for o in data
        .objects
        .iter()
        .filter(|o| o.ifc_class == "IfcBuildingStorey")
    {
        let el = parse_mm(o.elevation.as_deref());
        let mapped = level_map(st, opts.level_mapping, o.name.as_deref(), el);
        levels.push((
            el.unwrap_or(0.0),
            o.global_id.clone(),
            json!({
                "ifc_name": o.name,
                "elevation": el.map(|v| json!({"value": v, "unit": "mm"})),
                "mapped_to": mapped,
            }),
        ));
        level_table.push(json!({"global_id": o.global_id, "mapped_to": mapped}));
    }
    levels.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let levels: Vec<Value> = levels.into_iter().map(|l| l.2).collect();

    let mut rm = json!({
        "mode": "reference",
        "source": inp.path,
        "source_hash": data.source_hash.to_string(),
        "schema": s["header"]["schema"],
        "unit_scale": s["unit_scale"],
        "levels": level_table,
        "transform": null,
    });
    if let Some(d) = inp.discipline {
        rm["discipline"] = serde_json::to_value(d).unwrap_or(Value::Null);
    }
    if opts.georef == Georef::FromFile && !s["georef"].is_null() {
        rm["georef"] = s["georef"].clone();
    }
    let mut comps = BTreeMap::new();
    comps.insert("ref_model".to_string(), Component::new(1, rm));
    ops.push(Op::Create {
        id: rm_id,
        short_id: None,
        category: "ref_model".into(),
        name: Some(data.name.clone()),
        components: comps,
        ref_model: None,
    });

    let mut created = 0usize;
    let mut no_geom: BTreeMap<String, (u64, Vec<String>)> = BTreeMap::new();
    for o in &data.objects {
        let (category, prefix) = category_of(&o.ifc_class, o.predefined_type.as_deref());
        let mut prov = json!({
            "mode": "reference",
            "ref_model": rm_id.0.to_string(),
            "global_id": o.global_id,
            "ifc_class": o.ifc_class,
            "source_hash": data.source_hash.to_string(),
        });
        if let Some(n) = &o.name {
            prov["ifc_name"] = json!(n);
        }
        if let Some(p) = &o.predefined_type {
            prov["predefined_type"] = json!(p);
        }
        if let Some(sg) = &o.storey {
            prov["storey"] = json!(sg);
        }
        if let Some(e) = &o.elevation {
            prov["elevation"] = json!(e);
        }
        if o.psets.as_object().is_some_and(|m| !m.is_empty()) {
            let bytes = stk_foundation::canon::to_canonical_bytes(&o.psets)
                .map_err(|e| CommandError::internal(&e.to_string()))?;
            let b = Blob::new("application/json", bytes);
            prov["psets"] = json!(b.hash.to_string());
            blobs.entry(b.hash).or_insert(b);
        }
        let mut comps = BTreeMap::new();
        comps.insert("provenance".to_string(), Component::new(1, prov));
        match &o.mesh {
            Some(m) if !m.f.is_empty() => {
                let b = mesh_blob(m);
                comps.insert(
                    "ref_geometry".to_string(),
                    Component::new(
                        1,
                        json!({
                            "mesh": b.hash.to_string(),
                            "triangles": m.f.len() / 3,
                            "bbox": bbox(m),
                        }),
                    ),
                );
                blobs.entry(b.hash).or_insert(b);
            }
            _ if prefix.is_some() => {
                let e = no_geom.entry(o.ifc_class.clone()).or_default();
                e.0 += 1;
                if e.1.len() < 3 {
                    e.1.push(o.name.clone().unwrap_or_else(|| o.global_id.clone()));
                }
            }
            _ => {}
        }
        if let Some(ax) = &o.grid_axes {
            let axes: Vec<Value> = ax
                .iter()
                .filter(|a| a.start.len() == 3 && a.end.len() == 3)
                .map(|a| {
                    json!({
                        "tag": a.tag,
                        "start": a.start.iter().map(|v| mm(*v)).collect::<Vec<_>>(),
                        "end": a.end.iter().map(|v| mm(*v)).collect::<Vec<_>>(),
                    })
                })
                .collect();
            comps.insert("grid_axes".to_string(), Component::new(1, json!(axes)));
        }
        let short_id = match prefix {
            Some(p) => Some((ctx.new_short)(p)?),
            None => None,
        };
        ops.push(Op::Create {
            id: derived_id(&rm_id, &o.global_id),
            short_id,
            category: category.into(),
            name: if short_id.is_some() {
                o.name.clone()
            } else {
                None
            },
            components: comps,
            ref_model: Some(rm_id),
        });
        created += 1;
    }

    let mut entries: Vec<Value> = s["report"].as_array().cloned().unwrap_or_default();
    for (cls, (n, sample)) in &no_geom {
        if !entries.iter().any(|e| e["ifc_class"] == json!(cls)) {
            entries.push(json!({"code": "W_IFC_GEOMETRY_FALLBACK", "ifc_class": cls, "count": n, "sample": sample}));
        }
    }
    if !data.objects.iter().any(|o| o.ifc_class == "IfcSpace") {
        entries.push(
            json!({"code": "W_IFC_NO_SPACES", "ifc_class": "IfcSpace", "count": 0, "sample": []}),
        );
    }
    let warnings: u64 = entries
        .iter()
        .map(|e| e["count"].as_u64().unwrap_or(0).max(1))
        .sum();
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for o in &data.objects {
        *counts.entry(o.ifc_class.clone()).or_default() += 1;
    }
    let mut untrusted = vec!["/header/application".to_string()];
    untrusted.extend((0..levels.len()).map(|i| format!("/levels/{i}/ifc_name")));
    for (i, e) in entries.iter().enumerate() {
        let n = e["sample"].as_array().map_or(0, Vec::len);
        untrusted.extend((0..n).map(|j| format!("/report/entries/{i}/sample/{j}")));
    }
    let mut header = s["header"].clone();
    if let Value::Object(h) = &mut header {
        h.retain(|k, _| matches!(k.as_str(), "schema" | "application" | "file_size"));
    }
    Ok(Planned {
        ops,
        result: json!({
            "ref_model": data.name,
            "header": header,
            "counts": counts,
            "levels": levels,
            "report": {"warnings": warnings, "entries": entries},
            "unit_scale": s["unit_scale"],
            "entities": created,
        }),
        blobs: blobs.into_values().collect(),
        untrusted,
    })
}
