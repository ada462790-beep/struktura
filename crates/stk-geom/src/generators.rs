//! Generatoren Kanal rund (Paket 17): gerader Kanal, gepresster Bogen, Reduktion, Verbinder
//! (Nippel, Muffe). Masse kommen aus der Katalogzeile (A25); der Generator rechnet nur Geometrie.
//!
//! Konvention: Port `a` liegt im Ursprung mit Normale −x; der Körper beginnt dort und verläuft in +x
//! (Bogen: biegt in der xy-Ebene nach +y). Ein Rohr wird über Stutzen geschoben (Wickelfalz): Die
//! Achse eines Bauteils reicht von Port zu Port; die **Schnittlänge** eines geraden Stücks ist der
//! Portabstand plus die Einstecktiefen der Stutzen, die hineingreifen.

use crate::body::Body;
use crate::port::{Gender, Joint, Port, Shape, V3, add, cross, scale, unit};
use crate::{CHORD_TOLERANCE, port};

/// Ein generiertes Bauteil: Ports, Achse (Polylinie) und Körper, synchron (A12).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub generator: &'static str,
    pub ports: Vec<Port>,
    pub axis: Vec<V3>,
    pub body: Body,
}

impl Part {
    pub fn port(&self, name: &str) -> Option<&Port> {
        self.ports.iter().find(|p| p.name == name)
    }
}

/// Segmente eines Kreises mit Sehnenfehler ≤ [`CHORD_TOLERANCE`], Vielfaches von 4, 16…256.
pub fn segments(d: f64) -> usize {
    let r = d / 2.0;
    if r <= CHORD_TOLERANCE {
        return 16;
    }
    let half = libm::acos(1.0 - CHORD_TOLERANCE / r);
    let n = (std::f64::consts::PI / half).ceil() as usize;
    n.div_ceil(4).clamp(4, 64) * 4
}

/// Rohr aus Ringen entlang eines Pfads (Punkte + Tangenten + Radien), mit Deckeln.
fn tube(path: &[(V3, V3, f64)], n: usize) -> Body {
    let mut b = Body::default();
    // Bezugsrichtung senkrecht zur ersten Tangente; Pfade hier liegen in der xy-Ebene → z.
    let up: V3 = [0.0, 0.0, 1.0];
    for &(c, t, r) in path {
        let u = unit(cross(t, up));
        let u = if port::norm(u) < 0.5 {
            [0.0, 1.0, 0.0]
        } else {
            u
        };
        let v = unit(cross(t, u));
        for k in 0..n {
            let a = 2.0 * std::f64::consts::PI * k as f64 / n as f64;
            let p = add(
                c,
                add(scale(u, r * libm::cos(a)), scale(v, r * libm::sin(a))),
            );
            b.vertices.push(p);
        }
    }
    let rings = path.len();
    let n32 = n as u32;
    for i in 0..rings - 1 {
        let (o0, o1) = ((i * n) as u32, ((i + 1) * n) as u32);
        for k in 0..n32 {
            let k1 = (k + 1) % n32;
            b.triangles.push([o0 + k, o0 + k1, o1 + k1]);
            b.triangles.push([o0 + k, o1 + k1, o1 + k]);
        }
    }
    // Deckel als Fächer um je einen Mittelpunkt.
    let c0 = b.vertices.len() as u32;
    b.vertices.push(path[0].0);
    let c1 = b.vertices.len() as u32;
    b.vertices.push(path[rings - 1].0);
    let last = ((rings - 1) * n) as u32;
    for k in 0..n32 {
        let k1 = (k + 1) % n32;
        b.triangles.push([c0, k1, k]);
        b.triangles.push([c1, last + k, last + k1]);
    }
    if b.volume() < 0.0 {
        b.flip();
    }
    b
}

#[allow(clippy::too_many_arguments)]
fn round_port(
    name: &str,
    position: V3,
    normal: V3,
    d: f64,
    gender: Gender,
    insertion: f64,
) -> Port {
    Port {
        name: name.into(),
        position,
        normal,
        shape: Shape::Round { d },
        joint: Joint::Push,
        gender,
        insertion,
        overhang: 0.0,
        medium: "wie Anschluss".into(),
    }
}

/// `gen:kanal_rund`: gerades Wickelfalzrohr, Ports `a` (x = 0) und `b` (x = `length`), beide
/// `female` (Nippel greift hinein).
pub fn duct_round(d: f64, length: f64) -> Part {
    let x: V3 = [1.0, 0.0, 0.0];
    let n = segments(d);
    Part {
        generator: "gen:kanal_rund",
        ports: vec![
            round_port(
                "port[a]",
                [0.0; 3],
                [-1.0, 0.0, 0.0],
                d,
                Gender::Female,
                0.0,
            ),
            round_port("port[b]", [length, 0.0, 0.0], x, d, Gender::Female, 0.0),
        ],
        axis: vec![[0.0; 3], [length, 0.0, 0.0]],
        body: tube(
            &[([0.0; 3], x, d / 2.0), ([length, 0.0, 0.0], x, d / 2.0)],
            n,
        ),
    }
}

/// `gen:bogen_rund`: gepresster Bogen mit Achsradius `r` und Winkel `angle` (Grad, aus der
/// Winkelreihe), Stutzen `male` mit Einstecktiefe `insertion`. Die Stutzen sind gerade
/// Verlängerungen um `insertion` an beiden Enden; die Ports liegen am Stutzenende.
pub fn bend_round(d: f64, r: f64, angle: f64, insertion: f64) -> Part {
    let a = angle.to_radians();
    let n = segments(d);
    let arc_steps = ((a * (r + d / 2.0) / (4.0 * CHORD_TOLERANCE).max(1e-9))
        .sqrt()
        .ceil() as usize)
        .clamp(2, 64);
    let mut path = Vec::new();
    let mut axis = Vec::new();
    // Stutzen a: von (−insertion, 0) nach (0, 0).
    path.push(([-insertion, 0.0, 0.0], [1.0, 0.0, 0.0], d / 2.0));
    axis.push([-insertion, 0.0, 0.0]);
    for i in 0..=arc_steps {
        let t = a * i as f64 / arc_steps as f64;
        let c = [r * libm::sin(t), r - r * libm::cos(t), 0.0];
        let tan = [libm::cos(t), libm::sin(t), 0.0];
        path.push((c, tan, d / 2.0));
        axis.push(c);
    }
    let end = [r * libm::sin(a), r - r * libm::cos(a), 0.0];
    let dir_b = [libm::cos(a), libm::sin(a), 0.0];
    let pb = add(end, scale(dir_b, insertion));
    path.push((pb, dir_b, d / 2.0));
    axis.push(pb);
    if insertion == 0.0 {
        path.remove(0);
        path.pop();
        axis.remove(0);
        axis.pop();
    }
    Part {
        generator: "gen:bogen_rund",
        ports: vec![
            round_port(
                "port[a]",
                [-insertion, 0.0, 0.0],
                [-1.0, 0.0, 0.0],
                d,
                Gender::Male,
                insertion,
            ),
            round_port("port[b]", pb, dir_b, d, Gender::Male, insertion),
        ],
        axis,
        body: tube(&path, n),
    }
}

/// `gen:reduktion_rund`: konzentrische Reduktion von `d1` (Port a) auf `d2` (Port b), Baulänge
/// `length`, Stutzen `male`.
pub fn reducer_round(d1: f64, d2: f64, length: f64, insertion: f64) -> Part {
    let x: V3 = [1.0, 0.0, 0.0];
    let n = segments(d1.max(d2));
    let mut path = vec![([0.0; 3], x, d1 / 2.0)];
    if insertion > 0.0 && 2.0 * insertion < length {
        path.push(([insertion, 0.0, 0.0], x, d1 / 2.0));
        path.push(([length - insertion, 0.0, 0.0], x, d2 / 2.0));
    }
    path.push(([length, 0.0, 0.0], x, d2 / 2.0));
    Part {
        generator: "gen:reduktion_rund",
        ports: vec![
            round_port(
                "port[a]",
                [0.0; 3],
                [-1.0, 0.0, 0.0],
                d1,
                Gender::Male,
                insertion,
            ),
            round_port(
                "port[b]",
                [length, 0.0, 0.0],
                x,
                d2,
                Gender::Male,
                insertion,
            ),
        ],
        axis: vec![[0.0; 3], [length, 0.0, 0.0]],
        body: tube(&path, n),
    }
}

/// `gen:verbinder`: Nippel (`male` an beiden Enden, zwischen zwei Rohren) oder Muffe (`female`,
/// zwischen zwei Formstücken), Länge `length`, Mitte im Ursprung, Ports bei ±length/2.
pub fn connector_round(kind: crate::ConnectorKind, d: f64, length: f64, insertion: f64) -> Part {
    let x: V3 = [1.0, 0.0, 0.0];
    let gender = match kind {
        crate::ConnectorKind::Nipple => Gender::Male,
        _ => Gender::Female,
    };
    let generator = match kind {
        crate::ConnectorKind::Nipple => "gen:verbinder.nippel",
        crate::ConnectorKind::Socket => "gen:verbinder.muffe",
        crate::ConnectorKind::FlangePair => "gen:verbinder.flanschpaar",
    };
    let h = length / 2.0;
    let n = segments(d);
    Part {
        generator,
        ports: vec![
            round_port(
                "port[a]",
                [-h, 0.0, 0.0],
                [-1.0, 0.0, 0.0],
                d,
                gender,
                insertion,
            ),
            round_port("port[b]", [h, 0.0, 0.0], x, d, gender, insertion),
        ],
        axis: vec![[-h, 0.0, 0.0], [h, 0.0, 0.0]],
        body: tube(
            &[([-h, 0.0, 0.0], x, d / 2.0), ([h, 0.0, 0.0], x, d / 2.0)],
            n,
        ),
    }
}

/// Schnittlänge eines geraden Rohrs zwischen zwei Portlagen: Abstand plus die Einstecktiefen der
/// Stutzen (male), die an beiden Enden hineingreifen.
pub fn cut_length(port_distance: f64, insertion_a: f64, insertion_b: f64) -> f64 {
    port_distance + insertion_a + insertion_b
}
