//! Fixture-Generator (Paket 19): eine Befehlsfolge (`*.cmds.jsonl`) wird in einer frischen
//! Projektdatei über die Sitzung abgespielt, mit festem Takt und Seed. Ergebnis ist der
//! Zustands-Hash (B-4.9), den `cargo xtask golden` mit `fixtures/golden/<name>.hash` vergleicht.
//!
//! Zeilenformat (eine JSON-Zeile je Schritt, `#` am Zeilenanfang = Kommentar):
//! - `{"call": "<befehl>", "input": {…}}` – Befehl über `Session::call`, wie MCP und CLI;
//!   optional `"expect_error": "<CODE>"`, sonst bricht ein Fehler die Erzeugung ab.
//! - `{"library_import": ["<pfad>", …]}` – Kataloge (Format v0) in die Fixture-Bibliothek
//!   neben der Projektdatei; Pfade relativ zur `.cmds.jsonl`.
//!
//! Der Adapter übersetzt nur (A01): alle Modelländerungen laufen über Befehle.

use std::path::{Path, PathBuf};

use serde_json::Value;
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;

/// Fester Takt: 2027-01-01T00:00:00Z, je Aufruf +1 s.
pub const CLOCK_START_MS: u64 = 1_798_761_600_000;
/// Fester Seed für die ID-Erzeugung.
pub const SEED: u64 = 19;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureResult {
    /// Name ohne `.cmds.jsonl`.
    pub name: String,
    pub steps: usize,
    /// Zustands-Hash des Modells nach dem letzten Schritt.
    pub state: String,
    /// Inhalts-Hashes der importierten Kataloge, `<schlüssel> b3:<hex>`, sortiert.
    pub catalogs: Vec<String>,
}

impl FixtureResult {
    /// Inhalt der Golden-Datei: eine Zeile je Wert, stabil sortiert.
    pub fn golden(&self) -> String {
        let mut s = format!("state {}\n", self.state);
        for c in &self.catalogs {
            s.push_str(&format!("catalog {c}\n"));
        }
        s
    }
}

pub fn fixture_name(cmds: &Path) -> String {
    cmds.file_name()
        .and_then(|f| f.to_str())
        .map(|f| f.trim_end_matches(".cmds.jsonl").to_string())
        .unwrap_or_default()
}

/// Spielt `cmds` in die neue Projektdatei `out` (darf nicht existieren) ab.
pub fn generate(cmds: &Path, out: &Path) -> Result<FixtureResult, String> {
    let text = std::fs::read_to_string(cmds).map_err(|e| format!("{}: {e}", cmds.display()))?;
    let base = cmds.parent().unwrap_or(Path::new("."));
    if out.exists() {
        return Err(format!("{} existiert schon", out.display()));
    }
    let clock = SteppingClock::new(CLOCK_START_MS, 1000);
    let mut session = Session::create(out, "PR-0001", clock, SEED, Principal::human("fixture"))
        .map_err(|e| format!("{}: {e}", e.code()))?;
    let library: PathBuf = out.with_extension("stklib");
    session.services.library = Some(library.clone());
    // Dateien der Fixture (z. B. Referenz-IFC) liegen neben der Befehlsfolge, nicht im Projektordner.
    let base_abs = base
        .canonicalize()
        .map_err(|e| format!("{}: {e}", base.display()))?;
    session.services.read_dirs.insert(0, base_abs);
    session
        .services
        .extensions
        .insert(stk_ifc::EXTENSION.into(), stk_ifc::extension_from_env());
    session
        .planners
        .insert("ifc.import".into(), stk_ifc::import_planner());
    session
        .readers
        .insert("model.snap_points".into(), stk_place::snap_reader());
    for (name, p) in stk_place::planners() {
        session.planners.insert(name.into(), p);
    }
    let mut catalogs = Vec::new();
    let mut steps = 0;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = format!("{}:{}", cmds.display(), i + 1);
        let step: Value = serde_json::from_str(line).map_err(|e| format!("{at}: {e}"))?;
        steps += 1;
        if let Some(files) = step.get("library_import") {
            let files = files
                .as_array()
                .ok_or_else(|| format!("{at}: library_import erwartet eine Liste"))?;
            let mut lib =
                stk_library::Library::create_or_open(&library).map_err(|e| format!("{at}: {e}"))?;
            for f in files {
                let p = base.join(f.as_str().ok_or_else(|| format!("{at}: Pfad"))?);
                let doc: Value = std::fs::read_to_string(&p)
                    .map_err(|e| e.to_string())
                    .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
                    .map_err(|e| format!("{at}: {}: {e}", p.display()))?;
                let (key, _, hash) = lib.import(&doc, None).map_err(|e| format!("{at}: {e}"))?;
                catalogs.push(format!("{key} b3:{hash}"));
            }
            continue;
        }
        let cmd = step["call"]
            .as_str()
            .ok_or_else(|| format!("{at}: weder «call» noch «library_import»"))?;
        let input = step
            .get("input")
            .cloned()
            .unwrap_or(Value::Object(Default::default()));
        let expect = step["expect_error"].as_str();
        let mut result = session.call(cmd, input);
        // Job-Muster (C §1.7): auf das Ergebnis warten.
        while let Ok(env) = &result
            && env["status"] == serde_json::json!("running")
        {
            let id = env["job_id"].clone();
            let _ = session.call(
                "job.status",
                serde_json::json!({"job_id": id, "wait_s": 30}),
            );
            result = match session.call("job.result", serde_json::json!({"job_id": id})) {
                Err(e) if e["error"]["code"] == serde_json::json!("E_JOB_RUNNING") => {
                    Ok(serde_json::json!({"status": "running", "job_id": id}))
                }
                other => other,
            };
        }
        match (result, expect) {
            (Ok(_), None) => {}
            (Err(e), Some(code)) if e["error"]["code"] == code => {}
            (Ok(_), Some(code)) => {
                return Err(format!("{at}: {cmd}: {code} erwartet, ok erhalten"));
            }
            (Err(e), _) => {
                return Err(format!(
                    "{at}: {cmd}: {} {}",
                    e["error"]["code"].as_str().unwrap_or("?"),
                    e["error"]["message"].as_str().unwrap_or("")
                ));
            }
        }
    }
    catalogs.sort();
    let state = session.state_hash().to_string();
    drop(session);
    // Ebene 1 (B-12.7): das Op-Log ergibt beim Neuabspielen denselben Zustand.
    let replay = stk_core::replay(out).map_err(|e| format!("Replay: {}: {e}", e.code()))?;
    if !replay.identical() || replay.stored.to_string() != state {
        return Err(format!(
            "Replay weicht ab: {} gegen {}",
            replay.replayed, replay.stored
        ));
    }
    Ok(FixtureResult {
        name: fixture_name(cmds),
        steps,
        state,
        catalogs,
    })
}
