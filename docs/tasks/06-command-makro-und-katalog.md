# Paket 6: `#[command]`-Makro und Katalog

Status: offen
Woche (Vollzeit): 2–3

## Inhalt

**`#[command]`-Makro und Katalog:** serde/schemars, Prüfung gegen `commands.toml` beim Build, Export `catalog.json`, Envelope und Fehler-Envelope (K03/K04), `catalog.search`/`catalog.describe`; `schemas/place/v1.json` aus C §6.0.2 eingecheckt

## Abnahme

Befehl ohne Registereintrag ist ein Compile-Fehler; `catalog.json` validiert; Kontrakttest-Generator erzeugt Tests (1) und (2) aus B-12.2.1; die Beispiele aus C §6.0 validieren gegen das Platzier-Schema
