//! Kommandozeile `struktura`. Paket 8: `replay`. Ab Paket 9: serve, mcp, --approver-policy.

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Aufruf:
  struktura --version
  struktura replay <datei.stk>   Op-Log ab Stand 0 neu abspielen und mit dem Arbeitsstand vergleichen
  struktura catalog search <text> [--profile <p>]   Befehle suchen (wie catalog_search)
  struktura catalog describe <befehl>               Befehl beschreiben (wie catalog_describe)
  struktura catalog export <datei>                  catalog.json schreiben
  struktura new <datei.stk>                         neue Projektdatei
  struktura call <datei.stk> <befehl> '<json>' [--as human:<id> | agent:<id>:<stufe>] [--approver-policy <datei>]
                                                    Befehl über die Sitzung ausführen (gleicher Weg wie MCP)";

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
        ["new", file] => new_project(Path::new(file)),
        ["call", file, cmd, json, rest @ ..] => call(Path::new(file), cmd, json, rest),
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

/// Systemuhr: nur hier im Adapter; der Kern bekommt sie injiziert.
#[derive(Debug, Clone, Copy)]
struct SystemClock;

impl stk_foundation::id::Clock for SystemClock {
    fn now_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

fn seed() -> u64 {
    use stk_foundation::id::Clock;
    SystemClock.now_ms() ^ u64::from(std::process::id()).rotate_left(32)
}

fn new_project(path: &Path) -> ExitCode {
    match stk_core::Actor::create(
        path,
        "PR-0001",
        concat!("struktura ", env!("CARGO_PKG_VERSION")),
    ) {
        Ok(_) => {
            println!("angelegt: {}", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", e.code());
            ExitCode::from(1)
        }
    }
}

fn call(path: &Path, cmd: &str, json: &str, rest: &[&str]) -> ExitCode {
    let input: serde_json::Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("E_VALIDATION: Eingabe ist kein JSON: {e}");
            return ExitCode::from(2);
        }
    };
    let mut principal = stk_core::Principal::human("cli");
    let mut approver = None;
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        match (*flag, it.next()) {
            ("--as", Some(who)) => {
                let parts: Vec<&str> = who.split(':').collect();
                principal = match parts.as_slice() {
                    ["human", id] => stk_core::Principal::human(id),
                    ["agent", id, level] => stk_core::Principal::agent(id, level),
                    _ => {
                        eprintln!("--as human:<id> oder agent:<id>:<stufe>");
                        return ExitCode::from(2);
                    }
                }
            }
            ("--approver-policy", Some(f)) => {
                let text = match std::fs::read_to_string(f) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("Policy: {e}");
                        return ExitCode::from(2);
                    }
                };
                match stk_core::approver::ApproverPolicy::load(
                    &text,
                    stk_core::approver::Trust::current(),
                ) {
                    Ok(p) => approver = Some(p),
                    Err(e) => {
                        eprintln!("E_PERMISSION: {e}");
                        return ExitCode::from(1);
                    }
                }
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let actor = match stk_core::Actor::open(path) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{}: {e}", e.code());
            return ExitCode::from(1);
        }
    };
    let mut session = stk_core::Session::new(actor, SystemClock, seed(), principal, approver);
    let (env, code) = match session.call(cmd, input) {
        Ok(env) => (env, ExitCode::SUCCESS),
        Err(env) => (env, ExitCode::from(1)),
    };
    println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    code
}
