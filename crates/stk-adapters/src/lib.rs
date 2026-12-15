//! MCP-, RPC- und Tauri-Adapter (nur Uebersetzung, keine Fachlogik).
//!
//! Paket 10: MCP-Server (Feature `mcp`). RPC und Tauri folgen mit der UI.

#[cfg(feature = "mcp")]
pub mod mcp;

/// Systemuhr: nur in Adaptern; der Kern bekommt die Uhr injiziert (Determinismus).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl stk_foundation::id::Clock for SystemClock {
    fn now_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Startwert für IDs aus Uhr und Prozess-ID.
pub fn seed() -> u64 {
    use stk_foundation::id::Clock;
    SystemClock.now_ms() ^ u64::from(std::process::id()).rotate_left(32)
}

/// Hängt die Hilfsprozesse an eine Sitzung (A14): den IFC-Worker (`ifc.inspect`, später
/// `ifc.import`). Er startet erst beim ersten Aufruf; Konfiguration über `STK_IFCD_*`.
pub fn attach_workers<C: stk_foundation::id::Clock + Clone>(session: &mut stk_core::Session<C>) {
    session
        .services
        .extensions
        .insert(stk_ifc::EXTENSION.into(), stk_ifc::extension_from_env());
}
