//! `cargo xtask <befehl>` – Entwicklerwerkzeuge (D-2, D-6).
//!
//! - `check-fast`: fmt, clippy, Tests (Hook vor jedem Commit).
//! - `layercheck`: erlaubte Abhängigkeitsrichtung der Crates (D-2) über `cargo metadata`.

use std::collections::BTreeMap;
use std::process::{Command, ExitCode};

/// Erlaubte interne Abhängigkeiten je Crate (D-2). Alles andere ist ein Fehler.
const LAYERS: &[(&str, &[&str])] = &[
    ("stk-foundation", &[]),
    ("stk-catalog-macros", &[]),
    ("stk-model", &["stk-foundation"]),
    ("stk-store", &["stk-foundation", "stk-model"]),
    (
        "stk-catalog",
        &["stk-foundation", "stk-model", "stk-catalog-macros"],
    ),
    (
        "stk-core",
        &["stk-foundation", "stk-model", "stk-store", "stk-catalog"],
    ),
    ("stk-geom", &["stk-foundation", "stk-model", "stk-core"]),
    ("stk-library", &["stk-foundation", "stk-model", "stk-core"]),
    (
        "stk-place",
        &[
            "stk-foundation",
            "stk-model",
            "stk-core",
            "stk-geom",
            "stk-library",
        ],
    ),
    (
        "stk-ifc",
        &["stk-foundation", "stk-model", "stk-core", "stk-geom"],
    ),
    ("stk-calc", &["stk-foundation", "stk-model", "stk-core"]),
    (
        "stk-adapters",
        &[
            "stk-foundation",
            "stk-model",
            "stk-store",
            "stk-core",
            "stk-catalog",
            "stk-geom",
            "stk-library",
            "stk-place",
            "stk-ifc",
            "stk-calc",
        ],
    ),
    (
        "struktura-cli",
        &["stk-adapters", "stk-foundation", "stk-core", "stk-catalog"],
    ),
    ("xtask", &[]),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-fast") => check_fast(),
        Some("layercheck") => layercheck(),
        _ => {
            eprintln!("Verwendung: cargo xtask <check-fast|layercheck>");
            ExitCode::from(2)
        }
    }
}

fn run(cmd: &str, args: &[&str]) -> bool {
    eprintln!("» {cmd} {}", args.join(" "));
    Command::new(cmd)
        .args(args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn check_fast() -> ExitCode {
    let ok = run("cargo", &["fmt", "--all", "--check"])
        && run(
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        )
        && run("cargo", &["test", "--workspace", "--quiet"])
        && layercheck() == ExitCode::SUCCESS;
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn layercheck() -> ExitCode {
    let out = match Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
    {
        Ok(o) if o.status.success() => o.stdout,
        _ => {
            eprintln!("cargo metadata fehlgeschlagen");
            return ExitCode::FAILURE;
        }
    };
    let meta: serde_json::Value = match serde_json::from_slice(&out) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("cargo metadata nicht lesbar: {e}");
            return ExitCode::FAILURE;
        }
    };
    let allowed: BTreeMap<&str, &[&str]> = LAYERS.iter().copied().collect();
    let members: Vec<&str> = meta["packages"]
        .as_array()
        .map(|a| a.iter().filter_map(|p| p["name"].as_str()).collect())
        .unwrap_or_default();
    let mut errors = Vec::new();
    for p in meta["packages"].as_array().into_iter().flatten() {
        let name = p["name"].as_str().unwrap_or("?");
        let Some(ok) = allowed.get(name) else {
            errors.push(format!(
                "{name}: nicht in der Layer-Tabelle (xtask/src/main.rs, D-2)"
            ));
            continue;
        };
        for d in p["dependencies"].as_array().into_iter().flatten() {
            let dep = d["name"].as_str().unwrap_or("?");
            let dev = d["kind"].as_str() == Some("dev");
            if members.contains(&dep) && !dev && !ok.contains(&dep) {
                errors.push(format!("{name} → {dep}: verbotene Abhängigkeit (D-2)"));
            }
        }
    }
    if errors.is_empty() {
        eprintln!("layercheck: ok ({} Crates)", members.len());
        ExitCode::SUCCESS
    } else {
        for e in &errors {
            eprintln!("layercheck: {e}");
        }
        ExitCode::FAILURE
    }
}
