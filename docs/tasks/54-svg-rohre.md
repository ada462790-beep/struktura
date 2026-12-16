# Paket 54 (Welle G): Rohre im Grundriss (`view.render_svg`)

Status: fertig zur Prüfung

## Inhalt

- Rohre als eigene Klasse `pipe` (rot), Zähler `counts.pipes`, Gefälle hinter der Kennung.
- Linien mindestens 30 mm breit, damit kleine Rohre sichtbar bleiben (einlinig); ab Ø 30 mm
  massstäblich wie bisher. Kanäle sind davon nicht betroffen (Ø ≥ 100 mm).
- Von Claude im Auftrag «alles selber» festgelegt.

## Abnahme

- Rohrzug Ø 22 mm mit 1 %: 2 Rohre, 1 Formstück, 0 Kanäle; Strich 30 mm; Text «EL-0001 1 %».
- Bisherige SVG-Tests unverändert grün.

Tests: `crates/stk-place/tests/svg.rs` (5).

## Übergabenotiz

Nicht drin: Fliessrichtungspfeil, Formstücke im Rohrnetz in Rohrfarbe, Höhenkoten an Rohren.
