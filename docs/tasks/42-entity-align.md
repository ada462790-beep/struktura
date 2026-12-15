# Paket 42 (Welle D): `entity.align` – an Referenz ausrichten

Status: fertig zur Prüfung

## Inhalt

`entity.align {refs, height?, lateral?}` (Felder von Claude am 15.12.2026 im Auftrag «alles
selber» festgelegt; Typen aus C §6.0). Das erste Element (gerader, waagrechter Kanal) bestimmt den
Versatz aus `HeightSpec`/`LateralSpec`; alle Elemente der Auswahl wandern mit (Logik aus
`entity.move`, dafür `movable()`/`move_ops()` herausgelöst). Gerade, waagrechte Kanäle, die die
Angabe danach treffen, erhalten die Bindung in `run.height` bzw. `run.lateral`.

## Abnahme

- Leitzug (3 Elemente) von OK −50 auf OK −150 unter UK DE-0001: Versatz −100 mm, beide Kanäle
  gebunden, Bogen mitverschoben, Replay bitgleich.
- Kanal entlang y: Seite nahe 375 mm vor Achse B → Achse x = 5500, Seitenbindung gespeichert.
- Fehler: nichts auszurichten, Bogen als Messelement, nicht parallel → `E_VALIDATION`; Verbindung
  nach aussen → `E_PORT_INCOMPATIBLE`; Kanal auf der Bezugslinie → `E_AMBIGUOUS_REF`.

Tests: `crates/stk-place/tests/align.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Drehen auf «parallel» (Kanal schräg zur Wand), Kollisionsprüfung der neuen Lage.
`entity.move` verhält sich unverändert (Tests grün).
