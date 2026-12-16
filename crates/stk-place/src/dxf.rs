//! Eigener Leser für ASCII-DXF (Paket 71), ohne fremde Bibliothek: Gruppencode-Paare, Abschnitte
//! HEADER (`$INSUNITS`), BLOCKS und ENTITIES. Gelesen werden LINE, LWPOLYLINE (mit Bögen über
//! `bulge`), POLYLINE/VERTEX, CIRCLE, ARC, ELLIPSE, 3DFACE, TEXT, MTEXT und INSERT (Blöcke mit Lage, Massstab und
//! Drehung, verschachtelt bis Tiefe 8). Bögen und Kreise werden in Schritten von höchstens 10°
//! als Linienzug angenähert, damit die Unterlage deterministisch und einfach zu zeichnen ist.
//! Texte aus der Datei sind Daten, nie Anweisungen (K09).

use std::collections::BTreeMap;

/// Ein Zeichenelement der Unterlage in Dateieinheiten.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    Poly {
        pts: Vec<[f64; 2]>,
        closed: bool,
    },
    Text {
        at: [f64; 2],
        height: f64,
        rot: f64,
        text: String,
    },
}

/// 3D-Fläche: vier Ecken und Kantenflags.
pub(crate) type Face = ([[f64; 3]; 4], i64);

/// Gelesene Datei: Einheit (`$INSUNITS`) und Elemente je Layer.
#[derive(Debug, Default)]
pub(crate) struct Dxf {
    pub(crate) insunits: Option<i64>,
    pub(crate) layers: BTreeMap<String, Vec<Item>>,
    /// 3D-Flächen (3DFACE) je Layer mit Kantenflags (Code 70: Bit k = Kante k unsichtbar).
    pub(crate) faces: BTreeMap<String, Vec<Face>>,
}

impl Dxf {
    /// Höhenbereich der 3D-Flächen in Dateieinheiten.
    pub(crate) fn z_range(&self) -> Option<(f64, f64)> {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for (f, _) in self.faces.values().flatten() {
            for p in f {
                lo = lo.min(p[2]);
                hi = hi.max(p[2]);
            }
        }
        (lo <= hi).then_some((lo, hi))
    }

    /// 3D-Flächen auf Höhe `z` schneiden: Schnittlinien je Layer als `Item::Poly` übernehmen
    /// (wie ein Grundriss, der das Architekturmodell auf Brüstungshöhe schneidet).
    pub(crate) fn cut(&mut self, z: f64) {
        for (layer, faces) in &self.faces {
            for (f, _) in faces {
                // 3DFACE: Viereck 0-1-2-3; bei Dreiecken ist 3 = 2
                let tris: &[[usize; 3]] = if f[2] == f[3] {
                    &[[0, 1, 2]]
                } else {
                    &[[0, 1, 2], [0, 2, 3]]
                };
                for t in tris {
                    let mut pts: Vec<[f64; 2]> = Vec::new();
                    for k in 0..3 {
                        let (a, b) = (f[t[k]], f[t[(k + 1) % 3]]);
                        if (a[2] - z) * (b[2] - z) < 0.0 {
                            let u = (z - a[2]) / (b[2] - a[2]);
                            pts.push([a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])]);
                        }
                    }
                    if pts.len() == 2 {
                        self.layers
                            .entry(layer.clone())
                            .or_default()
                            .push(Item::Poly { pts, closed: false });
                    }
                }
            }
        }
    }

    /// 3D-Flächen von oben gesehen: sichtbare Kanten (Flag 70) in den Grundriss projizieren,
    /// doppelte Kanten (gemeinsame Kanten zweier Flächen) nur einmal, Punkte auf 0,1 Einheit.
    pub(crate) fn project(&mut self) {
        let q = |v: f64| (v * 10.0).round() as i64;
        for (layer, faces) in &self.faces {
            let mut seen = std::collections::BTreeSet::new();
            for (f, flags) in faces {
                for k in 0..4 {
                    if flags & (1 << k) != 0 {
                        continue;
                    }
                    let (a, b) = (f[k], f[(k + 1) % 4]);
                    let (ka, kb) = ((q(a[0]), q(a[1])), (q(b[0]), q(b[1])));
                    if ka == kb {
                        continue;
                    }
                    let key = if ka < kb { (ka, kb) } else { (kb, ka) };
                    if seen.insert(key) {
                        self.layers
                            .entry(layer.clone())
                            .or_default()
                            .push(Item::Poly {
                                pts: vec![[a[0], a[1]], [b[0], b[1]]],
                                closed: false,
                            });
                    }
                }
            }
        }
    }
}

type Pair = (i32, String);

/// Höchstens so viele Elemente (nach Auflösen der Blöcke), damit eine Unterlage nicht ausufert.
pub(crate) const MAX_ITEMS: usize = 500_000;

fn pairs(text: &str) -> Result<Vec<Pair>, String> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(code) = lines.next() {
        let code = code.trim();
        if code.is_empty() {
            continue;
        }
        let c: i32 = code
            .parse()
            .map_err(|_| format!("Gruppencode «{code}» ist keine Zahl (keine ASCII-DXF?)"))?;
        let v = lines.next().ok_or("Datei endet mitten in einem Paar")?;
        out.push((c, v.trim_end_matches('\r').to_string()));
    }
    Ok(out)
}

/// Ein DXF-Objekt: Typ und seine Gruppencodes.
#[derive(Debug, Clone)]
struct Ent {
    kind: String,
    codes: Vec<Pair>,
}

impl Ent {
    fn f(&self, c: i32) -> Option<f64> {
        self.codes
            .iter()
            .find(|p| p.0 == c)
            .and_then(|p| p.1.trim().parse().ok())
    }
    fn s(&self, c: i32) -> Option<&str> {
        self.codes.iter().find(|p| p.0 == c).map(|p| p.1.as_str())
    }
    fn layer(&self) -> String {
        self.s(8).unwrap_or("0").trim().to_string()
    }
}

/// Objekte eines Abschnitts (Beginn bei Code 0).
fn split(ps: &[Pair]) -> Vec<Ent> {
    let mut out: Vec<Ent> = Vec::new();
    for p in ps {
        if p.0 == 0 {
            out.push(Ent {
                kind: p.1.trim().to_string(),
                codes: Vec::new(),
            });
        } else if let Some(e) = out.last_mut() {
            e.codes.push(p.clone());
        }
    }
    out
}

/// Bogen um `c` mit Radius `r` von `a0` bis `a1` (Grad, gegen den Uhrzeigersinn).
fn arc(c: [f64; 2], r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let mut sweep = a1 - a0;
    while sweep <= 0.0 {
        sweep += 360.0;
    }
    let n = (sweep / 10.0).ceil().max(1.0) as usize;
    (0..=n)
        .map(|k| {
            let a = (a0 + sweep * k as f64 / n as f64).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// Bogensegment zwischen `p` und `q` mit Ausbuchtung `b` (tan(Winkel/4)), ohne Endpunkt `q`.
fn bulge(p: [f64; 2], q: [f64; 2], b: f64) -> Vec<[f64; 2]> {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let chord = (dx * dx + dy * dy).sqrt();
    if b.abs() < 1e-9 || chord < 1e-12 {
        return vec![p];
    }
    let theta = 4.0 * b.atan(); // Öffnungswinkel, Vorzeichen = Richtung
    let r = chord / (2.0 * (theta / 2.0).sin().abs());
    let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
    let h = r * (theta / 2.0).cos().abs(); // Abstand Mitte → Zentrum
    let n = [-dy / chord, dx / chord];
    // Zentrum links der Sehne bei b>0 und |θ|<180°
    let side = if (b > 0.0) == (theta.abs() < std::f64::consts::PI) {
        1.0
    } else {
        -1.0
    };
    let c = [mid[0] + n[0] * h * side, mid[1] + n[1] * h * side];
    let a0 = (p[1] - c[1]).atan2(p[0] - c[0]);
    let steps = (theta.abs().to_degrees() / 10.0).ceil().max(1.0) as usize;
    (0..steps)
        .map(|k| {
            let a = a0 + theta * k as f64 / steps as f64;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// Lage, Massstab und Drehung eines INSERT.
#[derive(Debug, Clone, Copy)]
struct Tf {
    o: [f64; 2],
    s: [f64; 2],
    rot: f64,
}

impl Tf {
    const ID: Tf = Tf {
        o: [0.0, 0.0],
        s: [1.0, 1.0],
        rot: 0.0,
    };
    fn apply(&self, p: [f64; 2]) -> [f64; 2] {
        let (x, y) = (p[0] * self.s[0], p[1] * self.s[1]);
        let (c, s) = (self.rot.to_radians().cos(), self.rot.to_radians().sin());
        [self.o[0] + x * c - y * s, self.o[1] + x * s + y * c]
    }
    /// Erst `inner`, dann `self`.
    fn then(&self, inner: &Tf) -> Tf {
        Tf {
            o: self.apply(inner.o),
            s: [self.s[0] * inner.s[0], self.s[1] * inner.s[1]],
            rot: self.rot + inner.rot,
        }
    }
}

struct Reader<'a> {
    blocks: &'a BTreeMap<String, (Vec<Ent>, [f64; 2])>,
    out: &'a mut Dxf,
    count: usize,
}

impl Reader<'_> {
    fn push(&mut self, layer: String, it: Item) -> Result<(), String> {
        self.count += 1;
        if self.count > MAX_ITEMS {
            return Err(format!(
                "mehr als {MAX_ITEMS} Elemente; Layer filtern oder Datei verkleinern"
            ));
        }
        self.out.layers.entry(layer).or_default().push(it);
        Ok(())
    }

    fn poly(
        &mut self,
        layer: String,
        pts: Vec<[f64; 2]>,
        closed: bool,
        tf: &Tf,
    ) -> Result<(), String> {
        if pts.len() < 2 {
            return Ok(());
        }
        let pts = pts.into_iter().map(|p| tf.apply(p)).collect();
        self.push(layer, Item::Poly { pts, closed })
    }

    /// Objekte einer Liste (ENTITIES oder ein Block); `inherit` = Layer des INSERT für Layer «0».
    fn ents(
        &mut self,
        ents: &[Ent],
        tf: &Tf,
        inherit: Option<&str>,
        depth: usize,
    ) -> Result<(), String> {
        let mut i = 0;
        while i < ents.len() {
            let e = &ents[i];
            let layer = match (e.layer().as_str(), inherit) {
                ("0", Some(l)) => l.to_string(),
                (l, _) => l.to_string(),
            };
            let xy = |a: i32, b: i32| Some([e.f(a)?, e.f(b)?]);
            match e.kind.as_str() {
                "LINE" => {
                    if let (Some(p), Some(q)) = (xy(10, 20), xy(11, 21)) {
                        self.poly(layer, vec![p, q], false, tf)?;
                    }
                }
                "LWPOLYLINE" => {
                    let closed = e.f(70).is_some_and(|f| (f as i64) & 1 == 1);
                    let mut verts: Vec<([f64; 2], f64)> = Vec::new();
                    let mut x = None;
                    for (c, v) in &e.codes {
                        match c {
                            10 => x = v.trim().parse::<f64>().ok(),
                            20 => {
                                if let (Some(px), Ok(py)) = (x.take(), v.trim().parse::<f64>()) {
                                    verts.push(([px, py], 0.0));
                                }
                            }
                            42 => {
                                if let (Some(last), Ok(b)) =
                                    (verts.last_mut(), v.trim().parse::<f64>())
                                {
                                    last.1 = b;
                                }
                            }
                            _ => {}
                        }
                    }
                    let pts = expand(&verts, closed);
                    self.poly(layer, pts, closed, tf)?;
                }
                "POLYLINE" => {
                    let closed = e.f(70).is_some_and(|f| (f as i64) & 1 == 1);
                    let mut verts = Vec::new();
                    let mut j = i + 1;
                    while j < ents.len() && ents[j].kind == "VERTEX" {
                        if let (Some(x), Some(y)) = (ents[j].f(10), ents[j].f(20)) {
                            verts.push(([x, y], ents[j].f(42).unwrap_or(0.0)));
                        }
                        j += 1;
                    }
                    if j < ents.len() && ents[j].kind == "SEQEND" {
                        j += 1;
                    }
                    let pts = expand(&verts, closed);
                    self.poly(layer, pts, closed, tf)?;
                    i = j;
                    continue;
                }
                "CIRCLE" => {
                    if let (Some(c), Some(r)) = (xy(10, 20), e.f(40)) {
                        let mut pts = arc(c, r, 0.0, 360.0);
                        pts.pop();
                        self.poly(layer, pts, true, tf)?;
                    }
                }
                "ARC" => {
                    if let (Some(c), Some(r), Some(a0), Some(a1)) =
                        (xy(10, 20), e.f(40), e.f(50), e.f(51))
                    {
                        self.poly(layer, arc(c, r, a0, a1), false, tf)?;
                    }
                }
                "ELLIPSE" => {
                    // Mitte 10/20, Hauptachse 11/21 relativ, Verhältnis 40, Parameter 41/42 (rad)
                    if let (Some(c), Some(m), Some(ratio)) = (xy(10, 20), xy(11, 21), e.f(40)) {
                        let t0 = e.f(41).unwrap_or(0.0);
                        let mut t1 = e.f(42).unwrap_or(std::f64::consts::TAU);
                        while t1 <= t0 {
                            t1 += std::f64::consts::TAU;
                        }
                        let minor = [-m[1] * ratio, m[0] * ratio];
                        let n = ((t1 - t0).to_degrees() / 10.0).ceil().max(1.0) as usize;
                        let pts: Vec<[f64; 2]> = (0..=n)
                            .map(|k| {
                                let t = t0 + (t1 - t0) * k as f64 / n as f64;
                                [
                                    c[0] + m[0] * t.cos() + minor[0] * t.sin(),
                                    c[1] + m[1] * t.cos() + minor[1] * t.sin(),
                                ]
                            })
                            .collect();
                        self.poly(layer, pts, false, tf)?;
                    }
                }
                "3DFACE" => {
                    let p = |a: i32, b: i32, c: i32| -> Option<[f64; 3]> {
                        let q = tf.apply([e.f(a)?, e.f(b)?]);
                        Some([q[0], q[1], e.f(c).unwrap_or(0.0)])
                    };
                    if let (Some(a), Some(b), Some(c)) =
                        (p(10, 20, 30), p(11, 21, 31), p(12, 22, 32))
                    {
                        let d = p(13, 23, 33).unwrap_or(c);
                        self.count += 1;
                        if self.count > MAX_ITEMS * 4 {
                            return Err("zu viele 3D-Flächen".into());
                        }
                        let flags = e.f(70).map_or(0, |v| v as i64);
                        self.out
                            .faces
                            .entry(layer)
                            .or_default()
                            .push(([a, b, c, d], flags));
                    }
                }
                "TEXT" | "MTEXT" => {
                    if let (Some(p), Some(h)) = (xy(10, 20), e.f(40)) {
                        let raw: String = e
                            .codes
                            .iter()
                            .filter(|c| c.0 == 3 || c.0 == 1)
                            .map(|c| c.1.as_str())
                            .collect();
                        let text = clean_text(&raw);
                        if !text.is_empty() {
                            let own = e.f(50).unwrap_or(0.0);
                            let rot = own + tf.rot;
                            // Gezeichnet wird mittig; DXF-Text ist links ausgerichtet (TEXT ohne
                            // 72/73, MTEXT Anfügepunkt 71 = 1/4/7). Mitte ≈ halbe Textbreite weiter
                            // (Helvetica ≈ 0,5 × Höhe je Zeichen).
                            let half = text.chars().count() as f64 * 0.5 * h / 2.0;
                            let (h72, v73) = (e.f(72).unwrap_or(0.0), e.f(73).unwrap_or(0.0));
                            let anchor = match e.kind.as_str() {
                                "TEXT" if h72 != 0.0 || v73 != 0.0 => match xy(11, 21) {
                                    // ausgerichtet: 11/21 ist der Ausrichtepunkt
                                    Some(q) if h72 == 1.0 || h72 == 4.0 => q,
                                    Some(q) if h72 == 2.0 => {
                                        let a = own.to_radians();
                                        [q[0] - half * a.cos(), q[1] - half * a.sin()]
                                    }
                                    Some(q) => {
                                        let a = own.to_radians();
                                        [q[0] + half * a.cos(), q[1] + half * a.sin()]
                                    }
                                    None => p,
                                },
                                "MTEXT" if matches!(e.f(71).map(|v| v as i64), Some(2 | 5 | 8)) => {
                                    p
                                }
                                "MTEXT" if matches!(e.f(71).map(|v| v as i64), Some(3 | 6 | 9)) => {
                                    let a = own.to_radians();
                                    [p[0] - half * a.cos(), p[1] - half * a.sin()]
                                }
                                _ => {
                                    let a = own.to_radians();
                                    [p[0] + half * a.cos(), p[1] + half * a.sin()]
                                }
                            };
                            let at = tf.apply(anchor);
                            let height = h * tf.s[1].abs();
                            self.push(
                                layer,
                                Item::Text {
                                    at,
                                    height,
                                    rot,
                                    text,
                                },
                            )?;
                        }
                    }
                }
                "INSERT" if depth < 8 => {
                    let name = e.s(2).unwrap_or_default().trim().to_string();
                    if let Some((bents, base)) = self.blocks.get(&name) {
                        let ins = Tf {
                            o: xy(10, 20).unwrap_or([0.0, 0.0]),
                            s: [e.f(41).unwrap_or(1.0), e.f(42).unwrap_or(1.0)],
                            rot: e.f(50).unwrap_or(0.0),
                        };
                        let shift = Tf {
                            o: [-base[0], -base[1]],
                            ..Tf::ID
                        };
                        let t = tf.then(&ins).then(&shift);
                        let bents = bents.clone();
                        self.ents(&bents, &t, Some(&layer), depth + 1)?;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        Ok(())
    }
}

/// Polylinie mit Ausbuchtungen in Punkte auflösen.
fn expand(verts: &[([f64; 2], f64)], closed: bool) -> Vec<[f64; 2]> {
    let mut pts = Vec::new();
    let n = verts.len();
    for k in 0..n {
        let (p, b) = verts[k];
        let next = if k + 1 < n {
            Some(verts[k + 1].0)
        } else if closed {
            Some(verts[0].0)
        } else {
            None
        };
        match next {
            Some(q) if b.abs() > 1e-9 => pts.extend(bulge(p, q, b)),
            _ => pts.push(p),
        }
    }
    pts
}

/// MTEXT-Formatierung grob entfernen (`\P` Zeilenumbruch → Leerzeichen, `{\f…;` usw.).
fn clean_text(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('P') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some(_) => {
                    // Formatcode bis «;» überspringen
                    for d in chars.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                None => {}
            },
            '{' | '}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    let s = out.split_whitespace().collect::<Vec<_>>().join(" ");
    s.chars().take(200).collect()
}

/// ASCII-DXF lesen.
pub(crate) fn parse(bytes: &[u8]) -> Result<Dxf, String> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err("Binäre DXF wird nicht gelesen; als ASCII-DXF speichern".into());
    }
    // DXF ab R2007 ist UTF-8, ältere sind meist Windows-1252: ungültige Bytes als Latin-1 lesen.
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    let ps = pairs(&text)?;
    // Abschnitte
    let mut sections: BTreeMap<String, Vec<Pair>> = BTreeMap::new();
    let mut k = 0;
    while k + 1 < ps.len() {
        if ps[k] == (0, "SECTION".into()) && ps[k + 1].0 == 2 {
            let name = ps[k + 1].1.trim().to_string();
            let mut j = k + 2;
            let start = j;
            while j < ps.len() && ps[j] != (0, "ENDSEC".into()) {
                j += 1;
            }
            sections.insert(name, ps[start..j].to_vec());
            k = j;
        }
        k += 1;
    }
    if !sections.contains_key("ENTITIES") {
        return Err("kein Abschnitt ENTITIES (keine DXF-Datei?)".into());
    }
    let mut out = Dxf::default();
    if let Some(h) = sections.get("HEADER")
        && let Some(i) = h.iter().position(|p| p.0 == 9 && p.1.trim() == "$INSUNITS")
    {
        out.insunits = h.get(i + 1).and_then(|p| p.1.trim().parse().ok());
    }
    let mut blocks = BTreeMap::new();
    if let Some(b) = sections.get("BLOCKS") {
        let ents = split(b);
        let mut i = 0;
        while i < ents.len() {
            if ents[i].kind == "BLOCK" {
                let name = ents[i].s(2).unwrap_or_default().trim().to_string();
                let base = [ents[i].f(10).unwrap_or(0.0), ents[i].f(20).unwrap_or(0.0)];
                let mut j = i + 1;
                while j < ents.len() && ents[j].kind != "ENDBLK" {
                    j += 1;
                }
                blocks.insert(name, (ents[i + 1..j].to_vec(), base));
                i = j;
            }
            i += 1;
        }
    }
    let ents = split(&sections["ENTITIES"]);
    let mut r = Reader {
        blocks: &blocks,
        out: &mut out,
        count: 0,
    };
    r.ents(&ents, &Tf::ID, None, 0)?;
    Ok(out)
}

/// Faktor Dateieinheit → mm nach `$INSUNITS` (1 Zoll, 2 Fuss, 4 mm, 5 cm, 6 m); sonst `None`.
pub(crate) fn unit_mm(insunits: i64) -> Option<f64> {
    match insunits {
        1 => Some(25.4),
        2 => Some(304.8),
        4 => Some(1.0),
        5 => Some(10.0),
        6 => Some(1000.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dxf(body: &str) -> String {
        format!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nTUER\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n0\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n"
        )
    }

    #[test]
    fn reads_lines_polylines_blocks_and_text() {
        let body = "0\nLINE\n8\nWAND\n10\n0\n20\n0\n11\n4\n21\n0\n\
                    0\nLWPOLYLINE\n8\nWAND\n70\n1\n10\n0\n20\n0\n10\n4\n20\n0\n10\n4\n20\n3\n\
                    0\nINSERT\n8\nTUER\n2\nTUER\n10\n2\n20\n3\n50\n90\n\
                    0\nTEXT\n8\nTXT\n10\n1\n20\n1\n40\n0.25\n1\nBüro\n\
                    0\nMTEXT\n8\nTXT\n10\n1\n20\n2\n40\n0.2\n1\n{\\fArial;Technik\\PRaum}\n";
        let d = parse(dxf(body).as_bytes()).expect("dxf");
        assert_eq!(d.insunits, Some(6));
        assert_eq!(d.layers["WAND"].len(), 2);
        // Block-Linie (0,0)-(1,0) um 90° gedreht bei (2,3) → (2,3)-(2,4), Layer vom INSERT
        match &d.layers["TUER"][0] {
            Item::Poly { pts, .. } => {
                assert!(
                    (pts[1][0] - 2.0).abs() < 1e-9 && (pts[1][1] - 4.0).abs() < 1e-9,
                    "{pts:?}"
                );
            }
            it => panic!("{it:?}"),
        }
        match &d.layers["TXT"][1] {
            Item::Text { text, .. } => assert_eq!(text, "Technik Raum"),
            it => panic!("{it:?}"),
        }
        // TEXT links ausgerichtet bei (1,1): Mitte ≈ 4 Zeichen × 0,5 × 0,25 / 2 weiter rechts
        match &d.layers["TXT"][0] {
            Item::Text { at, .. } => assert!(
                (at[0] - 1.25).abs() < 1e-9 && (at[1] - 1.0).abs() < 1e-9,
                "{at:?}"
            ),
            it => panic!("{it:?}"),
        }
    }

    #[test]
    fn ellipse_points_lie_on_ellipse() {
        // Mitte (1,1), Hauptachse 2 entlang x, Verhältnis 0,5 → Halbachsen 2 und 1
        let body =
            "0\nELLIPSE\n8\nE\n10\n1\n20\n1\n11\n2\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307179586\n";
        let d = parse(dxf(body).as_bytes()).expect("dxf");
        match &d.layers["E"][0] {
            Item::Poly { pts, .. } => {
                assert!(pts.len() >= 36);
                for p in pts {
                    let v = ((p[0] - 1.0) / 2.0).powi(2) + (p[1] - 1.0).powi(2);
                    assert!((v - 1.0).abs() < 1e-9, "{p:?}");
                }
            }
            it => panic!("{it:?}"),
        }
    }

    #[test]
    fn bulge_makes_half_circle() {
        // Halbkreis von (0,0) nach (2,0), b = 1 → Scheitel bei (1,-1) (im Uhrzeigersinn? nein: links)
        let pts = expand(&[([0.0, 0.0], 1.0), ([2.0, 0.0], 0.0)], false);
        let top = pts.iter().map(|p| p[1].abs()).fold(0.0, f64::max);
        assert!((top - 1.0).abs() < 0.02, "{pts:?}");
        for p in &pts {
            assert!((((p[0] - 1.0).powi(2) + p[1].powi(2)).sqrt() - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn cuts_3dfaces_at_height() {
        // senkrechte Wandfläche von (0,0) nach (4,0), Höhe 0..3 → Schnitt auf 1 m = Linie (0,0)-(4,0)
        let body = "0\n3DFACE\n8\nWAND\n10\n0\n20\n0\n30\n0\n11\n4\n21\n0\n31\n0\n12\n4\n22\n0\n32\n3\n13\n0\n23\n0\n33\n3\n";
        let mut d = parse(dxf(body).as_bytes()).expect("dxf");
        assert_eq!(d.z_range(), Some((0.0, 3.0)));
        d.cut(1.0);
        let segs: Vec<&Item> = d.layers["WAND"].iter().collect();
        assert_eq!(segs.len(), 2, "{segs:?}"); // zwei Dreiecke, je ein Stück
        let mut xs: Vec<f64> = segs
            .iter()
            .flat_map(|i| match i {
                Item::Poly { pts, .. } => pts.iter().map(|p| p[0]).collect::<Vec<_>>(),
                Item::Text { .. } => vec![],
            })
            .collect();
        xs.sort_by(f64::total_cmp);
        assert!((xs[0]).abs() < 1e-9 && (xs[3] - 4.0).abs() < 1e-9, "{xs:?}");
    }

    #[test]
    fn projects_visible_face_edges_once() {
        // Zwei Dreiecke eines Quadrats 0..2, Diagonale in beiden unsichtbar (Flag 8 bzw. 1)
        let body = "0\n3DFACE\n8\nD\n70\n8\n10\n0\n20\n0\n11\n2\n21\n0\n12\n2\n22\n2\n13\n2\n23\n2\n\
                    0\n3DFACE\n8\nD\n70\n1\n10\n0\n20\n0\n11\n2\n21\n2\n12\n0\n22\n2\n13\n0\n23\n2\n";
        let mut d = parse(dxf(body).as_bytes()).expect("dxf");
        d.project();
        // Kanten: unten, links, oben, rechts → 4 (Diagonale unsichtbar)
        assert_eq!(d.layers["D"].len(), 4, "{:?}", d.layers["D"]);
        // ohne Flags: Diagonale sichtbar, aber als gemeinsame Kante nur einmal → 5
        let mut d = parse(dxf(&body.replace("70\n8\n", "").replace("70\n1\n", "")).as_bytes())
            .expect("dxf");
        d.project();
        assert_eq!(d.layers["D"].len(), 5, "{:?}", d.layers["D"]);
    }

    #[test]
    fn rejects_binary_and_non_dxf() {
        assert!(parse(b"AutoCAD Binary DXF\r\n\x1a\0").is_err());
        assert!(parse(b"hallo\nwelt\n").is_err());
        assert!(parse(b"0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n").is_err());
    }
}
