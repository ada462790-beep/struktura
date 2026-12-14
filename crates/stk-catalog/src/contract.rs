//! Kontrakttest-Generator (B-12.2.1). Erzeugt je implementiertem Befehl die Fälle
//! (1) jedes Beispiel der Doku validiert gegen Ein- und Ausgabeschema und läuft auf dem Fixture,
//! (2) `dry_run` bzw. ein lesender Aufruf ändert den Modell-Hash nicht.
//! Die Fälle (3)–(8) folgen mit dem Schreibpfad (Paket 9 ff.).

use serde_json::{Value, json};

use crate::catalog::Catalog;
use crate::envelope::run;
use crate::examples;
use crate::register;
use crate::schema;
use crate::spec::{CommandEntry, Context};

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub command: &'static str,
    /// «(1) Beispiel 2» usw.
    pub label: String,
    pub outcome: Result<(), String>,
}

/// Erzeugt und führt alle Fälle der lesenden Befehle auf dem Fixture `ctx` aus.
pub fn run_all_read(ctx: &Context) -> Vec<Case> {
    Catalog::implemented()
        .into_iter()
        .flat_map(|e| cases_for(e, ctx))
        .collect()
}

/// Beispiele eines Befehls aus seiner Doku (für Kontrakttests ausserhalb dieser Crate).
pub fn doc_examples(e: &CommandEntry) -> Result<Vec<examples::Example>, String> {
    let doc = e
        .doc
        .ok_or_else(|| format!("docs/commands/{}.md fehlt", e.name))?;
    let x = examples::parse(doc)?;
    if x.is_empty() {
        Err("kein Beispiel in der Doku".into())
    } else {
        Ok(x)
    }
}

fn cases_for(e: &'static CommandEntry, ctx: &Context) -> Vec<Case> {
    let mut out = Vec::new();
    let Some(doc) = e.doc else {
        out.push(Case {
            command: e.name,
            label: "Doku".into(),
            outcome: Err(format!("docs/commands/{}.md fehlt", e.name)),
        });
        return out;
    };
    let exs = match examples::parse(doc) {
        Ok(x) if !x.is_empty() => x,
        Ok(_) => {
            out.push(Case {
                command: e.name,
                label: "Doku".into(),
                outcome: Err("kein Beispiel in der Doku".into()),
            });
            return out;
        }
        Err(err) => {
            out.push(Case {
                command: e.name,
                label: "Doku".into(),
                outcome: Err(err),
            });
            return out;
        }
    };
    for (i, ex) in exs.iter().enumerate() {
        out.push(Case {
            command: e.name,
            label: format!("(1) Beispiel {}", i + 1),
            outcome: example_case(e, ctx, ex),
        });
        out.push(Case {
            command: e.name,
            label: format!("(2) Beispiel {}", i + 1),
            outcome: hash_case(e, ctx, &ex.input),
        });
    }
    out
}

fn example_case(e: &CommandEntry, ctx: &Context, ex: &examples::Example) -> Result<(), String> {
    if register::mcp_name(e.name) != ex.tool {
        return Err(format!(
            "Beispiel ruft «{}», Befehl heisst «{}»",
            ex.tool,
            register::mcp_name(e.name)
        ));
    }
    schema::validate(&(e.input_schema)(), &ex.input).map_err(|v| format!("Eingabe: {v:?}"))?;
    let env = run(e, ctx, ex.input.clone()).map_err(|err| format!("Aufruf scheitert: {err}"))?;
    schema::validate(&(e.output_schema)(), &env["result"])
        .map_err(|v| format!("Ausgabe: {v:?}"))?;
    if let Some(expected) = &ex.output
        && expected.get("ok") != Some(&json!(true))
    {
        return Err("Beispielantwort ist kein Erfolg".into());
    }
    Ok(())
}

fn hash_case(e: &CommandEntry, ctx: &Context, input: &Value) -> Result<(), String> {
    let before = ctx.snapshot.state.state_hash();
    let mut input = input.clone();
    if e.side_effect != "keiner"
        && let Value::Object(m) = &mut input
    {
        m.insert("dry_run".into(), json!(true));
    }
    let _ = run(e, ctx, input);
    let after = ctx.snapshot.state.state_hash();
    if before == after {
        Ok(())
    } else {
        Err("Modell-Hash hat sich geändert".into())
    }
}
