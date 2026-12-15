# Paket 43 (Welle D): `library.load` – Katalogtypen versioniert ins Projekt

Status: fertig zur Prüfung

## Inhalt

`library.load {types, update?}` (Felder von Claude am 15.12.2026 im Auftrag «alles selber»
festgelegt). Je Typ entsteht eine Entität der Kategorie `type` ohne Kurz-ID (R11) mit der
Komponente `catalog_type` = {ref, key, catalog, version, trust, hash, doc, catalog_doc}. Gleicher
Hash → `unchanged`; anderer Hash → `outdated` mit Anzahl betroffener Bauteile, übernommen nur mit
`update: true` (A25, als Vorschlag).

## Abnahme

- Zwei Typen laden, erneut laden → `unchanged`; Replay bitgleich.
- Bibliothek auf Version 0.2 (geänderter Typname): ohne `update` gemeldet (`used_by` 1), mit
  `update` übernommen, danach `unchanged` 0.2; Replay bitgleich.
- Fehler: unbekannter Typ → `E_TYPE_NOT_FOUND` (`/types/0`), leere Liste → `E_VALIDATION`.

Tests: `crates/stk-place/tests/libload.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Platzierbefehle lesen Massdaten weiter direkt aus der Bibliothek, nicht aus dem
Projektstand. Der Umstieg (Typ im Projekt hat Vorrang, fehlt er, wird er beim Platzieren
mitgeladen) ist ein eigenes Paket, weil er alle Platzierbefehle berührt. `used_by` zählt
`catalog_item.type` = `lib:<key>` exakt.
