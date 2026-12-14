//! Einheiten nach A08: intern SI als `f64`, an der Schnittstelle jede Grösse als String mit Einheit
//! (`"350 m3/h"`, `"125 mm"`) oder als `{"value": …, "unit": …}`. Reine Zahlen gelten in der
//! Standardeinheit des Feldes. Zusätzlich die Fachschreibweisen `Ø250`, `400x200`, `DN32`, `2 ‰`.
//!
//! Längen werden nach A17 auf 0,01 mm quantisiert ([`quantize_length`]).

use std::fmt;

use serde_json::Value as Json;

/// Physikalische Dimension einer Grösse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dimension {
    Length,
    Area,
    Volume,
    VolumeFlow,
    Pressure,
    Velocity,
    Temperature,
    Power,
    /// Verhältnis, z. B. Gefälle (1 % = 0,01).
    Ratio,
}

/// Eine Einheit: Symbol, Dimension, Faktor und Offset zur SI-Einheit (`si = wert * faktor + offset`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    pub symbol: &'static str,
    pub dim: Dimension,
    pub factor: f64,
    pub offset: f64,
}

const fn u(symbol: &'static str, dim: Dimension, factor: f64) -> Unit {
    Unit {
        symbol,
        dim,
        factor,
        offset: 0.0,
    }
}

/// Alle bekannten Einheiten. Das erste Symbol je Dimension ist die SI-Einheit.
pub const UNITS: &[Unit] = &[
    u("m", Dimension::Length, 1.0),
    u("mm", Dimension::Length, 1e-3),
    u("cm", Dimension::Length, 1e-2),
    u("m2", Dimension::Area, 1.0),
    u("m²", Dimension::Area, 1.0),
    u("cm2", Dimension::Area, 1e-4),
    u("cm²", Dimension::Area, 1e-4),
    u("m3", Dimension::Volume, 1.0),
    u("m³", Dimension::Volume, 1.0),
    u("l", Dimension::Volume, 1e-3),
    u("m3/s", Dimension::VolumeFlow, 1.0),
    u("m³/s", Dimension::VolumeFlow, 1.0),
    u("m3/h", Dimension::VolumeFlow, 1.0 / 3600.0),
    u("m³/h", Dimension::VolumeFlow, 1.0 / 3600.0),
    u("l/s", Dimension::VolumeFlow, 1e-3),
    u("Pa", Dimension::Pressure, 1.0),
    u("hPa", Dimension::Pressure, 100.0),
    u("kPa", Dimension::Pressure, 1e3),
    u("bar", Dimension::Pressure, 1e5),
    u("m/s", Dimension::Velocity, 1.0),
    u("K", Dimension::Temperature, 1.0),
    Unit {
        symbol: "°C",
        dim: Dimension::Temperature,
        factor: 1.0,
        offset: 273.15,
    },
    u("W", Dimension::Power, 1.0),
    u("kW", Dimension::Power, 1e3),
    u("1", Dimension::Ratio, 1.0),
    u("%", Dimension::Ratio, 1e-2),
    u("‰", Dimension::Ratio, 1e-3),
];

pub fn unit(symbol: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.symbol == symbol)
}

/// Eine Grösse in SI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quantity {
    pub si: f64,
    pub dim: Dimension,
}

impl Quantity {
    pub fn new(value: f64, unit: &Unit) -> Self {
        Quantity {
            si: value * unit.factor + unit.offset,
            dim: unit.dim,
        }
    }

    /// Wert in einer Einheit gleicher Dimension.
    pub fn in_unit(&self, unit: &Unit) -> Result<f64, UnitError> {
        if unit.dim != self.dim {
            return Err(UnitError::DimensionMismatch {
                expected: self.dim,
                unit: unit.symbol.into(),
            });
        }
        Ok((self.si - unit.offset) / unit.factor)
    }

    /// Ausgabe immer mit Einheit (A08), z. B. `"125 mm"`.
    pub fn format(&self, unit: &Unit) -> Result<String, UnitError> {
        Ok(format!(
            "{} {}",
            fmt_number(self.in_unit(unit)?),
            unit.symbol
        ))
    }
}

/// Ein Wert, wie er an der Schnittstelle vorkommt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Scalar(Quantity),
    /// `Ø250`: Durchmesser (Länge).
    Diameter(Quantity),
    /// `400x200`: Breite × Höhe (Längen).
    Rect {
        width: Quantity,
        height: Quantity,
    },
    /// `DN32`: Nennweite (dimensionslos, Katalogschlüssel).
    Nominal(u32),
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum UnitError {
    #[error("Wert «{0}» nicht lesbar")]
    Unparsable(String),
    #[error("Einheit «{0}» unbekannt")]
    UnknownUnit(String),
    #[error("Einheit «{unit}» passt nicht zur Dimension {expected:?}")]
    DimensionMismatch { expected: Dimension, unit: String },
    #[error("Wert ist keine endliche Zahl")]
    NotFinite,
}

/// Liest einen Wert. `default_unit` gilt für reine Zahlen und für `Ø`/`x`-Schreibweisen ohne Einheit.
pub fn parse(input: &str, default_unit: &str) -> Result<Value, UnitError> {
    let def = unit(default_unit).ok_or_else(|| UnitError::UnknownUnit(default_unit.into()))?;
    let s = input.trim();
    if let Some(rest) = s.strip_prefix("DN") {
        let n: u32 = rest
            .trim()
            .parse()
            .map_err(|_| UnitError::Unparsable(input.into()))?;
        return Ok(Value::Nominal(n));
    }
    if let Some(rest) = s.strip_prefix('Ø').or_else(|| s.strip_prefix("ø")) {
        let q = parse_scalar(rest, def, Dimension::Length)?;
        return Ok(Value::Diameter(q));
    }
    if let Some((a, b)) = s.split_once(['x', '×']) {
        // Einheit darf am Ende stehen und gilt dann für beide Masse: «400x200 mm».
        let (b_num, b_unit) = split_unit(b.trim());
        let unit_for_both = if b_unit.is_empty() {
            def
        } else {
            lookup(b_unit)?
        };
        let width = parse_scalar(a, unit_for_both, Dimension::Length)?;
        let height = parse_scalar(b_num, unit_for_both, Dimension::Length)?;
        return Ok(Value::Rect { width, height });
    }
    Ok(Value::Scalar(parse_scalar(s, def, def.dim)?))
}

/// Liest einen Wert aus JSON: Zahl (Standardeinheit), String oder `{"value": …, "unit": …}`.
pub fn parse_json(v: &Json, default_unit: &str) -> Result<Value, UnitError> {
    match v {
        Json::Number(n) => {
            let x = n.as_f64().ok_or(UnitError::NotFinite)?;
            let def =
                unit(default_unit).ok_or_else(|| UnitError::UnknownUnit(default_unit.into()))?;
            Ok(Value::Scalar(Quantity::new(finite(x)?, def)))
        }
        Json::String(s) => parse(s, default_unit),
        Json::Object(o) => {
            let x = o
                .get("value")
                .and_then(Json::as_f64)
                .ok_or_else(|| UnitError::Unparsable(v.to_string()))?;
            let sym = o.get("unit").and_then(Json::as_str).unwrap_or(default_unit);
            let un = lookup(sym)?;
            let def =
                unit(default_unit).ok_or_else(|| UnitError::UnknownUnit(default_unit.into()))?;
            if un.dim != def.dim {
                return Err(UnitError::DimensionMismatch {
                    expected: def.dim,
                    unit: sym.into(),
                });
            }
            Ok(Value::Scalar(Quantity::new(finite(x)?, un)))
        }
        _ => Err(UnitError::Unparsable(v.to_string())),
    }
}

fn lookup(sym: &str) -> Result<&'static Unit, UnitError> {
    unit(sym).ok_or_else(|| UnitError::UnknownUnit(sym.into()))
}

fn finite(x: f64) -> Result<f64, UnitError> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(UnitError::NotFinite)
    }
}

/// Trennt Zahl und Einheit: «-2'500.5 mm» → («-2'500.5», «mm»).
fn split_unit(s: &str) -> (&str, &str) {
    let end = s
        .char_indices()
        .find(|(_, c)| {
            !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | '\'' | '’' | 'e' | 'E'))
        })
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    // «e» nur als Exponent zulassen, nicht als Anfang einer Einheit wie «each».
    (s[..end].trim(), s[end..].trim())
}

fn parse_scalar(s: &str, def: &Unit, expected: Dimension) -> Result<Quantity, UnitError> {
    let (num, sym) = split_unit(s.trim());
    if num.is_empty() {
        return Err(UnitError::Unparsable(s.into()));
    }
    let un = if sym.is_empty() { def } else { lookup(sym)? };
    if un.dim != expected {
        return Err(UnitError::DimensionMismatch {
            expected,
            unit: un.symbol.into(),
        });
    }
    let cleaned: String = num.chars().filter(|c| *c != '\'' && *c != '’').collect();
    let x: f64 = cleaned
        .parse()
        .map_err(|_| UnitError::Unparsable(s.into()))?;
    Ok(Quantity::new(finite(x)?, un))
}

/// Länge in m auf 0,01 mm quantisiert (A17).
pub fn quantize_length(m: f64) -> f64 {
    let q = (m * 1e5).round() / 1e5;
    if q == 0.0 { 0.0 } else { q }
}

/// Kurze, stabile Zahlausgabe: höchstens 6 Nachkommastellen, ohne nachlaufende Nullen.
pub fn fmt_number(x: f64) -> String {
    let r = (x * 1e6).round() / 1e6;
    let r = if r == 0.0 { 0.0 } else { r };
    let s = format!("{r:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

impl fmt::Display for Dimension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn scalar(v: Value) -> Quantity {
        match v {
            Value::Scalar(q) => q,
            other => panic!("Skalar erwartet, war {other:?}"),
        }
    }

    #[test]
    fn plain_number_uses_field_default() {
        let q = scalar(parse("125", "mm").expect("ok"));
        assert!((q.si - 0.125).abs() < 1e-12);
        let q = scalar(parse("350", "m3/h").expect("ok"));
        assert!((q.si - 350.0 / 3600.0).abs() < 1e-12);
    }

    #[test]
    fn explicit_units_and_swiss_thousands() {
        assert!((scalar(parse("2'900 mm", "m").expect("ok")).si - 2.9).abs() < 1e-12);
        assert!((scalar(parse("-50 mm", "mm").expect("ok")).si + 0.05).abs() < 1e-12);
        assert!((scalar(parse("350 m³/h", "m3/h").expect("ok")).si - 350.0 / 3600.0).abs() < 1e-12);
        assert!((scalar(parse("20 °C", "°C").expect("ok")).si - 293.15).abs() < 1e-9);
        assert!((scalar(parse("2 ‰", "%").expect("ok")).si - 0.002).abs() < 1e-12);
    }

    #[test]
    fn trade_notations() {
        match parse("Ø250", "mm").expect("ok") {
            Value::Diameter(d) => assert!((d.si - 0.25).abs() < 1e-12),
            o => panic!("{o:?}"),
        }
        match parse("400x200", "mm").expect("ok") {
            Value::Rect { width, height } => {
                assert!((width.si - 0.4).abs() < 1e-12 && (height.si - 0.2).abs() < 1e-12)
            }
            o => panic!("{o:?}"),
        }
        match parse("0.4×0.2 m", "mm").expect("ok") {
            Value::Rect { width, .. } => assert!((width.si - 0.4).abs() < 1e-12),
            o => panic!("{o:?}"),
        }
        assert_eq!(parse("DN32", "mm").expect("ok"), Value::Nominal(32));
    }

    #[test]
    fn errors_are_specific() {
        assert!(matches!(
            parse("50 Pa", "mm"),
            Err(UnitError::DimensionMismatch { .. })
        ));
        assert!(matches!(
            parse("50 furlong", "mm"),
            Err(UnitError::UnknownUnit(_))
        ));
        assert!(matches!(parse("abc", "mm"), Err(UnitError::Unparsable(_))));
    }

    #[test]
    fn json_forms() {
        let j: Json = serde_json::json!({"value": 50, "unit": "mm"});
        assert!((scalar(parse_json(&j, "m").expect("ok")).si - 0.05).abs() < 1e-12);
        let j: Json = serde_json::json!(125);
        assert!((scalar(parse_json(&j, "mm").expect("ok")).si - 0.125).abs() < 1e-12);
        let j: Json = serde_json::json!({"value": 50, "unit": "Pa"});
        assert!(parse_json(&j, "mm").is_err());
    }

    #[test]
    fn format_always_has_unit() {
        let q = Quantity::new(0.125, unit("m").expect("m"));
        assert_eq!(q.format(unit("mm").expect("mm")).expect("ok"), "125 mm");
        let q = Quantity::new(293.15, unit("K").expect("K"));
        assert_eq!(q.format(unit("°C").expect("°C")).expect("ok"), "20 °C");
    }

    proptest! {
        #[test]
        fn roundtrip_length_mm(x in -1.0e6f64..1.0e6) {
            let mm = unit("mm").expect("mm");
            let q = Quantity::new(x, mm);
            let s = q.format(mm).expect("fmt");
            let back = scalar(parse(&s, "mm").expect("parse"));
            prop_assert!((back.si - q.si).abs() <= 1e-9 * x.abs().max(1.0));
        }

        #[test]
        fn quantize_is_idempotent(x in -1.0e4f64..1.0e4) {
            let q = quantize_length(x);
            prop_assert_eq!(quantize_length(q), q);
            prop_assert!((q - x).abs() <= 0.5e-5 + 1e-12);
        }
    }
}
