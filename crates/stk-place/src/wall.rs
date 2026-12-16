//! `wall.create` (Paket 60): Wand zwischen zwei Punkten mit Dicke und Höhenbezug.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `level`, `start`, `end` (PointRef nach
//! C §6.0), `thickness`, `height?`, `base_offset?`, `alignment?` (`axis`, `side_a`, `side_b`),
//! `type?`, `name?`. Die Wand ist ein Quader über der Achse; Seite a und b bestimmt der Fang aus
//! dem Netz wie bei Referenzwänden (`features::wall`), die Ausrichtung folgt dem. Ihr Netz geht als Blob mit, damit Fang (`wall_face`, `seite.a/b`) und Seitenbezug
//! eigene Wände wie Referenzwände behandeln.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, Execute, Services, command};
use stk_core::Op;
use stk_core::cmds::{Blob, PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Component;

use crate::scene::{Scene, kote};
use crate::snap;

/// Lage der Punkte zur Wand.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WallAlignment {
    /// Punkte auf der Wandachse.
    #[default]
    Axis,
    /// Punkte auf Seite a (wie im Fang `WD-….seite.a`).
    SideA,
    /// Punkte auf Seite b.
    SideB,
}

/// Wand zwischen zwei Referenzen/Punkten mit Typ und Höhenbezug.
#[command(name = "wall.create", level = "vorschlagen", side_effect = "Vorschlag", milestone = "I1", profiles = ["architektur"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallCreate {
    /// Geschoss, auf dessen FBOK die Wand steht, z. B. `level:EG`.
    #[schemars(length(min = 1))]
    pub level: String,
    /// Anfangspunkt (PointRef, C §6.0); z wird ignoriert.
    pub start: Value,
    /// Endpunkt (PointRef, C §6.0); z wird ignoriert.
    pub end: Value,
    /// Wanddicke, z. B. "200 mm".
    pub thickness: Value,
    /// Höhe ab Unterkante; ohne Angabe bis FBOK des nächsten Geschosses.
    pub height: Option<Value>,
    /// Unterkante relativ zur FBOK, positiv nach oben (z. B. "-120 mm" bis Rohboden).
    pub base_offset: Option<Value>,
    pub alignment: Option<WallAlignment>,
    /// Wandtyp als Bezeichnung, z. B. «Beton 200» (Katalog für Wandtypen folgt).
    #[schemars(length(min = 1, max = 200))]
    pub r#type: Option<String>,
    /// Name, z. B. «Treppenhauswand».
    #[schemars(length(min = 1, max = 200))]
    pub name: Option<String>,
}

impl Execute for WallCreate {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal(
            "wall.create läuft nur über die Sitzung (Session::call)",
        ))
    }
}

/// Länge in 0,01 mm (Netzformat).
fn cmm(m: f64) -> i64 {
    (m * 100_000.0).round() as i64
}

/// Quader über der Achse a→b (m), Dicke t, von z0 bis z1, Mitte der Dicke auf der Achse.
fn box_mesh(a: [f64; 2], b: [f64; 2], t: f64, z0: f64, z1: f64) -> (Vec<i64>, Vec<u32>) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let n = [-d[1] / l * t / 2.0, d[0] / l * t / 2.0]; // nach links (Seite a)
    let base = [
        [a[0] + n[0], a[1] + n[1]],
        [b[0] + n[0], b[1] + n[1]],
        [b[0] - n[0], b[1] - n[1]],
        [a[0] - n[0], a[1] - n[1]],
    ];
    let mut v = Vec::with_capacity(24);
    for z in [z0, z1] {
        for p in base {
            v.extend([cmm(p[0]), cmm(p[1]), cmm(z)]);
        }
    }
    // Dreiecke nach aussen orientiert (unten 0–3, oben 4–7).
    let f = vec![
        0, 2, 1, 0, 3, 2, // unten
        4, 5, 6, 4, 6, 7, // oben
        0, 1, 5, 0, 5, 4, // Seite a
        2, 3, 7, 2, 7, 6, // Seite b
        1, 2, 6, 1, 6, 5, // Ende
        3, 0, 4, 3, 4, 7, // Anfang
    ];
    (v, f)
}

/// Länge als String nach A08 (mm, quantisiert nach A17).
fn mm(m: f64) -> String {
    format!("{} mm", crate::scene::mm_num(m))
}

/// Planer für `wall.create`.
#[derive(Debug, Default)]
pub struct WallCreatePlanner;

impl ExternalPlanner for WallCreatePlanner {
    fn prepare(
        &self,
        _: &Value,
        _: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        Ok(Box::new(()))
    }

    fn wants_blobs(&self) -> bool {
        true
    }

    fn plan(
        &self,
        input: Value,
        _: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let inp: WallCreate = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        // Geschoss und FBOK
        let lid = stk_core::cmds::resolve(st, &inp.level, "/level")?;
        let levels = stk_core::reads::level_elevations(st);
        let pos = levels
            .iter()
            .position(|(e, _, _)| e.id == lid)
            .ok_or_else(|| {
                CommandError::validation("/level", &format!("«{}» ist kein Geschoss", inp.level))
                    .suggest("level.list", json!({}))
            })?;
        let (le, _, fbok) = &levels[pos];
        let fbok = fbok.ok_or_else(|| {
            CommandError::validation(
                "/level",
                &format!("Höhe von «{}» ist nicht bestimmt", inp.level),
            )
        })?;
        let level_sid = le
            .short_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| le.id.0.to_string());
        let level_name = le.name.clone().unwrap_or_default();
        let thickness = snap::length(&inp.thickness, "/thickness")?;
        if !(0.01..=3.0).contains(&thickness) {
            return Err(CommandError::validation(
                "/thickness",
                "Wanddicke zwischen 10 mm und 3000 mm angeben",
            ));
        }
        let base_offset = match &inp.base_offset {
            Some(v) => snap::length(v, "/base_offset")?,
            None => 0.0,
        };
        let height = match &inp.height {
            Some(v) => snap::length(v, "/height")?,
            None => {
                let next = levels
                    .iter()
                    .skip(pos + 1)
                    .find_map(|(_, _, f)| *f)
                    .ok_or_else(|| {
                        CommandError::validation(
                            "/height",
                            &format!("«{level_name}» ist das oberste Geschoss: Höhe angeben"),
                        )
                        .hint("z. B. \"height\": \"2600 mm\"")
                    })?;
                next - fbok - base_offset
            }
        };
        if !(0.05..=50.0).contains(&height) {
            return Err(CommandError::validation(
                "/height",
                "Wandhöhe zwischen 50 mm und 50 m angeben",
            ));
        }
        // Punkte
        let blobs = ctx.blobs;
        let scene = Scene::new(st, blobs);
        let (p, _) = scene.point(&inp.start, "/start")?;
        let (q, _) = scene.point(&inp.end, "/end")?;
        let d = [q[0] - p[0], q[1] - p[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len < 0.01 {
            return Err(CommandError::validation(
                "/end",
                "Anfangs- und Endpunkt liegen weniger als 10 mm auseinander",
            ));
        }
        let align = inp.alignment.unwrap_or_default();
        let left = [-d[1] / len, d[0] / len];
        // Seite a/b bestimmt der Fang aus dem Netz (wie bei Referenzwänden, features::wall).
        // Die Ausrichtung richtet sich danach, damit `seite.a` im Fang dieselbe Fläche ist.
        let z0 = fbok + base_offset;
        let z1 = z0 + height;
        let a_is_left = {
            let (v0, f0) = box_mesh([p[0], p[1]], [q[0], q[1]], thickness, z0, z1);
            let vv: Vec<[i64; 3]> = v0.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            let tt: Vec<[u32; 3]> = f0.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            crate::features::wall(&crate::features::MeshM::from_blob_data(&vv, &tt))
                .is_none_or(|w| w.side_a.n[0] * left[0] + w.side_a.n[1] * left[1] > 0.0)
        };
        let to_a = if a_is_left { 1.0 } else { -1.0 }; // Richtung von der Achse zu Seite a
        let shift = match align {
            WallAlignment::Axis => 0.0,
            WallAlignment::SideA => -to_a * thickness / 2.0, // Punkte auf Seite a
            WallAlignment::SideB => to_a * thickness / 2.0,
        };
        let a = [p[0] + left[0] * shift, p[1] + left[1] * shift];
        let b = [q[0] + left[0] * shift, q[1] + left[1] * shift];
        let (v, f) = box_mesh(a, b, thickness, z0, z1);
        let blob = Blob::new(stk_model::mesh::MIME, stk_model::mesh::encode(&v, &f));
        let mut bmin = [f64::MAX; 3];
        let mut bmax = [f64::MIN; 3];
        for c in v.chunks_exact(3) {
            for k in 0..3 {
                let x = c[k] as f64 / 100_000.0;
                bmin[k] = bmin[k].min(x);
                bmax[k] = bmax[k].max(x);
            }
        }
        let id = (ctx.new_id)();
        let sid = (ctx.new_short)("WD")?;
        let axis = json!({
            "start": [mm(a[0]), mm(a[1]), mm(z0)],
            "end": [mm(b[0]), mm(b[1]), mm(z0)],
        });
        let data = json!({
            "level": level_sid,
            "axis": axis,
            "thickness": mm(thickness),
            "height": mm(height),
            "base_offset": mm(base_offset),
            "alignment": align,
            "type": inp.r#type,
        });
        let geometry = json!({
            "bbox": {"min": bmin.map(mm), "max": bmax.map(mm)},
            "mesh": blob.hash.to_string(),
        });
        let mut components = BTreeMap::new();
        components.insert("wall".to_string(), Component::new(1, data));
        components.insert("geometry".to_string(), Component::new(1, geometry));
        let sid_s = sid.to_string();
        let result = json!({
            "id": sid_s,
            "level": level_name,
            "length": mm(len),
            "thickness": mm(thickness),
            "height": mm(height),
            "bottom": kote(base_offset),
            "top": kote(base_offset + height),
            "axis": axis,
            "sides": {"a": format!("{sid_s}.seite.a"), "b": format!("{sid_s}.seite.b")},
        });
        Ok(Planned {
            ops: vec![Op::Create {
                id,
                short_id: Some(sid),
                category: "wall".into(),
                name: inp.name.clone(),
                components,
                ref_model: None,
            }],
            result,
            blobs: vec![blob],
            notes: vec![format!(
                "Wand {sid_s} auf {level_name}: UK {} / OK {} ab FBOK",
                kote(base_offset),
                kote(base_offset + height)
            )],
            next: vec!["space_create".into()],
            ..Default::default()
        })
    }
}
