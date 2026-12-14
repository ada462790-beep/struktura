# Paket 5: Foundation

Status: erledigt (14.12.2026)
Woche (Vollzeit): 2

## Inhalt

**Foundation:** in `stk-foundation` die Module `id` (UUIDv7 mit injizierbarem Takt, Kurz-ID, GlobalId), `units` (Parser A08 inkl. `Ø250`, `400x200`, `DN32`, ‰/%, vorzeichenbehaftete Längen), `canon` (kanonisches JSON, BLAKE3)

## Abnahme

Property-Tests: Round-Trip Einheiten; kanonische Serialisierung stabil über 10'000 Zufallsobjekte; Golden-Hashes eingecheckt

## Übergabenotiz

`stk-foundation`: `id` (deterministischer UUIDv7-Generator mit injiziertem Takt, Kurz-ID, IFC-GlobalId inkl. Round-Trip), `units` (A08: Einheiten, `Ø250`, `400x200`, `DN32`, ‰/%, Schweizer Tausender-Apostroph, JSON-Formen, Quantisierung 0,01 mm), `canon` (kanonisches JSON, BLAKE3, Golden-Hash). 18 Tests inkl. Property-Tests (10'000 Fälle für kanonisches JSON). Offen: Grössen wie `Ø250` mit Toleranzklassen, Formatierung nach Feld-Standardeinheit aus `numbers.toml`.
