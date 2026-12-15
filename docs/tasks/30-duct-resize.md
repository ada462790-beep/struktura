# Paket 30 (Welle C): `duct.resize` – Kanal umdimensionieren

Status: fertig zur Prüfung

## Inhalt

`duct.resize {element, size, scope?, fittings?}` (Felder vom Auftraggeber am 15.12.2026
freigegeben): neuer Ø aus der Grössenreihe; an verbundenen Enden mit altem Ø eine Reduktion aus
dem Katalog (A13-gerecht gesteckt), Kanal um die Baulänge gekürzt, Verbindungen umgehängt.
Testkatalog: neue Reduktion mit Muffe auf der grossen Seite (`test.formstueck.reduktion_muffe`).

Zusätzlich (Entscheid Auftraggeber 15.12.2026): LateralSpec ohne `edge` misst bis zur nahen
Kanalseite (`side_near`, Schema-Default), nicht mehr bis zur Achse. Angepasst in
`duct.create_polyline`, `duct.offset`, `duct.update`.

## Abnahme

- Leitbeispiel: EL-0001 von Ø 250 auf 200 → Reduktion 250/200 am Bogen, Kanal 180 mm kürzer,
  Verbindungen Bogen ↔ Reduktion ↔ Kanal, weiter 2 offene Enden, Replay bitgleich.
- Freier Kanal: nur neue Grösse. Fehler: gleiche Grösse, `scope: run`, Grösse fehlt, kein Kanal,
  `mode: none`, Muffe nötig (Ø 315), zu kurz.

Tests: `crates/stk-place/tests/resize.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: `scope: run` (Bögen und Nippel mitändern), exzentrische Reduktionen, eckige Kanäle,
Übergänge rund/eckig.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test resize`.
