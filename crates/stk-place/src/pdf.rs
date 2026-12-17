//! `pdf.export` (Paket 62): Plan (`PL-…`) als PDF, eigene Vektorausgabe ohne fremde Bibliothek.
//!
//! Felder (Claude, Auftrag «alles selber», 16.12.2026): `view`, `path`, `paper?` (A4–A0 quer;
//! ohne Angabe das kleinste passende). Massstäblich nach dem Massstab der Ansicht, Schriftfeld
//! unten rechts (Projekt, Ansicht, Geschoss, Massstab, Stand). Die Datei ist deterministisch:
//! gleicher Stand → gleiche Bytes (kein Datum, feste Objektreihenfolge).

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_catalog::{CommandError, Context, ErrorCode, Execute, Services, command};
use stk_core::cmds::{PlanCtx, Planned};
use stk_core::jobs::{ExternalPlanner, Prepared, ProgressHandle};
use stk_model::Hash;

use crate::plan::{PlanScale, paper_for};
use crate::svg::{Area, Dash, DrawIn, Drawing, Prim, draw};

/// Papierformat (quer).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub enum Paper {
    A4,
    A3,
    A2,
    A1,
    A0,
}

impl Paper {
    fn size(self) -> (f64, f64) {
        match self {
            Paper::A4 => (297.0, 210.0),
            Paper::A3 => (420.0, 297.0),
            Paper::A2 => (594.0, 420.0),
            Paper::A1 => (841.0, 594.0),
            Paper::A0 => (1189.0, 841.0),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
            Paper::A1 => "A1",
            Paper::A0 => "A0",
        }
    }
    fn from_name(n: &str) -> Option<Self> {
        Some(match n {
            "A4" => Paper::A4,
            "A3" => Paper::A3,
            "A2" => Paper::A2,
            "A1" => Paper::A1,
            "A0" => Paper::A0,
            _ => return None,
        })
    }
}

/// Plan, Plansatz oder Ansicht als PDF ausgeben.
#[command(name = "pdf.export", level = "vorschlagen", side_effect = "Datei", job = true, milestone = "I1", profiles = ["plan", "interop"], output = Value)]
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PdfExport {
    /// Ansicht `PL-…` aus `view.create_plan`.
    #[schemars(length(min = 1))]
    pub view: String,
    /// Zieldatei `.pdf`, relativ zum Projektordner.
    #[schemars(length(min = 1, max = 4096))]
    pub path: String,
    /// Papierformat quer; ohne Angabe das kleinste, auf das der Plan im Massstab passt.
    pub paper: Option<Paper>,
}

impl Execute for PdfExport {
    fn execute(self, _: &Context) -> Result<Value, CommandError> {
        Err(CommandError::internal("pdf.export läuft über die Sitzung"))
    }
}

static SEQ: AtomicU64 = AtomicU64::new(0);

fn tmp_path(hash: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "stk-pdf-export-{}-{}-{}.pdf",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed),
        &hash[..hash.len().min(16)]
    ))
}

/// Text als PDF-Zeichenkette (WinAnsi; Umlaute, ², °, ± als Oktal-Escape).
fn pdf_str(s: &str) -> String {
    let mut o = String::from("(");
    for c in s.chars() {
        let b: u32 = match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
                continue;
            }
            c if (c as u32) < 128 => {
                o.push(c);
                continue;
            }
            'ä' => 0xE4,
            'ö' => 0xF6,
            'ü' => 0xFC,
            'Ä' => 0xC4,
            'Ö' => 0xD6,
            'Ü' => 0xDC,
            'ß' => 0xDF,
            'é' => 0xE9,
            'è' => 0xE8,
            'à' => 0xE0,
            '²' => 0xB2,
            'Ø' => 0xD8,
            'ø' => 0xF8,
            '×' => 0xD7,
            '±' => 0xB1,
            '·' => 0xB7,
            '³' => 0xB3,
            '°' => 0xB0,
            '’' => 0x92,
            '–' => 0x96,
            '…' => 0x85,
            _ => b'?' as u32,
        };
        let _ = write!(o, "\\{b:03o}");
    }
    o.push(')');
    o
}

const PT: f64 = 72.0 / 25.4;

fn f(x: f64) -> String {
    let v = (x * 100.0).round() / 100.0;
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" { "0".into() } else { s }
}

/// Inhaltsstrom der Seite.
const MARGIN: f64 = 10.0;
/// Felder im Plankopf (Format, Projekt-Nr., Massstab, Plan, Planart, Index).
const TITLE_CELLS: usize = 6;
const TITLE_W: f64 = 180.0;
const POS_ROW_H: f64 = 5.0;
const POS_LAB_W: f64 = 17.0;
const POS_CIRC: f64 = 6.0;
const POS_GAP: f64 = 4.0;

/// Plankopfhöhe in mm: links 3 Zeilen, rechts Felder 2 × n, darunter die Fusszeile.
fn title_height(cells: usize) -> f64 {
    cells.div_ceil(2).max(3) as f64 * 6.0 + 6.0
}

/// Breite der Wertespalte im Positionskasten (Helvetica 2,5 mm: ≈ 1,3 mm je Zeichen).
fn pos_value_width(dr: &Drawing) -> f64 {
    dr.positions
        .iter()
        .flat_map(|p| [p.art.clone(), p.manufacturer.clone(), pos_type(p)])
        .map(|t| t.chars().count() as f64 * 1.3 + 3.0)
        .fold(28.0, f64::max)
        .min(70.0)
}

fn pos_type(p: &crate::svg::PosRow) -> String {
    if p.size.is_empty() || p.type_name.contains(&p.size) {
        p.type_name.clone()
    } else {
        format!("{} {}", p.type_name, p.size)
    }
}

/// Lage der Positionskästen (linke untere Ecke je Kasten, mm Papier, y von unten) wie im
/// Montageplan: links neben dem Plankopf, je Spalte zwei Kästen (ungerade Nummer oben),
/// Spalten von links nach rechts, die untere Reihe auf Höhe des Plankopfs. Reicht die Breite
/// nicht, beginnt darüber eine neue Doppelreihe; ist neben dem Plankopf kein Platz, stehen
/// die Kästen über ihm.
fn pos_layout(dr: &Drawing, paper: (f64, f64), cells: usize) -> Vec<(f64, f64)> {
    let n = dr.positions.len();
    if n == 0 {
        return Vec::new();
    }
    let (pw, _) = paper;
    let bh = title_height(cells);
    let block_w = POS_CIRC + 2.0 + POS_LAB_W + pos_value_width(dr);
    let block_h = 4.0 * POS_ROW_H;
    let gap_c = 2.0 * POS_GAP;
    let beside = pw - MARGIN - TITLE_W - 10.0;
    let (right, y_low, left) = if beside - MARGIN >= block_w {
        (beside, MARGIN + bh - block_h, MARGIN)
    } else {
        (pw - MARGIN, MARGIN + bh + 3.0, MARGIN)
    };
    let per_band = (((right - left + gap_c) / (block_w + gap_c)).floor() as usize).max(1);
    (0..n)
        .map(|i| {
            let band = i / (2 * per_band);
            let k = i % (2 * per_band);
            let in_band = (n - band * 2 * per_band).min(2 * per_band).div_ceil(2);
            let (col, row) = ((k / 2) as f64, (k % 2) as f64);
            let x = right - in_band as f64 * (block_w + gap_c) + gap_c + col * (block_w + gap_c);
            let y =
                y_low + (1.0 - row) * (block_h + POS_GAP) + band as f64 * 2.0 * (block_h + POS_GAP);
            (x, y)
        })
        .collect()
}

/// Belegte Flächen unten rechts (Plankopf, Positionskästen) als (x0, y0, x1, y1) in mm,
/// y von unten.
fn reserved(dr: &Drawing, paper: (f64, f64), cells: usize) -> Vec<[f64; 4]> {
    let (pw, _) = paper;
    let bh = title_height(cells);
    let right = pw - MARGIN;
    let mut out = vec![[right - TITLE_W, MARGIN, right, MARGIN + bh]];
    let lay = pos_layout(dr, paper, cells);
    if !lay.is_empty() {
        let block_w = POS_CIRC + 2.0 + POS_LAB_W + pos_value_width(dr);
        let block_h = 4.0 * POS_ROW_H;
        let x0 = lay.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let y0 = lay.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let x1 = lay
            .iter()
            .map(|p| p.0 + block_w)
            .fold(f64::NEG_INFINITY, f64::max);
        let y1 = lay
            .iter()
            .map(|p| p.1 + block_h)
            .fold(f64::NEG_INFINITY, f64::max);
        out.push([x0, y0, x1, y1]);
    }
    out
}

/// Lage der Zeichnung (linke untere Ecke, mm Papier): mittig in der freien Fläche über
/// oder links der belegten Ecke, dort wo am meisten Luft bleibt; `None`, wenn sie nirgends
/// ganz frei liegt.
fn place_drawing(w: f64, h: f64, paper: (f64, f64), res: &[[f64; 4]]) -> Option<(f64, f64)> {
    let (pw, ph) = paper;
    let gap = 3.0;
    let top = res.iter().map(|r| r[3]).fold(MARGIN, f64::max);
    let left = res.iter().map(|r| r[0]).fold(pw - MARGIN, f64::min);
    // freie Rechtecke (x0, y0, x1, y1)
    let free = [
        [MARGIN, top + gap, pw - MARGIN, ph - MARGIN],
        [MARGIN, MARGIN, left - gap, ph - MARGIN],
    ];
    free.iter()
        .filter(|f| f[2] - f[0] >= w - 1e-9 && f[3] - f[1] >= h - 1e-9)
        .map(|f| {
            let slack = (f[2] - f[0] - w).min(f[3] - f[1] - h);
            (
                slack,
                f[0] + (f[2] - f[0] - w) / 2.0,
                f[1] + (f[3] - f[1] - h) / 2.0,
            )
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, x, y)| (x, y))
}

fn content(dr: &Drawing, scale: f64, paper: (f64, f64), title: &TitleBlock) -> String {
    let (pw, ph) = paper;
    let margin = MARGIN;
    // Zeichenfläche: frei von Plankopf und Positionskästen, sonst (zu kleines Papier) mittig
    let (w, h) = ((dr.hi[0] - dr.lo[0]) / scale, (dr.hi[1] - dr.lo[1]) / scale);
    let (ox, oy) = place_drawing(w, h, paper, &reserved(dr, paper, title.cells.len())).unwrap_or((
        margin + ((pw - 2.0 * margin) - w) / 2.0,
        margin + ((ph - 2.0 * margin) - h) / 2.0,
    ));
    let tx = |x: f64| (ox + (x - dr.lo[0]) / scale) * PT;
    let ty = |y: f64| (oy + (y - dr.lo[1]) / scale) * PT;
    let mut c = String::new();
    let style = |class: &str| -> (&str, &str, f64, bool) {
        // (Füllfarbe, Strichfarbe, Strichbreite mm Papier, gestrichelt)
        match class {
            "space" => ("0.933 0.965 0.933", "0.478 0.639 0.478", 0.18, false),
            "wall" => ("0.867 0.867 0.867", "0.333 0.333 0.333", 0.35, false),
            "beam" => ("", "0.533 0.533 0.533", 0.25, true),
            "duct" | "fitting" => ("", "0.122 0.435 0.698", 0.0, false),
            "pipe" => ("", "0.71 0.208 0.165", 0.0, false),
            "part" => ("0.949 0.722 0.294", "0.478 0.322 0", 0.25, false),
            "contour" => ("", "0 0 0", 0.0, false),
            "dim" => ("", "0 0.2 0.8", 0.0, false),
            "fill-zul" => ("0.961 0.639 0.639", "0.961 0.639 0.639", 0.05, false),
            "fill-abl" => ("0.957 0.89 0.635", "0.957 0.89 0.635", 0.05, false),
            "fill-aul" => ("0.6 1 0.6", "0.6 1 0.6", 0.05, false),
            "fill-fol" => ("0.8 0.6 0.502", "0.8 0.6 0.502", 0.05, false),
            "fill-device" => ("0.75 0.75 0.75", "0.75 0.75 0.75", 0.05, false),
            "box" => ("1 1 1", "0 0 0", 0.25, false),
            "fill-uml" => ("0.973 0.769 0.443", "0.973 0.769 0.443", 0.05, false),
            "fill-vl" => ("0.957 0.651 0.651", "0.957 0.651 0.651", 0.05, false),
            "fill-rl" => ("0.651 0.784 0.957", "0.651 0.784 0.957", 0.05, false),
            "fill-kon" => ("0.843 0.741 0.886", "0.843 0.741 0.886", 0.05, false),
            "fill-none" => ("0.8 0.88 0.95", "0.8 0.88 0.95", 0.05, false),
            "fill-black" => ("0 0 0", "0 0 0", 0.05, false),
            "fill-valve" => ("0.761 0.831 0.91", "0.761 0.831 0.91", 0.05, false),
            "contour-white" => ("", "1 1 1", 0.0, false),
            "note" => ("1 1 1", "0.85 0 0", 0.5, false),
            "stage" => ("", "0.85 0 0", 0.0, false),
            "underlay" => ("", "0.7 0.7 0.7", 0.0, false),
            "wall-plan" => ("0.9 0.9 0.9", "0.45 0.45 0.45", 0.25, false),
            "hatch" => ("", "0.55 0.55 0.55", 0.0, false),
            "bsk" => ("", "0.85 0 0", 0.0, false),
            "fill-white" => ("1 1 1", "1 1 1", 0.05, false),
            "air-zul" => ("1 0.671 0.671", "1 0.671 0.671", 0.0, false),
            "air-abl" => ("0.996 0.929 0.663", "0.996 0.929 0.663", 0.0, false),
            "space-plan" => ("1 1 1", "0.7 0.7 0.7", 0.13, false),
            "beam-plan" => ("", "0.6 0.6 0.6", 0.18, true),
            "sys-zul" => ("", "0.851 0.102 0.102", 0.0, false),
            "sys-abl" => ("", "0.784 0.588 0", 0.0, false),
            "sys-aul" => ("", "0.102 0.549 0.102", 0.0, false),
            "sys-fol" => ("", "0.6 0.2 0", 0.0, false),
            "sys-uml" => ("", "0.902 0.451 0", 0.0, false),
            "sys-vl" => ("", "0.8 0 0", 0.0, false),
            "sys-rl" => ("", "0 0.302 0.8", 0.0, false),
            "sys-kon" => ("", "0.502 0.2 0.604", 0.0, false),
            "sys-none" => ("", "0.122 0.435 0.698", 0.0, false),
            _ => ("", "0 0 0", 0.25, false),
        }
    };
    // Zeichnung auf den Ausschnitt beschneiden (Elemente ragen sonst über den Rahmen)
    let _ = writeln!(
        c,
        "q 1 J 1 j {} {} {} {} re W n",
        f(tx(dr.lo[0])),
        f(ty(dr.lo[1])),
        f(w * PT),
        f(h * PT)
    );
    for s in &dr.shapes {
        for p in &s.prims {
            match p {
                Prim::Rect { class, lo, hi } => {
                    let (fill, stroke, lw, dash) = style(class);
                    let _ = writeln!(
                        c,
                        "{} w {}",
                        f(lw * PT),
                        if dash { "[4 2] 0 d" } else { "[] 0 d" }
                    );
                    let rect = format!(
                        "{} {} {} {} re",
                        f(tx(lo[0])),
                        f(ty(lo[1])),
                        f(tx(hi[0]) - tx(lo[0])),
                        f(ty(hi[1]) - ty(lo[1]))
                    );
                    if fill.is_empty() {
                        let _ = writeln!(c, "{stroke} RG {rect} S");
                    } else {
                        let _ = writeln!(c, "{fill} rg {stroke} RG {rect} B");
                    }
                }
                Prim::Polygon { class, pts } => {
                    let (fill, stroke, lw, _) = style(class);
                    let _ = writeln!(c, "{} w [] 0 d {fill} rg {stroke} RG", f(lw * PT));
                    for (i, q) in pts.iter().enumerate() {
                        let _ = writeln!(
                            c,
                            "{} {} {}",
                            f(tx(q[0])),
                            f(ty(q[1])),
                            if i == 0 { "m" } else { "l" }
                        );
                    }
                    let _ = writeln!(c, "h B");
                }
                Prim::Line {
                    class,
                    pts,
                    width,
                    dash,
                } => {
                    let (_, stroke, _, _) = style(class);
                    let lw = (width / scale).max(0.1);
                    let d = match dash {
                        Dash::Solid => "[] 0 d".to_string(),
                        // Büropläne: gestrichelt 0,35/0,39 mm, Strichpunkt 1,6/0,4/Punkt/0,4 mm
                        Dash::Dashed => format!("[{} {}] 0 d", f(0.35 * PT), f(0.39 * PT)),
                        Dash::Axis => format!(
                            "[{} {} {} {}] 0 d",
                            f(1.6 * PT),
                            f(0.4 * PT),
                            f(0.1 * PT),
                            f(0.4 * PT)
                        ),
                    };
                    let _ = writeln!(c, "{} w {d} {stroke} RG", f(lw * PT));
                    for (i, q) in pts.iter().enumerate() {
                        let _ = writeln!(
                            c,
                            "{} {} {}",
                            f(tx(q[0])),
                            f(ty(q[1])),
                            if i == 0 { "m" } else { "l" }
                        );
                    }
                    let _ = writeln!(c, "S");
                }
                Prim::Text {
                    class,
                    at,
                    text,
                    size,
                    rot,
                } => {
                    let size = size.map_or(2.5, |z| z / scale) * PT;
                    let gray = match class {
                        Some("ref") => "0.4 0.4 0.4",
                        Some("space") => "0.184 0.373 0.184",
                        Some("dim") => "0 0.2 0.8",
                        Some("note") => "0.85 0 0",
                        Some("underlay") => "0.55 0.55 0.55",
                        _ => "0 0 0",
                    };
                    // Helvetica: mittlere Zeichenbreite ≈ 0,5 × Schrifthöhe; Text mittig setzen.
                    let width = text.chars().count() as f64 * size * 0.5;
                    let (cs, sn) = (rot.to_radians().cos(), rot.to_radians().sin());
                    let (x0, y0) = (tx(at[0]), ty(at[1]));
                    let (dx, dy) = (-width / 2.0, -size * 0.35);
                    let _ = writeln!(
                        c,
                        "BT /F1 {} Tf {gray} rg {} {} {} {} {} {} Tm {} Tj ET",
                        f(size),
                        f(cs),
                        f(sn),
                        f(-sn),
                        f(cs),
                        f(x0 + dx * cs - dy * sn),
                        f(y0 + dx * sn + dy * cs),
                        pdf_str(text)
                    );
                }
            }
        }
    }
    let _ = writeln!(c, "Q");
    // Plankopf unten rechts: 180 mm breit; links 3 Zeilen 4,5 mm, rechts Felder 2 × n
    let (bw, lw_) = (TITLE_W, 100.0);
    let row = 6.0;
    let foot_h = 6.0;
    let bh = title_height(title.cells.len());
    let top_h = bh - foot_h;
    let (bx, by) = (pw - margin - bw, margin);
    let rect = |c: &mut String, x: f64, y: f64, w: f64, h: f64| {
        let _ = writeln!(
            c,
            "{} {} {} {} re S",
            f(x * PT),
            f(y * PT),
            f(w * PT),
            f(h * PT)
        );
    };
    let text = |c: &mut String, x: f64, y: f64, size: f64, rgb: &str, t: &str| {
        let _ = writeln!(
            c,
            "BT /F1 {} Tf {rgb} rg {} {} Td {} Tj ET",
            f(size * PT),
            f(x * PT),
            f(y * PT),
            pdf_str(t)
        );
    };
    let _ = writeln!(
        c,
        "0.3 w [] 0 d 1 1 1 rg 0 0 0 RG {} {} {} {} re B",
        f(bx * PT),
        f(by * PT),
        f(bw * PT),
        f(bh * PT)
    );
    rect(&mut c, bx, by + foot_h, lw_, top_h);
    let lh = top_h / 3.0;
    for (i, l) in title.lines.iter().enumerate() {
        let y = by + foot_h + top_h - (i as f64 + 1.0) * lh + (lh - 4.5) / 2.0 + 0.8;
        text(&mut c, bx + 3.0, y, 4.5, "0 0 0", l);
    }
    let cw = (bw - lw_) / 2.0;
    for (i, (k, v, red)) in title.cells.iter().enumerate() {
        let (col, r) = ((i % 2) as f64, (i / 2) as f64);
        let x = bx + lw_ + col * cw;
        let y = by + foot_h + top_h - (r + 1.0) * row;
        rect(&mut c, x, y, cw, row);
        text(&mut c, x + 1.5, y + 2.0, 2.0, "0.25 0.25 0.25", k);
        let rgb = if *red { "0.85 0 0" } else { "0 0 0" };
        text(&mut c, x + 17.0, y + 1.8, 3.0, rgb, v);
    }
    rect(&mut c, bx, by, bw, foot_h);
    text(
        &mut c,
        bx + 3.0,
        by + 2.0,
        2.2,
        "0.35 0.35 0.35",
        &title.footer,
    );
    // Positionen über dem Plankopf wie in den Montageplänen des Auftraggebers: je Position
    // ein Kreis mit der Nummer und daneben ein Kasten «Art: / Fabrikat: / Typ: / Menge:»;
    // die Kästen stehen in Spalten zu zwei (unten beginnend), von rechts nach links
    if !dr.positions.is_empty() {
        let (rh, lab_w, circ) = (POS_ROW_H, POS_LAB_W, POS_CIRC);
        let typ = pos_type;
        let val_w = pos_value_width(dr);
        let fit = |t: &str| -> String {
            let max = ((val_w - 2.0) / 1.3).floor().max(1.0) as usize;
            if t.chars().count() <= max {
                t.to_string()
            } else {
                let mut s: String = t.chars().take(max.saturating_sub(1)).collect();
                s.push('…');
                s
            }
        };
        let block_h = 4.0 * rh;
        let lay = pos_layout(dr, paper, title.cells.len());
        for (p, &(x, y)) in dr.positions.iter().zip(&lay) {
            // Kreis mit Nummer, mittig neben dem Kasten
            let (cx, cy, rr) = (x + circ / 2.0, y + block_h / 2.0, circ / 2.0);
            let k = 0.5523 * rr;
            let _ = writeln!(
                c,
                "0.25 w [] 0 d 1 1 1 rg 0 0 0 RG {} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c B",
                f((cx + rr) * PT),
                f(cy * PT),
                f((cx + rr) * PT),
                f((cy + k) * PT),
                f((cx + k) * PT),
                f((cy + rr) * PT),
                f(cx * PT),
                f((cy + rr) * PT),
                f((cx - k) * PT),
                f((cy + rr) * PT),
                f((cx - rr) * PT),
                f((cy + k) * PT),
                f((cx - rr) * PT),
                f(cy * PT),
                f((cx - rr) * PT),
                f((cy - k) * PT),
                f((cx - k) * PT),
                f((cy - rr) * PT),
                f(cx * PT),
                f((cy - rr) * PT),
                f((cx + k) * PT),
                f((cy - rr) * PT),
                f((cx + rr) * PT),
                f((cy - k) * PT),
                f((cx + rr) * PT),
                f(cy * PT)
            );
            let num = p.pos.to_string();
            let nw = num.chars().count() as f64 * 1.4;
            text(&mut c, cx - nw / 2.0, cy - 1.0, 2.8, "0 0 0", &num);
            let bx0 = x + circ + 2.0;
            let rows = [
                ("Art:", p.art.clone()),
                ("Fabrikat:", p.manufacturer.clone()),
                ("Typ:", typ(p)),
                ("Menge:", format!("{} Stk.", p.refs.len())),
            ];
            let _ = writeln!(
                c,
                "0.3 w [] 0 d 1 1 1 rg 0 0 0 RG {} {} {} {} re B",
                f(bx0 * PT),
                f(y * PT),
                f((lab_w + val_w) * PT),
                f(block_h * PT)
            );
            for (k, (l, v)) in rows.iter().enumerate() {
                let yy = y + (3.0 - k as f64) * rh;
                rect(&mut c, bx0, yy, lab_w, rh);
                rect(&mut c, bx0 + lab_w, yy, val_w, rh);
                text(&mut c, bx0 + 1.0, yy + 1.5, 2.5, "0 0 0", l);
                text(&mut c, bx0 + lab_w + 1.0, yy + 1.5, 2.5, "0 0 0", &fit(v));
            }
        }
    }
    // Rahmen
    let _ = writeln!(
        c,
        "0.5 w {} {} {} {} re S",
        f(margin * PT),
        f(margin * PT),
        f((pw - 2.0 * margin) * PT),
        f((ph - 2.0 * margin) * PT)
    );
    c
}

/// PDF 1.4 mit einer Seite, Helvetica (Standardschrift, WinAnsi).
fn pdf_bytes(stream: &str, paper: (f64, f64), title: &str) -> Vec<u8> {
    let (pw, ph) = (paper.0 * PT, paper.1 * PT);
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
            f(pw),
            f(ph)
        ),
        format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_string(),
        format!("<< /Title {} /Producer (Struktura) >>", pdf_str(title)),
    ];
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    let mut x = format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for o in offsets {
        let _ = writeln!(x, "{o:010} 00000 n ");
    }
    let _ = write!(
        x,
        "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    );
    out.extend_from_slice(x.as_bytes());
    out
}

#[derive(Debug)]
struct Prep {
    target: std::path::PathBuf,
    project_id: String,
    project_name: Option<String>,
    project_number: Option<String>,
}

/// Plankopf nach Vorbild der Montagepläne: links drei Zeilen (Objekt, Gewerk, Plan), rechts
/// Felder mit Bezeichnung und Wert, unten der Modellstand.
pub(crate) struct TitleBlock {
    pub(crate) lines: [String; 3],
    /// (Bezeichnung, Wert, rot hervorheben)
    pub(crate) cells: Vec<(String, String, bool)>,
    pub(crate) footer: String,
}

/// Planer: PDF im Kern erzeugen, Datei erst in `commit` schreiben.
#[derive(Debug, Default)]
pub struct PdfExportPlanner;

impl ExternalPlanner for PdfExportPlanner {
    fn prepare(
        &self,
        input: &Value,
        services: &Services,
        _: &ProgressHandle,
    ) -> Result<Prepared, CommandError> {
        let inp: PdfExport = serde_json::from_value(input.clone())
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let target = services.allowed_write(&inp.path, "/path", "pdf")?;
        Ok(Box::new(Prep {
            target,
            project_id: services
                .project_id
                .clone()
                .unwrap_or_else(|| "PR-0000".into()),
            project_name: services.project_name.clone(),
            project_number: services.project_number.clone(),
        }))
    }

    fn wants_blobs(&self) -> bool {
        true
    }

    fn plan(
        &self,
        input: Value,
        prepared: Prepared,
        ctx: &mut PlanCtx<'_>,
    ) -> Result<Planned, CommandError> {
        let prep = *prepared
            .downcast::<Prep>()
            .map_err(|_| CommandError::internal("pdf.export: falsche Vorbereitung"))?;
        let inp: PdfExport = serde_json::from_value(input)
            .map_err(|e| CommandError::validation("", &e.to_string()))?;
        let st = ctx.state;
        let vid = stk_core::cmds::resolve(st, &inp.view, "/view")?;
        let ve = st
            .entity(&vid)
            .ok_or_else(|| CommandError::internal("Entität fehlt"))?;
        let Some(v) = ve.components.get("view").filter(|_| ve.category == "view") else {
            return Err(CommandError::validation(
                "/view",
                &format!("«{}» ist keine Ansicht", inp.view),
            )
            .suggest(
                "view.create_plan",
                json!({"level": "level:EG", "kind": "floor_plan"}),
            ));
        };
        let v = v.data.clone();
        let scale: PlanScale = serde_json::from_value(v["scale"].clone()).unwrap_or(PlanScale::S50);
        let area: Option<Area> = v["area"].as_object().map(|a| Area {
            from: a["from"].clone(),
            to: a["to"].clone(),
        });
        let level = v["level"].as_str().unwrap_or_default().to_string();
        let dr = draw(
            st,
            ctx.blobs,
            &DrawIn {
                level: &level,
                area: area.as_ref(),
                labels: true,
                reference: v["reference"].as_bool().unwrap_or(true),
                plan: Some(scale.denominator()),
                annotations: v["annotations"].as_array().map_or(&[], Vec::as_slice),
            },
        )?;
        let den = scale.denominator();
        let (w, h) = (dr.hi[0] - dr.lo[0], dr.hi[1] - dr.lo[1]);
        // Zeichnung muss neben Plankopf und Positionskästen frei liegen
        let fits = |p: Paper| {
            place_drawing(
                w / den,
                h / den,
                p.size(),
                &reserved(&dr, p.size(), TITLE_CELLS),
            )
            .is_some()
        };
        // kleinstes Format, auf dem die Zeichnung frei liegt
        let smallest = paper_for(w, h, den)
            .and_then(Paper::from_name)
            .and_then(|first| {
                [Paper::A4, Paper::A3, Paper::A2, Paper::A1, Paper::A0]
                    .into_iter()
                    .skip_while(|p| *p != first)
                    .find(|p| fits(*p))
            });
        let paper = match inp.paper {
            Some(p) => {
                let (pw, ph) = p.size();
                if w / den + 20.0 > pw || h / den + 20.0 > ph || !fits(p) {
                    return Err(CommandError::validation(
                        "/paper",
                        &format!("Plan ({} × {} mm im Massstab) passt neben Plankopf und Positionen nicht auf {p:?} quer", (w / den).round(), (h / den).round()),
                    )
                    .hint(smallest.map_or("Kleineren Massstab in der Ansicht wählen".to_string(), |n| format!("Mindestens {} wählen", n.name()))));
                }
                p
            }
            None => smallest.ok_or_else(|| {
                CommandError::validation("/view", "Plan passt im Massstab auch auf A0 nicht")
                    .hint("In der Ansicht einen kleineren Massstab oder Ausschnitt wählen (view.create_plan).")
            })?,
        };
        let kind = match v["kind"].as_str() {
            Some("ceiling_plan") => "Deckenspiegel",
            _ => "Grundriss",
        };
        let vname = ve.name.clone().unwrap_or_default();
        let sid = ve.short_id.map(|s| s.to_string()).unwrap_or_default();
        let plan_type = v["plan_type"].as_str().unwrap_or("VOR").to_string();
        let title = TitleBlock {
            lines: [
                prep.project_name
                    .clone()
                    .unwrap_or_else(|| prep.project_id.clone()),
                "BKP 244 Lüftungsanlage".to_string(),
                format!("{kind} {}", dr.level),
            ],
            cells: vec![
                ("Format".into(), paper.name().to_string(), false),
                (
                    "Projekt-Nr.".into(),
                    prep.project_number.clone().unwrap_or_else(|| "-".into()),
                    false,
                ),
                ("Massstab".into(), format!("1:{den}"), false),
                ("Plan".into(), sid.clone(), false),
                ("Planart".into(), plan_type, true),
                (
                    "Index".into(),
                    v["revision"].as_str().unwrap_or("-").to_string(),
                    false,
                ),
            ],
            footer: format!(
                "{vname}  ·  Stand Modell {}  ·  Struktura",
                &st.state_hash().to_hex()[..12]
            ),
        };
        let stream = content(&dr, den, paper.size(), &title);
        let bytes = pdf_bytes(&stream, paper.size(), &format!("{sid} {vname}"));
        let hash = Hash::of_bytes(&bytes).to_hex();
        let tmp = tmp_path(&hash);
        std::fs::write(&tmp, &bytes).map_err(|e| CommandError::internal(&e.to_string()))?;
        Ok(Planned {
            ops: vec![],
            result: json!({
                "path": prep.target.to_string_lossy(),
                "view": sid,
                "paper": paper,
                "scale": scale,
                "bytes": bytes.len(),
                "pdf_hash": hash,
                "tmp": tmp.to_string_lossy(),
                "positions": dr.positions.iter().map(crate::svg::PosRow::to_json).collect::<Vec<_>>(),
                "counts": {"spaces": dr.count("space"), "walls": dr.count("wall"), "ducts": dr.count("duct"),
                           "pipes": dr.count("pipe"), "fittings": dr.count("fitting"), "parts": dr.count("part")},
            }),
            ..Default::default()
        })
    }

    fn outside_model(&self) -> bool {
        true
    }

    fn commit(&self, _input: &Value, result: &Value, _: &Services) -> Result<Value, CommandError> {
        let tmp = std::path::PathBuf::from(result["tmp"].as_str().unwrap_or_default());
        let target = result["path"].as_str().unwrap_or_default().to_string();
        let r = std::fs::copy(&tmp, &target);
        let _ = std::fs::remove_file(&tmp);
        r.map_err(|e| {
            CommandError::new(
                ErrorCode::E_EXPORT_FAILED,
                format!("PDF nicht schreibbar: {e}"),
            )
            .field("/path")
        })?;
        Ok(json!({"path": target, "bytes": result["bytes"], "pdf_hash": result["pdf_hash"]}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(x: f64, y: f64, w: f64, h: f64, r: &[f64; 4]) -> bool {
        x < r[2] && x + w > r[0] && y < r[3] && y + h > r[1]
    }

    #[test]
    fn drawing_stays_clear_of_title_block() {
        // A4 quer, 120 × 100 mm: passt über den Plankopf (24 mm hoch)
        let res = [[107.0, 10.0, 287.0, 34.0]];
        let (x, y) = place_drawing(120.0, 100.0, (297.0, 210.0), &res).expect("passt");
        assert!(!overlaps(x, y, 120.0, 100.0, &res[0]), "{x} {y}");
        // 270 × 180 mm passt auf A4 nirgends frei
        assert!(place_drawing(270.0, 180.0, (297.0, 210.0), &res).is_none());
    }

    fn drawing_with(n: usize) -> Drawing {
        Drawing {
            level: "DG".into(),
            shapes: Vec::new(),
            lo: [0.0, 0.0],
            hi: [1.0, 1.0],
            positions: (1..=n)
                .map(|i| crate::svg::PosRow {
                    pos: i,
                    art: "Luftdurchlassgehäuse".into(),
                    manufacturer: "Test".into(),
                    type_name: "Testklappe".into(),
                    size: "90".into(),
                    refs: Vec::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn position_boxes_left_of_title_block_column_wise() {
        // A1 quer wie Montageplan DG.1: 5 Positionen → Spalten 1/2, 3/4, 5 links vom Plankopf
        let paper = (841.0, 594.0);
        let lay = pos_layout(&drawing_with(5), paper, TITLE_CELLS);
        assert_eq!(lay.len(), 5);
        let title_x = 841.0 - MARGIN - TITLE_W;
        let block_w = POS_CIRC + 2.0 + POS_LAB_W + pos_value_width(&drawing_with(5));
        for (x, _) in &lay {
            assert!(x + block_w <= title_x - 10.0 + 1e-9, "{lay:?}");
        }
        // ungerade oben, gerade darunter, gleiche Spalte
        assert!(
            lay[0].1 > lay[1].1 && (lay[0].0 - lay[1].0).abs() < 1e-9,
            "{lay:?}"
        );
        // Spalten von links nach rechts
        assert!(lay[0].0 < lay[2].0 && lay[2].0 < lay[4].0, "{lay:?}");
        // 5 steht oben wie 1 und 3
        assert!((lay[4].1 - lay[0].1).abs() < 1e-9, "{lay:?}");
        // untere Reihe endet nicht unter dem Rand
        assert!(lay[1].1 >= MARGIN, "{lay:?}");
    }

    #[test]
    fn position_boxes_wrap_into_a_band_above() {
        // A4 quer: neben dem Plankopf hat nur eine Spalte Platz → 3. Kasten darüber
        let lay = pos_layout(&drawing_with(3), (297.0, 210.0), TITLE_CELLS);
        assert!((lay[2].0 - lay[0].0).abs() < 1e-9, "{lay:?}");
        assert!(lay[2].1 > lay[0].1, "{lay:?}");
    }

    #[test]
    fn tall_drawing_goes_left_of_position_boxes() {
        // A3 quer, Positionskästen bis 120 mm hoch rechts: hoher Plan links davon
        let res = [[230.0, 10.0, 410.0, 34.0], [250.0, 37.0, 410.0, 120.0]];
        let (x, y) = place_drawing(150.0, 260.0, (420.0, 297.0), &res).expect("passt");
        for r in &res {
            assert!(!overlaps(x, y, 150.0, 260.0, r), "{x} {y} {r:?}");
        }
        assert!(x + 150.0 <= 227.0 + 1e-9);
    }
}
