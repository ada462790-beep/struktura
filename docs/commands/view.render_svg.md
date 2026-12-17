# view.render_svg

Grundriss eines Geschosses als vereinfachtes SVG mit Kurz-IDs (K06). Gedacht, damit ein Agent
oder ein Mensch die Lage schnell sieht; massgebend bleiben Modell und Pläne.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `level` (Geschoss),
  `area` {from, to} (zwei Ecken als `PointRef`, nur x/y zählen), `labels` (Standard `true`),
  `reference` (Standard `true`), `style` (`plan` Standard seit Paket 100: Planstil wie `pdf.export`
  im Massstab 1:50, das Bild für Menschen; `schema`: einlinige Prüfansicht mit Kurz-IDs, nur zum
  Nachsehen von Kennungen).
- Inhalt: eigene Elemente zwischen FBOK des Geschosses und FBOK des nächsten Geschosses:
  Kanäle als Linie mit Ø als Strichbreite, Rohre ebenso (Klasse `pipe`, Gefälle hinter der
  Kennung), Linien mindestens 30 mm breit, Formstücke als Linienzug durch ihre Ports, Bauteile
  als Quadrat (mindestens 100 mm). Eigene Räume (`space.create`) als Fläche mit Nummer, Name und
  Fläche, eigene Wände (`wall.create`) als Umriss. Referenzschicht: Wände und Stützen als Fläche, Unterzüge
  gestrichelt. Decken und Dächer erscheinen nicht.
- Koordinaten in mm, auf 1 mm gerundet, y nach oben (im SVG gespiegelt), Reihenfolge Räume, Wände,
  Unterzüge, Kanäle, Formstücke, Bauteile, je nach Kurz-ID. Gleicher Stand → gleiches SVG.
- Antwort: `level`, `unit`, `view_box` [x_min, y_min, x_max, y_max], `counts`, `refs`,
  `positions` (nur `style: "plan"`: Positionen der Bauteile wie in `pdf.export`), `svg`.

## Fehler

- `E_NOT_FOUND`: Geschoss oder Punktbezug unbekannt.
- `E_VALIDATION`: `level` ist kein Geschoss; Ausschnitt ohne Fläche.

## Beispiele

```json
→ view_render_svg {"level": "GE-0001", "labels": false, "style": "schema"}
← {"ok": true, "result": {"level": "EG", "unit": "mm", "view_box": [0, 0, 1000, 1000], "counts": {"ducts": 0, "pipes": 0, "fittings": 0, "parts": 0, "walls": 0, "beams": 0, "spaces": 0}, "refs": [], "positions": [], "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 -1000 1000 1000\" data-level=\"EG\" data-unit=\"mm\">…</svg>"}}
```
