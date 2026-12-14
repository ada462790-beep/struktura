# Paket 4: Crate-Skelett und Layercheck

Status: erledigt (14.12.2026)
Woche (Vollzeit): 2

## Inhalt

**Crate-Skelett und Layercheck:** 12 Crates nach D-2, `xtask layercheck` über `cargo metadata`

## Abnahme

Eine absichtlich verbotene Abhängigkeit lässt CI scheitern

## Übergabenotiz

12 Crates + CLI + xtask. `cargo xtask layercheck` prüft die Richtung; Test mit verbotener Abhängigkeit manuell durchgeführt.
