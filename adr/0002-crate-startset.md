# ADR-0002 Crate-Startset

Status: angenommen, 14.12.2026 (Paket 4)

Zwölf Crates nach D-2 plus `apps/cli` und `xtask`. Die erlaubte Abhängigkeitsrichtung steht als
Tabelle in `xtask/src/main.rs` (`LAYERS`) und wird mit `cargo xtask layercheck` in CI geprüft.
Abweichung von D-2: `stk-ifc` darf `stk-geom` nutzen (Meshes der Referenzschicht, A20).
Ein Crate wird erst ab 15'000 Zeilen oder an einer Worker-/FFI-Grenze geteilt (A29), jeweils per ADR.
