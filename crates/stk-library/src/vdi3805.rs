//! Herstellerdaten nach VDI 3805 → Struktura-Katalogformat v0 (Paket 98).
//!
//! VDI-3805-Dateien (z. B. TROX Blatt 16 Brandschutzklappen, Blatt 35 Klappen/Regler) sind
//! Textsätze `Satzart;Index;Feld;…`. Übernommen werden nur die Teile, die ein Kanalbauteil im
//! Modell braucht:
//! - `100` Produktgruppe (z. B. «eckige Brandschutzklappe»), `110` Produkt (z. B. «FK-K90»);
//! - `700` Grössenzeilen des Produkts;
//! - `610` Geometrie-Funktion: Zeilen `B=VDIRWert('700',I70,4)` sagen, in welchem Feld der
//!   700-Zeile Breite, Höhe, Länge oder Nennweite stehen. Feld n = n-tes Feld der Zeile (1 =
//!   Satzart). Die übrige Funktion (Fortran) wird nicht ausgeführt.
//!
//! Jedes Produkt wird ein Kanalbauteil mit zwei Anschlüssen an den Enden (x = 0 und x = L),
//! eckig `B × H` oder rund `DN`. Produkte mit mehreren Baulängen je Grösse werden je Länge ein
//! Typ. Die Daten bleiben `untrusted` (K09); was nicht abbildbar ist, nennt der Bericht.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Angaben, die nicht in der Datei stehen.
#[derive(Debug, Clone)]
pub struct Options {
    /// Präfix der Schlüssel, z. B. `trox.vdi3805_16`.
    pub key: String,
    pub title: String,
    /// Quelle für `validity.source`.
    pub source: String,
}

/// Ergebnis: Katalog Format v0, Bericht, Anzahl Typen und nicht übernommener Produkte.
#[derive(Debug, Clone)]
pub struct Converted {
    pub catalog: Value,
    pub report: Vec<String>,
    pub types: usize,
    pub skipped: usize,
}

/// Datei als Text: UTF-8, sonst ISO-8859-1 (so liefern Hersteller VDI-Dateien meist).
pub fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|b| char::from(*b)).collect(),
    }
}

#[derive(Default)]
struct Product {
    group: String,
    name: String,
    code: Vec<String>,
    rows: Vec<Row>,
}

/// Grössenzeile (700) mit ihren Untersätzen 730 nach Index.
struct Row {
    main: Vec<String>,
    sub: BTreeMap<String, Vec<String>>,
}

/// Quelle einer Variablen: Feld n der 700-Zeile oder des 730-Untersatzes k.
#[derive(Clone, Copy)]
struct Src {
    sub: Option<usize>,
    n: usize,
}

fn parse(text: &str) -> (Vec<String>, Vec<Product>) {
    let mut head = Vec::new();
    let mut out: Vec<Product> = Vec::new();
    let mut group = String::new();
    for line in text.lines() {
        let f: Vec<String> = line.split(';').map(|s| s.trim().to_string()).collect();
        match f.first().map(String::as_str) {
            Some("010") => head = f,
            Some("100") => group = f.get(3).cloned().unwrap_or_default(),
            Some("110") => out.push(Product {
                group: group.clone(),
                name: f.get(3).cloned().unwrap_or_default(),
                ..Product::default()
            }),
            Some("610") => {
                if let Some(p) = out.last_mut() {
                    p.code
                        .push(f.get(2..).map(|x| x.join(";")).unwrap_or_default());
                }
            }
            Some("700") => {
                if let Some(p) = out.last_mut() {
                    p.rows.push(Row {
                        main: f,
                        sub: BTreeMap::new(),
                    });
                }
            }
            Some("730") => {
                if let Some(r) = out.last_mut().and_then(|p| p.rows.last_mut()) {
                    let k = f.get(1).cloned().unwrap_or_default();
                    r.sub.entry(k).or_insert(f);
                }
            }
            _ => {}
        }
    }
    (head, out)
}

/// Quellen der Grössen b, h, l, d aus Zeilen wie `B=VDIRWert('700',I70,4)`,
/// `L1=VdiRWert('700',I70,'730',1,4)` und Umbenennungen `L=L1`.
fn fields(code: &[String]) -> BTreeMap<&'static str, Src> {
    let mut vars: BTreeMap<String, Src> = BTreeMap::new();
    for line in code {
        let up = line.to_uppercase().replace(' ', "");
        let up = up.trim_end_matches(';');
        let Some((var, rest)) = up.split_once('=') else {
            continue;
        };
        if let Some(args) = rest
            .strip_prefix("VDIRWERT('700',")
            .and_then(|r| r.strip_suffix(')'))
        {
            let a: Vec<&str> = args.split(',').collect();
            let src = match a.as_slice() {
                [_, n] => n.parse().ok().map(|n| Src { sub: None, n }),
                [_, "'730'", k, n] => k
                    .parse()
                    .ok()
                    .zip(n.parse().ok())
                    .map(|(k, n)| Src { sub: Some(k), n }),
                _ => None,
            };
            if let Some(src) = src {
                vars.entry(var.to_string()).or_insert(src);
            }
        } else if let Some(src) = vars.get(rest).copied() {
            vars.entry(var.to_string()).or_insert(src);
        }
    }
    let mut m = BTreeMap::new();
    for (var, src) in vars {
        let what = match var.as_str() {
            "B" | "BREITE" => "b",
            "H" | "HOEHE" => "h",
            "L" | "LAENGE" => "l",
            "DN" | "D" | "ND" | "NDURCH" => "d",
            _ => continue,
        };
        m.entry(what).or_insert(src);
    }
    m
}

fn value(row: &Row, src: Src) -> Option<f64> {
    match src.sub {
        None => num(&row.main, src.n),
        Some(k) => num(row.sub.get(&k.to_string())?, src.n),
    }
}

fn num(row: &[String], n: usize) -> Option<f64> {
    let v: f64 = row.get(n.checked_sub(1)?)?.replace(',', ".").parse().ok()?;
    (v > 0.0).then_some(v)
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').chars().take(60).collect()
}

fn mm(v: f64) -> String {
    format!("{} mm", (v * 10.0).round() / 10.0)
}

pub fn to_catalog(text: &str, opt: &Options) -> Converted {
    let (head, products) = parse(text);
    let maker = head.get(3).cloned().filter(|s| !s.is_empty());
    let date = head
        .get(4)
        .filter(|d| d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()))
        .map(|d| format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]))
        .unwrap_or_else(|| "1970-01-01".into());
    let mut report = Vec::new();
    let mut types = Vec::new();
    let mut skipped = 0;
    let mut keys = std::collections::BTreeSet::new();
    for p in &products {
        let f = fields(&p.code);
        // DN aus der Tabelle heisst rund, auch wenn B/H (andere Bedeutung) vorkommen
        let round = f.contains_key("d");
        let rect = !round && f.contains_key("b") && f.contains_key("h");
        let Some(&fl) = f.get("l") else {
            report.push(format!(
                "{}: Baulänge (L) nicht als Feld der Grössentabelle gefunden – nicht übernommen",
                p.name
            ));
            skipped += 1;
            continue;
        };
        if !rect && !round {
            report.push(format!(
                "{}: weder B × H noch DN in der Grössentabelle – nicht übernommen",
                p.name
            ));
            skipped += 1;
            continue;
        }
        // Grössen je Baulänge
        let mut by_len: BTreeMap<i64, Vec<(String, Value)>> = BTreeMap::new();
        let mut bad = 0;
        for row in &p.rows {
            let l = value(row, fl);
            let dims = if rect {
                value(row, f["b"]).zip(value(row, f["h"]))
            } else {
                value(row, f["d"]).map(|d| (d, d))
            };
            let (Some(l), Some((a, b))) = (l, dims) else {
                bad += 1;
                continue;
            };
            let (key, values) = if rect {
                (
                    format!("{}x{}", a.round() as i64, b.round() as i64),
                    json!({"b": mm(a), "h": mm(b), "l": mm(l)}),
                )
            } else {
                (
                    format!("{}", a.round() as i64),
                    json!({"d": mm(a), "l": mm(l)}),
                )
            };
            let list = by_len.entry(l.round() as i64).or_default();
            if !list.iter().any(|(k, _)| *k == key) {
                list.push((key, values));
            }
        }
        if bad > 0 {
            report.push(format!(
                "{}: {bad} Grössenzeilen ohne lesbare Masse weggelassen",
                p.name
            ));
        }
        if by_len.is_empty() {
            report.push(format!("{}: keine Grössen – nicht übernommen", p.name));
            skipped += 1;
            continue;
        }
        // Je Baulänge ein Typ nur, wenn dieselbe Grösse mehrere Baulängen hat (z. B. L=500/375);
        // sonst wechselt L mit der Grösse und alles bleibt ein Typ
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for list in by_len.values() {
            for (k, _) in list {
                *count.entry(k.as_str()).or_default() += 1;
            }
        }
        let several = count.values().any(|n| *n > 1);
        let groups: Vec<(i64, Vec<(String, Value)>)> = if several {
            by_len.into_iter().collect()
        } else {
            vec![(0, by_len.into_values().flatten().collect())]
        };
        for (l, mut sizes) in groups {
            sizes.sort_by(|x, y| {
                let n =
                    |k: &str| -> Vec<i64> { k.split('x').filter_map(|t| t.parse().ok()).collect() };
                n(&x.0).cmp(&n(&y.0))
            });
            let (name, key) = if several {
                (
                    format!("{} L={l}", p.name),
                    format!("{}_l{l}", slug(&p.name)),
                )
            } else {
                (p.name.clone(), slug(&p.name))
            };
            let full = format!("{}.{key}", opt.key);
            if !keys.insert(full.clone()) {
                report.push(format!(
                    "{}: Schlüssel {full} doppelt – nicht übernommen",
                    p.name
                ));
                skipped += 1;
                continue;
            }
            let (shape, dim, columns) = if rect {
                (
                    "rect",
                    json!([{"column": "b"}, {"column": "h"}]),
                    json!([
                        {"name": "b", "dimension": "length", "title": "Breite"},
                        {"name": "h", "dimension": "length", "title": "Höhe"},
                        {"name": "l", "dimension": "length", "title": "Baulänge"}
                    ]),
                )
            } else {
                (
                    "round",
                    json!([{"column": "d"}]),
                    json!([
                        {"name": "d", "dimension": "length", "title": "Nennweite"},
                        {"name": "l", "dimension": "length", "title": "Baulänge"}
                    ]),
                )
            };
            let joint = if rect { "flange" } else { "push" };
            let port = |n: &str, pos: Value, dir: [i32; 3]| {
                json!({
                    "name": n, "medium": "Luft", "shape": shape, "dimension": dim,
                    "joint": joint, "gender": "male", "flow": "both",
                    "frame": {"position": pos, "direction": dir}
                })
            };
            report.push(format!(
                "{}: {} «{name}» ({}), {} Grössen",
                p.name,
                if rect { "eckig" } else { "rund" },
                p.group,
                sizes.len()
            ));
            types.push(json!({
                "key": full,
                // Gruppe im Namen: Planstil erkennt daran BSK, Regler, Jalousieklappe …
                "name": format!("{name} ({})", p.group),
                "category": "damper",
                "shape": shape,
                "medium": ["Luft"],
                "columns": columns,
                "size_mode": {"mode": "list"},
                "sizes": sizes.into_iter().map(|(k, v)| json!({"key": k, "values": v})).collect::<Vec<_>>(),
                "ports": [
                    port("port[a]", json!(["0 mm", "0 mm", "0 mm"]), [-1, 0, 0]),
                    port("port[b]", json!([{"column": "l"}, "0 mm", "0 mm"]), [1, 0, 0]),
                ],
            }));
        }
    }
    let n = types.len();
    Converted {
        catalog: json!({
            "format": "struktura-catalog",
            "format_version": 0,
            "catalog": {
                "key": opt.key,
                "title": opt.title,
                "version": date,
                "manufacturer": maker.unwrap_or_else(|| "unbekannt".into()),
                "validity": {"date": date, "source": opt.source},
                "trust": "untrusted",
                "note": "Aus VDI 3805 umgewandelt (struktura library from-vdi3805); nur Grössen und Endanschlüsse, Masse vor Gebrauch prüfen."
            },
            "types": types,
        }),
        report,
        types: n,
        skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetische Datei im Aufbau VDI 3805 (keine Herstellerdaten).
    const SAMPLE: &str = "010;16;200307;MUSTER;20120124;
100;1;;eckige Brandschutzklappe;;;20110822;
110;1;;BK-1;;;20110822;
610;1;LOGICAL FUNCTION GEOMETRIE(B,H,L);
610;2;H=VDIRWert('700',I70,3);
610;3;B=VDIRWert('700',I70,4);
610;4;L=VDIRWERT('700',I70,5);
700;1;200;300;500;x;
700;2;200;300;375;x;
700;3;250;400;500;x;
100;2;;Volumenstromregler;;;20110822;
110;2;;VR-1;;;20110822;
610;1;DN =VdiRWert('700',I70,7);
610;2;L=VdiRWert('700',I70,6);
700;1;;;;400;160;
700;2;;;;310;100;
110;4;;VR-2;;;20110822;
610;1;DN=VdiRWert('700',I70,3);
610;2;L1 =VdiRWert('700',I70,'730',1,4);
610;3;B  =VdiRWert('700',I70,'730',1,5);
610;4;H  =VdiRWert('700',I70,'730',2,5);
610;5;L=L1;
700;1;125;x;
720;1;100;
730;1;11;500;9;
730;2;11;1;7;
110;3;;OHNE;;;20110822;
610;1;x=1;
700;1;1;2;3;
";

    fn opt() -> Options {
        Options {
            key: "muster.vdi".into(),
            title: "Test".into(),
            source: "synthetisch".into(),
        }
    }

    #[test]
    fn products_become_types_with_sizes_and_end_ports() {
        let c = to_catalog(SAMPLE, &opt());
        assert_eq!((c.types, c.skipped), (4, 1), "{:?}", c.report);
        assert_eq!(c.catalog["catalog"]["manufacturer"], "MUSTER");
        assert_eq!(c.catalog["catalog"]["version"], "2012-01-24");
        let t: Vec<&Value> = c.catalog["types"]
            .as_array()
            .expect("test")
            .iter()
            .collect();
        // zwei Baulängen → zwei Typen; B = Feld 4, H = Feld 3
        assert_eq!(t[0]["key"], "muster.vdi.bk_1_l375");
        assert_eq!(t[1]["key"], "muster.vdi.bk_1_l500");
        assert_eq!(t[1]["sizes"][0]["key"], "300x200");
        assert_eq!(t[1]["sizes"][1]["key"], "400x250");
        assert_eq!(t[1]["name"], "BK-1 L=500 (eckige Brandschutzklappe)");
        assert_eq!(t[1]["ports"][0]["shape"], "rect");
        assert_eq!(
            t[1]["ports"][1]["frame"]["position"][0],
            json!({"column": "l"})
        );
        // rund: DN Feld 7, L Feld 6, Grössen sortiert
        assert_eq!(t[2]["shape"], "round");
        let keys: Vec<&str> = t[2]["sizes"]
            .as_array()
            .expect("test")
            .iter()
            .map(|r| r["key"].as_str().expect("test"))
            .collect();
        assert_eq!(keys, ["100", "160"]);
        assert_eq!(t[2]["sizes"][1]["values"]["l"], "400 mm");
        // Baulänge aus Untersatz 730 über Umbenennung L=L1; rund trotz B/H
        assert_eq!(t[3]["shape"], "round");
        assert_eq!(t[3]["sizes"][0]["values"]["l"], "500 mm");
        assert!(c.report.iter().any(|r| r.starts_with("OHNE:")));
        let lint = crate::format::lint(&c.catalog, None, &Default::default());
        assert!(lint.is_empty(), "{lint:?}");
    }

    #[test]
    fn latin1_is_decoded() {
        assert_eq!(decode(b"Geh\xe4use"), "Gehäuse");
        assert_eq!(decode("Gehäuse".as_bytes()), "Gehäuse");
    }
}
