//! Fangmerkmale der Referenzschicht (B-7.4.4, Z50): deterministisch aus dem Mesh-Blob abgeleitet.
//!
//! - Decken: `uk` = flächengrösste horizontale Gruppe der Unterseite, `uk_min` = tiefste,
//!   `ok` = höchste Oberseite; Hinweis, wenn mehr als eine Unterseiten-Ebene über 5 % der Fläche hat.
//! - Wände: zwei dominante parallele senkrechte Flächen → `seite.a` (links der Achsrichtung),
//!   `seite.b` (rechts) und `achse` als Mittelfläche.
//! - Träger und Stützen: `uk`, `ok` und `achse` (Längsachse).
//!
//! Ebenen werden mit `ref_plane_fit` = 2 mm geclustert (B-7.7). Längen in Metern (f64), die
//! Mesh-Ecken kommen in 0,01 mm.

/// Toleranz für Ebenen-Clustering (B-7.7, Startwert).
pub const REF_PLANE_FIT: f64 = 0.002;
/// Grenze für «horizontal» bzw. «senkrecht» über die z-Komponente der Normalen.
const FLAT: f64 = 0.999;
const VERTICAL: f64 = 0.01;

pub type P3 = [f64; 3];

/// Netz in Metern.
#[derive(Debug, Clone)]
pub struct MeshM {
    pub v: Vec<P3>,
    pub t: Vec<[u32; 3]>,
}

impl MeshM {
    pub fn from_blob_data(v: &[[i64; 3]], t: &[[u32; 3]]) -> Self {
        MeshM {
            v: v.iter().map(|p| p.map(|c| c as f64 / 100_000.0)).collect(),
            t: t.to_vec(),
        }
    }

    pub fn bbox(&self) -> Option<(P3, P3)> {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.v {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        lo[0].is_finite().then_some((lo, hi))
    }

    /// (Normale, doppelte Fläche, Schwerpunkt) je Dreieck; entartete fallen weg.
    fn faces(&self) -> Vec<(P3, f64, P3)> {
        self.t
            .iter()
            .filter_map(|tri| {
                let [a, b, c] = tri.map(|i| self.v[i as usize]);
                let u = sub(b, a);
                let w = sub(c, a);
                let n = cross(u, w);
                let l = norm(n);
                (l > 1e-12).then(|| {
                    (
                        n.map(|x| x / l),
                        l / 2.0,
                        [
                            (a[0] + b[0] + c[0]) / 3.0,
                            (a[1] + b[1] + c[1]) / 3.0,
                            (a[2] + b[2] + c[2]) / 3.0,
                        ],
                    )
                })
            })
            .collect()
    }
}

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn norm(a: P3) -> f64 {
    dot(a, a).sqrt()
}

/// Horizontale Ebene mit Fläche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub z: f64,
    pub area: f64,
}

/// Fasst Werte mit Gewicht zu Gruppen innerhalb `tol` zusammen (sortiert, deterministisch).
fn cluster(mut vals: Vec<(f64, f64)>, tol: f64) -> Vec<Level> {
    vals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64, f64)> = Vec::new(); // (Summe z·A, A, letztes z)
    for (z, a) in vals {
        match out.last_mut() {
            Some(g) if z - g.2 <= tol => {
                g.0 += z * a;
                g.1 += a;
                g.2 = z;
            }
            _ => out.push((z * a, a, z)),
        }
    }
    out.into_iter()
        .map(|(za, a, _)| Level { z: za / a, area: a })
        .collect()
}

/// Horizontale Merkmale (Decke, Träger, Stütze).
#[derive(Debug, Clone, PartialEq)]
pub struct Horizontal {
    /// Unterseiten-Ebenen, nach z aufsteigend.
    pub bottoms: Vec<Level>,
    /// Oberseiten-Ebenen, nach z aufsteigend.
    pub tops: Vec<Level>,
}

impl Horizontal {
    /// `uk`: flächengrösste Unterseite (bei Gleichstand die tiefere).
    pub fn uk(&self) -> Option<f64> {
        self.bottoms
            .iter()
            .max_by(|a, b| a.area.total_cmp(&b.area).then(b.z.total_cmp(&a.z)))
            .map(|l| l.z)
    }

    /// `uk_min`: tiefste Unterseite.
    pub fn uk_min(&self) -> Option<f64> {
        self.bottoms.first().map(|l| l.z)
    }

    /// `ok`: höchste Oberseite.
    pub fn ok(&self) -> Option<f64> {
        self.tops.last().map(|l| l.z)
    }

    /// Mehr als eine Unterseiten-Ebene über 5 % der Fläche (Hinweis B-7.4.4).
    pub fn stepped(&self) -> bool {
        let total: f64 = self.bottoms.iter().map(|l| l.area).sum();
        self.bottoms
            .iter()
            .filter(|l| l.area > 0.05 * total)
            .count()
            > 1
    }
}

pub fn horizontal(m: &MeshM) -> Horizontal {
    let mut down = Vec::new();
    let mut up = Vec::new();
    for (n, a, c) in m.faces() {
        if n[2] <= -FLAT {
            down.push((c[2], a));
        } else if n[2] >= FLAT {
            up.push((c[2], a));
        }
    }
    Horizontal {
        bottoms: cluster(down, REF_PLANE_FIT),
        tops: cluster(up, REF_PLANE_FIT),
    }
}

/// Senkrechte Ebene: Aussennormale (horizontal, Einheitslänge) und Abstand `d` (n·p = d).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub n: P3,
    pub d: f64,
    pub area: f64,
}

/// Wandmerkmale: Seiten und Achse (Mittelfläche) mit Ausdehnung.
#[derive(Debug, Clone, PartialEq)]
pub struct WallFeatures {
    /// Links der Achsrichtung.
    pub side_a: Plane,
    /// Rechts der Achsrichtung.
    pub side_b: Plane,
    /// Achsrichtung (horizontal, Einheitslänge).
    pub dir: P3,
    /// Achse: Start- und Endpunkt auf der Mittelfläche (z = Wand-UK).
    pub start: P3,
    pub end: P3,
    pub z_min: f64,
    pub z_max: f64,
    pub thickness: f64,
}

/// Zwei dominante parallele senkrechte Flächen mit entgegengesetzten Normalen.
pub fn wall(m: &MeshM) -> Option<WallFeatures> {
    // Normalen auf 0,001 rad quantisiert gruppieren, dann je Richtung die Abstände clustern.
    let mut planes: Vec<Plane> = Vec::new();
    let mut by_dir: std::collections::BTreeMap<i64, Vec<(f64, f64, P3)>> = Default::default();
    for (n, a, c) in m.faces() {
        if n[2].abs() > VERTICAL {
            continue;
        }
        let ang = n[1].atan2(n[0]);
        let key = (ang * 1000.0).round() as i64;
        let key = if key <= -3142 { key + 6283 } else { key };
        by_dir.entry(key).or_default().push((dot(n, c), a, n));
    }
    for group in by_dir.into_values() {
        let n0 = group[0].2;
        let nh = {
            let l = (n0[0] * n0[0] + n0[1] * n0[1]).sqrt();
            [n0[0] / l, n0[1] / l, 0.0]
        };
        for l in cluster(
            group.iter().map(|(d, a, _)| (*d, *a)).collect(),
            REF_PLANE_FIT,
        ) {
            planes.push(Plane {
                n: nh,
                d: l.z,
                area: l.area,
            });
        }
    }
    planes.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.d.total_cmp(&b.d)));
    let p = *planes.first()?;
    let q = *planes.iter().find(|q| dot(q.n, p.n) < -1.0 + 1e-6)?;
    // Achsrichtung: Normale von p um +90° gedreht; p liegt dann rechts oder links.
    let dir0 = [-p.n[1], p.n[0], 0.0];
    let (bb_lo, bb_hi) = m.bbox()?;
    // Seite a = links der Achsrichtung: Aussennormale zeigt nach links (n = z × dir).
    let left = |dir: P3| [-dir[1], dir[0], 0.0];
    let (side_a, side_b, dir) = if dot(p.n, left(dir0)) > 0.0 {
        (p, q, dir0)
    } else {
        (q, p, dir0)
    };
    // Mittelfläche: Punkte x mit left·x = (d_a - d_b)/2 (q.n = -p.n).
    let la = left(dir);
    let mid = (side_a.d - side_b.d) / 2.0; // side_b.n = -la → n_b·x = d_b ⇒ la·x = -d_b
    let thickness = side_a.d + side_b.d;
    let (mut smin, mut smax) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in &m.v {
        let s = dot(dir, *v);
        smin = smin.min(s);
        smax = smax.max(s);
    }
    let at = |s: f64| [dir[0] * s + la[0] * mid, dir[1] * s + la[1] * mid, bb_lo[2]];
    Some(WallFeatures {
        side_a,
        side_b,
        dir,
        start: at(smin),
        end: at(smax),
        z_min: bb_lo[2],
        z_max: bb_hi[2],
        thickness,
    })
}

/// Längsachse eines Trägers (längste horizontale Ausdehnung) bzw. einer Stütze (senkrecht) als
/// Linie durch die Mitte des Hüllquaders.
pub fn member_axis(m: &MeshM, vertical: bool) -> Option<(P3, P3)> {
    let (lo, hi) = m.bbox()?;
    let c = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    Some(if vertical {
        ([c[0], c[1], lo[2]], [c[0], c[1], hi[2]])
    } else if hi[0] - lo[0] >= hi[1] - lo[1] {
        ([lo[0], c[1], c[2]], [hi[0], c[1], c[2]])
    } else {
        ([c[0], lo[1], c[2]], [c[0], hi[1], c[2]])
    })
}

/// z der Fläche einer Ebene unter (x, y), wenn der Punkt in einem ihrer Dreiecke liegt.
pub fn z_at(m: &MeshM, x: f64, y: f64, z_plane: f64, down: bool) -> Option<f64> {
    for tri in &m.t {
        let [a, b, c] = tri.map(|i| m.v[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let l = norm(n);
        if l < 1e-12 {
            continue;
        }
        let nz = n[2] / l;
        let flat = if down { nz <= -FLAT } else { nz >= FLAT };
        let zc = (a[2] + b[2] + c[2]) / 3.0;
        if flat && (zc - z_plane).abs() <= REF_PLANE_FIT && in_tri([x, y], a, b, c) {
            return Some(zc);
        }
    }
    None
}

fn in_tri(p: [f64; 2], a: P3, b: P3, c: P3) -> bool {
    let s = |u: P3, v: P3| (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0]);
    let (d1, d2, d3) = (s(a, b), s(b, c), s(c, a));
    let neg = d1 < -1e-12 || d2 < -1e-12 || d3 < -1e-12;
    let pos = d1 > 1e-12 || d2 > 1e-12 || d3 > 1e-12;
    !(neg && pos)
}
