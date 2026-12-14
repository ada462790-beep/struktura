//! Kommandozeile `struktura`. Paket 8: `replay`. Ab Paket 9: serve, mcp, --approver-policy.

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Aufruf:
  struktura --version
  struktura replay <datei.stk>   Op-Log ab Stand 0 neu abspielen und mit dem Arbeitsstand vergleichen";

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
