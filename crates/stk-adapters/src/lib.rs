//! MCP-, RPC- und Tauri-Adapter (nur Uebersetzung, keine Fachlogik).
//!
//! Paket 10: MCP-Server (Feature `mcp`). RPC und Tauri folgen mit der UI.

#[cfg(feature = "mcp")]
pub mod mcp;

pub mod fixture;

/// Angaben für `library from-ifc` (Paket 73).
pub use stk_ifc::catalog::Options as IfcCatalogOptions;
pub use stk_library::vdi3805::Options as Vdi3805Options;

/// Systemuhr: nur in Adaptern; der Kern bekommt die Uhr injiziert (Determinismus).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl stk_foundation::id::Clock for SystemClock {
    fn now_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Startwert für IDs aus Uhr und Prozess-ID.
pub fn seed() -> u64 {
    use stk_foundation::id::Clock;
    SystemClock.now_ms() ^ u64::from(std::process::id()).rotate_left(32)
}

/// Hängt die Hilfsprozesse an eine Sitzung (A14): den IFC-Worker (`ifc.inspect`, später
/// `ifc.import`). Er startet erst beim ersten Aufruf; Konfiguration über `STK_IFCD_*`.
pub fn attach_workers<C: stk_foundation::id::Clock + Clone>(session: &mut stk_core::Session<C>) {
    session
        .services
        .extensions
        .insert(stk_ifc::EXTENSION.into(), stk_ifc::extension_from_env());
    session
        .planners
        .insert("ifc.import".into(), stk_ifc::import_planner());
    for (name, r) in stk_place::readers() {
        session.readers.insert(name.into(), r);
    }
    session
        .planners
        .insert("library.import".into(), stk_library::import_planner());
    for (name, p) in stk_place::planners() {
        session.planners.insert(name.into(), p);
    }
    session.services.library = stk_library::store::default_path();
}

/// `struktura library import`: Kataloge (Format v0) in die Bürobibliothek. Pflegearbeit ausserhalb
/// eines Projekts (A25); in der Sitzung macht dasselbe der Befehl `library.import` (Stufe verwalten).
pub fn library_import(
    library: Option<&std::path::Path>,
    files: &[&std::path::Path],
) -> Result<String, String> {
    let path = library
        .map(std::path::Path::to_path_buf)
        .or_else(stk_library::store::default_path)
        .ok_or("Kein Ort für die Bürobibliothek (STK_LIBRARY setzen)")?;
    let mut lib = stk_library::Library::create_or_open(&path).map_err(|e| e.to_string())?;
    let mut out = format!("Bürobibliothek {}\n", path.display());
    for f in files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let doc: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        let r = lib
            .import_partial(&doc, Some(f))
            .map_err(|e| format!("{}: {e}", f.display()))?;
        out.push_str(&format!(
            "{}: {} Typen ({} Artikel) importiert, {} Typen ({} Artikel) abgewiesen, b3:{}\n",
            r.catalog,
            r.imported.len(),
            r.articles,
            r.rejected.len(),
            r.articles_rejected,
            &r.hash[..12]
        ));
        for x in &r.rejected {
            out.push_str(&format!(
                "  abgewiesen {} ({}):\n",
                x.key.as_deref().unwrap_or("?"),
                x.index
            ));
            for g in &x.reasons {
                out.push_str(&format!("    {}: {}\n", g.pointer, g.message));
            }
        }
    }
    Ok(out)
}

/// `struktura library from-ifc`: Herstellerbauteil-IFCs (z. B. MEPcontent) in einen Katalog im
/// Format v0 umwandeln (Paket 73). Schreibt nur die Katalogdatei; übernommen wird sie wie jeder
/// Katalog mit `library import` bzw. `library.import`. Gibt den Bericht zurück.
pub fn library_from_ifc(
    out: &std::path::Path,
    opt: &stk_ifc::catalog::Options,
    files: &[&std::path::Path],
) -> Result<String, String> {
    if files.is_empty() {
        return Err("keine IFC-Datei angegeben".into());
    }
    let c = stk_ifc::catalog_from_ifc(files, opt)?;
    let known = std::collections::BTreeSet::new();
    let lint = stk_library::format::lint(&c.catalog, Some(out), &known);
    if !lint.is_empty() {
        let mut bad = String::from("Umgewandelter Katalog verletzt Format v0:\n");
        for x in lint {
            bad.push_str(&format!("  {}: {}\n", x.pointer, x.message));
        }
        return Err(bad);
    }
    let text = serde_json::to_string_pretty(&c.catalog).map_err(|e| e.to_string())?;
    std::fs::write(out, text + "\n").map_err(|e| format!("{}: {e}", out.display()))?;
    let mut msg = format!(
        "{}: {} Typen geschrieben, {} Dateien nicht übernommen\n",
        out.display(),
        c.types,
        c.skipped
    );
    for r in &c.report {
        msg.push_str(&format!("  {r}\n"));
    }
    Ok(msg)
}

/// `struktura library from-vdi3805`: VDI-3805-Datei (z. B. TROX Blatt 16/35) → Katalog v0.
pub fn library_from_vdi3805(
    out: &std::path::Path,
    opt: &stk_library::vdi3805::Options,
    file: &std::path::Path,
) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let c = stk_library::vdi3805::to_catalog(&stk_library::vdi3805::decode(&bytes), opt);
    if c.types == 0 {
        return Err(format!(
            "{}: keine Produkte übernommen\n  {}\n",
            file.display(),
            c.report.join("\n  ")
        ));
    }
    let known = std::collections::BTreeSet::new();
    let lint = stk_library::format::lint(&c.catalog, Some(out), &known);
    if !lint.is_empty() {
        let mut bad = String::from("Umgewandelter Katalog verletzt Format v0:\n");
        for x in lint {
            bad.push_str(&format!("  {}: {}\n", x.pointer, x.message));
        }
        return Err(bad);
    }
    let text = serde_json::to_string_pretty(&c.catalog).map_err(|e| e.to_string())?;
    std::fs::write(out, text + "\n").map_err(|e| format!("{}: {e}", out.display()))?;
    let mut msg = format!(
        "{}: {} Typen geschrieben, {} Produkte nicht übernommen\n",
        out.display(),
        c.types,
        c.skipped
    );
    for r in &c.report {
        msg.push_str(&format!("  {r}\n"));
    }
    Ok(msg)
}

/// `struktura library lint`: Schema-Lint ohne Import (Format v0).
pub fn library_lint(files: &[&std::path::Path]) -> Result<String, String> {
    let mut docs = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let doc: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        docs.push((*f, doc));
    }
    let known: std::collections::BTreeSet<String> = docs
        .iter()
        .flat_map(|(_, d)| d["types"].as_array().cloned().unwrap_or_default())
        .filter_map(|t| t["key"].as_str().map(str::to_string))
        .collect();
    let mut bad = String::new();
    for (f, d) in &docs {
        for x in stk_library::format::lint(d, Some(f), &known) {
            bad.push_str(&format!("{}: {}: {}\n", f.display(), x.pointer, x.message));
        }
    }
    if bad.is_empty() {
        Ok(format!("ok: {} Datei(en)\n", docs.len()))
    } else {
        Err(bad)
    }
}
