# ADR-0001 Werkzeugkette

Status: angenommen, 14.12.2026 (Paket 1)

| Werkzeug | Pin | Geprüft | Quelle |
|---|---|---|---|
| Rust | 1.97.0 (`rust-toolchain.toml`) | 14.12.2026 | `rustc --version` in der Entwicklungsumgebung (2d8144b78 2026-07-07) |
| Rust-Edition | 2024 | 14.12.2026 | Workspace `Cargo.toml` |
| Cargo-Resolver | 3 | 14.12.2026 | Workspace `Cargo.toml` |
| serde_json | 1.x mit `preserve_order`, `float_roundtrip` | 14.12.2026 | `float_roundtrip` ist nötig, damit kanonisches JSON beim Wiedereinlesen bitgleich bleibt (Test `canonical_is_stable_through_reparse`) |
| uuid | 1.x mit `v7` | 14.12.2026 | `Cargo.lock` |
| blake3 | 1.x | 14.12.2026 | `Cargo.lock` |
| Node, pnpm, Tauri | noch nicht gepinnt | – | ab G4e (D-5) |
| Python, IfcOpenShell | noch nicht gepinnt | – | ab Paket 12 (D-5) |
| Manifold, OCCT | noch nicht gepinnt | – | ab Paket 17 bzw. Bedarf I1 (D-5) |
| MCP-SDK (`rmcp`) | noch nicht gepinnt | – | Paket 10, Entscheid in Paket 11 |

Regel: Wechsel der Rust-Version nur per ADR, höchstens einmal je Quartal. Alle «noch nicht gepinnt» werden
im jeweiligen Paket gegen die offizielle Quelle geprüft und hier mit Datum eingetragen.
