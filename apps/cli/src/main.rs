//! Kommandozeile `struktura`. Paket 8: `replay`. Ab Paket 9: serve, mcp, --approver-policy.

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Aufruf:
  struktura --version
  struktura replay <datei.stk>   Op-Log ab Stand 0 neu abspielen und mit dem Arbeitsstand vergleichen
  struktura catalog search <text> [--profile <p>]   Befehle suchen (wie catalog_search)
  struktura catalog describe <befehl>               Befehl beschreiben (wie catalog_describe)
  struktura catalog export <datei>                  catalog.json schreiben";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] | ["--version"] => {
            println!("struktura {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["replay", file] => replay(Path::new(file)),
        ["catalog", "search", text] => {
            catalog("catalog.search", serde_json::json!({"query": text}), "core")
        }
        ["catalog", "search", text, "--profile", p] => {
            catalog("catalog.search", serde_json::json!({"query": text}), p)
        }
        ["catalog", "describe", name] => catalog(
            "catalog.describe",
            serde_json::json!({"command": name}),
            "core",
        ),
        ["catalog", "export", file] => export(Path::new(file)),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn replay(path: &Path) -> ExitCode {
    match stk_core::replay(path) {
        Ok(r) => {
            println!("Stände:        {}", r.revisions);
            println!("Replay:        {}", r.replayed);
            println!("Arbeitsstand:  {}", r.stored);
            if r.identical() {
                println!("bitgleich (Ebene 1)");
                ExitCode::SUCCESS
            } else {
                eprintln!("ABWEICHUNG: Replay und Arbeitsstand unterscheiden sich");
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("{}: {e}", e.code());
            ExitCode::from(1)
        }
    }
}

/// Ruft einen Katalogbefehl über denselben Weg wie MCP auf und gibt die Hülle aus.
fn catalog(name: &str, input: serde_json::Value, profile: &str) -> ExitCode {
    let Some(entry) = stk_catalog::Catalog::get(name) else {
        eprintln!("E_INTERNAL: {name} nicht registriert");
        return ExitCode::from(1);
    };
    let mut ctx = stk_catalog::Context::empty();
    ctx.profile = profile.to_string();
    let (env, code) = match stk_catalog::run(entry, &ctx, input) {
        Ok(env) => (env, ExitCode::SUCCESS),
        Err(env) => (env, ExitCode::from(1)),
    };
    println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    code
}

fn export(path: &Path) -> ExitCode {
    let text =
        serde_json::to_string_pretty(&stk_catalog::Catalog::export()).unwrap_or_default() + "\n";
    match std::fs::write(path, text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("E_EXPORT_FAILED: {e}");
            ExitCode::from(1)
        }
    }
}
