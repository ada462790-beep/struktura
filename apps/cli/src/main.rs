//! Kommandozeile `struktura`. Paket 8: `replay`. Ab Paket 9: serve, mcp, --approver-policy.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "Aufruf:
  struktura --version
  struktura replay <datei.stk>   Op-Log ab Stand 0 neu abspielen und mit dem Arbeitsstand vergleichen
  struktura catalog search <text> [--profile <p>]   Befehle suchen (wie catalog_search)
  struktura catalog describe <befehl>               Befehl beschreiben (wie catalog_describe)
  struktura catalog export <datei>                  catalog.json schreiben
  struktura new <datei.stk>                         neue Projektdatei
  struktura call <datei.stk> <befehl> '<json>'|@<eingabe.json> [--as human:<id> | agent:<id>:<stufe>] [--approver-policy <datei>]
                                                    Befehl über die Sitzung ausführen (gleicher Weg wie MCP)
  struktura library import [--library <datei.stklib>] <katalog.json>…   Kataloge (Format v0) in die Bürobibliothek
  struktura library lint <katalog.json>…            Katalogformat v0 prüfen (Schema-Lint)
  struktura library from-ifc --out <katalog.json> --key <präfix> [--title <t>] [--date <JJJJ-MM-TT>]
                             [--manufacturer <h>] [--source <q>] <bauteil.ifc>…
                                                    Hersteller-IFCs mit Ports in einen Katalog (Format v0) umwandeln
  struktura library from-vdi3805 --out <katalog.json> --key <präfix> [--title <t>] [--source <q>] <datei.vdi>
                                                    Herstellerdaten VDI 3805 (Klappen, Regler) in einen Katalog umwandeln
  struktura fixture <befehle.cmds.jsonl> <datei.stk>  Befehlsfolge mit festem Takt abspielen, Golden-Hash ausgeben
  struktura mcp [--project <datei.stk>] [--token-file <datei>] [--http 127.0.0.1:<port>] [--approver-policy <datei>]
                                                    MCP-Server (stdio, ohne --project mit project_open/project_create;
                                                    mit --http Streamable HTTP, Token und --project Pflicht)";

/// Hinweis, wenn das Programm ohne Argumente (Doppelklick) startet: Es hat noch kein Fenster.
const DOPPELKLICK: &str = "\nStruktura hat noch kein eigenes Programmfenster.\n\
Zum Einrichten im entpackten Ordner 1-EINRICHTEN.cmd doppelklicken.\n\
Danach arbeitest du in Claude Desktop; PDF-Pläne schreibt 2-PLAN-PDF.cmd.\n\n\
Enter zum Schliessen.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--version"] => {
            println!("struktura {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        [] => {
            println!("struktura {}", env!("CARGO_PKG_VERSION"));
            println!("{}", DOPPELKLICK);
            // Doppelklick im Explorer: Fenster offen lassen, bis die Meldung gelesen ist
            if cfg!(windows) && std::io::stdin().is_terminal() {
                let mut zeile = String::new();
                let _ = std::io::stdin().read_line(&mut zeile);
            }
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
        ["mcp", rest @ ..] => mcp(rest),
        ["fixture", cmds, out] => fixture(Path::new(cmds), Path::new(out)),
        ["library", "import", rest @ ..] => {
            let (lib, files): (Option<&Path>, Vec<&Path>) = match rest {
                ["--library", l, files @ ..] => {
                    (Some(Path::new(*l)), files.iter().map(Path::new).collect())
                }
                files => (None, files.iter().map(Path::new).collect()),
            };
            report(stk_adapters::library_import(lib, &files))
        }
        ["library", "from-ifc", rest @ ..] => from_ifc(rest),
        ["library", "from-vdi3805", rest @ ..] => from_vdi3805(rest),
        ["library", "lint", files @ ..] => {
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            report(stk_adapters::library_lint(&files))
        }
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

use stk_adapters::{SystemClock, seed};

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

/// Eingabe von `call`: JSON direkt oder `@datei` (Windows PowerShell 5.1 verliert beim Aufruf
/// die Anführungszeichen im JSON; eine Datei umgeht das). Ein UTF-8-BOM am Dateianfang zählt nicht.
fn input_text(arg: &str) -> Result<String, String> {
    match arg.strip_prefix('@') {
        Some(f) => std::fs::read_to_string(f)
            .map(|t| t.trim_start_matches('\u{feff}').to_string())
            .map_err(|e| format!("{f}: {e}")),
        None => Ok(arg.to_string()),
    }
}

fn call(path: &Path, cmd: &str, json: &str, rest: &[&str]) -> ExitCode {
    let json = match input_text(json) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("E_VALIDATION: Eingabedatei: {e}");
            return ExitCode::from(2);
        }
    };
    let input: serde_json::Value = match serde_json::from_str(&json) {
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
    stk_adapters::attach_workers(&mut session);
    let mut result = session.call(cmd, input);
    // Job-Muster (C §1.7): Die Kommandozeile wartet, bis der Job fertig ist, weil die Sitzung mit
    // dem Prozess endet.
    while let Ok(env) = &result
        && env["status"] == serde_json::json!("running")
    {
        let id = env["job_id"].clone();
        if let Ok(st) = session.call(
            "job.status",
            serde_json::json!({"job_id": id, "wait_s": 30}),
        ) {
            let p = &st["progress"];
            eprintln!(
                "… {} {}/{}",
                p["phase"].as_str().unwrap_or(""),
                p["done"],
                p["total"]
            );
        }
        result = match session.call("job.result", serde_json::json!({"job_id": id})) {
            Err(e) if e["error"]["code"] == serde_json::json!("E_JOB_RUNNING") => {
                Ok(serde_json::json!({"status": "running", "job_id": id}))
            }
            other => other,
        };
    }
    let (env, code) = match result {
        Ok(env) => (env, ExitCode::SUCCESS),
        Err(env) => (env, ExitCode::from(1)),
    };
    println!("{}", serde_json::to_string_pretty(&env).unwrap_or_default());
    code
}

fn fixture(cmds: &Path, out: &Path) -> ExitCode {
    match stk_adapters::fixture::generate(cmds, out) {
        Ok(r) => {
            print!("{}", r.golden());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Fixture: {e}");
            ExitCode::from(1)
        }
    }
}

fn load_policy(f: &str) -> Result<stk_core::approver::ApproverPolicy, ExitCode> {
    let text = std::fs::read_to_string(f).map_err(|e| {
        eprintln!("Policy: {e}");
        ExitCode::from(2)
    })?;
    stk_core::approver::ApproverPolicy::load(&text, stk_core::approver::Trust::current()).map_err(
        |e| {
            eprintln!("E_PERMISSION: {e}");
            ExitCode::from(1)
        },
    )
}

/// MCP-Server (B-5.3.1): headless über stdio, oder Streamable HTTP auf Loopback mit Token.
/// Auf stdout spricht nur das Protokoll; Meldungen gehen nach stderr.
fn mcp(rest: &[&str]) -> ExitCode {
    use stk_adapters::mcp::{Access, StrukturaMcp, serve_http, serve_stdio};
    let (mut project, mut token_file, mut http, mut policy) = (None, None, None, None);
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        match (*flag, it.next()) {
            ("--project", Some(v)) => project = Some(*v),
            ("--token-file", Some(v)) => token_file = Some(*v),
            ("--http", Some(v)) => http = Some(*v),
            ("--approver-policy", Some(v)) => policy = Some(*v),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if project.is_none() && http.is_some() {
        eprintln!("--project <datei.stk> fehlt (über HTTP gehört das Projekt zum Token)");
        return ExitCode::from(2);
    }
    let access = match token_file {
        None => Access::anonymous(),
        Some(f) => match std::fs::read_to_string(f)
            .map_err(|e| e.to_string())
            .and_then(|t| Access::from_token_file(&t))
        {
            Ok(a) => a,
            Err(e) => {
                eprintln!("E_PERMISSION: {e}");
                return ExitCode::from(1);
            }
        },
    };
    let approver = match policy.map(load_policy).transpose() {
        Ok(p) => p,
        Err(code) => return code,
    };
    // Projektordner: der Ordner des Projekts, sonst das Arbeitsverzeichnis (headless).
    let dir = match project {
        Some(p) => Path::new(p)
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| ".".into()),
        None => ".".into(),
    };
    let mut host = stk_core::Host::new(
        SystemClock,
        seed(),
        access.principal.clone(),
        approver,
        vec![dir],
    )
    .with_setup(std::sync::Arc::new(
        stk_adapters::attach_workers::<SystemClock>,
    ));
    host.may_open = http.is_none();
    if let Some(p) = project
        && let Err(e) = host.open(Path::new(p))
    {
        eprintln!("{}: {}", e.code.code(), e.message);
        return ExitCode::from(1);
    }
    let server = match StrukturaMcp::with_host(host, &access) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("E_VALIDATION: {e}");
            return ExitCode::from(2);
        }
    };
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("E_INTERNAL: {e}");
            return ExitCode::from(1);
        }
    };
    let result = rt.block_on(async move {
        match http {
            None => serve_stdio(server).await,
            Some(addr) => {
                let Some(token) = access.token.clone() else {
                    return Err("HTTP braucht --token-file (Bearer-Token, B-5.3.1)".to_string());
                };
                let addr = addr.parse().map_err(|e| format!("--http {addr}: {e}"))?;
                let (bound, handle) = serve_http(server, addr, token).await?;
                eprintln!("struktura mcp: http://{bound}/mcp");
                handle.await.map_err(|e| e.to_string())
            }
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("E_INTERNAL: {e}");
            ExitCode::from(1)
        }
    }
}

fn report(r: Result<String, String>) -> ExitCode {
    match r {
        Ok(s) => {
            print!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprint!("{e}");
            ExitCode::from(1)
        }
    }
}

fn from_ifc(args: &[&str]) -> ExitCode {
    let mut out = None;
    let mut opt = stk_ifc_options();
    let mut files = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| -> Option<String> {
            let v = it.next().map(|s| (*s).to_string());
            if v.is_none() {
                eprintln!("{name} braucht einen Wert");
            }
            v
        };
        match *a {
            "--out" => out = val("--out"),
            "--key" => match val("--key") {
                Some(v) => opt.key = v,
                None => return ExitCode::from(2),
            },
            "--title" => match val("--title") {
                Some(v) => opt.title = v,
                None => return ExitCode::from(2),
            },
            "--date" => match val("--date") {
                Some(v) => opt.date = v,
                None => return ExitCode::from(2),
            },
            "--manufacturer" => opt.manufacturer = val("--manufacturer"),
            "--source" => match val("--source") {
                Some(v) => opt.source = v,
                None => return ExitCode::from(2),
            },
            f => files.push(Path::new(f)),
        }
    }
    let (Some(out), false) = (out, opt.key.is_empty()) else {
        eprintln!("--out und --key sind Pflicht\n{USAGE}");
        return ExitCode::from(2);
    };
    if opt.title.is_empty() {
        opt.title = format!("Hersteller-IFC {}", opt.key);
    }
    report(stk_adapters::library_from_ifc(
        Path::new(&out),
        &opt,
        &files,
    ))
}

fn from_vdi3805(args: &[&str]) -> ExitCode {
    let (mut out, mut key, mut title, mut source, mut file) = (None, None, None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = |it: &mut std::slice::Iter<&str>| it.next().map(|s| (*s).to_string());
        match *a {
            "--out" => out = v(&mut it),
            "--key" => key = v(&mut it),
            "--title" => title = v(&mut it),
            "--source" => source = v(&mut it),
            f => file = Some(Path::new(f)),
        }
    }
    let (Some(out), Some(key), Some(file)) = (out, key, file) else {
        eprintln!("--out, --key und eine VDI-Datei sind Pflicht\n{USAGE}");
        return ExitCode::from(2);
    };
    let opt = stk_adapters::Vdi3805Options {
        title: title.unwrap_or_else(|| format!("VDI 3805 {key}")),
        source: source.unwrap_or_else(|| "VDI 3805".into()),
        key,
    };
    report(stk_adapters::library_from_vdi3805(
        Path::new(&out),
        &opt,
        file,
    ))
}

fn stk_ifc_options() -> stk_adapters::IfcCatalogOptions {
    stk_adapters::IfcCatalogOptions {
        key: String::new(),
        title: String::new(),
        date: today(),
        manufacturer: None,
        source: "Hersteller-IFC".into(),
    }
}

/// Heutiges Datum (UTC) als JJJJ-MM-TT für `validity.date`; Werkzeug ausserhalb des Kerns.
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    // Zivilkalender aus Tagen seit 1970 (Howard Hinnant, gemeinfrei)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::input_text;

    #[test]
    fn call_input_from_file_without_bom() {
        let dir = std::env::temp_dir().join(format!("stk-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let f = dir.join("eingabe.json");
        std::fs::write(&f, "\u{feff}{\"view\": \"view:EG Grundriss\"}").expect("write");
        let t = input_text(&format!("@{}", f.display())).expect("lesen");
        assert_eq!(t, "{\"view\": \"view:EG Grundriss\"}");
        assert_eq!(input_text("{}").expect("direkt"), "{}");
        assert!(input_text("@gibt-es-nicht.json").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
