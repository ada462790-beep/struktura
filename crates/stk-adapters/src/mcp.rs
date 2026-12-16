//! MCP-Server (K01, B-5.3): dünne Fassade über der Sitzung. Der Adapter übersetzt nur zwischen dem
//! offiziellen Rust-SDK (`rmcp`) und dem Katalog; Fachlogik, Stufenprüfung, Validierung und
//! Bestätigungen liegen im Kern (A01). Transporte: stdio (headless) und Streamable HTTP auf
//! `127.0.0.1` mit Bearer-Token und `Origin`-Prüfung.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    Implementation, InitializeResult, ListToolsResult, PaginatedRequestParams, ServerCapabilities,
    Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde::Deserialize;
use serde_json::{Value, json};
use stk_catalog::mcp::{self as view, ToolView};
use stk_catalog::{ErrorCode, register};
use stk_core::{Host, Mode, Principal, Session};
use stk_foundation::id::Clock;

/// Gültigkeit der Tool-Liste im Client-Cache (B-5.3.2): 1 h, privat (hängt am Token).
pub const TOOLS_TTL_MS: u64 = 3_600_000;

/// Ein KI-Zugang: Prinzipal mit Stufe und Modus, Profile, Token (B-5.3.1: «Stufe und Profil im
/// Token»). Ohne Token-Datei läuft ein stdio-Start mit Stufe `lesen` und Profil `core`.
#[derive(Debug, Clone)]
pub struct Access {
    pub principal: Principal,
    pub profiles: Vec<String>,
    pub token: Option<String>,
}

/// Inhalt einer Token-Datei (JSON). Erzeugt wird sie später von `permission.create_token`
/// (nur Mensch, I1); bis dahin von Hand oder im Test.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenFile {
    pub token: String,
    /// Token-ID; zugleich Prinzipal des Undo-Stapels und Autor im Audit.
    pub principal: String,
    #[serde(default = "agent")]
    pub kind: String,
    pub level: String,
    #[serde(default = "vorschlagen")]
    pub mode: String,
    pub profiles: Vec<String>,
}

fn agent() -> String {
    "agent".into()
}
fn vorschlagen() -> String {
    "vorschlagen".into()
}

impl Access {
    /// Zugang ohne Token: Stufe `lesen`, Profil `core` (B-5.3.1).
    pub fn anonymous() -> Self {
        Access {
            principal: Principal::agent("mcp-anonym", "lesen"),
            profiles: vec!["core".into()],
            token: None,
        }
    }

    pub fn from_token_file(text: &str) -> Result<Self, String> {
        let t: TokenFile =
            serde_json::from_str(text).map_err(|e| format!("Token-Datei ungültig: {e}"))?;
        if t.token.len() < 16 {
            return Err("Token zu kurz (mindestens 16 Zeichen)".into());
        }
        if view::level_rank(&t.level) == 0 && t.level != "lesen" {
            return Err(format!("Stufe «{}» gibt es nicht (K07)", t.level));
        }
        let mut principal = match t.kind.as_str() {
            "agent" => Principal::agent(&t.principal, &t.level),
            "human" => {
                let mut p = Principal::human(&t.principal);
                p.level = t.level.clone();
                p
            }
            other => return Err(format!("Art «{other}» gibt es nicht (agent, human)")),
        };
        principal.mode = match t.mode.as_str() {
            "vorschlagen" => Mode::Vorschlagen,
            "ausfuehren" => Mode::Ausfuehren,
            other => return Err(format!("Modus «{other}» gibt es nicht (K08)")),
        };
        view::profile_entries(&t.profiles).map_err(|e| e.to_string())?;
        Ok(Access {
            principal,
            profiles: t.profiles,
            token: Some(t.token),
        })
    }
}

/// Der Server: ein Host je Prozess (B-5.3.2: der Shim öffnet beim Start das Projekt und die
/// Standardsitzung; weitere Sitzungen über `session.open`, Paket 63).
pub struct StrukturaMcp<C: Clock + Clone + Send + 'static> {
    session: Arc<Mutex<Host<C>>>,
    tools: Arc<Vec<ToolView>>,
    profiles: Vec<String>,
}

impl<C: Clock + Clone + Send + 'static> std::fmt::Debug for StrukturaMcp<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StrukturaMcp")
            .field("tools", &self.tools.len())
            .field("profiles", &self.profiles)
            .finish()
    }
}

impl<C: Clock + Clone + Send + 'static> Clone for StrukturaMcp<C> {
    fn clone(&self) -> Self {
        StrukturaMcp {
            session: self.session.clone(),
            tools: self.tools.clone(),
            profiles: self.profiles.clone(),
        }
    }
}

impl<C: Clock + Clone + Send + 'static> StrukturaMcp<C> {
    /// Baut den Server; die Profilgrenze (K02) wird hier geprüft.
    pub fn new(session: Session<C>, access: &Access) -> Result<Self, String> {
        let host = Host::from_session(session, 0x6d63_7000);
        Self::with_host(host, access)
    }

    /// Baut den Server über einem Host (auch ohne offenes Projekt, nur headless).
    pub fn with_host(mut host: Host<C>, access: &Access) -> Result<Self, String> {
        let tools = view::tools_for(&access.profiles, &access.principal.level)
            .map_err(|e| e.to_string())?;
        host.set_principal(access.principal.clone());
        host.set_profiles(access.profiles.clone());
        Ok(StrukturaMcp {
            session: Arc::new(Mutex::new(host)),
            tools: Arc::new(tools),
            profiles: access.profiles.clone(),
        })
    }

    /// Die gelisteten Tools (sortiert).
    pub fn tool_views(&self) -> &[ToolView] {
        &self.tools
    }

    /// Ein Tool-Aufruf als fertiges MCP-Ergebnis (K03). Öffentlich für Tests und den RPC-Adapter.
    pub fn call(&self, tool: &str, args: Value) -> CallToolResult {
        let envelope = match self.command_for(tool) {
            Ok(command) => {
                let mut session = match self.session.lock() {
                    Ok(s) => s,
                    Err(poisoned) => poisoned.into_inner(),
                };
                match session.call(command, args) {
                    Ok(env) => env,
                    Err(env) => env,
                }
            }
            Err(env) => env,
        };
        to_result(&envelope)
    }

    /// Toolname → Befehl. Nicht gelistete Tools enden mit `E_NOT_FOUND` und Hinweis auf
    /// `catalog_search`/`command_execute` (B-5.5.4); die Stufe prüft der Kern.
    fn command_for(&self, tool: &str) -> Result<&'static str, Value> {
        if let Some(t) = self.tools.iter().find(|t| t.name == tool) {
            return Ok(t.command);
        }
        let reg = register::from_mcp_name(tool);
        if let Some(r) = reg
            && self.profiles.iter().any(|p| register::in_profile(r, p))
            && let Some(e) = stk_catalog::Catalog::get(&r.name)
        {
            // Im Profil, aber wegen der Stufe nicht gelistet: der Kern antwortet mit E_PERMISSION.
            return Ok(e.name);
        }
        let mut err = stk_catalog::CommandError::new(
            ErrorCode::E_NOT_FOUND,
            format!("Werkzeug «{tool}» ist in diesem Zugang nicht gelistet"),
        );
        err = match reg {
            Some(r) => err
                .hint(format!(
                    "«{}» liegt ausserhalb des Profils; über command_execute aufrufen.",
                    r.name
                ))
                .suggest("command.execute", json!({"command": r.name, "input": {}})),
            None => err.suggest("catalog.search", json!({"query": tool})),
        };
        Err(err.envelope())
    }
}

/// Hülle → MCP-Ergebnis (B-5.5.2): `structuredContent` roh, `content` = Zusammenfassung +
/// kompaktes JSON mit sortierten Schlüsseln und markierten Fremdtexten.
pub fn to_result(envelope: &Value) -> CallToolResult {
    let content = vec![
        ContentBlock::text(view::summary(envelope)),
        ContentBlock::text(view::model_json(envelope)),
    ];
    let mut r = if envelope["ok"] == json!(true) {
        CallToolResult::success(content)
    } else {
        CallToolResult::error(content)
    };
    r.structured_content = Some(envelope.clone());
    r
}

fn object(v: &Value) -> Arc<serde_json::Map<String, Value>> {
    Arc::new(v.as_object().cloned().unwrap_or_default())
}

/// Katalog-Sicht → SDK-Typ.
pub fn to_tool(t: &ToolView) -> Tool {
    let ann = ToolAnnotations::new()
        .read_only(t.hints.read_only)
        .destructive(t.hints.destructive)
        .idempotent(t.hints.idempotent)
        .open_world(t.hints.open_world);
    let mut tool = Tool::new(
        t.name.clone(),
        t.description.clone(),
        object(&t.input_schema),
    )
    .with_raw_output_schema(object(&t.output_schema))
    .with_annotations(ann);
    tool.meta = Some(rmcp::model::MetaObject::from(t.meta.clone()));
    tool
}

impl<C: Clock + Clone + Send + Sync + 'static> ServerHandler for StrukturaMcp<C> {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("struktura", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Struktura: KI-natives BIM/CAD für Gebäudetechnik. Jede Änderung ist ein Vorschlag \
                 (VS-…); zuerst proposal_create, dann proposal_id in jedem Aufruf. Lage nur über \
                 Referenzen, nie über Koordinaten. Befehle ausserhalb der Liste: catalog_search → \
                 command_execute.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let mut r = ListToolsResult::with_all_items(self.tools.iter().map(to_tool).collect());
        r.ttl_ms = Some(TOOLS_TTL_MS);
        r.cache_scope = Some(CacheScope::Private);
        Ok(r)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let args = Value::Object(request.arguments.unwrap_or_default());
        Ok(self.call(&request.name, args).into())
    }
}

/// stdio-Transport (headless, B-5.3.1). Läuft, bis der Client die Verbindung schliesst.
pub async fn serve_stdio<C: Clock + Clone + Send + Sync + 'static>(
    server: StrukturaMcp<C>,
) -> Result<(), String> {
    use rmcp::ServiceExt;
    let running = server
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|e| e.to_string())?;
    running.waiting().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Streamable HTTP auf einer Loopback-Adresse mit Bearer-Token (B-5.3.1). Liefert die gebundene
/// Adresse (Port 0 = zufällig) und den Server-Task.
pub async fn serve_http<C: Clock + Clone + Send + Sync + 'static>(
    server: StrukturaMcp<C>,
    addr: SocketAddr,
    token: String,
) -> Result<(SocketAddr, tokio::task::JoinHandle<()>), String> {
    use rmcp::transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    };
    if !addr.ip().is_loopback() {
        return Err(format!(
            "{addr}: nur Loopback-Adressen (127.0.0.1, ::1); Fernzugriff kommt mit dem Projektserver (I3)"
        ));
    }
    let config = StreamableHttpServerConfig::default()
        .with_allowed_origins(["http://127.0.0.1:*", "http://localhost:*", "http://[::1]:*"])
        .enforce_origin_validation();
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let token = Arc::new(format!("Bearer {token}"));
    let app = axum::Router::new()
        .nest_service("/mcp", service)
        .layer(axum::middleware::from_fn(
            move |req: axum::extract::Request, next: axum::middleware::Next| {
                let token = token.clone();
                async move { bearer(req, next, &token).await }
            },
        ));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("{addr}: {e}"))?;
    let bound = listener.local_addr().map_err(|e| e.to_string())?;
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok((bound, handle))
}

/// Vergleich in konstanter Zeit, damit die Antwortzeit das Token nicht verrät.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn bearer(
    req: axum::extract::Request,
    next: axum::middleware::Next,
    expected: &str,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let ok = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .is_some_and(|v| same(v.as_bytes(), expected.as_bytes()));
    if ok {
        next.run(req).await
    } else {
        (
            axum::http::StatusCode::UNAUTHORIZED,
            [(axum::http::header::WWW_AUTHENTICATE, "Bearer")],
            "Token fehlt oder ist falsch",
        )
            .into_response()
    }
}
