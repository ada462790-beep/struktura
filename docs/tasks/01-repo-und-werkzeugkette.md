# Paket 1: Repo und Werkzeugkette

Status: erledigt (14.12.2026)
Woche (Vollzeit): 1

## Inhalt

**Repo und Werkzeugkette:** Monorepo nach D-2, `rust-toolchain.toml`, Workspace, `.editorconfig`, ADR-0001 mit den geprüften Pins aus D-5, GitHub Actions Stufe Woche 1 (D-6)

## Abnahme

Leerer Workspace baut auf Linux in CI unter 5 min; lokal `cargo xtask check-fast` grün; ADR-0001 nennt jede Version mit Prüfdatum und Quelle

## Übergabenotiz

Workspace, Toolchain-Pin Rust 1.97.0, CI (fmt, clippy, test, layercheck) angelegt. ADR-0001 enthält nur die bereits genutzten Pins; Node/Tauri/Python/IfcOpenShell/Manifold/MCP werden in ihren Paketen gepinnt. `cargo-deny`, `nextest` folgen, sobald CI läuft.
