# Paket 61: view.create_plan

Status: fertig (PR)

## Ziel

`view.create_plan` aus C (I1, vorschlagen, Profil plan): Ansicht `PL-…` für Grundriss oder
Deckenspiegel mit Massstab und Ausschnitt; Grundlage für `pdf.export`.

## Abnahme

- Ansicht speichert nur Einstellungen; gezeichnet wird immer aus dem aktuellen Modell.
- Antwort mit Ausdehnung, kleinstem passendem Papierformat und Zählung.
- `view.render_svg` zeigt eigene Räume (Nummer, Name, Fläche) und eigene Wände (Umriss).
- Fehler: Name doppelt (`/name`), Geschoss unbekannt.

## Übergabenotiz

- **Fertig:** `crates/stk-place/src/plan.rs`; `svg.rs` in eine Zeichenliste (`Drawing`/`Shape`/
  `Prim`) und die SVG-Ausgabe getrennt, damit SVG und PDF dieselbe Zeichnung nutzen; Räume und
  eigene Wände im Plan. Tests `crates/stk-place/tests/plan_pdf.rs`, Doku.
- **Annahmen:** Felder nach Auftrag «alles selber». Massstäbe 1:20/50/100/200. Deckenspiegel
  zeichnet vorerst denselben Inhalt wie der Grundriss (von oben gesehen); eine eigene
  Deckenspiegel-Darstellung (Decke schneiden, Auslässe hervorheben) folgt mit der Planlegende.
  Papier A4–A0 quer, 10 mm Rand.
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test plan_pdf --test svg`.
