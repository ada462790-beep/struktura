//! Beispiele aus der Befehlsdoku (`docs/commands/<name>.md`, C §6.0): Aufrufe der Form
//! `→ <mcp_name> {json}`, optional gefolgt von `← {json}`. Sie sind Kontrakttests (B-12.2.1).

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Example {
    pub tool: String,
    pub input: Value,
    pub output: Option<Value>,
}

/// Liest das JSON-Objekt, das bei `start` beginnt (Klammern zählen, Strings beachten).
fn object_at(s: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = s.as_bytes();
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for (i, &b) in bytes.iter().enumerate().skip(start) {
        if in_str {
            match (esc, b) {
                (true, _) => esc = false,
                (false, b'\\') => esc = true,
                (false, b'"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[start..=i], i + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// Alle Beispiele eines Markdown-Texts. Fehlerhaftes JSON ist ein Fehler, kein stilles Auslassen.
pub fn parse(markdown: &str) -> Result<Vec<Example>, String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(off) = markdown[pos..].find("→ ") {
        let at = pos + off + "→ ".len();
        let rest = &markdown[at..];
        let tool: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        // Nur Aufrufe am Zeilenanfang der Form `→ tool_name {`; Pfeile im Fliesstext zählen nicht.
        let line_start = markdown[..pos + off].rfind('\n').map_or(0, |i| i + 1);
        let is_call = markdown[line_start..pos + off].trim().is_empty()
            && !tool.is_empty()
            && rest[tool.len()..].trim_start_matches(' ').starts_with('{');
        if !is_call {
            pos = at;
            continue;
        }
        let brace = at + rest.find('{').ok_or("Beispiel ohne JSON")?;
        let (txt, end) = object_at(markdown, brace).ok_or("Beispiel-JSON nicht geschlossen")?;
        let input: Value =
            serde_json::from_str(txt).map_err(|e| format!("Beispiel {tool}: {e}"))?;
        pos = end;
        let mut output = None;
        let tail = &markdown[pos..];
        if let Some(o) = tail.find("\n← ").map(|o| o + 1) {
            let next_call = tail.find("→ ").unwrap_or(usize::MAX);
            if o < next_call {
                let ob = pos + o + tail[o..].find('{').ok_or("Antwort ohne JSON")?;
                let (t, e) = object_at(markdown, ob).ok_or("Antwort-JSON nicht geschlossen")?;
                output = Some(serde_json::from_str(t).map_err(|e| format!("Antwort {tool}: {e}"))?);
                pos = e;
            }
        }
        out.push(Example {
            tool,
            input,
            output,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_calls_and_answers() {
        let md = "Pfeil im Text: a → b {c}\nx\n```json\n→ catalog_search {\"query\": \"a}b\", \"limit\": 3}\n← {\"ok\": true}\n```\n→ catalog_describe {\"command\": \"x\"}";
        let ex = parse(md).expect("parse");
        assert_eq!(ex.len(), 2);
        assert_eq!(ex[0].tool, "catalog_search");
        assert_eq!(ex[0].input["query"], "a}b");
        assert_eq!(ex[0].output.as_ref().expect("out")["ok"], true);
        assert!(ex[1].output.is_none());
    }
}
