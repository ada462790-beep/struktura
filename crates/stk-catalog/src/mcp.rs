//! Abbildung Katalog → MCP-Tool (B-5.5.1) und Ergebnisform (B-5.5.2, K03).
//!
//! Reine Funktionen ohne Protokollbibliothek: Der MCP-Adapter (`stk-adapters`, Feature `mcp`)
//! übersetzt nur noch in die Typen des SDK. So bleibt die Abbildung ohne Netz testbar, und die
//! UI- und RPC-Adapter können dieselben Beschreibungen verwenden.

use serde_json::{Map, Value, json};

use crate::examples;
use crate::register::{self, RegisterEntry};
use crate::schema;
use crate::spec::CommandEntry;

/// Höchstlänge der Tool-Beschreibung (C §5, B-5.5.1).
pub const DESCRIPTION_MAX: usize = 700;
/// Höchstlänge eines MCP-Toolnamens (C §1.2): mit Client-Präfix `mcp__struktura__` ≤ 64.
pub const TOOL_NAME_MAX: usize = 48;
/// Höchstzahl Tools je Profil (K02).
pub const PROFILE_MAX: usize = 60;
/// Präfix der Metadaten-Schlüssel in `_meta` (B-5.5.1).
pub const META_PREFIX: &str = "ch.struktura/";

const LEVELS: [&str; 4] = ["lesen", "vorschlagen", "uebernehmen", "verwalten"];

/// Rang einer Stufe (K07); unbekannt = `lesen`.
pub fn level_rank(level: &str) -> usize {
    LEVELS.iter().position(|l| *l == level).unwrap_or(0)
}

/// Die vier Annotations nach Seiteneffekt, immer explizit (B-5.5.1, C §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hints {
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub open_world: bool,
}

pub fn hints(entry: &CommandEntry) -> Hints {
    let mut h = match entry.side_effect {
        "keiner" => Hints {
            read_only: true,
            destructive: false,
            idempotent: true,
            open_world: false,
        },
        "Modell" => Hints {
            read_only: false,
            destructive: true,
            idempotent: false,
            open_world: false,
        },
        "Datei" | "Netz" => Hints {
            read_only: false,
            destructive: false,
            idempotent: false,
            open_world: true,
        },
        // Vorschlag, Darstellung, Projektdaten
        _ => Hints {
            read_only: false,
            destructive: false,
            idempotent: false,
            open_world: false,
        },
    };
    if entry.name == "command.execute" {
        h.destructive = true;
    }
    h
}

/// Ein Tool, wie es der Adapter listet.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolView {
    pub name: String,
    pub command: &'static str,
    pub description: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub hints: Hints,
    pub meta: Map<String, Value>,
}

/// Fehler in der Profilliste (Lint).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    UnknownProfile(String),
    TooMany { profiles: Vec<String>, count: usize },
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileError::UnknownProfile(p) => write!(f, "Profil «{p}» gibt es nicht"),
            ProfileError::TooMany { profiles, count } => write!(
                f,
                "Profile {profiles:?} hätten {count} Tools, erlaubt sind {PROFILE_MAX} (K02)"
            ),
        }
    }
}

/// Alle Profilnamen aus dem Register.
pub fn known_profiles() -> Vec<String> {
    let mut v: Vec<String> = register::entries()
        .iter()
        .flat_map(|e| e.profiles.iter().cloned())
        .collect();
    v.sort();
    v.dedup();
    v
}

fn in_any(e: &RegisterEntry, profiles: &[String]) -> bool {
    profiles.iter().any(|p| register::in_profile(e, p))
}

/// Registereinträge eines Zugangs (Profile vereinigt, `core` immer dabei), nach Name sortiert.
/// Prüft die Grenze von 60 Tools gegen den Zielbild-Umfang (K02), unabhängig vom Bau-Stand.
pub fn profile_entries(profiles: &[String]) -> Result<Vec<&'static RegisterEntry>, ProfileError> {
    let known = known_profiles();
    for p in profiles {
        if !known.contains(p) {
            return Err(ProfileError::UnknownProfile(p.clone()));
        }
    }
    let v: Vec<&'static RegisterEntry> = register::entries()
        .iter()
        .filter(|e| in_any(e, profiles))
        .collect();
    if v.len() > PROFILE_MAX {
        return Err(ProfileError::TooMany {
            profiles: profiles.to_vec(),
            count: v.len(),
        });
    }
    Ok(v)
}

/// Tools eines Zugangs: Profil, implementiert, Stufe des Zugangs genügt (B-5.5.3: ein
/// `lesen`-Zugang sieht nur lesende Tools). Deterministisch nach Toolname sortiert (B-5.3.2).
pub fn tools_for(profiles: &[String], access_level: &str) -> Result<Vec<ToolView>, ProfileError> {
    let entries = profile_entries(profiles)?;
    let mut tools: Vec<ToolView> = entries
        .into_iter()
        .filter_map(|r| crate::Catalog::get(&r.name))
        .filter(|e| level_rank(e.level) <= level_rank(access_level))
        .map(tool_view)
        .collect();
    if level_rank(access_level) == 0
        && let Some(t) = tools.iter_mut().find(|t| t.command == "command.execute")
    {
        // Ein `lesen`-Zugang sieht `command_execute` lesend mit Auswahl lesender Ziele (C §1.8).
        t.hints.read_only = true;
        let reads: Vec<&str> = crate::Catalog::implemented()
            .into_iter()
            .filter(|e| e.side_effect == "keiner")
            .map(|e| e.name)
            .collect();
        if let Some(p) = t.input_schema.pointer_mut("/properties/command") {
            p["enum"] = json!(reads);
        }
    }
    tools.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(tools)
}

/// Projektion eines implementierten Befehls auf ein Tool.
pub fn tool_view(entry: &'static CommandEntry) -> ToolView {
    let mut meta = Map::new();
    for (k, v) in [
        ("command", json!(entry.name)),
        ("level", json!(entry.level)),
        ("side_effect", json!(entry.side_effect)),
        ("job", json!(entry.job)),
        ("version", json!(entry.version)),
        ("milestone", json!(entry.milestone)),
        ("catalog_version", json!(catalog_version())),
    ] {
        meta.insert(format!("{META_PREFIX}{k}"), v);
    }
    ToolView {
        name: register::mcp_name(entry.name),
        command: entry.name,
        description: description(entry),
        input_schema: flatten(&(entry.input_schema)()),
        output_schema: output_schema(entry),
        hints: hints(entry),
        meta,
    }
}

/// Katalogversion: Hash über Register und implementierte Befehle mit Version.
pub fn catalog_version() -> String {
    let implemented: Vec<Value> = crate::Catalog::implemented()
        .iter()
        .map(|e| json!([e.name, e.version]))
        .collect();
    let h = stk_foundation::canon::hash(&json!({
        "register": register::entries(),
        "implemented": implemented
    }))
    .unwrap_or_default();
    format!("cat-{}", &h[..12.min(h.len())])
}

/// Beschreibung ≤ 700 Zeichen: Zweck, «Wann verwenden», ein Beispiel, Fehlercodes (B-5.5.1).
pub fn description(entry: &CommandEntry) -> String {
    let purpose = register::find(entry.name)
        .map(|r| r.purpose.clone())
        .unwrap_or_else(|| entry.purpose.to_string());
    let doc = entry.doc.unwrap_or("");
    let when = section(doc, "Wann verwenden").map(|s| first_paragraph(&s));
    let example = examples::parse(doc)
        .ok()
        .and_then(|v| v.into_iter().next())
        .map(|x| {
            format!(
                "Beispiel: {} {}",
                register::mcp_name(entry.name),
                stk_foundation::canon::to_canonical_bytes(&x.input)
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default()
            )
        });
    let errors = section(doc, "Fehler").map(|s| {
        let mut codes: Vec<String> = s
            .split('`')
            .filter(|w| {
                (w.starts_with("E_") || w.starts_with("W_"))
                    && w.chars().all(|c| c.is_ascii_uppercase() || c == '_')
            })
            .map(str::to_string)
            .collect();
        codes.dedup();
        format!("Fehler: {}", codes.join(", "))
    });
    let mut parts: Vec<String> = vec![purpose];
    parts.extend(when);
    parts.extend(example);
    parts.extend(errors.filter(|e| e != "Fehler: "));
    // Kürzen: zuerst «Wann verwenden», dann das Beispiel, zuletzt hart.
    let mut text = parts.join("\n");
    if text.chars().count() > DESCRIPTION_MAX && parts.len() > 2 {
        parts.remove(1);
        text = parts.join("\n");
    }
    if text.chars().count() > DESCRIPTION_MAX {
        parts.retain(|p| !p.starts_with("Beispiel: "));
        text = parts.join("\n");
    }
    if text.chars().count() > DESCRIPTION_MAX {
        text = text.chars().take(DESCRIPTION_MAX - 1).collect::<String>() + "…";
    }
    text
}

fn section(doc: &str, title: &str) -> Option<String> {
    let mut out = String::new();
    let mut inside = false;
    for line in doc.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            if inside {
                break;
            }
            inside = h.trim() == title;
            continue;
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    (!out.trim().is_empty()).then(|| out.trim().to_string())
}

fn first_paragraph(s: &str) -> String {
    s.split("\n\n")
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ausgabeschema der Hülle (C §1.5) mit dem befehlsspezifischen `result`.
pub fn output_schema(entry: &CommandEntry) -> Value {
    let mut result = flatten(&(entry.output_schema)());
    if let Value::Object(m) = &mut result {
        // Lockerer als die Eingabe: Ergebnisse dürfen in späteren Befehlsversionen Felder ergänzen.
        strip_key(m, "additionalProperties");
    }
    json!({
        "type": "object",
        "required": ["ok"],
        "properties": {
            "ok": {"type": "boolean"},
            "command": {"type": "string"},
            "command_version": {"type": "integer"},
            "revision": {"type": "object"},
            "proposal": {"type": ["object", "null"]},
            "result": result,
            "diff": {"type": ["object", "null"]},
            "warnings": {"type": "array"},
            "notes": {"type": "array"},
            "next": {"type": "array"},
            "untrusted": {"type": "array"},
            "error": {"type": "object"}
        }
    })
}

fn strip_key(m: &mut Map<String, Value>, key: &str) {
    m.remove(key);
    for v in m.values_mut() {
        match v {
            Value::Object(o) => strip_key(o, key),
            Value::Array(a) => a.iter_mut().for_each(|x| {
                if let Value::Object(o) = x {
                    strip_key(o, key)
                }
            }),
            _ => {}
        }
    }
}

/// Eingabeschema für MCP flach machen (B-5.5.1): alle `$ref` (lokal und `struktura://`) auflösen,
/// `allOf` in die Eigenschaften einbetten, `additionalProperties: false` auf jedem Objekt, keine
/// `$defs`. Die referenzierenden Schemas bleiben in `catalog.json`.
pub fn flatten(schema_v: &Value) -> Value {
    let resources: Vec<(String, Value)> = schema::resources();
    let mut v = resolve(schema_v, schema_v, &resources, 0, &mut Vec::new());
    close_objects(&mut v);
    if let Value::Object(m) = &mut v {
        for k in ["$defs", "definitions", "$id", "$schema"] {
            m.remove(k);
        }
    }
    v
}

fn lookup<'a>(root: &'a Value, resources: &'a [(String, Value)], r: &str) -> Option<&'a Value> {
    let (base, frag) = r.split_once('#').unwrap_or((r, ""));
    let doc = if base.is_empty() {
        root
    } else {
        &resources.iter().find(|(id, _)| id == base)?.1
    };
    if frag.is_empty() {
        Some(doc)
    } else {
        doc.pointer(frag)
    }
}

/// Rekursive Typen (z. B. `PointRef` mit Versatz ab einem `PointRef`) werden beim zweiten
/// Auftreten auf demselben Pfad abgeschnitten: Dort steht ein offenes Schema mit Beschreibung; der
/// Server prüft die Eingabe weiterhin gegen das vollständige Schema.
fn resolve(
    v: &Value,
    root: &Value,
    resources: &[(String, Value)],
    depth: usize,
    stack: &mut Vec<String>,
) -> Value {
    if depth > 64 {
        return v.clone();
    }
    match v {
        Value::Object(m) => {
            if let Some(r) = m.get("$ref").and_then(Value::as_str) {
                let base = r.split_once('#').map_or(r, |(b, _)| b);
                let key = if base.is_empty() {
                    format!("{}{r}", root["$id"].as_str().unwrap_or_default())
                } else {
                    r.to_string()
                };
                if stack.contains(&key) {
                    let name = r.rsplit('/').next().unwrap_or(r);
                    return json!({"description": format!("{name} (rekursiv; vollständiges Schema in catalog.json, der Server prüft es)")});
                }
                let (target, new_root) = match lookup(root, resources, r) {
                    Some(t) if base.is_empty() => (t.clone(), root.clone()),
                    Some(t) => {
                        let doc = lookup(root, resources, base)
                            .cloned()
                            .unwrap_or(Value::Null);
                        (t.clone(), doc)
                    }
                    None => return v.clone(),
                };
                stack.push(key);
                let mut out = resolve(&target, &new_root, resources, depth + 1, stack);
                stack.pop();
                if let Value::Object(o) = &mut out {
                    for (k, val) in m {
                        if k != "$ref" {
                            o.insert(k.clone(), resolve(val, root, resources, depth + 1, stack));
                        }
                    }
                    o.remove("$id");
                }
                return merge_all_of(out);
            }
            let mut out = Map::new();
            for (k, val) in m {
                out.insert(k.clone(), resolve(val, root, resources, depth + 1, stack));
            }
            merge_all_of(Value::Object(out))
        }
        Value::Array(a) => Value::Array(
            a.iter()
                .map(|x| resolve(x, root, resources, depth + 1, stack))
                .collect(),
        ),
        _ => v.clone(),
    }
}

/// `allOf` aus Objektschemas in Eigenschaften und `required` des Elternschemas einbetten.
fn merge_all_of(v: Value) -> Value {
    let Value::Object(mut m) = v else { return v };
    let Some(Value::Array(parts)) = m.remove("allOf") else {
        return Value::Object(m);
    };
    let mut rest = Vec::new();
    for p in parts {
        match p {
            Value::Object(pm)
                if pm.contains_key("properties") || pm.get("type") == Some(&json!("object")) =>
            {
                if let Some(Value::Object(props)) = pm.get("properties") {
                    let target = m
                        .entry("properties")
                        .or_insert_with(|| json!({}))
                        .as_object_mut();
                    if let Some(t) = target {
                        for (k, val) in props {
                            t.entry(k.clone()).or_insert_with(|| val.clone());
                        }
                    }
                }
                if let Some(Value::Array(req)) = pm.get("required") {
                    let r = m.entry("required").or_insert_with(|| json!([]));
                    if let Some(a) = r.as_array_mut() {
                        for x in req {
                            if !a.contains(x) {
                                a.push(x.clone());
                            }
                        }
                    }
                }
                m.entry("type").or_insert_with(|| json!("object"));
            }
            other => rest.push(other),
        }
    }
    if !rest.is_empty() {
        m.insert("allOf".into(), Value::Array(rest));
    }
    Value::Object(m)
}

/// Jedes Objekt mit `properties` bekommt `additionalProperties: false`; `unevaluatedProperties`
/// entfällt (nach dem Einbetten gleichwertig).
fn close_objects(v: &mut Value) {
    match v {
        Value::Object(m) => {
            // Nur Objekte mit Eigenschaften schliessen; ein freies Objekt (`input` von
            // `command.execute`, Merge Patch) bleibt offen.
            let is_object = m.contains_key("properties");
            if is_object && !m.contains_key("oneOf") && !m.contains_key("anyOf") {
                m.remove("unevaluatedProperties");
                if !matches!(m.get("additionalProperties"), Some(Value::Object(_))) {
                    m.insert("additionalProperties".into(), json!(false));
                }
            }
            for val in m.values_mut() {
                close_objects(val);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(close_objects),
        _ => {}
    }
}

/// Unsichtbare und steuernde Unicode-Zeichen, die im Modelltext maskiert werden (K03).
fn invisible(c: char) -> bool {
    let u = c as u32;
    c.is_control()
        || matches!(u,
            0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F
            | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F
            | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB | 0xE0000..=0xE0FFF)
}

/// Text des zweiten `content`-Blocks (B-5.5.2): kompaktes JSON mit sortierten Schlüsseln;
/// Fremdtexte an den `untrusted`-Pointern stehen in `⟦…⟧` (⟦ ⟧ darin werden `[[` `]]`),
/// unsichtbare und Steuerzeichen als `\u…`.
pub fn model_json(envelope: &Value) -> String {
    let mut v = envelope.clone();
    let pointers: Vec<String> = envelope["untrusted"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|u| u["path"].as_str().or(u.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for p in pointers {
        if let Some(Value::String(s)) = v.pointer_mut(&p) {
            *s = format!("⟦{}⟧", s.replace('⟦', "[[").replace('⟧', "]]"));
        }
    }
    let bytes = stk_foundation::canon::to_canonical_bytes(&v).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if invisible(c) && !matches!(c, '\n' | '\r' | '\t') {
            let mut buf = [0u16; 2];
            for unit in c.encode_utf16(&mut buf) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Erster `content`-Block: eine Zeile aus Vorlagen des Kerns, ohne Fremdtext (B-5.5.2).
pub fn summary(envelope: &Value) -> String {
    let cmd = envelope["command"].as_str().unwrap_or("?");
    if envelope["ok"] != json!(true) {
        return format!(
            "{cmd} Fehler {}",
            envelope["error"]["code"].as_str().unwrap_or("?")
        );
    }
    let mut s = format!("{cmd} ok");
    if let Some(id) = envelope["proposal"]["id"].as_str() {
        s.push_str(&format!(
            " ({id}, {})",
            envelope["proposal"]["status"].as_str().unwrap_or("?")
        ));
    }
    let d = &envelope["diff"];
    if d.is_object() {
        s.push_str(&format!(
            ": +{} ~{} −{}",
            d["created"].as_u64().unwrap_or(0),
            d["modified"].as_u64().unwrap_or(0),
            d["deleted"].as_u64().unwrap_or(0)
        ));
    }
    if envelope["dry_run"] == json!(true) {
        s.push_str(", Probelauf");
    }
    let w = envelope["warnings"].as_array().map_or(0, Vec::len);
    if w > 0 {
        s.push_str(&format!(", {w} Warnung(en)"));
    }
    if let Some(rev) = envelope["revision"]["after"]
        .as_u64()
        .or(envelope["revision"]["base"].as_u64())
    {
        s.push_str(&format!(", Stand {rev}"));
    }
    s.push('.');
    s
}

/// Lint der Toolnamen (C §1.2): `_` statt `.`, ≤ 48 Zeichen, keine zwei Befehle mit demselben
/// MCP-Namen, Rückabbildung per Lookup eindeutig. Liefert die Verstösse.
pub fn lint_tool_names() -> Vec<String> {
    let mut errs = Vec::new();
    let mut seen: std::collections::BTreeMap<String, &str> = std::collections::BTreeMap::new();
    for e in register::entries() {
        let n = register::mcp_name(&e.name);
        if n.chars().count() > TOOL_NAME_MAX {
            errs.push(format!(
                "{n}: {} Zeichen > {TOOL_NAME_MAX}",
                n.chars().count()
            ));
        }
        if !n
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            errs.push(format!("{n}: nur a–z, 0–9 und _ erlaubt"));
        }
        if let Some(prev) = seen.insert(n.clone(), &e.name) {
            errs.push(format!("{n}: Kollision {prev} / {}", e.name));
        }
        if register::from_mcp_name(&n).map(|r| r.name.as_str()) != Some(e.name.as_str()) {
            errs.push(format!("{n}: Rückabbildung nicht eindeutig"));
        }
    }
    errs
}
