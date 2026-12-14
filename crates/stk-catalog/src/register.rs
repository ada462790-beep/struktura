//! Das Befehlsregister (A28), zur Übersetzungszeit eingebettet. Massgebend ist die Datei
//! `register/commands.toml`; der Katalog liest sie nur.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegisterEntry {
    pub name: String,
    pub purpose: String,
    pub level: String,
    pub side_effect: String,
    pub job: bool,
    pub milestone: String,
    pub profiles: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    command: Vec<RegisterEntry>,
}

const RAW: &str = include_str!("../../../register/commands.toml");

/// Alle Registereinträge, nach Name sortiert.
pub fn entries() -> &'static [RegisterEntry] {
    static E: OnceLock<Vec<RegisterEntry>> = OnceLock::new();
    E.get_or_init(|| {
        // Das Register wird in CI von `cargo xtask regen --check` geprüft; unlesbar heisst leer.
        let mut v = toml::from_str::<File>(RAW)
            .map(|f| f.command)
            .unwrap_or_default();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    })
}

pub fn find(name: &str) -> Option<&'static RegisterEntry> {
    entries().iter().find(|e| e.name == name)
}

/// MCP-Toolname nach C §1.2: `.` → `_`.
pub fn mcp_name(name: &str) -> String {
    name.replace('.', "_")
}

/// Befehlsname aus MCP-Toolname (eindeutig, das Register prüft Kollisionen).
pub fn from_mcp_name(tool: &str) -> Option<&'static RegisterEntry> {
    entries().iter().find(|e| mcp_name(&e.name) == tool)
}

/// Ist der Befehl im Profil als eigenes Tool gelistet? Jedes Fachprofil enthält `core` (K02).
pub fn in_profile(e: &RegisterEntry, profile: &str) -> bool {
    e.profiles.iter().any(|p| p == profile || p == "core")
}
