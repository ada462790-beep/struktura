//! Verbinder-Regel (A13, CLAUDE.md): Passen zwei Ports bis auf die Steckrichtung, setzt der Kern
//! einen Verbinder aus dem Katalog: Nippel zwischen zwei `female` (Rohr–Rohr), Muffe zwischen zwei
//! `male` (Formstück–Formstück), Flanschpaar bei Flanschen. `male` + `female` steckt direkt.
//! Alles andere ist `E_PORT_INCOMPATIBLE`, nie eine stille Anpassung.

use crate::port::{Gender, Joint, Port, Shape};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorKind {
    Nipple,
    Socket,
    FlangePair,
}

impl ConnectorKind {
    /// Rolle im Katalog (`system` des Typs, A23).
    pub fn role(self) -> &'static str {
        match self {
            ConnectorKind::Nipple => "nipple",
            ConnectorKind::Socket => "socket",
            ConnectorKind::FlangePair => "flange_pair",
        }
    }
}

/// Warum zwei Ports nicht zusammenpassen (→ `E_PORT_INCOMPATIBLE`).
#[derive(Debug, Clone, PartialEq)]
pub enum PortMismatch {
    Shape,
    Dimension { a: Shape, b: Shape },
    Joint { a: Joint, b: Joint },
    Medium { a: String, b: String },
}

impl std::fmt::Display for PortMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PortMismatch::Shape => write!(
                f,
                "Querschnittsform passt nicht (rund/eckig): Übergang nötig"
            ),
            PortMismatch::Dimension { a, b } => {
                write!(f, "Dimension passt nicht ({a:?} / {b:?}): Reduktion nötig")
            }
            PortMismatch::Joint { a, b } => write!(f, "Verbindungsart passt nicht ({a:?} / {b:?})"),
            PortMismatch::Medium { a, b } => write!(f, "Medium passt nicht ({a} / {b})"),
        }
    }
}

fn same_dim(a: Shape, b: Shape) -> Option<bool> {
    match (a, b) {
        (Shape::Round { d: x }, Shape::Round { d: y }) => Some((x - y).abs() < 1e-9),
        (Shape::Rect { b: b1, h: h1 }, Shape::Rect { b: b2, h: h2 }) => {
            Some((b1 - b2).abs() < 1e-9 && (h1 - h2).abs() < 1e-9)
        }
        _ => None,
    }
}

/// Welcher Verbinder zwischen zwei Ports nötig ist: `Ok(None)` = steckt direkt.
pub fn connector_for(a: &Port, b: &Port) -> Result<Option<ConnectorKind>, PortMismatch> {
    match same_dim(a.shape, b.shape) {
        None => return Err(PortMismatch::Shape),
        Some(false) => {
            return Err(PortMismatch::Dimension {
                a: a.shape,
                b: b.shape,
            });
        }
        Some(true) => {}
    }
    let wild = |m: &str| m == "wie Anschluss";
    if !wild(&a.medium) && !wild(&b.medium) && a.medium != b.medium {
        return Err(PortMismatch::Medium {
            a: a.medium.clone(),
            b: b.medium.clone(),
        });
    }
    if a.joint != b.joint {
        return Err(PortMismatch::Joint {
            a: a.joint,
            b: b.joint,
        });
    }
    Ok(match (a.joint, a.gender, b.gender) {
        (Joint::Flange, _, _) => Some(ConnectorKind::FlangePair),
        (_, Gender::Female, Gender::Female) => Some(ConnectorKind::Nipple),
        (_, Gender::Male, Gender::Male) => Some(ConnectorKind::Socket),
        _ => None,
    })
}

/// Starre Lage, die `port` eines Bauteils auf `target` setzt: gleiche Lage, entgegengesetzte
/// Normale (A13). Die Drehung ist die kürzeste (Rodrigues); um die Portachse wird nicht gedreht.
pub fn mate(port: &Port, target: &Port) -> crate::port::Transform {
    use crate::port::{Transform, cross, dot, norm, scale, sub, unit};
    let from = unit(port.normal);
    let to = scale(unit(target.normal), -1.0);
    let c = dot(from, to);
    let axis = cross(from, to);
    let s = norm(axis);
    let r = if s < 1e-12 {
        if c > 0.0 {
            Transform::IDENTITY.r
        } else {
            // 180°: um eine zu `from` senkrechte Achse drehen.
            let k = unit(if from[2].abs() < 0.9 {
                cross(from, [0.0, 0.0, 1.0])
            } else {
                cross(from, [1.0, 0.0, 0.0])
            });
            let m = |i: usize, j: usize| 2.0 * k[i] * k[j] - if i == j { 1.0 } else { 0.0 };
            [
                [m(0, 0), m(0, 1), m(0, 2)],
                [m(1, 0), m(1, 1), m(1, 2)],
                [m(2, 0), m(2, 1), m(2, 2)],
            ]
        }
    } else {
        let k = scale(axis, 1.0 / s);
        let v = 1.0 - c;
        [
            [
                c + k[0] * k[0] * v,
                k[0] * k[1] * v - k[2] * s,
                k[0] * k[2] * v + k[1] * s,
            ],
            [
                k[1] * k[0] * v + k[2] * s,
                c + k[1] * k[1] * v,
                k[1] * k[2] * v - k[0] * s,
            ],
            [
                k[2] * k[0] * v - k[1] * s,
                k[2] * k[1] * v + k[0] * s,
                c + k[2] * k[2] * v,
            ],
        ]
    };
    let rot = Transform { r, t: [0.0; 3] };
    let t = sub(target.position, rot.dir(port.position));
    Transform { r, t }
}

/// Port-Tabelle (CSV, deterministisch): je Bauteil und Port Lage, Normale, Querschnitt,
/// Verbindungsart, Steckrichtung, Einstecktiefe; Längen in mm auf 0,01 mm.
pub fn port_table(rows: &[(String, crate::Part)]) -> String {
    let mm = |x: f64| {
        let v = (x * 1e5).round() / 100.0;
        format!("{}", if v == 0.0 { 0.0 } else { v })
    };
    let nn = |x: f64| {
        let v = (x * 1e9).round() / 1e9;
        format!("{}", if v == 0.0 { 0.0 } else { v })
    };
    let mut out =
        String::from("bauteil;generator;port;x;y;z;nx;ny;nz;querschnitt;joint;gender;insertion\n");
    for (label, part) in rows {
        for p in &part.ports {
            let q = match p.shape {
                Shape::Round { d } => format!("Ø{}", mm(d)),
                Shape::Rect { b, h } => format!("{}x{}", mm(b), mm(h)),
            };
            out.push_str(&format!(
                "{label};{};{};{};{};{};{};{};{};{q};{:?};{:?};{}\n",
                part.generator,
                p.name,
                mm(p.position[0]),
                mm(p.position[1]),
                mm(p.position[2]),
                nn(p.normal[0]),
                nn(p.normal[1]),
                nn(p.normal[2]),
                p.joint,
                p.gender,
                mm(p.insertion)
            ));
        }
    }
    out
}
