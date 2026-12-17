//! Struktura-Katalogformat v0 (A25): Schema `schemas/catalog/v0.json` plus Regeln, die ein
//! JSON-Schema nicht ausdrücken kann (Schema-Lint).

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;
use stk_foundation::units::{self, Dimension};

/// Das eingefrorene Schema (Paket 15). Änderungen nur als neue Formatversion.
pub const SCHEMA_V0: &str = include_str!("../../../schemas/catalog/v0.json");

/// Spaltennamen, die nicht aus der Grössenzeile kommen, sondern vom Exemplar (Länge eines geraden
/// Stücks) bzw. vom gewählten Winkel.
pub const INSTANCE_COLUMNS: &[&str] = &["length", "angle"];

pub fn schema() -> Value {
    serde_json::from_str(SCHEMA_V0).unwrap_or(Value::Null)
}

/// Ein Befund des Lints: JSON-Pointer und Meldung.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub pointer: String,
    pub message: String,
}

fn f(pointer: impl Into<String>, message: impl Into<String>) -> Finding {
    Finding {
        pointer: pointer.into(),
        message: message.into(),
    }
}

/// Liest eine Grösse mit Einheit (A08) in SI; `None` bei Text ohne Einheit.
pub fn quantity(s: &str) -> Option<units::Quantity> {
    let t = s.trim();
    let split = t
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | '-' | ' ')))
        .map(|(i, _)| i)?;
    let v: f64 = t[..split].trim().parse().ok()?;
    let u = units::unit(t[split..].trim())?;
    Some(units::Quantity::new(v, u))
}

fn check_value_ref(v: &Value, ptr: &str, columns: &BTreeSet<String>, out: &mut Vec<Finding>) {
    match v {
        Value::String(s) => {
            if quantity(s).is_none() {
                out.push(f(
                    ptr,
                    format!("«{s}» ist keine Grösse mit bekannter Einheit"),
                ));
            }
        }
        Value::Object(o) => {
            if let Some(c) = o.get("column").and_then(Value::as_str)
                && !columns.contains(c)
                && !INSTANCE_COLUMNS.contains(&c)
            {
                out.push(f(
                    format!("{ptr}/column"),
                    format!("Spalte «{c}» gibt es nicht"),
                ));
            }
            if let Some(Value::String(a)) = o.get("add")
                && quantity(a).is_none()
            {
                out.push(f(format!("{ptr}/add"), format!("«{a}» ist keine Grösse")));
            }
        }
        _ => {}
    }
}

/// Schema-Lint eines Katalogs. `path` entscheidet, ob `trust: confirmed_by_review` erlaubt ist
/// (nur Dateien unter `catalogs/`, die der Auftraggeber freigibt; CODEOWNERS).
/// `known_types`: Typschlüssel, die ausserhalb dieser Datei schon bekannt sind (für `system`).
pub fn lint(doc: &Value, path: Option<&Path>, known_types: &BTreeSet<String>) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Err(v) = stk_catalog::schema::validate(&schema(), doc) {
        out.extend(v.into_iter().map(|x| f(x.pointer, x.message)));
        return out;
    }
    let trust = doc["catalog"]["trust"].as_str().unwrap_or("");
    if trust == "confirmed_by_review" {
        let under_catalogs = path.is_some_and(|p| {
            p.components().any(|c| c.as_os_str() == "catalogs")
                && !p.components().any(|c| c.as_os_str() == "fixtures")
        });
        if !under_catalogs {
            out.push(f(
                "/catalog/trust",
                "confirmed_by_review nur für freigegebene Dateien unter catalogs/ (A25, K09)",
            ));
        }
    }
    if doc["catalog"]["manufacturer"] == "Norm" && doc["catalog"]["norm"].as_str().is_none() {
        out.push(f("/catalog/norm", "Normkatalog ohne Normbezeichnung"));
    }
    let types = doc["types"].as_array().cloned().unwrap_or_default();
    let mut keys = BTreeSet::new();
    let mut all_keys: BTreeSet<String> = known_types.clone();
    for t in &types {
        if let Some(k) = t["key"].as_str() {
            all_keys.insert(k.to_string());
        }
    }
    let cat_key = doc["catalog"]["key"].as_str().unwrap_or("");
    for (i, t) in types.iter().enumerate() {
        let p = format!("/types/{i}");
        let key = t["key"].as_str().unwrap_or("");
        if !keys.insert(key.to_string()) {
            out.push(f(format!("{p}/key"), format!("Typ «{key}» doppelt")));
        }
        if !key.starts_with(&format!("{cat_key}.")) {
            out.push(f(
                format!("{p}/key"),
                format!("Typschlüssel muss mit dem Katalogschlüssel «{cat_key}.» beginnen"),
            ));
        }
        let columns: BTreeSet<String> = t["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["name"].as_str().map(str::to_string))
            .collect();
        let dims: Vec<(String, String)> = t["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                Some((
                    c["name"].as_str()?.to_string(),
                    c["dimension"].as_str()?.to_string(),
                ))
            })
            .collect();
        let shape = t["shape"].as_str().unwrap_or("");
        let grid = t["size_mode"]["mode"] == "grid";
        if grid {
            if shape != "rect" {
                out.push(f(
                    format!("{p}/size_mode"),
                    "Raster nur für eckige Teile (A25)",
                ));
            }
            for c in ["b", "h"] {
                if !columns.contains(c) {
                    out.push(f(
                        format!("{p}/columns"),
                        format!("Raster braucht die Spalte «{c}»"),
                    ));
                }
            }
            for k in ["step", "min", "max"] {
                let q = t["size_mode"][k].as_str().and_then(quantity);
                if q.is_none_or(|q| q.dim != Dimension::Length || q.si <= 0.0) {
                    out.push(f(format!("{p}/size_mode/{k}"), "positive Länge erwartet"));
                }
            }
        } else if t["sizes"].as_array().is_none_or(Vec::is_empty) {
            out.push(f(format!("{p}/sizes"), "Reihe ohne Grössen"));
        }
        if t["fitting_kind"] == "bend" && t["angle_mode"].is_null() {
            out.push(f(format!("{p}/angle_mode"), "Bogen ohne Winkelangabe"));
        }
        let mut size_keys = BTreeSet::new();
        for (j, s) in t["sizes"].as_array().into_iter().flatten().enumerate() {
            let sp = format!("{p}/sizes/{j}");
            let sk = s["key"].as_str().unwrap_or("");
            if !size_keys.insert(sk.to_string()) {
                out.push(f(format!("{sp}/key"), format!("Grösse «{sk}» doppelt")));
            }
            if let Some(vals) = s["values"].as_object() {
                for (c, v) in vals {
                    let Some((_, dim)) = dims.iter().find(|(n, _)| n == c) else {
                        out.push(f(
                            format!("{sp}/values/{c}"),
                            format!("Spalte «{c}» gibt es nicht"),
                        ));
                        continue;
                    };
                    if dim == "length" {
                        let ok = v
                            .as_str()
                            .and_then(quantity)
                            .is_some_and(|q| q.dim == Dimension::Length);
                        if !ok {
                            out.push(f(format!("{sp}/values/{c}"), "Länge mit Einheit erwartet"));
                        }
                    }
                }
                for (c, dim) in &dims {
                    if dim == "length" && !vals.contains_key(c) {
                        out.push(f(format!("{sp}/values"), format!("Wert für «{c}» fehlt")));
                    }
                }
            }
        }
        for (j, pk) in t["preferred"].as_array().into_iter().flatten().enumerate() {
            let pk = pk.as_str().unwrap_or("");
            let ok = if grid {
                crate::sizes::grid_size(&t["size_mode"], pk).is_ok()
            } else {
                size_keys.contains(pk)
            };
            if !ok {
                out.push(f(
                    format!("{p}/preferred/{j}"),
                    format!("Vorzugsmass «{pk}» nicht in der Reihe"),
                ));
            }
        }
        let mut port_names = BTreeSet::new();
        for (j, port) in t["ports"].as_array().into_iter().flatten().enumerate() {
            let pp = format!("{p}/ports/{j}");
            let name = port["name"].as_str().unwrap_or("");
            if !port_names.insert(name.to_string()) {
                out.push(f(format!("{pp}/name"), format!("Port «{name}» doppelt")));
            }
            let n = port["dimension"].as_array().map_or(0, Vec::len);
            let want = if port["shape"] == "rect" { 2 } else { 1 };
            if n != want {
                out.push(f(
                    format!("{pp}/dimension"),
                    format!("Form {} braucht {want} Mass", port["shape"]),
                ));
            }
            for (k, v) in port["dimension"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                check_value_ref(v, &format!("{pp}/dimension/{k}"), &columns, &mut out);
            }
            for k in ["insertion", "overhang"] {
                if !port[k].is_null() {
                    check_value_ref(&port[k], &format!("{pp}/{k}"), &columns, &mut out);
                }
            }
            for (k, v) in port["frame"]["position"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                check_value_ref(v, &format!("{pp}/frame/position/{k}"), &columns, &mut out);
            }
            if let Some(d) = port["frame"]["direction"].as_array() {
                let len: f64 = d
                    .iter()
                    .filter_map(Value::as_f64)
                    .map(|x| x * x)
                    .sum::<f64>()
                    .sqrt();
                if (len - 1.0).abs() > 1e-6 {
                    out.push(f(
                        format!("{pp}/frame/direction"),
                        "Richtung muss Länge 1 haben",
                    ));
                }
            }
        }
        for k in ["delivery_length", "max_length"] {
            if !t[k].is_null() {
                check_value_ref(&t[k], &format!("{p}/{k}"), &columns, &mut out);
            }
        }
        if !t["bendable"].is_null() {
            check_value_ref(
                &t["bendable"]["min_radius"],
                &format!("{p}/bendable/min_radius"),
                &columns,
                &mut out,
            );
        }
        if let Some(sa) = t["support_allowance"].as_object() {
            for (k, v) in sa {
                check_value_ref(v, &format!("{p}/support_allowance/{k}"), &columns, &mut out);
            }
        }
        for (j, z) in t["service_zones"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            for k in ["depth", "width"] {
                if !z[k].is_null() {
                    check_value_ref(
                        &z[k],
                        &format!("{p}/service_zones/{j}/{k}"),
                        &columns,
                        &mut out,
                    );
                }
            }
        }
        if let Some(sys) = t["system"].as_object() {
            for (role, target) in sys {
                let target = target.as_str().unwrap_or("");
                if !all_keys.contains(target) {
                    out.push(f(
                        format!("{p}/system/{role}"),
                        format!("Typ «{target}» ist unbekannt"),
                    ));
                }
            }
        }
    }
    out.sort();
    out
}
