//! Ports (A13): Lage, Normale (nach aussen), Querschnitt, Verbindungsart, Steckrichtung.

use serde::Serialize;

pub type V3 = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    Round { d: f64 },
    Rect { b: f64, h: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Joint {
    Push,
    Flange,
    SlideBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
    Neutral,
}

/// Ein Port eines Bauteils. `normal` zeigt aus dem Bauteil heraus (Strömungsrichtung beim Austritt).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Port {
    pub name: String,
    pub position: V3,
    pub normal: V3,
    #[serde(flatten)]
    pub shape: Shape,
    pub joint: Joint,
    pub gender: Gender,
    /// Einstecktiefe (male: wie weit der Stutzen in das Gegenstück greift).
    pub insertion: f64,
    /// Überstand über die Kontur (Flansch, Muffe) für die Montagehülle.
    pub overhang: f64,
    pub medium: String,
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn norm(a: V3) -> f64 {
    libm::sqrt(dot(a, a))
}
pub fn unit(a: V3) -> V3 {
    let n = norm(a);
    if n == 0.0 { a } else { scale(a, 1.0 / n) }
}
pub fn dist(a: V3, b: V3) -> f64 {
    norm(sub(a, b))
}

/// Starre Transformation: Rotation (Zeilen) + Verschiebung.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub r: [V3; 3],
    pub t: V3,
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0, 0.0, 0.0],
    };

    /// Drehung um z (Grad) und Verschiebung.
    pub fn rot_z(deg: f64, t: V3) -> Transform {
        let a = deg.to_radians();
        let (s, c) = (libm::sin(a), libm::cos(a));
        Transform {
            r: [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
            t,
        }
    }

    pub fn dir(&self, v: V3) -> V3 {
        [dot(self.r[0], v), dot(self.r[1], v), dot(self.r[2], v)]
    }

    pub fn point(&self, p: V3) -> V3 {
        add(self.dir(p), self.t)
    }

    pub fn port(&self, p: &Port) -> Port {
        Port {
            position: self.point(p.position),
            normal: self.dir(p.normal),
            ..p.clone()
        }
    }
}
