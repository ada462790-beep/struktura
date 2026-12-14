//! Körper als Dreiecksnetz: geschlossen, mannigfaltig, nach aussen orientiert (B-12.6).

use std::collections::BTreeMap;

use crate::port::{V3, cross, dot, sub};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Body {
    pub vertices: Vec<V3>,
    pub triangles: Vec<[u32; 3]>,
}

impl Body {
    /// Jede Kante genau zweimal, in entgegengesetzter Richtung: geschlossen und mannigfaltig.
    pub fn is_closed_manifold(&self) -> bool {
        let mut edges: BTreeMap<(u32, u32), i32> = BTreeMap::new();
        for t in &self.triangles {
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                return false;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a, b)).or_default() += 1;
            }
        }
        edges
            .iter()
            .all(|(&(a, b), &n)| n == 1 && edges.get(&(b, a)) == Some(&1))
    }

    /// Volumen (Divergenzsatz); positiv bei Orientierung nach aussen.
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.vertices[i as usize]);
                dot(a, cross(b, c)) / 6.0
            })
            .sum()
    }

    pub fn flip(&mut self) {
        for t in &mut self.triangles {
            t.swap(1, 2);
        }
    }

    /// Manifold-Körper (A12 Schicht 2). `None`, wenn Manifold das Netz nicht annimmt.
    pub fn to_manifold(&self) -> Option<manifold3d::Manifold> {
        let verts: Vec<f64> = self
            .vertices
            .iter()
            .flat_map(|v| v.iter().copied())
            .collect();
        let tris: Vec<u64> = self
            .triangles
            .iter()
            .flat_map(|t| t.iter().map(|&i| u64::from(i)))
            .collect();
        manifold3d::Manifold::from_mesh_f64(&verts, 3, &tris).ok()
    }

    /// Kleinster Dreieckswinkel-Test für entartete Dreiecke (Fläche > 0).
    pub fn has_degenerate(&self) -> bool {
        self.triangles.iter().any(|t| {
            let [a, b, c] = t.map(|i| self.vertices[i as usize]);
            let n = cross(sub(b, a), sub(c, a));
            dot(n, n) < 1e-24
        })
    }
}
