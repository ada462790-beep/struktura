//! `ref_model.align` (Paket 13, B-9.13.2): Referenzmodell lagerichtig ausrichten.
//!
//! Eingabefelder vom Auftraggeber freigegeben am 14.12.2026 (docs/tasks/13): `ref_model`, `mode`
//! (`by_georef`, `by_origin`, `by_points`, `by_offset`), `pairs` (2–3 Punktpaare), `offset`
//! (x, y, z), `rotation`. Die Transformation steht am Referenzmodell (Komponente `ref_model`,
//! Feld `transform`); die Referenzentitäten und ihre Meshes bleiben in Dateikoordinaten (A20).
//! Abbildung: p_projekt = R_z(rotation) · p_datei + translation.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, command};
use stk_model::Component;

use crate::cmds::{Plan, PlanCtx, Planned, length, resolve};
use crate::ops::{Op, merge_patch};

/// Art der Ausrichtung.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlignMode {
    /// Aus der Georeferenz der Datei (IfcMapConversion) gegen die des Projekts.
    ByGeoref,
    /// Ursprung der Datei = Projektnull, ohne Drehung.
    ByOrigin,
    /// 2–3 Punktpaare (Datei → Projekt), Drehung um z und Versatz nach kleinsten Quadraten.
    ByPoints,
    /// Versatz und Drehung direkt angeben.
    ByOffset,
}

/// Ein Punktpaar: Punkt in Dateikoordinaten des Referenzmodells und Zielpunkt im Projekt.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointPair {
    /// Punkt im Referenzmodell als Rohkoordinaten `{"xyz": [x, y, z]}` (Längen nach A08).
    pub from: Value,
    /// Zielpunkt im Projekt als Rohkoordinaten `{"xyz": [x, y, z], "crs": "project"}`.
    pub to: Value,
}

/// Versatz in x, y, z.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Offset {
    pub x: Option<Value>,
    pub y: Option<Value>,
    pub z: Option<Value>,
}

/// Referenzmodell lagerichtig ausrichten (Versatz, Drehung, Georeferenz).
#[command(name = "ref_model.align", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["interop"], output = Value)]
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefModelAlign {
    /// Referenzmodell, z. B. `ref_model:arch_v7`.
    #[schemars(length(min = 1))]
    pub ref_model: String,
    pub mode: AlignMode,
    /// Nur `by_points`: 2–3 Punktpaare.
    #[schemars(length(min = 2, max = 3))]
    pub pairs: Option<Vec<PointPair>>,
    /// Nur `by_offset`: Versatz (fehlende Achsen = 0).
    pub offset: Option<Offset>,
    /// Nur `by_offset`: Drehung um z in Grad, gegen den Uhrzeigersinn, z. B. `"12.5°"` oder 12.5.
    pub rotation: Option<Value>,
}

impl Execute for RefModelAlign {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::new(
            ErrorCode::E_INTERNAL,
            "ref_model.align läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Winkel in Grad: Zahl oder String mit `°`/`deg`.
fn angle(v: &Value, field: &str) -> Result<f64, CommandError> {
    let bad = || {
        CommandError::new(ErrorCode::E_UNIT, format!("{field}: Winkel erwartet"))
            .field(field)
            .hint("Grad, z. B. \"12.5°\" oder 12.5")
    };
    let d = match v {
        Value::Number(n) => n.as_f64().ok_or_else(bad)?,
        Value::String(s) => s
            .trim()
            .trim_end_matches("deg")
            .trim_end_matches('°')
            .trim()
            .parse::<f64>()
            .map_err(|_| bad())?,
        _ => return Err(bad()),
    };
    if !d.is_finite() {
        return Err(bad());
    }
    Ok(d)
}

/// Punkt aus `{"xyz": [x, y, z]}` in m.
fn xyz(v: &Value, field: &str) -> Result<[f64; 3], CommandError> {
    let a = v["xyz"]
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| {
            CommandError::validation(field, "Punkt als {\"xyz\": [x, y, z]} angeben")
                .hint("Fang- und Achsbezüge folgen mit model.snap_points (Paket 18).")
        })?;
    if let Some(c) = v.get("crs").and_then(Value::as_str)
        && c != "project"
        && c != "file"
    {
        return Err(CommandError::validation(
            &format!("{field}/crs"),
            "crs ist «project» oder «file»",
        ));
    }
    let mut p = [0.0; 3];
    for (k, x) in a.iter().enumerate() {
        p[k] = length(x, &format!("{field}/xyz/{k}"))?;
    }
    Ok(p)
}

fn rot(theta: f64, p: [f64; 3]) -> [f64; 3] {
    let (s, c) = theta.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

/// Starre 2D-Ausrichtung (Drehung um z, Versatz) nach kleinsten Quadraten; z als Mittelwert.
pub fn fit_points(pairs: &[([f64; 3], [f64; 3])]) -> (f64, [f64; 3]) {
    let n = pairs.len() as f64;
    let mut cf = [0.0; 3];
    let mut ct = [0.0; 3];
    for (f, t) in pairs {
        for k in 0..3 {
            cf[k] += f[k] / n;
            ct[k] += t[k] / n;
        }
    }
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for (f, t) in pairs {
        let (a, b) = ([f[0] - cf[0], f[1] - cf[1]], [t[0] - ct[0], t[1] - ct[1]]);
        sxx += a[0] * b[0] + a[1] * b[1];
        sxy += a[0] * b[1] - a[1] * b[0];
    }
    let theta = sxy.atan2(sxx);
    let r = rot(theta, cf);
    (theta, [ct[0] - r[0], ct[1] - r[1], ct[2] - r[2]])
}

fn mm(m: f64) -> String {
    let v = (m * 100_000.0).round() / 100.0;
    let s = format!("{v:.2}");
    format!("{} mm", s.trim_end_matches('0').trim_end_matches('.'))
}

fn deg(r: f64) -> String {
    let v = (r.to_degrees() * 1e6).round() / 1e6;
    let s = format!("{v:.6}");
    format!("{}°", s.trim_end_matches('0').trim_end_matches('.'))
}

/// Abbildung Karte → Datei aus einer IfcMapConversion (Längen in m).
fn map_conv(g: &Value) -> Option<(f64, [f64; 3])> {
    if g["kind"] != json!("map_conversion") {
        return None;
    }
    let e = g["eastings"].as_f64()?;
    let n = g["northings"].as_f64()?;
    let h = g["orthogonal_height"].as_f64().unwrap_or(0.0);
    let a = g["x_axis_abscissa"].as_f64().unwrap_or(1.0);
    let o = g["x_axis_ordinate"].as_f64().unwrap_or(0.0);
    Some((o.atan2(a), [e, n, h]))
}

impl Plan for RefModelAlign {
    fn plan(self, ctx: &mut PlanCtx<'_>) -> Result<Planned, CommandError> {
        let st = ctx.state;
        let id = resolve(st, &self.ref_model, "/ref_model")?;
        let e = st
            .entity(&id)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        if e.category != "ref_model" {
            return Err(CommandError::validation(
                "/ref_model",
                &format!("«{}» ist kein Referenzmodell", self.ref_model),
            )
            .suggest("model.query", json!({"filter": {"category": "ref_model"}})));
        }
        let comp = e
            .components
            .get("ref_model")
            .ok_or_else(|| CommandError::internal("ref_model ohne Komponente"))?;
        let unused = |f: &str, v: bool| -> Result<(), CommandError> {
            if v {
                Err(CommandError::validation(
                    &format!("/{f}"),
                    &format!("«{f}» gilt nicht für diesen mode"),
                ))
            } else {
                Ok(())
            }
        };
        let mut residuals: Vec<f64> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        let (theta, t) = match self.mode {
            AlignMode::ByOrigin => {
                unused("pairs", self.pairs.is_some())?;
                unused("offset", self.offset.is_some())?;
                unused("rotation", self.rotation.is_some())?;
                (0.0, [0.0; 3])
            }
            AlignMode::ByOffset => {
                unused("pairs", self.pairs.is_some())?;
                let o = self.offset.as_ref();
                let get = |v: Option<&Value>, f: &str| v.map_or(Ok(0.0), |v| length(v, f));
                let t = [
                    get(o.and_then(|o| o.x.as_ref()), "/offset/x")?,
                    get(o.and_then(|o| o.y.as_ref()), "/offset/y")?,
                    get(o.and_then(|o| o.z.as_ref()), "/offset/z")?,
                ];
                let r = self
                    .rotation
                    .as_ref()
                    .map_or(Ok(0.0), |v| angle(v, "/rotation"))?;
                (r.to_radians(), t)
            }
            AlignMode::ByPoints => {
                unused("offset", self.offset.is_some())?;
                unused("rotation", self.rotation.is_some())?;
                let pairs = self
                    .pairs
                    .as_ref()
                    .filter(|p| (2..=3).contains(&p.len()))
                    .ok_or_else(|| {
                        CommandError::validation("/pairs", "by_points braucht 2–3 Punktpaare")
                            .hint("z. B. Achsschnitte A/1 und C/4 in Datei und Projekt")
                    })?;
                let mut pts = Vec::new();
                for (i, p) in pairs.iter().enumerate() {
                    pts.push((
                        xyz(&p.from, &format!("/pairs/{i}/from"))?,
                        xyz(&p.to, &format!("/pairs/{i}/to"))?,
                    ));
                }
                let (theta, t) = fit_points(&pts);
                for (f, to) in &pts {
                    let r = rot(theta, *f);
                    let d = [
                        r[0] + t[0] - to[0],
                        r[1] + t[1] - to[1],
                        r[2] + t[2] - to[2],
                    ];
                    residuals.push((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                }
                if pts.len() == 2 {
                    notes.push("2 Punktpaare: keine Überbestimmung, Restabweichung nicht aussagekräftig (empfohlen 3)".into());
                }
                (theta, t)
            }
            AlignMode::ByGeoref => {
                unused("pairs", self.pairs.is_some())?;
                unused("offset", self.offset.is_some())?;
                unused("rotation", self.rotation.is_some())?;
                let (a1, m1) = map_conv(&comp.data["georef"]).ok_or_else(|| {
                    CommandError::validation("/mode", "Die Datei hat keine IfcMapConversion")
                        .hint("mode by_points mit zwei bis drei Achsschnitten verwenden")
                })?;
                // Projektgeoreferenz bis I2: die des ersten per Georeferenz ausgerichteten Modells.
                let first = st
                    .entities
                    .values()
                    .filter(|o| o.category == "ref_model" && o.id != id)
                    .filter_map(|o| {
                        let d = &o.components.get("ref_model")?.data;
                        (d["transform"]["mode"] == json!("by_georef")).then(|| d["georef"].clone())
                    })
                    .find_map(|g| map_conv(&g));
                match first {
                    None => {
                        notes.push(
                            "Erstes Modell mit Georeferenz: es legt die Projektgeoreferenz fest"
                                .into(),
                        );
                        (0.0, [0.0; 3])
                    }
                    Some((a0, m0)) => {
                        let d = rot(-a0, [m1[0] - m0[0], m1[1] - m0[1], m1[2] - m0[2]]);
                        (a1 - a0, d)
                    }
                }
            }
        };
        let mode = serde_json::to_value(self.mode).unwrap_or(Value::Null);
        let transform = json!({
            "mode": mode,
            "translation": t.map(mm),
            "rotation": deg(theta),
            "residuals": residuals.iter().map(|r| mm(*r)).collect::<Vec<_>>(),
        });
        let patch = json!({"transform": transform});
        let post = Component::new(comp.v, merge_patch(&comp.data, &patch)).hash("ref_model");
        let max = residuals
            .iter()
            .copied()
            .fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.max(r))));
        Ok(Planned {
            ops: vec![Op::Set {
                id,
                key: "ref_model".into(),
                patch,
                pre: comp.hash("ref_model"),
                post,
            }],
            result: json!({
                "ref_model": e.name,
                "transform": transform,
                "max_residual": max.map(mm),
                "notes": notes,
            }),
            blobs: vec![],
            untrusted: vec![],
            ..Default::default()
        })
    }
}

impl serde::Serialize for AlignMode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match self {
            AlignMode::ByGeoref => "by_georef",
            AlignMode::ByOrigin => "by_origin",
            AlignMode::ByPoints => "by_points",
            AlignMode::ByOffset => "by_offset",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_points_recovers_rotation_and_offset() {
        let theta = 12.5f64.to_radians();
        let t = [2_600_000.0, 1_200_000.0, 0.45];
        let src = [[0.0, 0.0, 0.0], [12.0, 0.0, 0.0], [12.0, 18.0, 0.0]];
        let pairs: Vec<_> = src
            .iter()
            .map(|p| {
                let r = rot(theta, *p);
                (*p, [r[0] + t[0], r[1] + t[1], r[2] + t[2]])
            })
            .collect();
        let (th, tt) = fit_points(&pairs);
        assert!((th - theta).abs() < 1e-9);
        for k in 0..3 {
            assert!((tt[k] - t[k]).abs() < 1e-6, "{k}: {}", tt[k]);
        }
    }

    #[test]
    fn angle_and_format() {
        assert_eq!(angle(&json!("12.5°"), "/r").ok(), Some(12.5));
        assert_eq!(angle(&json!("-90 deg"), "/r").ok(), Some(-90.0));
        assert_eq!(angle(&json!(30), "/r").ok(), Some(30.0));
        assert_eq!(
            angle(&json!("x"), "/r").map_err(|e| e.code),
            Err(ErrorCode::E_UNIT)
        );
        assert_eq!(mm(0.0004), "0.4 mm");
        assert_eq!(mm(12.0), "12000 mm");
        assert_eq!(deg(std::f64::consts::FRAC_PI_2), "90°");
    }
}
