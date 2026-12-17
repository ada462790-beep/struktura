# Paket 36 (Welle D): `duct.create` – ein Kanalstück

Status: fertig zur Prüfung

## Inhalt

`duct.create` mit dem Schema aus C §6.0.4 (wie `duct.create_polyline`, genau zwei Punkte). Der
Planer prüft die Punktzahl und nutzt dieselbe Kette (`load_kit`, `plan`) wie der Kanalzug; damit
gelten Höhenbezug, Seite, Verbinder nach A13 und Kollisionswarnungen unverändert.

Welle D (Pakete 36–43) hat Claude am 15.12.2026 selbst gewählt (Auftraggeber: «Mach einfach alles
bis am Schluss selber»): duct.create, level.list, model.measure, view.section_text,
network.describe, network.rebuild_topology, entity.align, library.load.

## Abnahme

- Gerades Stück 3000 mm, Achse +13'000, keine Formstücke, Replay bitgleich.
- Drei Punkte → `E_VALIDATION` (`/route/points`); Typ fehlt; Grösse nicht in der Reihe.

Tests: `crates/stk-place/tests/ductcreate.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Keine eigene Logik: Änderungen am Kanalzug gelten automatisch auch hier.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test ductcreate`.
