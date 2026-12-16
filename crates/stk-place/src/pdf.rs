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
use crate::svg::{Area, DrawIn, Drawing, Prim, draw};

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
            '³' => 0xB3,
            '°' => 0xB0,
            '±' => 0xB1,
            '’' => 0x92,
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
fn content(dr: &Drawing, scale: f64, paper: (f64, f64), title: &[(String, String)]) -> String {
    let (pw, ph) = paper;
    let margin = 10.0;
    // Zeichenfläche: Papier ohne Rand; Plan mittig
    let (w, h) = ((dr.hi[0] - dr.lo[0]) / scale, (dr.hi[1] - dr.lo[1]) / scale);
    let ox = margin + ((pw - 2.0 * margin) - w) / 2.0;
    let oy = margin + ((ph - 2.0 * margin) - h) / 2.0;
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
                Prim::Line { class, pts, width } => {
                    let (_, stroke, _, _) = style(class);
                    let lw = (width / scale).max(0.25);
                    let _ = writeln!(c, "{} w [] 0 d {stroke} RG", f(lw * PT));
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
                Prim::Text { class, at, text } => {
                    let size = 2.5 * PT;
                    let gray = match class {
                        Some("ref") => "0.4 0.4 0.4",
                        Some("space") => "0.184 0.373 0.184",
                        _ => "0 0 0",
                    };
                    let width = text.chars().count() as f64 * size * 0.5;
                    let _ = writeln!(
                        c,
                        "BT /F1 {} Tf {gray} rg {} {} Td {} Tj ET",
                        f(size),
                        f(tx(at[0]) - width / 2.0),
                        f(ty(at[1]) - size * 0.35),
                        pdf_str(text)
                    );
                }
            }
        }
    }
    let _ = writeln!(c, "Q");
    // Schriftfeld unten rechts: 120 × (6 × Zeilen) mm
    let (bw, row) = (120.0, 6.0);
    let bh = row * title.len() as f64;
    let (bx, by) = (pw - margin - bw, margin);
    let _ = writeln!(
        c,
        "0.3 w [] 0 d 1 1 1 rg 0 0 0 RG {} {} {} {} re B",
        f(bx * PT),
        f(by * PT),
        f(bw * PT),
        f(bh * PT)
    );
    for (i, (k, v)) in title.iter().enumerate() {
        let y = by + bh - (i as f64 + 1.0) * row;
        if i > 0 {
            let _ = writeln!(
                c,
                "{} {} m {} {} l S",
                f(bx * PT),
                f((y + row) * PT),
                f((bx + bw) * PT),
                f((y + row) * PT)
            );
        }
        let _ = writeln!(
            c,
            "BT /F1 {} Tf 0 0 0 rg {} {} Td {} Tj ET",
            f(2.2 * PT),
            f((bx + 2.0) * PT),
            f((y + 2.0) * PT),
            pdf_str(k)
        );
        let _ = writeln!(
            c,
            "BT /F1 {} Tf 0 0 0 rg {} {} Td {} Tj ET",
            f(3.0 * PT),
            f((bx + 32.0) * PT),
            f((y + 1.8) * PT),
            pdf_str(v)
        );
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
            },
        )?;
        let den = scale.denominator();
        let (w, h) = (dr.hi[0] - dr.lo[0], dr.hi[1] - dr.lo[1]);
        let paper = match inp.paper {
            Some(p) => {
                let (pw, ph) = p.size();
                if w / den + 20.0 > pw || h / den + 20.0 + 0.0 > ph {
                    return Err(CommandError::validation(
                        "/paper",
                        &format!("Plan ({} × {} mm im Massstab) passt nicht auf {p:?} quer", (w / den).round(), (h / den).round()),
                    )
                    .hint(paper_for(w, h, den).map_or("Kleineren Massstab in der Ansicht wählen".to_string(), |n| format!("Mindestens {n} wählen"))));
                }
                p
            }
            None => paper_for(w, h, den).and_then(Paper::from_name).ok_or_else(|| {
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
        let title = vec![
            ("Projekt".to_string(), prep.project_id.clone()),
            ("Plan".to_string(), format!("{sid} {vname}")),
            ("Art".to_string(), format!("{kind}, Geschoss {}", dr.level)),
            ("Massstab".to_string(), format!("1:{den}")),
            (
                "Stand".to_string(),
                format!("Modell {}", &st.state_hash().to_hex()[..12]),
            ),
        ];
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
