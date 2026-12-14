//! `cargo xtask regen [--check]`: liest `register/commands.toml` und `register/errors.toml` (A28),
//! prüft Regeln und erzeugt `generated/` (Markdown-Tabellen von C, `register.json`).
//! `--check` vergleicht zusätzlich jede Befehlszeile mit `docs/konzept/C-befehlsregister.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const LEVELS: &[&str] = &["lesen", "vorschlagen", "uebernehmen", "verwalten"];
pub const MILESTONES: &[&str] = &["I1", "I2", "I3", "I4"];
pub const PROFILE_LIMIT: usize = 60;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Command {
    pub name: String,
    pub purpose: String,
    pub level: String,
    pub side_effect: String,
    pub job: bool,
    pub milestone: String,
    pub profiles: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CommandsFile {
    command: Vec<Command>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ErrorCode {
    pub code: String,
    pub meaning: String,
    pub retryable: String,
    pub hint: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WarningCode {
    pub code: String,
    pub meaning: String,
    pub source: String,
}

#[derive(Debug, Deserialize)]
pub struct ErrorsFile {
    pub error: Vec<ErrorCode>,
    #[serde(default)]
    pub warning: Vec<WarningCode>,
}

pub fn load_commands(root: &Path) -> Result<Vec<Command>, String> {
    let p = root.join("register/commands.toml");
    let s = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let f: CommandsFile = toml::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(f.command)
}

fn load_errors(root: &Path) -> Result<ErrorsFile, String> {
    let p = root.join("register/errors.toml");
    let s = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    toml::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}

fn ms_index(m: &str) -> usize {
    MILESTONES
        .iter()
        .position(|x| *x == m)
        .unwrap_or(usize::MAX)
}

fn valid_name(n: &str) -> bool {
    let parts: Vec<&str> = n.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        })
}

/// Regeln aus C §1 und §5. Liefert Fehlerliste (leer = ok).
pub fn lint(cmds: &[Command], errs: &ErrorsFile) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut mcp = BTreeSet::new();
    for c in cmds {
        if !seen.insert(&c.name) {
            out.push(format!("{}: doppelt", c.name));
        }
        if !mcp.insert(c.name.replace('.', "_")) {
            out.push(format!("{}: MCP-Name kollidiert", c.name));
        }
        if !valid_name(&c.name) {
            out.push(format!("{}: Name verletzt C §1.1", c.name));
        }
        if !LEVELS.contains(&c.level.as_str()) {
            out.push(format!("{}: Stufe «{}» unbekannt", c.name, c.level));
        }
        if !MILESTONES.contains(&c.milestone.as_str()) {
            out.push(format!(
                "{}: Meilenstein «{}» unbekannt",
                c.name, c.milestone
            ));
        }
        if c.purpose.trim().is_empty() {
            out.push(format!("{}: Zweck fehlt", c.name));
        }
    }
    for (p, sizes) in profile_sizes(cmds) {
        if let Some(n) = sizes.last()
            && *n > PROFILE_LIMIT
        {
            out.push(format!("Profil {p}: {n} Tools > {PROFILE_LIMIT} (K02)"));
        }
    }
    let mut codes = BTreeSet::new();
    for e in &errs.error {
        if !e.code.starts_with("E_") || !codes.insert(&e.code) {
            out.push(format!("Fehlercode {}: ungültig oder doppelt", e.code));
        }
    }
    for w in &errs.warning {
        if !w.code.starts_with("W_") || !codes.insert(&w.code) {
            out.push(format!("Warnungscode {}: ungültig oder doppelt", w.code));
        }
    }
    out
}

/// Grösse je Profil inkl. `core`, kumuliert bis I1..I4.
pub fn profile_sizes(cmds: &[Command]) -> BTreeMap<String, Vec<usize>> {
    let profiles: BTreeSet<&str> = cmds
        .iter()
        .flat_map(|c| c.profiles.iter().map(String::as_str))
        .collect();
    let mut out = BTreeMap::new();
    for p in profiles {
        let sizes = (0..MILESTONES.len())
            .map(|m| {
                cmds.iter()
                    .filter(|c| ms_index(&c.milestone) <= m)
                    .filter(|c| c.profiles.iter().any(|x| x == p || x == "core"))
                    .count()
            })
            .collect();
        out.insert(p.to_string(), sizes);
    }
    out
}

fn md_escape(s: &str) -> String {
    s.replace('|', "\\|")
}

pub fn render_markdown(cmds: &[Command], errs: &ErrorsFile) -> String {
    let mut by_domain: BTreeMap<&str, Vec<&Command>> = BTreeMap::new();
    for c in cmds {
        by_domain
            .entry(c.name.split('.').next().unwrap_or(""))
            .or_default()
            .push(c);
    }
    let mut s = String::from(
        "<!-- Erzeugt von `cargo xtask regen` aus register/*.toml. Nicht von Hand ändern. -->\n\n# Befehlstabellen\n\n",
    );
    s += &format!("{} Befehle in {} Domänen.\n\n", cmds.len(), by_domain.len());
    for (d, list) in &by_domain {
        s += &format!(
            "## `{d}`\n\n| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |\n|---|---|---|---|---|---|---|\n"
        );
        for c in list {
            let prof = if c.profiles.is_empty() {
                "–".to_string()
            } else {
                c.profiles.join(", ")
            };
            s += &format!(
                "| `{}` | {} | {} | {} | {} | {} | {} |\n",
                c.name,
                md_escape(&c.purpose),
                c.level,
                c.side_effect,
                if c.job { "ja" } else { "nein" },
                c.milestone,
                prof
            );
        }
        s.push('\n');
    }
    s += "# Tool-Profile (inkl. `core`)\n\n| Profil | bis I1 | bis I2 | bis I3 | bis I4 |\n|---|---|---|---|---|\n";
    for (p, v) in profile_sizes(cmds) {
        s += &format!("| `{p}` | {} | {} | {} | {} |\n", v[0], v[1], v[2], v[3]);
    }
    s += "\n# Fehlercodes\n\n| Code | Bedeutung | retryable | hint |\n|---|---|---|---|\n";
    for e in &errs.error {
        s += &format!(
            "| `{}` | {} | {} | {} |\n",
            e.code,
            md_escape(&e.meaning),
            e.retryable,
            md_escape(&e.hint)
        );
    }
    s += "\n# Warnungscodes\n\n| Code | Bedeutung | Quelle |\n|---|---|---|\n";
    for w in &errs.warning {
        s += &format!(
            "| `{}` | {} | {} |\n",
            w.code,
            md_escape(&w.meaning),
            w.source
        );
    }
    s
}

/// Zeilen der Befehlstabellen aus C §3 (Name → Zellen), für den Vergleich.
fn c_rows(c_md: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let mut in3 = false;
    for line in c_md.lines() {
        if line.starts_with("## ") {
            in3 = line.starts_with("## 3 ");
        }
        if !in3 || !line.starts_with("| `") {
            continue;
        }
        let cells: Vec<String> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|x| x.trim().to_string())
            .collect();
        if cells.len() == 7 {
            let name = cells[0].trim_matches('`').to_string();
            if valid_name(&name) {
                out.insert(name, cells);
            }
        }
    }
    out
}

pub fn run(root: &Path, check: bool) -> Result<(), String> {
    let cmds = load_commands(root)?;
    let errs = load_errors(root)?;
    let problems = lint(&cmds, &errs);
    let md = render_markdown(&cmds, &errs);
    let json = serde_json::json!({
        "commands": cmds,
        "errors": errs.error,
        "warnings": errs.warning,
        "profiles": profile_sizes(&cmds),
    });
    let gen_dir = root.join("generated");
    fs::create_dir_all(&gen_dir).map_err(|e| e.to_string())?;
    let md_path = gen_dir.join("befehlstabellen.md");
    let json_path = gen_dir.join("register.json");
    let json_s = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())? + "\n";
    let mut mismatches = Vec::new();
    if check {
        // Generierte Dateien müssen aktuell sein.
        if fs::read_to_string(&md_path).ok().as_deref() != Some(md.as_str())
            || fs::read_to_string(&json_path).ok().as_deref() != Some(json_s.as_str())
        {
            mismatches.push("generated/ ist veraltet: `cargo xtask regen` ausführen".to_string());
        }
        let c_md = fs::read_to_string(root.join("docs/konzept/C-befehlsregister.md"))
            .map_err(|e| e.to_string())?;
        let rows = c_rows(&c_md);
        let reg: BTreeMap<&str, &Command> = cmds.iter().map(|c| (c.name.as_str(), c)).collect();
        for (name, cells) in &rows {
            match reg.get(name.as_str()) {
                None => mismatches.push(format!("{name}: in C, fehlt in commands.toml")),
                Some(c) => {
                    let prof = if c.profiles.is_empty() {
                        "–".to_string()
                    } else {
                        c.profiles.join(", ")
                    };
                    let mine = [
                        c.purpose.clone(),
                        c.level.clone(),
                        c.side_effect.clone(),
                        (if c.job { "ja" } else { "nein" }).to_string(),
                        c.milestone.clone(),
                        prof,
                    ];
                    if mine.iter().zip(cells.iter().skip(1)).any(|(a, b)| a != b) {
                        mismatches.push(format!("{name}: weicht von C ab"));
                    }
                }
            }
        }
        for c in &cmds {
            if !rows.contains_key(&c.name) {
                mismatches.push(format!("{}: in commands.toml, fehlt in C", c.name));
            }
        }
    } else {
        fs::write(&md_path, &md).map_err(|e| e.to_string())?;
        fs::write(&json_path, &json_s).map_err(|e| e.to_string())?;
        // catalog.json braucht die implementierten Befehle (Schemas): über die CLI erzeugen.
        // Die Prüfung auf Aktualität macht der Test `stk-catalog::catalog_json_is_valid_and_current`.
        let status = std::process::Command::new(env!("CARGO"))
            .current_dir(root)
            .args([
                "run",
                "--quiet",
                "--package",
                "struktura-cli",
                "--",
                "catalog",
                "export",
                "generated/catalog.json",
            ])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            mismatches.push("generated/catalog.json konnte nicht erzeugt werden".to_string());
        }
    }
    for p in problems.iter().chain(mismatches.iter()) {
        eprintln!("regen: {p}");
    }
    let sizes = profile_sizes(&cmds);
    eprintln!(
        "regen: {} Befehle, {} Fehler-, {} Warnungscodes, {} Profile ({})",
        cmds.len(),
        errs.error.len(),
        errs.warning.len(),
        sizes.len(),
        sizes
            .iter()
            .map(|(p, v)| format!("{p} {}", v[3]))
            .collect::<Vec<_>>()
            .join(", ")
    );
    if problems.is_empty() && mismatches.is_empty() {
        Ok(())
    } else {
        Err(format!("{} Befunde", problems.len() + mismatches.len()))
    }
}
