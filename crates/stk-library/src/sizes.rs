//! Grössen eines Katalogtyps: Reihe (`size_mode: list`) oder Raster (`grid`, A25).

use serde_json::{Map, Value, json};
use stk_catalog::{CommandError, ErrorCode};

use crate::format::quantity;

/// Nennmass einer Grösse in mm: rund `[d]`, eckig `[b, h]`, Reduktion `[d1, d2]`.
pub fn nominal(key: &str) -> Option<Vec<f64>> {
    key.split(['x', '/'])
        .map(|p| p.trim().parse::<f64>().ok())
        .collect()
}

fn mm(q: &str) -> Option<f64> {
    quantity(q).map(|q| q.si * 1000.0)
}

/// Prüft eine Rastergrösse `"BxH"` gegen `size_mode: grid` und liefert die Zeile.
pub fn grid_size(mode: &Value, key: &str) -> Result<Value, String> {
    let (b, h) = key
        .split_once('x')
        .and_then(|(b, h)| Some((b.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?)))
        .ok_or_else(|| format!("«{key}» ist kein Mass B x H"))?;
    let step = mode["step"].as_str().and_then(mm).unwrap_or(0.0);
    let min = mode["min"].as_str().and_then(mm).unwrap_or(0.0);
    let max = mode["max"].as_str().and_then(mm).unwrap_or(f64::MAX);
    for (n, v) in [("Breite", b), ("Höhe", h)] {
        if v < min - 1e-9 || v > max + 1e-9 {
            return Err(format!("{n} {v} mm ausserhalb {min}…{max} mm"));
        }
        if step > 0.0 && ((v - min) / step - ((v - min) / step).round()).abs() > 1e-9 {
            return Err(format!("{n} {v} mm nicht im Raster {step} mm"));
        }
    }
    if let Some(a) = mode["aspect_max"].as_f64()
        && b.max(h) / b.min(h) > a + 1e-9
    {
        return Err(format!(
            "Seitenverhältnis {:.2} über {a}",
            b.max(h) / b.min(h)
        ));
    }
    Ok(json!({"key": key, "values": {"b": format!("{b} mm"), "h": format!("{h} mm")}}))
}

/// Alle Rastergrössen mit Breite und Höhe in `[from, to]` (mm), sortiert nach Breite, Höhe.
pub fn grid_sizes(mode: &Value, from: f64, to: f64) -> Vec<Value> {
    let step = mode["step"].as_str().and_then(mm).unwrap_or(0.0);
    let min = mode["min"].as_str().and_then(mm).unwrap_or(0.0);
    let max = mode["max"].as_str().and_then(mm).unwrap_or(0.0);
    if step <= 0.0 {
        return Vec::new();
    }
    let n = ((max - min) / step).round() as i64;
    let vals: Vec<f64> = (0..=n)
        .map(|i| min + i as f64 * step)
        .filter(|v| *v >= from - 1e-9 && *v <= to + 1e-9)
        .collect();
    let mut out = Vec::new();
    for b in &vals {
        for h in &vals {
            let key = format!("{b}x{h}");
            if let Ok(row) = grid_size(mode, &key) {
                out.push(row);
            }
        }
    }
    out
}

/// Löst eine Grösse eines Typs auf. Fehlt sie: `E_SIZE_NOT_IN_SERIES` mit den nächstgelegenen
/// Grössen im `hint` und `library.list_sizes` als Folgeaufruf (C §7, B-4.6).
pub fn resolve(type_doc: &Value, type_ref: &str, key: &str) -> Result<Value, CommandError> {
    if type_doc["size_mode"]["mode"] == "grid"
        && let Some(row) = type_doc["sizes"]
            .as_array()
            .and_then(|a| a.iter().find(|s| s["key"] == key))
    {
        return Ok(row.clone());
    }
    if type_doc["size_mode"]["mode"] == "grid" {
        return grid_size(&type_doc["size_mode"], key).map_err(|why| {
            CommandError::new(
                ErrorCode::E_SIZE_NOT_IN_SERIES,
                format!("«{key}» liegt nicht im Raster von {type_ref}: {why}"),
            )
            .field("/size")
            .suggest("library.list_sizes", json!({"type": type_ref}))
        });
    }
    let rows = type_doc["sizes"].as_array().cloned().unwrap_or_default();
    if let Some(r) = rows.iter().find(|s| s["key"] == key) {
        return Ok(r.clone());
    }
    let want = nominal(key).and_then(|v| v.first().copied());
    let mut near: Vec<(f64, String)> = rows
        .iter()
        .filter_map(|r| {
            let k = r["key"].as_str()?;
            let n = nominal(k)?.first().copied()?;
            Some(((n - want.unwrap_or(n)).abs(), k.to_string()))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let names: Vec<String> = near.into_iter().take(3).map(|(_, k)| k).collect();
    Err(CommandError::new(
        ErrorCode::E_SIZE_NOT_IN_SERIES,
        format!("Grösse «{key}» gibt es in {type_ref} nicht"),
    )
    .field("/size")
    .hint(format!("Nächstgelegene Grössen: {}", names.join(", ")))
    .suggest("library.list_sizes", json!({"type": type_ref})))
}

/// Grössen einer Reihe nach Bereich (Nennmass, erstes Mass) filtern.
pub fn in_range(rows: &[Value], from: Option<f64>, to: Option<f64>) -> Vec<Value> {
    rows.iter()
        .filter(|r| {
            let n = r["key"]
                .as_str()
                .and_then(nominal)
                .and_then(|v| v.first().copied());
            n.is_some_and(|n| {
                from.is_none_or(|f| n >= f - 1e-9) && to.is_none_or(|t| n <= t + 1e-9)
            })
        })
        .cloned()
        .collect()
}

/// Wert einer `ValueRef` (fest oder Spalte × Faktor + add) für eine Grössenzeile, in mm.
pub fn value_ref_mm(v: &Value, row: &Map<String, Value>) -> Option<f64> {
    match v {
        Value::String(s) => mm(s),
        Value::Object(o) => {
            let c = o.get("column")?.as_str()?;
            let base = row.get(c)?.as_str().and_then(mm)?;
            let k = o.get("factor").and_then(Value::as_f64).unwrap_or(1.0);
            let add = o
                .get("add")
                .and_then(Value::as_str)
                .and_then(mm)
                .unwrap_or(0.0);
            Some(base * k + add)
        }
        _ => None,
    }
}
