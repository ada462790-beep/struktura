# Paket 65: Planstil Lüftung (PDF und SVG)

Status: fertig (PR), Fortsetzung in weiteren Paketen

## Ziel

Pläne sollen aussehen wie die Montage- und Einlagepläne des Auftraggebers. Auslöser: Rückmeldung
zum ersten Beispiel-PDF (Kanal als dicker blauer Balken, «das Schlechteste»).

## Abnahme

- Kanäle/Rohre zweilinig, schwarze Kontur 0,35, farbige Fläche nach Teilsystem, Achse
  strichpunktiert 0,13, Dämmung gestrichelt, Bögen mit echtem Radius, Flexrohre mit Querstrichen.
- Beschriftung «Teilsystem Ø UK» parallel zum Kanal, UK ab FBOK in m.
- Architektur hellgrau, Räume ohne Füllung, keine Kurz-IDs der Referenz im Plan.
- Plankopf: Objekt, Gewerk, Plan; Format, Projekt-Nr., Massstab, Plan, Planart (rot), Index.
- `view.create_plan` mit `plan_type` und `revision`; `view.render_svg {"style": "plan"}`.

## Übergabenotiz

- **Fertig:** `crates/stk-place/src/planstil.rs`, Zeichenliste mit Linienart und gedrehtem Text
  (`svg.rs`), PDF-Ausgabe mit Strichmustern, gedrehtem Text, Füllfarben, neuem Plankopf
  (`pdf.rs`); Projektname/-nummer über `Services`. Tests `plan_pdf.rs`, Einheitstests in
  `planstil.rs`.
- **Annahmen:** Farben nach DIN 1946-1 und den Vorbildplänen (zwei Systeme rot/gelb); Zuordnung
  Zuluft rot / Abluft gelb beim Auftraggeber zu bestätigen. Gewerkzeile fest «BKP 244
  Lüftungsanlage» bis Büro-Einstellungen kommen. Flexrohr erkannt am Katalogtyp/Generator
  («flex»); im Testkatalog gibt es noch kein Flexrohr.
- **Nachtrag Paket 66:** Mass von der nächsten parallelen Wandfläche (eigene und Referenzwände,
  bis 6 m) zur Achse des längsten geraden Abschnitts, auf einem Drittel der Länge; blau.
- **Offen** (Reihenfolge aus der Stilanalyse): ganze Massketten (mehrere Masse in Reihe,
  Achsraster), Positionen mit
  Tabelle (Art/Fabrikat/Typ/Menge), Durchlass-/Gerätesymbole aus Hersteller-IFC, Hinweis-Box,
  Etappenlinien, Umfahrzonen, Architektur-Hintergrund aus DWG/PDF, Firmenblock im Plankopf.
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test plan_pdf --lib`; PDF ansehen.
