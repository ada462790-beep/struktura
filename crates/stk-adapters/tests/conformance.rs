//! Konformitätssuite MCP, erste Fälle (Paket 10, Abnahme). Abgeleitet aus C §1.2, §1.5, §1.8,
//! B-5.3 und B-5.5; die Fallliste steht in `docs/tasks/10-mcp-adapter-g4a.md`. Der Client ist das
//! Referenz-SDK (`rmcp`), einmal mit Protokoll 2026-07-28 (`server/discover`) und einmal mit dem
//! Kompatibilitätspfad 2025-11-25 (`initialize`).

#![cfg(feature = "mcp")]

use rmcp::model::{CallToolRequestParams, CallToolResult, ProtocolVersion, Tool};
use rmcp::service::{ClientLifecycleMode, RoleClient, RunningService, serve_client_with_lifecycle};
use serde_json::{Value, json};
use stk_adapters::mcp::{Access, StrukturaMcp, serve_http};
use stk_catalog::mcp as view;
use stk_core::{Principal, Session};
use stk_foundation::id::SteppingClock;

const TOKEN: &str = "test-token-0123456789abcdef";

fn clock() -> SteppingClock {
    SteppingClock::new(1_797_206_400_000, 1000)
}

fn access(level: &str, profiles: &[&str]) -> Access {
    Access::from_token_file(
        &json!({"token": TOKEN, "principal": "claude-test", "level": level, "profiles": profiles})
            .to_string(),
    )
    .expect("token")
}

/// Projekt mit EG (GE-0001), angelegt vom Menschen; dann Server mit dem Zugang.
fn server(dir: &tempfile::TempDir, acc: &Access) -> StrukturaMcp<SteppingClock> {
    let path = dir.path().join("k.stk");
    let mut s =
        Session::create(&path, "PR-0001", clock(), 3, Principal::human("u:mk")).expect("create");
    s.call(
        "level.create",
        json!({"name": "EG", "fbok": "0 mm", "apply": true}),
    )
    .expect("EG");
    StrukturaMcp::new(s, acc).expect("server")
}

type Client = RunningService<RoleClient, ()>;

async fn connect(srv: StrukturaMcp<SteppingClock>, mode: ClientLifecycleMode) -> Client {
    use rmcp::ServiceExt;
    let (a, b) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        if let Ok(running) = srv.serve(a).await {
            let _ = running.waiting().await;
        }
    });
    serve_client_with_lifecycle((), b, mode)
        .await
        .expect("client")
}

fn modern() -> ClientLifecycleMode {
    ClientLifecycleMode::Discover {
        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
    }
}

async fn call(c: &Client, tool: &str, args: Value) -> CallToolResult {
    let mut p = CallToolRequestParams::new(tool.to_string());
    if let Value::Object(m) = args {
        p = p.with_arguments(m);
    }
    c.call_tool(p).await.expect("call")
}

fn structured(r: &CallToolResult) -> Value {
    r.structured_content.clone().expect("structuredContent")
}

fn texts(r: &CallToolResult) -> Vec<String> {
    r.content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect()
}

fn walk(v: &Value, f: &mut dyn FnMut(&serde_json::Map<String, Value>)) {
    match v {
        Value::Object(m) => {
            f(m);
            m.values().for_each(|x| walk(x, f));
        }
        Value::Array(a) => a.iter().for_each(|x| walk(x, f)),
        _ => {}
    }
}

/// K1: `tools/list` ist nach Namen sortiert, byte-gleich bei Wiederholung, mit `ttlMs` 1 h und
/// `cacheScope: private` (B-5.3.2).
#[tokio::test]
async fn k01_tool_list_sorted_and_stable() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("vorschlagen", &["core"])), modern()).await;
    let a = c.list_tools(None).await.expect("list");
    let b = c.list_tools(None).await.expect("list");
    let names: Vec<&str> = a.tools.iter().map(|t| t.name.as_ref()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    assert_eq!(
        serde_json::to_string(&a.tools).expect("json"),
        serde_json::to_string(&b.tools).expect("json")
    );
    assert_eq!(a.ttl_ms, Some(3_600_000));
    assert_eq!(
        serde_json::to_value(a.cache_scope).expect("scope"),
        json!("private")
    );
    // Zwei Server mit gleichem Zugang liefern dieselbe Liste (Prompt-Cache).
    let dir2 = tempfile::tempdir().expect("tmp");
    let c2 = connect(server(&dir2, &access("vorschlagen", &["core"])), modern()).await;
    let a2 = c2.list_tools(None).await.expect("list");
    assert_eq!(
        serde_json::to_string(&a.tools).expect("json"),
        serde_json::to_string(&a2.tools).expect("json")
    );
}

/// K2: Toolnamen-Lint (C §1.2) über das ganze Register.
#[test]
fn k02_tool_name_lint() {
    let errs = view::lint_tool_names();
    assert!(errs.is_empty(), "{errs:#?}");
}

/// K3: Profilfilter (K02): nur Befehle des Profils plus `core`, höchstens 60.
#[test]
fn k03_profile_filter() {
    let core = view::tools_for(&["core".into()], "verwalten").expect("core");
    for t in &core {
        let r = stk_catalog::register::find(t.command).expect("reg");
        assert!(r.profiles.iter().any(|p| p == "core"), "{}", t.command);
    }
    assert!(!core.iter().any(|t| t.name == "level_create"));
    let arch = view::tools_for(&["architektur".into()], "verwalten").expect("arch");
    assert!(arch.iter().any(|t| t.name == "level_create"));
    assert!(
        arch.iter().any(|t| t.name == "model_get"),
        "core ist enthalten"
    );
    for p in view::known_profiles() {
        let n = view::profile_entries(std::slice::from_ref(&p))
            .unwrap_or_else(|e| panic!("{e}"))
            .len();
        assert!(n <= view::PROFILE_MAX, "{p}: {n}");
    }
    assert!(view::profile_entries(&["gibtsnicht".into()]).is_err());
}

/// K4: Ein `lesen`-Zugang sieht nur lesende Tools; `command_execute` lesend mit Auswahlliste
/// (C §1.8, B-5.5.3).
#[tokio::test]
async fn k04_read_access_lists_only_reading_tools() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("lesen", &["core"])), modern()).await;
    let tools = c.list_tools(None).await.expect("list").tools;
    assert!(!tools.is_empty());
    for t in &tools {
        let a = t.annotations.as_ref().expect("annotations");
        assert_eq!(a.read_only_hint, Some(true), "{}", t.name);
    }
    let ce = tools
        .iter()
        .find(|t| t.name == "command_execute")
        .expect("command_execute");
    let choices = &ce.input_schema["properties"]["command"]["enum"];
    assert!(
        choices
            .as_array()
            .is_some_and(|a| a.contains(&json!("model.get")))
    );
    assert!(
        !choices
            .as_array()
            .is_some_and(|a| a.contains(&json!("proposal.create")))
    );
    // Schreiben über das nicht gelistete Tool: der Kern lehnt ab.
    let r = call(&c, "proposal_create", json!({"title": "x"})).await;
    assert_eq!(r.is_error, Some(true));
    assert_eq!(structured(&r)["error"]["code"], "E_PERMISSION");
}

/// K5: Alle vier Annotations immer explizit, nach Seiteneffekt (B-5.5.1); `command_execute`
/// destruktiv; `_meta` mit Stufe und Seiteneffekt.
#[tokio::test]
async fn k05_annotations_explicit() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("uebernehmen", &["core"])), modern()).await;
    let tools = c.list_tools(None).await.expect("list").tools;
    let get = |n: &str| -> &Tool { tools.iter().find(|t| t.name == n).expect(n) };
    for t in &tools {
        let a = t.annotations.as_ref().expect("annotations");
        assert!(
            a.read_only_hint.is_some()
                && a.destructive_hint.is_some()
                && a.idempotent_hint.is_some()
                && a.open_world_hint.is_some(),
            "{}",
            t.name
        );
        let meta = t.meta.as_ref().expect("_meta");
        assert!(meta.get("ch.struktura/level").is_some(), "{}", t.name);
        assert!(
            t.description
                .as_ref()
                .is_some_and(|d| d.chars().count() <= 700)
        );
    }
    let ann = |n: &str| get(n).annotations.clone().expect("a");
    assert_eq!(ann("model_get").read_only_hint, Some(true));
    assert_eq!(ann("proposal_create").read_only_hint, Some(false));
    assert_eq!(ann("proposal_create").destructive_hint, Some(false));
    assert_eq!(ann("proposal_accept").destructive_hint, Some(true));
    assert_eq!(ann("command_execute").destructive_hint, Some(true));
}

/// K6: `inputSchema` flach (B-5.5.1): kein `$ref`, `additionalProperties: false` auf jedem
/// Objekt, gemeinsame Parameter eingebettet; die Doku-Beispiele bestehen das flache Schema.
#[test]
fn k06_input_schema_flat() {
    let tools = view::tools_for(&["architektur".into()], "verwalten").expect("tools");
    for t in &tools {
        let mut refs = 0;
        let mut open = Vec::new();
        walk(&t.input_schema, &mut |m| {
            refs += usize::from(m.contains_key("$ref"));
            let is_obj = m.contains_key("properties");
            if is_obj
                && !m.contains_key("oneOf")
                && m.get("additionalProperties") != Some(&json!(false))
            {
                open.push(m.keys().cloned().collect::<Vec<_>>());
            }
        });
        assert_eq!(refs, 0, "{}: $ref", t.name);
        assert!(open.is_empty(), "{}: offene Objekte {open:?}", t.name);
        assert!(
            t.input_schema.pointer("/properties/session_id").is_some(),
            "{}: Common fehlt",
            t.name
        );
        stk_catalog::schema::compiles(&t.input_schema)
            .unwrap_or_else(|e| panic!("{}: {e}", t.name));
        let entry = stk_catalog::Catalog::get(t.command).expect("entry");
        for ex in stk_catalog::contract::doc_examples(entry).unwrap_or_default() {
            stk_catalog::schema::validate(&t.input_schema, &ex.input)
                .unwrap_or_else(|v| panic!("{}: {v:?}", t.name));
        }
    }
}

/// K7: Erfolg (K03, B-5.5.2): `structuredContent` = JSON des zweiten Textblocks; erster Block eine
/// Zeile; `isError: false`.
#[tokio::test]
async fn k07_success_shape() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("vorschlagen", &["core"])), modern()).await;
    let r = call(&c, "model_get", json!({"refs": ["GE-0001"]})).await;
    assert_eq!(r.is_error, Some(false));
    let t = texts(&r);
    assert_eq!(t.len(), 2);
    assert!(
        !t[0].contains('\n') && t[0].starts_with("model.get ok"),
        "{}",
        t[0]
    );
    let parsed: Value = serde_json::from_str(&t[1]).expect("json");
    assert_eq!(parsed, structured(&r));
    // Schlüssel sortiert, kompakt.
    assert!(t[1].starts_with("{\"command\":\"model.get\""), "{}", t[1]);
    assert_eq!(structured(&r)["result"]["items"][0]["name"], "EG");
}

/// K8: Fehler (K04): `isError: true`, Code aus dem Register, `field`, `suggested_calls`.
#[tokio::test]
async fn k08_error_envelope() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("vorschlagen", &["core"])), modern()).await;
    let r = call(&c, "model_get", json!({"refs": "GE-0001"})).await;
    assert_eq!(r.is_error, Some(true));
    let e = structured(&r);
    assert_eq!(e["ok"], false);
    assert_eq!(e["error"]["code"], "E_VALIDATION");
    assert_eq!(e["error"]["field"], "/refs");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"],
        "catalog.describe"
    );
    let r = call(&c, "model_get", json!({"refs": ["GE-0404"]})).await;
    assert_eq!(structured(&r)["error"]["code"], "E_NOT_FOUND");
    assert!(
        texts(&r)[0].starts_with("model.get Fehler E_NOT_FOUND")
            || texts(&r)[0].contains("E_NOT_FOUND")
    );
}

/// K9: Nicht gelistete Befehle: `E_NOT_FOUND` mit Hinweis auf `command_execute`; der Fallback
/// führt den Befehl mit den Regeln des Zielbefehls aus (B-5.5.4).
#[tokio::test]
async fn k09_fallback_outside_profile() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("vorschlagen", &["core"])), modern()).await;
    let r = call(
        &c,
        "level_create",
        json!({"name": "1.OG", "storey_height": "3000 mm"}),
    )
    .await;
    let e = structured(&r);
    assert_eq!(e["error"]["code"], "E_NOT_FOUND");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"],
        "command.execute"
    );
    let r = call(
        &c,
        "command_execute",
        json!({"command": "level.create", "input": {"name": "1.OG", "storey_height": "3000 mm"}}),
    )
    .await;
    let ok = structured(&r);
    assert_eq!(ok["ok"], true, "{ok}");
    assert_eq!(ok["command"], "level.create");
    assert_eq!(ok["proposal"]["status"], "pending");
    let s = call(&c, "catalog_search", json!({"query": "Geschoss anlegen"})).await;
    let hits = &structured(&s)["result"]["hits"];
    let lc = hits
        .as_array()
        .and_then(|a| a.iter().find(|h| h["command"] == "level.create"))
        .expect("level.create gefunden");
    assert_eq!(lc["mcp_name"], Value::Null, "nicht im Profil core");
}

/// K10: Agent im Modus Vorschlagen: Schreiben ergibt einen Vorschlag, Übernahme braucht
/// Bestätigung (Z14 a) mit Folgeaufruf `proposal.status`.
#[tokio::test]
async fn k10_agent_proposal_needs_confirmation() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(server(&dir, &access("uebernehmen", &["core"])), modern()).await;
    let p = structured(&call(&c, "proposal_create", json!({"title": "Test"})).await);
    let id = p["proposal"]["id"].as_str().expect("id").to_string();
    let set = structured(
        &call(
            &c,
            "entity_set",
            json!({"refs": ["GE-0001"], "set": {"level": {"long_name": "Erdgeschoss"}}, "proposal_id": id}),
        )
        .await,
    );
    assert_eq!(set["proposal"]["id"], json!(id), "{set}");
    let acc = call(&c, "proposal_accept", json!({"proposal": id})).await;
    let e = structured(&acc);
    assert_eq!(e["error"]["code"], "E_CONFIRMATION_REQUIRED");
    assert_eq!(
        e["error"]["suggested_calls"][0]["command"],
        "proposal.status"
    );
    let st = structured(&call(&c, "proposal_status", json!({"proposal": id})).await);
    assert_eq!(st["result"]["status"], "pending");
    let info = structured(&call(&c, "session_info", json!({})).await);
    assert_eq!(info["result"]["principal"], "claude-test");
    assert_eq!(info["result"]["mode"], "vorschlagen");
}

/// K11: Kompatibilitätspfad 2025-11-25 mit `initialize` (K01).
#[tokio::test]
async fn k11_legacy_initialize() {
    let dir = tempfile::tempdir().expect("tmp");
    let c = connect(
        server(&dir, &access("vorschlagen", &["core"])),
        ClientLifecycleMode::Initialize,
    )
    .await;
    let info = c.peer_info().expect("peer");
    assert_eq!(
        info.server_info.as_ref().map(|s| s.name.as_str()),
        Some("struktura")
    );
    let tools = c.list_all_tools().await.expect("list");
    assert!(tools.iter().any(|t| t.name == "model_summary"));
    let r = call(&c, "model_summary", json!({"scope": "project"})).await;
    let text = structured(&r)["result"]["text"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(text.ends_with("Stand 1"), "{text}");
}

/// K12: Fremdtexte in `⟦…⟧`, ⟦ ⟧ ersetzt, unsichtbare Zeichen maskiert; `structuredContent` roh.
#[test]
fn k12_untrusted_text_marking() {
    let env = json!({
        "ok": true, "command": "x", "result": {"name": "Raum ⟦3⟧\u{200B}A"},
        "untrusted": [{"path": "/result/name", "source": "ifc:a.ifc"}]
    });
    let r = stk_adapters::mcp::to_result(&env);
    assert_eq!(structured(&r)["result"]["name"], "Raum ⟦3⟧\u{200B}A");
    let model = &texts(&r)[1];
    assert!(model.contains("\"⟦Raum [[3]]\\u200bA⟧\""), "{model}");
}

/// K13: Streamable HTTP auf Loopback: ohne oder mit falschem Token 401, fremder `Origin` 403,
/// mit Token arbeitet der Referenz-Client; Nicht-Loopback wird abgelehnt.
#[tokio::test]
async fn k13_http_token_and_origin() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().expect("tmp");
    let srv = server(&dir, &access("vorschlagen", &["core"]));
    assert!(
        serve_http(
            srv.clone(),
            "0.0.0.0:0".parse().expect("addr"),
            TOKEN.into()
        )
        .await
        .is_err()
    );
    let (addr, _h) = serve_http(srv, "127.0.0.1:0".parse().expect("addr"), TOKEN.into())
        .await
        .expect("http");
    async fn status(addr: std::net::SocketAddr, headers: &str) -> u16 {
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let mut s = tokio::net::TcpStream::connect(addr).await.expect("tcp");
        let req = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nMcp-Protocol-Version: 2025-11-25\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(req.as_bytes()).await.expect("write");
        let mut buf = vec![0u8; 64];
        let n = s.read(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf[..n])
            .split(' ')
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0)
    }
    assert_eq!(status(addr, "").await, 401);
    assert_eq!(status(addr, "Authorization: Bearer falsch\r\n").await, 401);
    let auth = format!("Authorization: Bearer {TOKEN}\r\n");
    assert_eq!(
        status(addr, &format!("{auth}Origin: http://evil.example\r\n")).await,
        403
    );
    use rmcp::transport::StreamableHttpClientTransport;
    use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
    let transport = StreamableHttpClientTransport::from_config(
        StreamableHttpClientTransportConfig::with_uri(format!("http://{addr}/mcp"))
            .auth_header(TOKEN),
    );
    let c = serve_client_with_lifecycle((), transport, modern())
        .await
        .expect("http client");
    let r = call(&c, "model_get", json!({"refs": ["GE-0001"]})).await;
    assert_eq!(structured(&r)["ok"], true);
}

/// Paket 63: headless ohne Projekt – `project_create` legt an und öffnet, danach laufen Befehle;
/// `session.open` über `command_execute`, Aufrufe mit fremder `session_id` enden abgelaufen.
#[test]
fn headless_without_project_creates_and_opens() {
    let dir = tempfile::tempdir().expect("tmp");
    let acc = access("vorschlagen", &["admin"]);
    let host = stk_core::Host::new(
        clock(),
        5,
        acc.principal.clone(),
        None,
        vec![dir.path().to_path_buf()],
    );
    let srv = StrukturaMcp::with_host(host, &acc).expect("server");
    let r = srv.call("session_info", json!({}));
    assert_eq!(r.is_error, Some(true));
    assert_eq!(structured(&r)["error"]["code"], "E_NOT_FOUND");
    let r = srv.call(
        "project_create",
        json!({"path": "neu.stk", "name": "Neu", "apply": true}),
    );
    assert_eq!(r.is_error, Some(false), "{:?}", structured(&r));
    assert!(dir.path().join("neu.stk").exists());
    let r = srv.call("session_info", json!({}));
    assert_eq!(r.is_error, Some(false), "{:?}", structured(&r));
    let r = srv.call(
        "command_execute",
        json!({"command": "session.open", "input": {"label": "Abschnitt"}}),
    );
    let sid = structured(&r)["result"]["session_id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(sid.starts_with("ses_"), "{:?}", structured(&r));
    let r = srv.call("session_info", json!({"session_id": sid}));
    assert_eq!(structured(&r)["result"]["session_id"], sid.as_str());
    let r = srv.call("session_info", json!({"session_id": "ses_fremd"}));
    assert_eq!(structured(&r)["error"]["code"], "E_SESSION_EXPIRED");
}
