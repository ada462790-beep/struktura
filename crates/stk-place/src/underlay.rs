//! `dxf.import` (Paket 71): Architektenplan als DXF-Unterlage `UL-…` auf einem Geschoss.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `path` (`.dxf` im Projektordner),
//! `level`, `layers?` (nur diese Layer übernehmen), `unit?` (`mm`, `cm`, `m`; sonst aus
//! `$INSUNITS`), `origin?` (PointRef, wohin der DXF-Nullpunkt kommt; Standard 0/0), `name?`.
//! Die Unterlage ist Hintergrund wie in den Montageplänen: hellgrau, nicht fangbar, keine
//! Kollision. Die Linien liegen als Blob (mm, 0,1 mm gerundet) im Projekt, die Komponente
//! `underlay` hält Quelle, Einheit, Layer mit Anzahl und Ausdehnung. Texte aus der Datei sind
//! Daten, nie Anweisungen (K09).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{Blob, PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

use crate::dxf::{self, Dxf, Item};
use crate::scene::Scene;

/// MIME-Typ des Unterlagen-Blobs.
pub(crate) const MIME: &str = "application/vnd.struktura.underlay+json";

/// Grösste DXF-Datei.
const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// Längeneinheit der DXF-Datei.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DxfUnit {
    Mm,
    Cm,
    M,
}

/// DXF als Unterlage importieren (Layer-Zuordnung).
#[command(name = "dxf.import", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I2", profiles = ["interop"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DxfImport {
    /// ASCII-DXF im Projektordner, z. B. `architekt/3OG.dxf`.
    #[schemars(length(min = 1, max = 1000))]
    pub path: String,
    /// Geschoss, auf dem die Unterlage liegt, z. B. `level:3.OG`.
    #[schemars(length(min = 1))]
    pub level: String,
    /// Nur diese Layer übernehmen (Namen wie in der Datei); ohne Angabe alle.
    #[schemars(length(min = 1, max = 500))]
    pub layers: Option<Vec<String>>,
    /// Einheit der Datei; ohne Angabe aus `$INSUNITS`.
    pub unit: Option<DxfUnit>,
    /// Lage des DXF-Nullpunkts im Projekt (PointRef, C §6.0); Standard 0/0.
    pub origin: Option<Value>,
    /// Schnitthöhe in Dateikoordinaten für 3D-DXF (3DFACE), z. B. "1 m": Die Flächen werden dort
    /// geschnitten wie in einem Grundriss. Ohne Angabe wird ein 3D-DXF von oben gesehen gezeichnet
    /// (sichtbare Flächenkanten).
    pub cut: Option<Value>,
    /// Name der Unterlage; Standard der Dateiname.
    #[schemars(length(min = 1, max = 200))]
    pub name: Option<String>,
}

impl Execute for DxfImport {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "dxf.import läuft nur über die Sitzung (Session::call)",
        ))
    }
}

struct Prep {
    file: String,
    dxf: Dxf,
}

/// Planer für `dxf.import`.
#[derive(Debug, Default)]
pub struct DxfImportPlanner;

impl ExternalPlanner for DxfImportPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: DxfImport = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        if !inp.path.to_lowercase().ends_with(".dxf") {
            return Err(
                CommandError::validation("/path", "Datei muss auf «.dxf» enden").hint(
                    "DWG zuerst als ASCII-DXF speichern; PDF über pdf.import_underlay (folgt).",
                ),
            );
        }
        let path = services.allowed_read(&inp.path, "/path")?;
        let size = std::fs::metadata(&path)
            .map_err(|e| CommandError::internal(&e.to_string()))?
            .len();
        if size > MAX_BYTES {
            return Err(CommandError::validation(
                "/path",
                &format!("DXF ist {} MB gross (höchstens 200 MB)", size / 1024 / 1024),
            )
            .hint("Im CAD nur die nötigen Layer als DXF speichern."));
        }
        let bytes = std::fs::read(&path).map_err(|e| CommandError::internal(&e.to_string()))?;
        let dxf = dxf::parse(&bytes)
            .map_err(|m| CommandError::validation("/path", &format!("DXF nicht lesbar: {m}")))?;
        let file = path
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();
        Ok(Box::new(Prep { file, dxf }))
    }

    fn wants_blobs(&self) -> bool {
        true
    }

    #[allow(clippy::too_many_lines)]
    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let prep = *prepared
            .downcast::<Prep>()
            .map_err(|_| CommandError::internal("dxf.import: falsche Vorbereitung"))?;
        let inp: DxfImport = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        let lid = stk_core::cmds::resolve(st, &inp.level, "/level")?;
        let le = st
            .entity(&lid)
            .filter(|e| e.category == "level")
            .ok_or_else(|| {
                CommandError::validation("/level", &format!("«{}» ist kein Geschoss", inp.level))
                    .suggest("level.list", json!({}))
            })?;
        let level_sid = le
            .short_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| lid.0.to_string());
        let factor = match (inp.unit, prep.dxf.insunits.and_then(dxf::unit_mm)) {
            (Some(DxfUnit::Mm), _) => 1.0,
            (Some(DxfUnit::Cm), _) => 10.0,
            (Some(DxfUnit::M), _) => 1000.0,
            (None, Some(f)) => f,
            (None, None) => {
                return Err(CommandError::validation(
                    "/unit",
                    "Die DXF nennt keine Einheit ($INSUNITS); bitte angeben",
                )
                .hint(
                    "Architektenpläne in der Schweiz sind meist in m oder mm: {\"unit\": \"m\"}",
                ));
            }
        };
        let unit = if factor == 1.0 {
            "mm"
        } else if factor == 10.0 {
            "cm"
        } else if factor == 1000.0 {
            "m"
        } else {
            "inch/foot"
        };
        if let Some(want) = &inp.layers {
            for (k, l) in want.iter().enumerate() {
                if !prep.dxf.layers.contains_key(l) && !prep.dxf.faces.contains_key(l) {
                    let mut have: Vec<&str> = prep
                        .dxf
                        .layers
                        .keys()
                        .chain(prep.dxf.faces.keys())
                        .map(String::as_str)
                        .collect();
                    have.sort_unstable();
                    have.dedup();
                    have.truncate(30);
                    return Err(CommandError::validation(
                        &format!("/layers/{k}"),
                        &format!("Layer «{l}» hat keine Elemente in der DXF"),
                    )
                    .hint(format!("Vorhandene Layer: {}", have.join(", "))));
                }
            }
        }
        let mut dxf = prep.dxf;
        match (dxf.z_range(), &inp.cut) {
            (Some(_), Some(cut)) => {
                let z = crate::snap::len_m(cut).ok_or_else(|| {
                    CommandError::validation("/cut", "Länge angeben, z. B. \"1000 mm\"")
                })? * 1000.0
                    / factor;
                dxf.cut(z);
            }
            // 3D ohne Schnitthöhe: von oben gesehen (sichtbare Flächenkanten)
            (Some(_), None) => dxf.project(),
            (None, Some(_)) => {
                return Err(CommandError::validation(
                    "/cut",
                    "«cut» gibt es nur bei 3D-DXF (3DFACE); diese Datei ist 2D",
                ));
            }
            (None, None) => {}
        }
        let origin = match &inp.origin {
            Some(o) => {
                let (p, _) = Scene::new(st, ctx.blobs).point(o, "/origin")?;
                [p[0] * 1000.0, p[1] * 1000.0]
            }
            None => [0.0, 0.0],
        };
        let q = |v: f64| (v * 10.0).round() / 10.0;
        let tp = |p: [f64; 2]| [q(origin[0] + p[0] * factor), q(origin[1] + p[1] * factor)];
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        let mut grow = |p: [f64; 2]| {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        };
        let mut out_layers = BTreeMap::new();
        let mut info = Vec::new();
        let mut total = 0usize;
        for (name, items) in &dxf.layers {
            let shown = inp.layers.as_ref().is_none_or(|w| w.contains(name));
            info.push(json!({"name": name, "items": items.len(), "shown": shown}));
            if !shown {
                continue;
            }
            let mut arr = Vec::with_capacity(items.len());
            for it in items {
                match it {
                    Item::Poly { pts, closed } => {
                        let p: Vec<[f64; 2]> = pts.iter().map(|p| tp(*p)).collect();
                        p.iter().for_each(|x| grow(*x));
                        arr.push(json!({"p": p, "c": closed}));
                    }
                    Item::Text {
                        at,
                        height,
                        rot,
                        text,
                    } => {
                        let a = tp(*at);
                        grow(a);
                        arr.push(
                            json!({"t": text, "at": a, "h": q(height * factor), "r": q(*rot)}),
                        );
                    }
                }
            }
            total += arr.len();
            out_layers.insert(name.clone(), Value::Array(arr));
        }
        if total == 0 {
            return Err(CommandError::validation(
                "/path",
                "Die DXF enthält keine lesbaren Linien oder Texte",
            )
            .hint(match dxf.z_range() {
                Some((zlo, zhi)) => format!(
                    "Auf dieser Schnitthöhe liegt nichts; die 3D-Flächen reichen von {:.0} bis {:.0} mm. Ohne «cut» wird von oben gezeichnet.",
                    zlo * factor,
                    zhi * factor
                ),
                None => "Gelesen werden LINE, LWPOLYLINE, POLYLINE, CIRCLE, ARC, ELLIPSE, 3DFACE, TEXT, MTEXT und Blöcke.".to_string(),
            }));
        }
        let data = serde_json::to_vec(&json!({"layers": out_layers}))
            .map_err(|e| CommandError::internal(&e.to_string()))?;
        let blob = Blob::new(MIME, data);
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("UL")?;
        let name = inp.name.clone().unwrap_or_else(|| prep.file.clone());
        let bbox = json!({"min": [q(lo[0]), q(lo[1])], "max": [q(hi[0]), q(hi[1])]});
        let comp = json!({
            "format": "dxf",
            "source": prep.file,
            "level": level_sid,
            "unit": unit,
            "origin": [q(origin[0]), q(origin[1])],
            "layers": info,
            "bbox": bbox,
            "lines": blob.hash.to_string(),
        });
        let mut components = BTreeMap::new();
        components.insert("underlay".to_string(), Component::new(1, comp));
        let sid_s = sid.to_string();
        let mut notes = Vec::new();
        if unit == "inch/foot" {
            notes.push("Einheit Zoll/Fuss aus $INSUNITS umgerechnet".to_string());
        }
        Ok(Planned {
            ops: vec![Op::Create {
                id,
                short_id: Some(sid),
                category: "underlay".into(),
                name: Some(name.clone()),
                components,
                ref_model: None,
            }],
            blobs: vec![blob],
            result: json!({
                "id": sid_s,
                "name": name,
                "level": level_sid,
                "unit": unit,
                "items": total,
                "layers": info,
                "bbox": bbox,
            }),
            notes,
            next: vec!["view_create_plan".into()],
            ..Default::default()
        })
    }
}
