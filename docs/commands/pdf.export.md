# pdf.export

Gibt eine Ansicht `PL-…` als PDF aus: massstäblich, mittig auf dem Blatt, mit Rahmen und
Plankopf nach Vorbild der Montagepläne (Objekt, «BKP 244 Lüftungsanlage», Plan; Format,
Projekt-Nr., Massstab, Plan, Planart rot, Index; Modellstand).

Planstil: Architektur hellgrau, Kanäle und Rohre zweilinig mit schwarzer Kontur, farbiger Fläche
nach Teilsystem (Zuluft rot, Abluft gelb, Aussenluft grün, Fortluft braun, Umluft orange; Vorlauf
rot, Rücklauf blau, Kondensat violett) und strichpunktierter Achse; Dämmung gestrichelt; Bögen
mit echtem Radius; Flexrohre mit Querstrichen; Beschriftung «Teilsystem Ø UK» parallel zum Kanal
(UK ab FBOK in m); Masslinie blau von der nächsten parallelen Wandfläche zur Achse jedes
geraden, achsparallelen Kanals ab 1 m (Mass in mm ohne Einheit, Schrägstriche an den Enden);
Liegen mehrere gerade Stücke desselben Teilsystems mit gleichem Ø auf einer Achse (z. B. zwischen
zwei Klappen, Lücken bis 2 m), wird nur das längste beschriftet und vermasst. Raumstempel oben im Raum. Luftdurchlass als schwarz gefülltes Quadrat in
Frontplattengrösse (Spalte `b` des geladenen Katalogtyps) mit «Ø» des Anschlusses, Gerät als Umriss
ohne Kreuz, übrige Bauteile (Klappen, Ventile) als Umriss mit Kreuz. Bauteile mit
Positionskreis (Ø 6 mm, Hinweisstrich) und Volumenstrom rechts neben dem Symbol, darüber dem
Plankopf die Positionstabelle «Pos, Art, Fabrikat, Typ, Grösse, Menge». Gleicher Katalogtyp und
gleiche Grösse ergeben eine Position; nummeriert nach Art, Typ und Grösse. Name und Fabrikat
kommen aus dem ins Projekt geladenen Katalogtyp (`library.load`), sonst stehen Typschlüssel und
«–». Strichstärken in mm auf Papier: Kontur 0,35, Dämmung 0,18, Achse 0,13;
Schrift 2,0 mm. Struktura schreibt das PDF
selbst (Vektoren, Standardschrift Helvetica), ohne fremde Bibliothek. Gleicher Modellstand ergibt
dieselben Bytes.

- Stufe vorschlagen, Seiteneffekt Datei, Job, Meilenstein I1, Profile `plan`, `interop`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `view`: Ansicht aus `view.create_plan`.
  - `path`: Zieldatei `.pdf` im Projektordner.
  - `paper?`: `A4`–`A0` quer; ohne Angabe das kleinste Format, auf das der Plan passt.
- Ohne `apply` nur Bericht, mit `apply` wird die Datei geschrieben. Agenten brauchen dafür eine
  Bestätigung (`E_CONFIRMATION_REQUIRED` mit `confirmation_id`, Z14 d).
- Antwort: `path`, `view`, `paper`, `scale`, `bytes`, `pdf_hash`, `positions` (je Position
  `pos`, `art`, `manufacturer`, `type`, `size`, `count`, `refs`), `counts`.

## Fehler

- `E_VALIDATION`: `view` ist keine Ansicht, Plan passt nicht auf das Papier (Hinweis mit
  Mindestformat), falsche Dateiendung.
- `E_PERMISSION`: Pfad ausserhalb des Projektordners.
- `E_CONFIRMATION_REQUIRED`: Agent ohne Bestätigung.
- `E_EXPORT_FAILED`: Datei nicht schreibbar.

## Beispiele

```json
→ pdf_export {"view": "PL-0001", "path": "3og-lueftung.pdf"}
← {"ok": true, "result": {"path": "3og-lueftung.pdf", "view": "PL-0001", "paper": "A1", "scale": "1:50"}}
```
