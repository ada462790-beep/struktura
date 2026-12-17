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
- **Nachtrag Paket 67:** Positionskreis an jedem Bauteil, Positionstabelle (Pos, Art, Fabrikat,
  Typ, Grösse, Menge) über dem Plankopf; `positions` in den Antworten von `pdf.export` und
  `view.render_svg`. Gruppierung nach Art, Typname, Grösse, Hersteller (Claude-Entscheid).
  Volumenstrom am Symbol statt Kurz-ID.
- **Nachtrag Paket 68:** Ein Strang = gerade Stücke gleichen Teilsystems, gleichen Ø, gleicher
  Achse und Höhe mit Lücken ≤ 2 m; nur das längste Stück wird beschriftet und vermasst
  (`planstil::quiet_runs`). Volumenstrom rechts neben dem Bauteil statt über dem Kanal.
- **Nachtrag Paket 69:** Durchlass schwarz in Frontplattengrösse mit «Ø160  125 m³/h», Gerät
  ohne Kreuz, Raumstempel oben im Raum. Kategorie aus dem geladenen Katalogtyp.
- **Nachtrag Paket 70:** `annotation.place` (Register I2, Profile leer) mit `text`, `note`
  (rote Box), `stage_line` (rote strichpunktierte Etappenlinie). Anmerkungen stehen in der
  Ansicht (`view.annotations`), Bezug `PL-….annotation[n]` – keine eigene Entität, weil A
  kein Kurz-ID-Präfix für Anmerkungen kennt (Claude-Entscheid). `view.render_svg` zeigt sie nicht
  (hat keine Ansicht als Eingabe).
- **Nachtrag Paket 71:** `dxf.import` (Register I2) mit eigenem ASCII-DXF-Leser (`dxf.rs`),
  Unterlage `UL-…` mit Linien-Blob, hellgrau im Plan. 3D-DXF: Schnitt (`cut`) oder Draufsicht.
  Geprüft lokal mit der Nova-3D-DXF des Auftraggebers (109 303 3DFACE, 108 k Kanten, Import 3,3 s,
  PDF 0,8 s); die Datei kommt nicht ins Repo. Session lädt Unterlagen-Blobs für Planer vor.
- **Nachtrag Paket 72:** DXF-Leser mit ELLIPSE und Textausrichtung (TEXT 72/73 mit 11/21,
  MTEXT 71; links ausgerichtete Texte um die halbe Breite versetzt, weil Pläne Text mittig setzen).
  Geprüft lokal mit dem Architekten-DWG des Auftraggebers (mit LibreDWG `dwg2dxf` als lokalem
  Werkzeug nach DXF gewandelt, nicht im Repo, nicht gelinkt): 8061 Elemente, 0,3 s; Wände, Türen,
  Sanitär, Treppe, Raumstempel und Masse kommen sauber. DWG direkt (`dwg.import`, I3) bleibt offen.
- **Offen** (Reihenfolge aus der Stilanalyse): ganze Massketten (mehrere Masse in Reihe,
  Achsraster, ein Mass je Strang), Durchlass-/Gerätesymbole aus Hersteller-IFC, Hinweis-Box,
  Etappenlinien, Umfahrzonen, Architektur-Hintergrund aus DWG/PDF, Firmenblock im Plankopf.
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test plan_pdf --lib`; PDF ansehen.
