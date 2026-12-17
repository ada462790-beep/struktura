# Paket 48 (Welle E): `view.render_svg` – Grundriss als SVG

Status: fertig zur Prüfung

## Inhalt

`view.render_svg {level, area?, labels?, reference?}` als Leser in `stk-place/src/svg.rs`
(Felder von Claude im Auftrag «alles selber» festgelegt). Eigene Elemente maßstäblich,
Referenzschicht als Umrisse, deterministische Ausgabe.

## Abnahme

- Leitzug auf 3.OG: 2 Kanäle, 1 Bogen, Wand WD-0001, Unterzug TR-0001; Strichbreite = Ø 250;
  zweimal gerendert gleich. Sichtprüfung: Kanal 300 mm neben Wandachse, Bogen, Unterzug
  gestrichelt (PNG lokal geprüft).
- Ausschnitt 0/0–8000/6000 ohne Referenz und Beschriftung: nur EL-0001, kein `<text>`.
- Fehler: kein Geschoss, Ausschnitt ohne Fläche (`E_VALIDATION`), unbekannt (`E_NOT_FOUND`).

Tests: `crates/stk-place/tests/svg.rs` (3, IFC-Worker). Mit `STK_SVG_OUT=<ordner>` schreibt der
erste Test das SVG zum Ansehen.

## Übergabenotiz

Vereinfachungen: Bogen als Sehne durch die Ports (kein Kreisbogen), Bauteile als Quadrat, keine
Dämmung, keine Höhenkoten im Bild. `pdf.export` und echte Pläne (`view.create_plan`) bauen
später auf einer eigenen Planableitung auf, nicht auf diesem SVG.
