//! Szene für Platzierbefehle (Paket 21): Punkte, Höhen- und Seitenbezüge aus der Referenzschicht
//! und den eigenen Elementen auflösen (C §6.0.1). Längen intern in Metern (Projektkoordinaten).

use serde_json::{Value, json};
use stk_catalog::{CommandError, ErrorCode};
use stk_model::{Entity, Hash, State};

use crate::features::{P3, dot};
use crate::snap::{self, Aabb, Feat, Index, Rigid};

/// Ein Port eines eigenen Elements (aus der Komponente `placement`).
#[derive(Debug, Clone)]
pub struct PortAt {
    pub owner: stk_model::EntityId,
    pub owner_label: String,
    pub name: String,
    pub position: P3,
    pub normal: P3,
    pub d: f64,
    pub gender: String,
    pub insertion: f64,
}

/// Horizontale oder senkrechte Bezugsebene bzw. -linie für den Seitenbezug (in der Ebene).
#[derive(Debug, Clone, Copy)]
pub struct Line2 {
    pub p: [f64; 2],
    pub dir: [f64; 2],
}

/// Hüllquader eines Referenzobjekts in Projektkoordinaten.
#[derive(Debug, Clone)]
pub struct Obstacle {
    pub label: String,
    pub category: String,
    pub bbox: Aabb,
}

/// Index plus Blobs.
pub struct Scene<'a> {
    pub state: &'a State,
    pub(crate) idx: Index,
    pub blobs: &'a dyn Fn(&Hash) -> Option<Vec<u8>>,
}

impl std::fmt::Debug for Scene<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene")
            .field("items", &self.idx.items.len())
            .finish()
    }
}

/// Länge in m auf 0,01 mm gerundet als Zahl in mm.
pub fn mm_num(m: f64) -> f64 {
    (m * 100_000.0).round() / 100.0
}

/// Kote in Worten: «+2'850» (mm, Tausendertrennung mit Apostroph).
pub fn kote(m: f64) -> String {
    let v = (m * 1000.0).round() as i64;
    let sign = if v < 0 { "−" } else { "+" };
    let s = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\'');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

/// Vorzeichenbehafteter Abstand in Worten: «−50 mm».
pub fn signed_mm(m: f64) -> String {
    let v = mm_num(m);
    if v < 0.0 {
        format!("−{} mm", fmt_num(-v))
    } else {
        format!("+{} mm", fmt_num(v))
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

fn label(e: &Entity) -> String {
    e.short_id
        .map(|s| s.to_string())
        .unwrap_or_else(|| e.id.0.to_string())
}

/// Teilt «EL-0201.port[b]» bzw. «DE-0031.uk» in Objekt und Teil.
pub fn split_part(r: &str) -> Option<(&str, &str)> {
    if r.starts_with("level:") || r.starts_with("grid:") {
        // level:"3.OG".ffb → Name in Anführungszeichen
        let (cat, rest) = r.split_once(':')?;
        if let Some(stripped) = rest.strip_prefix('"') {
            let end = stripped.find('"')?;
            let part = stripped[end + 1..].strip_prefix('.')?;
            return Some((&r[..cat.len() + 1 + end + 2], part));
        }
        let (o, p) = rest.split_once('.')?;
        return Some((&r[..cat.len() + 1 + o.len()], p));
    }
    r.split_once('.')
}

impl<'a> Scene<'a> {
    pub fn new(state: &'a State, blobs: &'a dyn Fn(&Hash) -> Option<Vec<u8>>) -> Self {
        Scene {
            state,
            idx: snap::build_index_state(state),
            blobs,
        }
    }

    fn tf(&self, it: &snap::Item) -> Rigid {
        it.rm
            .and_then(|m| self.idx.transforms.get(&m).copied())
            .unwrap_or(Rigid::IDENTITY)
    }

    fn item(&self, lbl: &str, field: &str) -> Result<&snap::Item, CommandError> {
        let found: Vec<&snap::Item> = self.idx.items.iter().filter(|i| i.label == lbl).collect();
        match found.as_slice() {
            [i] => Ok(i),
            [] => Err(CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("«{lbl}» ist kein Decken-, Unterzug- oder Wandobjekt der Referenzschicht"),
            )
            .field(field)
            .suggest("model.snap_points", json!({"near": {"xyz": ["0 mm", "0 mm", "0 mm"]}, "kinds": ["slab_bottom", "beam_bottom", "wall_face"]}))),
            _ => Err(CommandError::new(
                ErrorCode::E_AMBIGUOUS_REF,
                format!("«{lbl}» passt auf {} Objekte", found.len()),
            )
            .field(field)),
        }
    }

    /// FBOK (bzw. RBOK) eines Geschosses in m.
    fn level_z(&self, name_ref: &str, part: &str, field: &str) -> Result<f64, CommandError> {
        let id = stk_core::cmds::resolve(self.state, name_ref, field)?;
        let levels = stk_core::reads::level_elevations(self.state);
        let (e, _, fbok) = levels.iter().find(|(e, _, _)| e.id == id).ok_or_else(|| {
            CommandError::validation(field, &format!("«{name_ref}» ist kein Geschoss"))
        })?;
        let fbok = fbok.ok_or_else(|| {
            CommandError::validation(field, &format!("Höhe von «{name_ref}» ist nicht bestimmt"))
        })?; // m (A08, SI)
        match part {
            "ffb" => Ok(fbok),
            "rb" => {
                let build_up = e
                    .components
                    .get("level")
                    .and_then(|c| c.data["floor_build_up"].as_f64())
                    .unwrap_or(0.0);
                Ok(fbok - build_up)
            }
            other => Err(CommandError::validation(
                field,
                &format!("Geschossbezug «{other}» gibt es nicht; «ffb» oder «rb» angeben"),
            )),
        }
    }

    /// Geschoss, in dem die Höhe `z` liegt: das höchste mit FBOK ≤ z (Name, FBOK in m).
    pub fn level_base(&self, z: f64) -> Option<(String, f64)> {
        stk_core::reads::level_elevations(self.state)
            .into_iter()
            .filter_map(|(e, _, f)| Some((e.name.clone().unwrap_or_default(), f?)))
            .filter(|(_, f)| *f <= z + 1e-6)
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Höhe (m, Projektnull) eines Bezugs `datum` (C §6.0.1 HeightSpec).
    pub fn datum_z(&self, datum: &Value, field: &str) -> Result<(f64, String, bool), CommandError> {
        if let Some(z) = datum.get("z") {
            return Ok((
                snap::length(z, &format!("{field}/z"))?,
                "Kote".into(),
                false,
            ));
        }
        let r = datum.as_str().ok_or_else(|| {
            CommandError::validation(field, "Bezug als Referenz (z. B. \"DE-0031.uk\") angeben")
        })?;
        if r.contains(".port[") {
            let p = self.port(r, field)?;
            return Ok((p.position[2], r.to_string(), true));
        }
        let (obj, part) = split_part(r).ok_or_else(|| {
            CommandError::validation(field, &format!("«{r}»: Teil fehlt (z. B. .uk, .ok, .ffb)"))
        })?;
        if obj.starts_with("level:") {
            return Ok((self.level_z(obj, part, field)?, r.to_string(), true));
        }
        let it = self.item(obj, field)?;
        let tf = self.tf(it);
        let feat = snap::feat_of(it, self.blobs);
        let Feat::Horizontal(h, _) = &feat else {
            return Err(CommandError::validation(
                field,
                &format!("«{obj}» hat keine waagrechte Fläche"),
            ));
        };
        let z = match (it.category.as_str(), part) {
            ("beam", "uk") | (_, "uk_min") => h.uk_min(),
            (_, "uk") => h.uk(),
            (_, "ok") => h.ok(),
            _ => None,
        }
        .ok_or_else(|| {
            CommandError::validation(field, &format!("«{r}»: Fläche «{part}» gibt es nicht"))
                .hint("Teile: uk, uk_min, ok")
        })?;
        Ok((z + tf.t[2], r.to_string(), true))
    }

    /// Bezugslinie in der Ebene für den Seitenbezug: Achse (`grid:C`) oder Wandfläche/-achse.
    pub fn lateral_line(&self, datum: &str, field: &str) -> Result<Line2, CommandError> {
        if datum.starts_with("grid:") {
            let ax = crate::snap::SnapReader::axis(&self.idx, datum, field)?;
            let d = [ax.b[0] - ax.a[0], ax.b[1] - ax.a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            return Ok(Line2 {
                p: [ax.a[0], ax.a[1]],
                dir: [d[0] / l, d[1] / l],
            });
        }
        let (obj, part) = split_part(datum).ok_or_else(|| {
            CommandError::validation(field, &format!("«{datum}»: Teil fehlt (z. B. .seite.a)"))
        })?;
        let it = self.item(obj, field)?;
        let tf = self.tf(it);
        let feat = snap::feat_of(it, self.blobs);
        let Feat::Wall(w) = &feat else {
            return Err(CommandError::validation(
                field,
                &format!("«{obj}» ist keine Wand mit zwei Seitenflächen"),
            ));
        };
        let la = [-w.dir[1], w.dir[0], 0.0];
        let off = match part {
            "seite.a" => w.side_a.d,
            "seite.b" => -w.side_b.d,
            "achse" => dot(la, w.start),
            other => {
                return Err(CommandError::validation(
                    field,
                    &format!("Wandteil «{other}» gibt es nicht"),
                )
                .hint("Teile: seite.a, seite.b, achse"));
            }
        };
        let s = dot(w.dir, w.start);
        let p = tf.apply([w.dir[0] * s + la[0] * off, w.dir[1] * s + la[1] * off, 0.0]);
        let q = tf.apply([
            w.dir[0] * (s + 1.0) + la[0] * off,
            w.dir[1] * (s + 1.0) + la[1] * off,
            0.0,
        ]);
        Ok(Line2 {
            p: [p[0], p[1]],
            dir: [q[0] - p[0], q[1] - p[1]],
        })
    }

    /// Port eines eigenen Elements: «EL-0201.port[b]».
    pub fn port(&self, r: &str, field: &str) -> Result<PortAt, CommandError> {
        let (obj, part) = r.split_once('.').ok_or_else(|| {
            CommandError::validation(field, "Anschluss als «<Kurz-ID>.port[<name>]» angeben")
        })?;
        let id = stk_core::cmds::resolve(self.state, obj, field)?;
        let e = self
            .state
            .entity(&id)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        let ports = e
            .components
            .get("placement")
            .and_then(|c| c.data["ports"].as_array().cloned())
            .unwrap_or_default();
        let p = ports.iter().find(|p| p["name"] == part).ok_or_else(|| {
            CommandError::new(
                ErrorCode::E_NOT_FOUND,
                format!("«{obj}» hat keinen Anschluss «{part}»"),
            )
            .field(field)
            .suggest("model.get", json!({"refs": [obj]}))
        })?;
        let v3 = |k: &str| -> Option<P3> {
            let a = p[k].as_array()?;
            Some([
                a.first()?.as_f64()?,
                a.get(1)?.as_f64()?,
                a.get(2)?.as_f64()?,
            ])
        };
        let pos = v3("position").map(|v| [v[0] / 1000.0, v[1] / 1000.0, v[2] / 1000.0]);
        let (Some(position), Some(normal)) = (pos, v3("normal")) else {
            return Err(CommandError::internal("Port ohne Lage"));
        };
        Ok(PortAt {
            owner: id,
            owner_label: label(e),
            name: part.to_string(),
            position,
            normal,
            d: p["d"].as_f64().unwrap_or(0.0) / 1000.0,
            gender: p["gender"].as_str().unwrap_or("").to_string(),
            insertion: p["insertion"].as_f64().unwrap_or(0.0) / 1000.0,
        })
    }

    /// Ist der Port schon verbunden?
    pub fn port_taken(&self, p: &PortAt) -> bool {
        self.state.relations.values().any(|r| {
            r.rtype == "connects"
                && ((r.from == p.owner && r.from_part.as_deref() == Some(&p.name))
                    || (r.to == p.owner && r.to_part.as_deref() == Some(&p.name)))
        })
    }

    /// Punkt in der Ebene (z optional) aus einem `PointRef` (C §6.0.1).
    pub fn point(&self, v: &Value, field: &str) -> Result<(P3, bool), CommandError> {
        if let Some(a) = v.get("xyz").and_then(Value::as_array) {
            if a.len() != 3 {
                return Err(CommandError::validation(
                    &format!("{field}/xyz"),
                    "drei Koordinaten angeben",
                ));
            }
            let mut p = [0.0; 3];
            for (k, c) in a.iter().enumerate() {
                p[k] = snap::length(c, &format!("{field}/xyz/{k}"))?;
            }
            return Ok((p, true));
        }
        if let Some(a) = v.get("intersect").and_then(Value::as_array) {
            let r: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            if r.len() != 2 {
                return Err(CommandError::validation(
                    &format!("{field}/intersect"),
                    "zwei Achsen angeben",
                ));
            }
            let x =
                crate::snap::SnapReader::axis(&self.idx, r[0], &format!("{field}/intersect/0"))?;
            let y =
                crate::snap::SnapReader::axis(&self.idx, r[1], &format!("{field}/intersect/1"))?;
            let p = snap::line_intersection(x, y).ok_or_else(|| {
                CommandError::validation(&format!("{field}/intersect"), "Achsen sind parallel")
            })?;
            return Ok((p, false));
        }
        if let Some(line) = v.get("along").and_then(Value::as_str) {
            let ax =
                crate::snap::SnapReader::axis(&self.idx, line, &format!("{field}/along"))?.clone();
            let d = [ax.b[0] - ax.a[0], ax.b[1] - ax.a[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            let u = [d[0] / l, d[1] / l];
            let dist = snap::length(
                v.get("distance").unwrap_or(&Value::Null),
                &format!("{field}/distance"),
            )?;
            let (base, sign) = match v.get("from") {
                None => ([ax.a[0], ax.a[1]], 1.0),
                Some(Value::String(s)) if s == "start" => ([ax.a[0], ax.a[1]], 1.0),
                Some(Value::String(s)) if s == "end" => ([ax.b[0], ax.b[1]], -1.0),
                Some(other) => {
                    let (q, _) = self.point(other, &format!("{field}/from"))?;
                    // Fusspunkt auf der Linie
                    let t = (q[0] - ax.a[0]) * u[0] + (q[1] - ax.a[1]) * u[1];
                    ([ax.a[0] + u[0] * t, ax.a[1] + u[1] * t], 1.0)
                }
            };
            return Ok((
                [
                    base[0] + u[0] * dist * sign,
                    base[1] + u[1] * dist * sign,
                    ax.a[2],
                ],
                false,
            ));
        }
        if let Some(b) = v.get("base") {
            let (p, has_z) = self.point(b, &format!("{field}/base"))?;
            let o = v.get("offset").cloned().unwrap_or(Value::Null);
            let c = |k: &str| -> Result<f64, CommandError> {
                match o.get(k) {
                    None => Ok(0.0),
                    Some(x) => snap::length(x, &format!("{field}/offset/{k}")),
                }
            };
            let dz = c("dz")?;
            return Ok((
                [p[0] + c("dx")?, p[1] + c("dy")?, p[2] + dz],
                has_z || dz != 0.0,
            ));
        }
        if v.get("snap").is_some() {
            return Err(CommandError::validation(
                &format!("{field}/snap"),
                "Fang-IDs (snp_…) gelten nur innerhalb der UI-Sitzung",
            )
            .hint("Die kanonische Referenz aus model.snap_points verwenden (z. B. {\"intersect\": [\"grid:C\", \"grid:2\"]})."));
        }
        Err(CommandError::validation(
            field,
            "Punkt als {\"intersect\"}, {\"xyz\"}, {\"along\"} oder {\"base\", \"offset\"} angeben",
        ))
    }

    /// Hindernisse der Referenzschicht (Decken, Unterzüge, Wände, Dächer) als Hüllquader.
    pub fn obstacles(&self) -> Vec<Obstacle> {
        let mut out = Vec::new();
        for it in &self.idx.items {
            let tf = self.tf(it);
            let (lo, hi) = it.bbox;
            let mut bl = [f64::INFINITY; 3];
            let mut bh = [f64::NEG_INFINITY; 3];
            for x in [lo[0], hi[0]] {
                for y in [lo[1], hi[1]] {
                    for z in [lo[2], hi[2]] {
                        let p = tf.apply([x, y, z]);
                        for k in 0..3 {
                            bl[k] = bl[k].min(p[k]);
                            bh[k] = bh[k].max(p[k]);
                        }
                    }
                }
            }
            out.push(Obstacle {
                label: it.label.clone(),
                category: it.category.clone(),
                bbox: (bl, bh),
            });
        }
        out
    }
}
