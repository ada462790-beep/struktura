//! Herstellerbauteil-IFC → Struktura-Katalogformat v0 (Paket 73).
//!
//! Hersteller und Portale (z. B. MEPcontent) liefern Geräte, Durchlässe und Klappen als IFC mit
//! `IfcDistributionPort`s. Der Worker liest Klasse, Eigenschaftssätze, Hüllquader und Ports
//! (Methode `products`); diese Abbildung macht daraus Katalogtypen, die `library.import` übernimmt
//! – kein zweiter Weg ins Modell. Die Typen bleiben `untrusted` (A25, K09): Texte aus dem IFC sind
//! Daten, und jede Annahme steht im Bericht, damit ein Mensch sie prüft.
//!
//! Regeln:
//! - Je Datei ein Typ: das Element mit den meisten Ports. Weitere Elemente mit Ports und Dateien
//!   ohne Ports nennt der Bericht.
//! - Grössenreihen: Dateien mit gleichem Artikel, gleicher Kategorie und gleichen Anschlüssen
//!   (Name, Art, Richtung) werden ein Typ mit einer Zeile je Grösse; Port-Lagen, die sich je
//!   Grösse ändern, stehen in Spalten (`pa_x` …).
//! - Eckige Anschlüsse (kein Ø, aber Breite/Höhe): Port `rect` mit Spalten `kb` × `kh`.
//! - Ursprung des Typs = Mitte des Hüllquaders im Grundriss, Unterkante (wie `part.place` mit
//!   `height.edge = bottom`). Spalten `b` (x), `t` (y), `h` (z) = Hüllquader, `d` = Luftanschluss-Ø.
//! - Portart: `PredefinedType` DUCT/PIPE/CABLE, sonst Regel: `SOURCEANDSINK` neben gerichteten
//!   Ports = Strom (weggelassen); Port im untersten Zehntel bei vorhandenem Ablauf-Ø = Kondensat.
//! - Richtung: IFC-Exporte legen die z-Achse des Ports in Strömungsrichtung; die Anschlussnormale
//!   zeigt nach aussen, bei `SINK` also gegen z.

use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Angaben, die nicht im IFC stehen.
#[derive(Debug, Clone)]
pub struct Options {
    /// Präfix der Typschlüssel und Katalogschlüssel, z. B. `zehnder.mepcontent`.
    pub key: String,
    pub title: String,
    /// Stand der Daten (ISO-Datum), z. B. Download-Datum.
    pub date: String,
    /// Hersteller, falls er im IFC fehlt oder überschrieben werden soll.
    pub manufacturer: Option<String>,
    /// Quelle für `validity.source`, z. B. «MEPcontent (mepcontent.com)».
    pub source: String,
}

/// Ergebnis: Katalog im Format v0 und Bericht (eine Zeile je Annahme oder Auslassung).
#[derive(Debug, Clone)]
pub struct Converted {
    pub catalog: Value,
    pub report: Vec<String>,
    pub types: usize,
    pub skipped: usize,
}

const DUCT_D: &[&str] = &[
    "Duct Diameter",
    "Air Duct Connection Diameter",
    // Nennweite vor «Diameter»: Air-Concepts VSR-DW nennt dort den Aussen-Ø der Dämmung
    "Nominal Diameter 1",
    "Nominal Diameter",
    // Brink Flair: «Diameter» ist dort der Kondensatablauf
    "Connection Diameter",
    "Diameter 1",
    "Diameter",
    "Device diameter",
];
/// Eckiger Luftanschluss: Breite × Höhe (z. B. Air-Concepts VSQ «Plenum Width/Height»).
const DUCT_W: &[&str] = &["Plenum Width", "Duct Width", "Connection Width"];
const DUCT_H: &[&str] = &["Plenum Height", "Duct Height", "Connection Height"];
const DRAIN_D: &[&str] = &["Drain Diameter"];
const PIPE_D: &[&str] = &[
    "Drain Diameter",
    "Pipe Connection Diameter",
    "Water Inlet Connection Diameter",
];

/// Wert einer Eigenschaft aus irgendeinem Satz (Element vor Typ, Sätze alphabetisch).
fn prop<'a>(p: &'a Value, names: &[&str]) -> Option<&'a Value> {
    for name in names {
        for key in ["psets", "type_psets"] {
            if let Some(sets) = p[key].as_object() {
                for set in sets.values() {
                    if let Some(v) = set.get(*name)
                        && !v.is_null()
                        && v.as_str() != Some("")
                    {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

fn prop_text(p: &Value, names: &[&str]) -> Option<String> {
    prop(p, names).map(|v| match v {
        Value::String(s) => s.trim().to_string(),
        o => o.to_string(),
    })
}

/// Länge aus einem Eigenschaftssatz in mm (Modelleinheit × `unit`); Texte wie «160|190» nehmen die
/// erste Zahl.
fn prop_mm(p: &Value, names: &[&str], unit: f64) -> Option<f64> {
    let v = prop(p, names)?;
    let x = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .find(|t| !t.is_empty())?
            .parse()
            .ok()?,
        _ => return None,
    };
    (x > 0.0).then_some(x * unit)
}

fn r1(v: f64) -> f64 {
    let x = (v * 10.0).round() / 10.0;
    if x == 0.0 { 0.0 } else { x }
}

fn mm(v: f64) -> String {
    format!("{} mm", r1(v))
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c {
            'ä' => 'a',
            'ö' => 'o',
            'ü' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').chars().take(60).collect()
}

/// Nennweite im Artikelnamen, z. B. «CAV-AERO-DN125-…» → 125.
fn nominal_in_name(name: &str) -> Option<f64> {
    let up = name.to_uppercase();
    let i = up.find("DN")?;
    let digits: String = up[i + 2..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn category(p: &Value) -> (&'static str, bool) {
    match p["class"].as_str().unwrap_or("") {
        "IfcAirTerminal" => ("terminal", true),
        "IfcAirTerminalBox" | "IfcDamper" => ("damper", true),
        "IfcValve" => ("valve", true),
        "IfcHeatExchanger"
        | "IfcUnitaryEquipment"
        | "IfcFan"
        | "IfcAirToAirHeatRecovery"
        | "IfcCoil"
        | "IfcFilter"
        | "IfcDuctSilencer" => ("equipment", true),
        _ => match prop_text(p, &["Category"]).as_deref() {
            Some("Air Terminals") => ("terminal", false),
            Some("Duct Accessories") => ("damper", false),
            _ => ("equipment", false),
        },
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Kind {
    Air,
    Pipe,
}

struct PortIn {
    kind: Kind,
    flow: &'static str,
    pos: [f64; 3],
    dir: [f64; 3],
}

fn arr3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    Some([
        a.first()?.as_f64()?,
        a.get(1)?.as_f64()?,
        a.get(2)?.as_f64()?,
    ])
}

/// Katalog aus den Worker-Antworten (`products`) je Datei: `(Dateiname, Antwort)`.
pub fn to_catalog(sources: &[(String, Value)], opt: &Options) -> Converted {
    let mut report = Vec::new();
    let mut types = Vec::new();
    let mut keys = BTreeSet::new();
    let mut makers = BTreeSet::new();
    let mut skipped = 0;
    let mut raw: Vec<(String, Value)> = Vec::new();
    for (file, res) in sources {
        let unit = res["length_unit_mm"].as_f64().unwrap_or(1.0);
        let products = res["products"].as_array().cloned().unwrap_or_default();
        let mut with_ports: Vec<&Value> = products
            .iter()
            .filter(|p| p["ports"].as_array().is_some_and(|a| !a.is_empty()))
            .collect();
        // meiste Ports zuerst; bei Gleichstand die Reihenfolge des Workers (GlobalId)
        with_ports.sort_by_key(|p| std::cmp::Reverse(p["ports"].as_array().map_or(0, Vec::len)));
        let Some(p) = with_ports.first().copied() else {
            report.push(format!(
                "{file}: ohne Anschlüsse (Ports) – nicht übernommen"
            ));
            skipped += 1;
            continue;
        };
        if with_ports.len() > 1 {
            report.push(format!(
                "{file}: {} weitere Teile mit Anschlüssen nicht übernommen ({})",
                with_ports.len() - 1,
                with_ports[1..]
                    .iter()
                    .filter_map(|q| q["class"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        match one_type(file, p, unit, &mut report) {
            Some((t, maker)) => {
                makers.extend(maker);
                raw.push((file.clone(), t));
            }
            None => skipped += 1,
        }
    }
    for (file, mut t, merged) in merge_sizes(raw) {
        let mut key = t["key"].as_str().unwrap_or_default().to_string();
        if key.is_empty() {
            key = "typ".into();
        }
        let base = format!("{}.{key}", opt.key);
        let mut k = base.clone();
        let mut n = 2;
        while keys.contains(&k) {
            k = format!("{base}_{n}");
            n += 1;
        }
        if k != base {
            report.push(format!("{file}: Schlüssel {base} doppelt → {k}"));
        }
        if merged > 1 {
            report.push(format!(
                "{k}: {merged} Dateien als Grössenreihe zusammengefasst"
            ));
        }
        keys.insert(k.clone());
        t["key"] = json!(k);
        types.push(t);
    }
    let manufacturer = opt.manufacturer.clone().unwrap_or_else(|| {
        if makers.len() > 1 {
            report.push(format!(
                "mehrere Hersteller im IFC ({}); Katalog nennt den ersten",
                makers.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        makers
            .first()
            .cloned()
            .unwrap_or_else(|| "unbekannt".into())
    });
    let n = types.len();
    let catalog = json!({
        "format": "struktura-catalog",
        "format_version": 0,
        "catalog": {
            "key": opt.key,
            "title": opt.title,
            "version": opt.date,
            "manufacturer": manufacturer,
            "validity": {"date": opt.date, "source": opt.source},
            "trust": "untrusted",
            "note": "Aus Hersteller-IFC umgewandelt (struktura library from-ifc); Ports und Masse vor Gebrauch prüfen."
        },
        "types": types,
    });
    Converted {
        catalog,
        report,
        types: n,
        skipped,
    }
}

fn one_type(
    file: &str,
    p: &Value,
    unit: f64,
    report: &mut Vec<String>,
) -> Option<(Value, Option<String>)> {
    let (cat, by_class) = category(p);
    let class = p["class"].as_str().unwrap_or("?");
    if !by_class {
        report.push(format!(
            "{file}: {class} → Kategorie «{cat}» angenommen (aus Eigenschaft Category)"
        ));
    }
    let article = prop_text(p, &["Article Type", "Model", "Type Name"])
        .or_else(|| p["type_name"].as_str().map(str::to_string))
        .or_else(|| p["name"].as_str().map(str::to_string))
        .unwrap_or_else(|| file.to_string());
    let name: String = article.chars().take(200).collect();
    let maker = prop_text(p, &["Manufacturer"]);
    let art_no = prop_text(p, &["Manufacturer Art. No.", "ArticleNumber"]);

    // Hüllquader (mm) und Ursprung Mitte/Unterkante
    let (lo, hi) = match (arr3(&p["bbox"]["min"]), arr3(&p["bbox"]["max"])) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            report.push(format!(
                "{file}: keine Geometrie lesbar – Hüllquader fehlt, nicht übernommen"
            ));
            return None;
        }
    };
    let o = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
    let height = hi[2] - lo[2];

    let duct_d = prop_mm(p, DUCT_D, unit);
    let drain_d = prop_mm(p, DRAIN_D, unit);
    let pipe_d = prop_mm(p, PIPE_D, unit);
    let ports_in = p["ports"].as_array().cloned().unwrap_or_default();
    let directed = ports_in
        .iter()
        .filter(|q| matches!(q["flow"].as_str(), Some("SOURCE" | "SINK")))
        .count();
    let mut ports = Vec::new();
    let mut cable = 0;
    let mut interior = 0;
    for q in &ports_in {
        let (Some(pos), Some(z)) = (arr3(&q["position"]), arr3(&q["z"])) else {
            continue;
        };
        let flow_ifc = q["flow"].as_str().unwrap_or("");
        // Port ohne Art tief im Inneren des Hüllquaders (z. B. Messstutzen in der Achse eines
        // runden Reglers) ist kein Leitungsanschluss
        let inside = arr3(&q["z"]).is_some_and(|z| {
            // Achse, in die der Port zeigt: dort mehr als ein Viertel von beiden Flächen weg
            let i = (0..3)
                .max_by(|a, b| z[*a].abs().total_cmp(&z[*b].abs()))
                .unwrap_or(0);
            let m = 0.25 * (hi[i] - lo[i]);
            pos[i] > lo[i] + m && pos[i] < hi[i] - m
        });
        if inside && q["predefined"].as_str().is_none() {
            interior += 1;
            continue;
        }
        let kind = match q["predefined"].as_str() {
            Some("CABLE") => {
                cable += 1;
                continue;
            }
            Some("DUCT") => Kind::Air,
            Some("PIPE") => Kind::Pipe,
            _ if flow_ifc == "SOURCEANDSINK" && directed > 0 => {
                cable += 1;
                continue;
            }
            _ if drain_d.is_some() && pos[2] <= lo[2] + 0.1 * height => Kind::Pipe,
            _ => Kind::Air,
        };
        let s = if flow_ifc == "SINK" { -1.0 } else { 1.0 };
        let len = (z[0] * z[0] + z[1] * z[1] + z[2] * z[2]).sqrt().max(1e-9);
        let dir = z.map(|c| {
            let x = (s * c / len * 1e6).round() / 1e6;
            if x == 0.0 { 0.0 } else { x }
        });
        ports.push(PortIn {
            kind,
            flow: match flow_ifc {
                "SOURCE" => "out",
                "SINK" => "in",
                _ => "both",
            },
            pos: [pos[0] - o[0], pos[1] - o[1], pos[2] - o[2]],
            dir,
        });
    }
    // Zwei Luftanschlüsse mit Ø d können nicht näher als d beieinander liegen: solche Paare sind
    // Rohranschlüsse (z. B. Wasser am Heizregister), die das IFC ohne Portart liefert.
    if let Some(dd) = duct_d {
        let close: Vec<bool> = ports
            .iter()
            .enumerate()
            .map(|(i, a)| {
                a.kind == Kind::Air
                    && ports.iter().enumerate().any(|(j, b)| {
                        // nur gleich gerichtete Paare (Vor-/Rücklauf nebeneinander); einander
                        // gegenüberliegende Enden eines kurzen Bauteils bleiben Luftanschlüsse
                        let same =
                            a.dir[0] * b.dir[0] + a.dir[1] * b.dir[1] + a.dir[2] * b.dir[2] > 0.9;
                        j != i && same && b.kind == Kind::Air && {
                            let v = [
                                a.pos[0] - b.pos[0],
                                a.pos[1] - b.pos[1],
                                a.pos[2] - b.pos[2],
                            ];
                            (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() < 0.9 * dd
                        }
                    })
            })
            .collect();
        let n = close.iter().filter(|c| **c).count();
        if n > 0 {
            for (x, c) in ports.iter_mut().zip(&close) {
                if *c {
                    x.kind = Kind::Pipe;
                }
            }
            report.push(format!(
                "{file}: {n} Ports liegen enger als Ø{} mm beieinander → als Rohranschlüsse angenommen",
                r1(dd)
            ));
        }
    }
    if interior > 0 {
        report.push(format!(
            "{file}: {interior} Port(s) im Inneren des Bauteils ohne Portart weggelassen"
        ));
    }
    if cable > 0 {
        report.push(format!(
            "{file}: {cable} Port(s) als Stromanschluss weggelassen (CABLE oder ungerichtet)"
        ));
    }
    if ports.is_empty() {
        report.push(format!(
            "{file}: keine Luft- oder Rohranschlüsse – nicht übernommen"
        ));
        return None;
    }
    let has_air = ports.iter().any(|x| x.kind == Kind::Air);
    let has_pipe = ports.iter().any(|x| x.kind == Kind::Pipe);
    let rect = match (duct_d, prop_mm(p, DUCT_W, unit), prop_mm(p, DUCT_H, unit)) {
        (None, Some(w), Some(h)) if has_air && !has_pipe => Some((w, h)),
        _ => None,
    };
    let Some(d) = duct_d
        .filter(|_| has_air)
        .or(if has_air { None } else { pipe_d })
        .or(rect.map(|(w, h)| w.min(h)))
    else {
        report.push(format!(
            "{file}: Anschluss-Ø nicht gefunden (Eigenschaften {}; eckig {} × {}) – nicht übernommen",
            DUCT_D.join(", "),
            DUCT_W.join("/"),
            DUCT_H.join("/")
        ));
        return None;
    };
    let dk = if has_pipe && has_air {
        match pipe_d {
            Some(x) => Some(x),
            None => {
                report.push(format!(
                    "{file}: Rohranschluss ohne Ø – Rohranschlüsse weggelassen"
                ));
                ports.retain(|x| x.kind == Kind::Air);
                None
            }
        }
    } else {
        None
    };
    let pipe_medium = if drain_d.is_some() {
        "Kondensat"
    } else {
        "Wasser"
    };
    // feste Reihenfolge: Luft vor Rohr, dann von unten nach oben, y, x
    ports.sort_by(|a, b| {
        a.kind.cmp(&b.kind).then(
            [a.pos[2], a.pos[1], a.pos[0]]
                .partial_cmp(&[b.pos[2], b.pos[1], b.pos[0]])
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    let (mut na, mut np) = (0u8, 0usize);
    let air_only_pipe = !has_air;
    let ports_out: Vec<Value> = ports
        .iter()
        .map(|x| {
            let (pname, col, medium) = if x.kind == Kind::Air || air_only_pipe {
                let c = (b'a' + na.min(25)) as char;
                na += 1;
                (
                    format!("port[{c}]"),
                    "d",
                    if air_only_pipe { pipe_medium } else { "Luft" },
                )
            } else {
                np += 1;
                (format!("port[rohr_{np}]"), "dk", pipe_medium)
            };
            let (shape, dimension) = match rect {
                Some(_) => ("rect", json!([{"column": "kb"}, {"column": "kh"}])),
                None => ("round", json!([{"column": col}])),
            };
            json!({
                "name": pname,
                "medium": medium,
                "shape": shape,
                "dimension": dimension,
                "joint": "push",
                "gender": "male",
                "flow": x.flow,
                "frame": {"position": [mm(x.pos[0]), mm(x.pos[1]), mm(x.pos[2])], "direction": x.dir},
            })
        })
        .collect();
    if let Some(nominal) = nominal_in_name(&article)
        && (nominal - d).abs() > 0.5
    {
        report.push(format!(
            "{file}: Name nennt DN/Ø {nominal}, das IFC Ø{} mm – prüfen",
            r1(d)
        ));
    }
    let air = ports.iter().filter(|x| x.kind == Kind::Air).count();
    let conn = match rect {
        Some((w, h)) => format!("{} × {}", r1(w), r1(h)),
        None => format!("Ø{}", r1(d)),
    };
    report.push(format!(
        "{file}: {class} → {cat} «{name}», {conn} mm, {} × {} × {} mm, {air} Luft- / {} Rohranschlüsse",
        r1(hi[0] - lo[0]),
        r1(hi[1] - lo[1]),
        r1(height),
        ports.len() - air
    ));

    let mut columns = vec![
        json!({"name": "d", "dimension": "length", "title": if rect.is_some() { "Anschluss (kleinere Seite)" } else { "Anschluss-Ø" }}),
        json!({"name": "b", "dimension": "length", "title": "Breite (x)"}),
        json!({"name": "t", "dimension": "length", "title": "Tiefe (y)"}),
        json!({"name": "h", "dimension": "length", "title": "Höhe"}),
    ];
    let mut values = json!({
        "d": mm(d),
        "b": mm(hi[0] - lo[0]),
        "t": mm(hi[1] - lo[1]),
        "h": mm(height),
    });
    if let Some(k) = dk {
        columns.push(json!({"name": "dk", "dimension": "length", "title": "Rohranschluss-Ø"}));
        values["dk"] = json!(mm(k));
    }
    if let Some((w, h)) = rect {
        columns.push(json!({"name": "kb", "dimension": "length", "title": "Anschluss-Breite"}));
        columns.push(json!({"name": "kh", "dimension": "length", "title": "Anschluss-Höhe"}));
        values["kb"] = json!(mm(w));
        values["kh"] = json!(mm(h));
    }
    let size_key = match rect {
        Some((w, h)) => format!("{}x{}", w.round() as i64, h.round() as i64),
        None => format!("{}", d.round() as i64),
    };
    let mut row = json!({"key": size_key, "values": values});
    if let Some(a) = art_no {
        row["article_number"] = json!(a);
    }
    let key = slug(&article);
    let t = json!({
        "key": if key.is_empty() { "typ".to_string() } else { key },
        "name": name,
        "category": cat,
        "shape": if rect.is_some() { "rect" } else { "round" },
        "medium": ["Luft"],
        "columns": columns,
        "size_mode": {"mode": "list"},
        "sizes": [row],
        "ports": ports_out,
    });
    Some((t, maker))
}

/// Merkmal, das gleich sein muss, damit zwei Dateien eine Grössenreihe bilden: Artikel,
/// Kategorie, Form, Spalten und je Anschluss Name, Medium, Form, Fluss und Richtung.
fn family(t: &Value) -> String {
    let ports: Vec<Value> = t["ports"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| {
                    json!([
                        p["name"],
                        p["medium"],
                        p["shape"],
                        p["flow"],
                        p["frame"]["direction"]
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let cols: Vec<&Value> = t["columns"]
        .as_array()
        .map(|a| a.iter().map(|c| &c["name"]).collect())
        .unwrap_or_default();
    json!([series_name(t), t["category"], t["shape"], cols, ports]).to_string()
}

/// Artikelname ohne angehängte Grösse, z. B. «VCR-DW-160» mit Grösse 160 → «VCR-DW».
fn series_name(t: &Value) -> String {
    let name = t["name"].as_str().unwrap_or_default();
    let size = t["sizes"][0]["key"].as_str().unwrap_or_default();
    let sep = |c: char| matches!(c, '-' | '_' | ' ' | '/');
    match name.strip_suffix(size) {
        Some(rest) if !size.is_empty() && rest.ends_with(sep) => {
            rest.trim_end_matches(sep).to_string()
        }
        _ => name.to_string(),
    }
}

/// Fasst Dateien derselben Grössenreihe zu einem Typ zusammen (siehe Modulkopf). Eine Grösse,
/// die es in der Reihe schon gibt, bleibt ein eigener Typ. Gibt (erste Datei, Typ, Anzahl
/// Dateien) zurück, in der Reihenfolge der ersten Datei.
fn merge_sizes(raw: Vec<(String, Value)>) -> Vec<(String, Value, usize)> {
    let mut out: Vec<(String, Value, Vec<Value>)> = Vec::new();
    for (file, t) in raw {
        let fam = family(&t);
        let size = t["sizes"][0]["key"].clone();
        let slot = out.iter().position(|(_, u, members)| {
            family(u) == fam && !members.iter().any(|m| m["sizes"][0]["key"] == size)
        });
        match slot {
            Some(i) => out[i].2.push(t),
            None => {
                let first = t.clone();
                out.push((file, first, vec![t]));
            }
        }
    }
    out.into_iter()
        .map(|(file, mut t, members)| {
            let n = members.len();
            if n < 2 {
                return (file, t, 1);
            }
            let mut members = members;
            // Zeilen nach Anschlussgrösse
            let num = |m: &Value| -> (f64, f64) {
                let v = &m["sizes"][0]["values"];
                let f = |k: &str| {
                    v[k].as_str()
                        .and_then(|x| x.trim_end_matches(" mm").parse::<f64>().ok())
                        .unwrap_or(0.0)
                };
                if v.get("kb").is_some() {
                    (f("kb"), f("kh"))
                } else {
                    (f("d"), 0.0)
                }
            };
            members.sort_by(|a, b| num(a).partial_cmp(&num(b)).unwrap_or(std::cmp::Ordering::Equal));
            let ports = t["ports"].as_array().cloned().unwrap_or_default();
            let mut ports_out = ports.clone();
            let mut extra_cols = Vec::new();
            let mut rows: Vec<Value> = members.iter().map(|m| m["sizes"][0].clone()).collect();
            for (pi, port) in ports.iter().enumerate() {
                let letter = port["name"]
                    .as_str()
                    .unwrap_or("")
                    .trim_start_matches("port[")
                    .trim_end_matches(']')
                    .to_string();
                for (ci, axis) in ["x", "y", "z"].into_iter().enumerate() {
                    let vals: Vec<Value> = members
                        .iter()
                        .map(|m| m["ports"][pi]["frame"]["position"][ci].clone())
                        .collect();
                    if vals.iter().all(|v| *v == vals[0]) {
                        continue;
                    }
                    let col = format!("p{letter}_{axis}");
                    extra_cols.push(json!({"name": col, "dimension": "length", "title": format!("Lage {} {axis}", port["name"].as_str().unwrap_or(""))}));
                    for (row, v) in rows.iter_mut().zip(&vals) {
                        row["values"][&col] = v.clone();
                    }
                    ports_out[pi]["frame"]["position"][ci] = json!({"column": col});
                }
            }
            if let Some(cols) = t["columns"].as_array_mut() {
                cols.extend(extra_cols);
            }
            let series = series_name(&t);
            if series != t["name"].as_str().unwrap_or_default() {
                t["key"] = json!(slug(&series));
                t["name"] = json!(series);
            }
            t["ports"] = json!(ports_out);
            t["sizes"] = json!(rows);
            (file, t, n)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opt() -> Options {
        Options {
            key: "test.ifc".into(),
            title: "Test".into(),
            date: "2026-12-16".into(),
            manufacturer: None,
            source: "synthetisch".into(),
        }
    }

    fn device() -> Value {
        json!({
            "length_unit_mm": 1.0,
            "products": [{
                "class": "IfcHeatExchanger",
                "psets": {
                    "Dimensions": {"Width": 700.0},
                    "Identity Data": {"Article Type": "Gerät 350 R", "Manufacturer": "Muster AG", "Manufacturer Art. No.": "4711"},
                    "Other": {"Duct Diameter": 160.0, "Drain Diameter": 32.0}
                },
                "type_psets": {},
                "bbox": {"min": [-350.0, -600.0, 0.0], "max": [350.0, 0.0, 800.0]},
                "ports": [
                    {"flow": "SOURCE", "position": [-200.0, -150.0, 800.0], "z": [0.0, 0.0, 1.0]},
                    {"flow": "SINK", "position": [200.0, -150.0, 800.0], "z": [0.0, 0.0, -1.0]},
                    {"flow": "SINK", "position": [250.0, -300.0, 5.0], "z": [0.0, 0.0, 1.0]},
                    {"flow": "SOURCEANDSINK", "position": [0.0, -300.0, 820.0], "z": [0.0, 0.0, 1.0]}
                ]
            }]
        })
    }

    #[test]
    fn device_becomes_valid_catalog_type() {
        let c = to_catalog(&[("geraet.ifc".into(), device())], &opt());
        assert_eq!((c.types, c.skipped), (1, 0), "{:?}", c.report);
        let t = &c.catalog["types"][0];
        assert_eq!(t["key"], "test.ifc.gerat_350_r");
        assert_eq!(t["category"], "equipment");
        assert_eq!(c.catalog["catalog"]["manufacturer"], "Muster AG");
        let row = &t["sizes"][0];
        assert_eq!(row["key"], "160");
        assert_eq!(row["article_number"], "4711");
        assert_eq!(row["values"]["t"], "600 mm");
        assert_eq!(row["values"]["dk"], "32 mm");
        let ports = t["ports"].as_array().expect("test");
        assert_eq!(ports.len(), 3, "Strom weggelassen");
        // Ursprung Mitte/Unterkante: y −150 → +150, SINK zeigt nach aussen (oben)
        assert_eq!(ports[0]["name"], "port[a]");
        assert_eq!(
            ports[0]["frame"]["position"],
            json!(["-200 mm", "150 mm", "800 mm"])
        );
        assert_eq!(ports[0]["flow"], "out");
        assert_eq!(ports[1]["frame"]["direction"], json!([0.0, 0.0, 1.0]));
        assert_eq!(ports[1]["flow"], "in");
        assert_eq!(ports[2]["name"], "port[rohr_1]");
        assert_eq!(ports[2]["medium"], "Kondensat");
        assert_eq!(ports[2]["frame"]["direction"], json!([0.0, 0.0, -1.0]));
        assert!(c.report.iter().any(|r| r.contains("Stromanschluss")));
        // gültig nach Format v0
        let lint = stk_catalog::schema::validate(
            &serde_json::from_str(include_str!("../../../schemas/catalog/v0.json")).expect("test"),
            &c.catalog,
        );
        assert!(lint.is_ok(), "{lint:?}");
    }

    #[test]
    fn files_without_ports_or_diameter_are_reported() {
        let mut no_d = device();
        no_d["products"][0]["psets"]["Other"] = json!({});
        let no_ports = json!({"length_unit_mm": 1.0, "products": [{"class": "IfcAirTerminal", "psets": {}, "ports": []}]});
        let c = to_catalog(
            &[("a.ifc".into(), no_ports), ("b.ifc".into(), no_d)],
            &opt(),
        );
        assert_eq!((c.types, c.skipped), (0, 2));
        assert!(c.report[0].contains("ohne Anschlüsse"));
        assert!(
            c.report
                .iter()
                .any(|r| r.contains("Anschluss-Ø nicht gefunden"))
        );
    }

    #[test]
    fn close_ports_become_pipes_and_name_mismatch_is_reported() {
        let mut m = device();
        m["products"][0]["psets"]["Identity Data"]["Article Type"] = json!("Regler DN125");
        m["products"][0]["psets"]["Other"] =
            json!({"Duct Diameter": 160.0, "Pipe Connection Diameter": 22.0});
        let ports = m["products"][0]["ports"].as_array_mut().expect("test");
        ports.push(
            json!({"flow": "SINK", "position": [-300.0, -500.0, 100.0], "z": [1.0, 0.0, 0.0]}),
        );
        ports.push(
            json!({"flow": "SOURCE", "position": [-300.0, -450.0, 100.0], "z": [-1.0, 0.0, 0.0]}),
        );
        let c = to_catalog(&[("r.ifc".into(), m)], &opt());
        let t = &c.catalog["types"][0];
        let names: Vec<&str> = t["ports"]
            .as_array()
            .expect("test")
            .iter()
            .map(|p| p["name"].as_str().expect("test"))
            .collect();
        assert_eq!(
            names.iter().filter(|n| n.contains("rohr")).count(),
            2,
            "{names:?}"
        );
        assert!(c.report.iter().any(|r| r.contains("enger als Ø160")));
        assert!(c.report.iter().any(|r| r.contains("Name nennt DN/Ø 125")));
        // ohne Ablauf-Ø ist das Rohrmedium Wasser, Ø aus «Pipe Connection Diameter»
        assert_eq!(t["ports"][3]["medium"], "Wasser");
        assert_eq!(t["sizes"][0]["values"]["dk"], "22 mm");
    }

    /// Klappe mit zwei Luftanschlüssen längs x, Grösse `d` bzw. eckig `w` × `h`.
    fn box_file(d: Option<f64>, w: f64, h: f64, l: f64) -> Value {
        let mut dims = json!({"Plenum Width": w, "Plenum Height": h});
        if let Some(d) = d {
            dims["Nominal Diameter 1"] = json!(d);
        }
        json!({
            "length_unit_mm": 1.0,
            "products": [{
                "class": "IfcAirTerminalBox",
                "psets": {"Dimensions": dims, "Identity Data": {"Article Type": "VSX", "Manufacturer": "Muster AG"}},
                "type_psets": {},
                "bbox": {"min": [0.0, -w / 2.0, 0.0], "max": [l, w / 2.0, h]},
                "ports": [
                    {"flow": "SOURCEANDSINK", "position": [0.0, 0.0, h / 2.0], "z": [-1.0, 0.0, 0.0]},
                    {"flow": "SOURCEANDSINK", "position": [l, 0.0, h / 2.0], "z": [1.0, 0.0, 0.0]}
                ]
            }]
        })
    }

    #[test]
    fn sizes_of_one_article_become_one_type_with_port_columns() {
        let c = to_catalog(
            &[
                (
                    "vsx_160.ifc".into(),
                    box_file(Some(160.0), 200.0, 220.0, 500.0),
                ),
                (
                    "vsx_100.ifc".into(),
                    box_file(Some(100.0), 150.0, 160.0, 400.0),
                ),
            ],
            &opt(),
        );
        assert_eq!(c.types, 1, "{:?}", c.report);
        let t = &c.catalog["types"][0];
        assert_eq!(t["key"], "test.ifc.vsx");
        let keys: Vec<&str> = t["sizes"]
            .as_array()
            .expect("test")
            .iter()
            .map(|r| r["key"].as_str().expect("test"))
            .collect();
        assert_eq!(keys, ["100", "160"], "nach Grösse sortiert");
        // Lage von port[b] hängt von der Baulänge ab → Spalte; y bleibt fest
        assert_eq!(
            t["ports"][1]["frame"]["position"][0],
            json!({"column": "pb_x"})
        );
        assert_eq!(t["ports"][1]["frame"]["position"][1], json!("0 mm"));
        assert_eq!(t["sizes"][0]["values"]["pb_x"], "200 mm");
        assert_eq!(t["sizes"][1]["values"]["pb_x"], "250 mm");
        assert!(
            c.report
                .iter()
                .any(|r| r.contains("2 Dateien als Grössenreihe"))
        );
        // Grösse im Artikelnamen («VSX-100», «VSX-160») gehört zur Reihe «VSX»
        let named = |d: f64| {
            let mut m = box_file(Some(d), d + 50.0, d + 60.0, 400.0);
            m["products"][0]["psets"]["Identity Data"]["Article Type"] = json!(format!("VSX-{d}"));
            m
        };
        let c = to_catalog(
            &[
                ("a.ifc".into(), named(100.0)),
                ("b.ifc".into(), named(125.0)),
            ],
            &opt(),
        );
        assert_eq!(c.types, 1, "{:?}", c.report);
        assert_eq!(c.catalog["types"][0]["name"], "VSX");
        let lint = stk_catalog::schema::validate(
            &serde_json::from_str(include_str!("../../../schemas/catalog/v0.json")).expect("test"),
            &c.catalog,
        );
        assert!(lint.is_ok(), "{lint:?}");
    }

    #[test]
    fn short_box_keeps_opposite_ends_and_drops_interior_port() {
        // Ø 500, Baulänge 375: Enden liegen enger als Ø, zeigen aber gegeneinander
        let mut m = box_file(Some(500.0), 600.0, 600.0, 375.0);
        m["products"][0]["bbox"] =
            json!({"min": [0.0, -300.0, -300.0], "max": [375.0, 300.0, 300.0]});
        let ports = m["products"][0]["ports"].as_array_mut().expect("test");
        ports[0]["position"] = json!([0.0, 0.0, 0.0]);
        ports[1]["position"] = json!([375.0, 0.0, 0.0]);
        ports.push(
            json!({"flow": "SOURCEANDSINK", "position": [187.5, 0.0, 0.0], "z": [0.0, -1.0, 0.0]}),
        );
        let c = to_catalog(&[("vsr500.ifc".into(), m)], &opt());
        assert_eq!(c.types, 1, "{:?}", c.report);
        let ports = c.catalog["types"][0]["ports"].as_array().expect("test");
        assert_eq!(ports.len(), 2, "{ports:?}");
        assert!(ports.iter().all(|p| p["medium"] == "Luft"));
        assert!(c.report.iter().any(|r| r.contains("im Inneren")));
    }

    #[test]
    fn rectangular_connection_from_width_and_height() {
        let c = to_catalog(
            &[("vsq.ifc".into(), box_file(None, 1000.0, 200.0, 190.0))],
            &opt(),
        );
        assert_eq!(c.types, 1, "{:?}", c.report);
        let t = &c.catalog["types"][0];
        assert_eq!(t["shape"], "rect");
        assert_eq!(t["sizes"][0]["key"], "1000x200");
        assert_eq!(t["sizes"][0]["values"]["kb"], "1000 mm");
        assert_eq!(t["ports"][0]["shape"], "rect");
        assert_eq!(
            t["ports"][0]["dimension"],
            json!([{"column": "kb"}, {"column": "kh"}])
        );
        let lint = stk_catalog::schema::validate(
            &serde_json::from_str(include_str!("../../../schemas/catalog/v0.json")).expect("test"),
            &c.catalog,
        );
        assert!(lint.is_ok(), "{lint:?}");
    }

    #[test]
    fn duplicate_articles_get_distinct_keys_and_units_scale() {
        let mut m = device();
        m["length_unit_mm"] = json!(1000.0);
        m["products"][0]["psets"]["Other"] = json!({"Duct Diameter": 0.16});
        let c = to_catalog(&[("a.ifc".into(), device()), ("b.ifc".into(), m)], &opt());
        assert_eq!(c.catalog["types"][1]["key"], "test.ifc.gerat_350_r_2");
        assert_eq!(c.catalog["types"][1]["sizes"][0]["values"]["d"], "160 mm");
    }
}
