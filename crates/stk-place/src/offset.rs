//! Etagenbogen (A23, `FittingPolicy.offset`, Paket 22): Versatz eines Kanals um `delta` quer zur
//! Laufrichtung mit zwei Bögen gleichen Winkels und einem schrägen Rohrstück dazwischen.
//!
//! Ebene Geometrie in Laufrichtung `x` und Versatzrichtung `w` (m). Die Achse ist eine Polylinie
//! mit den Ecken `V1 = (x1, 0)` und `V2 = (x2, delta)`; an jeder Ecke sitzt ein Bogen mit Radius
//! `r` und Winkel `alpha`. Tangentenlänge je Bogen `t = r·tan(alpha/2)`, Stutzen `insertion`.
//! Zwischen den Bögen liegt ein Rohr mit Achslänge `L12 − 2·t − 2·insertion` (Stutzenspitzen).

use serde_json::json;
use stk_catalog::{CommandError, ErrorCode};

/// Kürzestes Rohrstück zwischen zwei Bögen (Achse), solange der Katalog keines nennt: 1 mm.
pub const MIN_PIECE: f64 = 0.001;

/// Wahl des Winkels (C §6.0.1 `FittingPolicy.offset`, ohne `offset_piece`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnglePolicy {
    /// Flachster Winkel der Reihe, der in die verfügbare Länge passt.
    Flattest,
    /// Fester Winkel in Grad.
    Fixed(f64),
}

/// Bogenwerte aus dem Katalog (m, Grad).
#[derive(Debug, Clone)]
pub struct BendData {
    pub r: f64,
    pub insertion: f64,
    pub angles: Vec<f64>,
}

/// Ergebnis: Ecken und Längen in m.
#[derive(Debug, Clone, PartialEq)]
pub struct Etage {
    pub alpha: f64,
    /// Lage der ersten Ecke ab Beginn der verfügbaren Strecke.
    pub x1: f64,
    /// Lage der zweiten Ecke.
    pub x2: f64,
    /// Länge in Laufrichtung von der ersten bis zur letzten Stutzenspitze.
    pub run: f64,
    /// Achslänge des schrägen Rohrs zwischen den Stutzenspitzen.
    pub piece_axis: f64,
}

/// Geometrie für einen Winkel, ohne Prüfung der verfügbaren Länge.
pub fn for_angle(delta: f64, alpha_deg: f64, b: &BendData) -> Option<Etage> {
    let a = alpha_deg.to_radians();
    let (s, c) = (libm::sin(a), libm::cos(a));
    if s <= 0.0 || delta <= 0.0 {
        return None;
    }
    let t = b.r * libm::tan(a / 2.0);
    let l12 = delta / s; // Abstand der Ecken
    let piece_axis = l12 - 2.0 * t - 2.0 * b.insertion;
    if piece_axis < MIN_PIECE - 1e-12 {
        return None;
    }
    // Von der äusseren Stutzenspitze des ersten Bogens bis zur Ecke: t + insertion.
    let lead = t + b.insertion;
    let x1 = lead;
    let x2 = x1 + l12 * c;
    Some(Etage {
        alpha: alpha_deg,
        x1,
        x2,
        run: x2 + lead,
        piece_axis,
    })
}

/// Wählt den Winkel nach `policy` und prüft, dass der Versatz in `avail` passt.
pub fn plan(
    delta: f64,
    avail: f64,
    b: &BendData,
    policy: AnglePolicy,
) -> Result<Etage, CommandError> {
    if delta <= 0.0 {
        return Err(CommandError::validation(
            "/height",
            "Kein Versatz: neue Lage gleich der alten",
        ));
    }
    let mut angles: Vec<f64> = match policy {
        AnglePolicy::Flattest => b.angles.clone(),
        AnglePolicy::Fixed(a) => {
            if !b.angles.iter().any(|x| (x - a).abs() <= 0.01) {
                return Err(CommandError::new(
                    ErrorCode::E_NO_FITTING,
                    format!("Kein Bogen {a}° in der Winkelreihe"),
                )
                .field("/fittings/offset")
                .hint(format!(
                    "Verfügbare Winkel: {}",
                    b.angles
                        .iter()
                        .map(|x| format!("{x}°"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
            vec![a]
        }
    };
    angles.sort_by(f64::total_cmp);
    let mut best_need: Option<f64> = None;
    for a in angles {
        let Some(e) = for_angle(delta, a, b) else {
            continue;
        };
        if e.run <= avail + 1e-9 {
            return Ok(e);
        }
        best_need = Some(best_need.map_or(e.run, |n: f64| n.min(e.run)));
    }
    let need = best_need;
    Err(CommandError::new(
        ErrorCode::E_DOES_NOT_FIT,
        match need {
            Some(n) => format!(
                "Etagenbogen braucht mindestens {} mm Länge, verfügbar sind {} mm",
                crate::scene::mm_num(n),
                crate::scene::mm_num(avail)
            ),
            None => format!(
                "Versatz {} mm ist mit diesen Bögen nicht möglich (Stück zwischen den Bögen zu kurz)",
                crate::scene::mm_num(delta)
            ),
        },
    )
    .field("/fittings/offset")
    .hint("Längeren Abschnitt wählen, steileren Winkel zulassen oder ein Etagenstück aus dem Katalog nehmen.")
    .suggest("library.search", json!({"query": "etagenstück"})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bend() -> BendData {
        // Testkatalog rund Ø 250: R = 250 mm, Einstecktiefe 40 mm, Winkel 15…90°.
        BendData {
            r: 0.25,
            insertion: 0.04,
            angles: vec![15.0, 30.0, 45.0, 60.0, 90.0],
        }
    }

    #[test]
    fn rise_and_run_close() {
        let b = bend();
        for a in [15.0, 30.0, 45.0, 60.0, 90.0] {
            let Some(e) = for_angle(0.4, a, &b) else {
                continue;
            };
            let ar = a.to_radians();
            // Ecken liegen auf der Geraden mit Winkel a; Versatz exakt.
            let rise = (e.x2 - e.x1) * libm::tan(ar);
            if a < 90.0 {
                assert!((rise - 0.4).abs() < 1e-9, "{a}: {rise}");
            }
            let t = b.r * libm::tan(ar / 2.0);
            assert!((e.run - (e.x2 - e.x1) - 2.0 * (t + b.insertion)).abs() < 1e-12);
        }
    }

    #[test]
    fn flattest_fits_or_steeper() {
        let b = bend();
        // 400 mm Versatz, viel Platz → 15°.
        let e = plan(0.4, 10.0, &b, AnglePolicy::Flattest).expect("15°");
        assert_eq!(e.alpha, 15.0);
        // wenig Platz → steiler
        let e2 = plan(0.4, e.run - 0.01, &b, AnglePolicy::Flattest).expect("steiler");
        assert!(e2.alpha > 15.0);
        assert!(e2.run <= e.run - 0.01);
    }

    #[test]
    fn too_short_and_too_small() {
        let b = bend();
        let e = plan(0.4, 0.3, &b, AnglePolicy::Flattest).expect_err("kurz");
        assert_eq!(e.code, ErrorCode::E_DOES_NOT_FIT);
        // 10 mm Versatz: bei keinem Winkel bleibt ein Stück zwischen den Bögen.
        let e = plan(0.01, 10.0, &b, AnglePolicy::Flattest).expect_err("klein");
        assert_eq!(e.code, ErrorCode::E_DOES_NOT_FIT);
        let e = plan(0.4, 10.0, &b, AnglePolicy::Fixed(75.0)).expect_err("75");
        assert_eq!(e.code, ErrorCode::E_NO_FITTING);
    }

    #[test]
    fn piece_axis_matches_corner_distance() {
        let b = bend();
        let e = plan(0.4, 10.0, &b, AnglePolicy::Fixed(45.0)).expect("45");
        let l12 = 0.4 / libm::sin(45f64.to_radians());
        let t = 0.25 * libm::tan(22.5f64.to_radians());
        assert!((e.piece_axis - (l12 - 2.0 * t - 0.08)).abs() < 1e-12);
    }
}
