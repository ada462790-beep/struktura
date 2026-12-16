# space.create

Legt einen Raum an: entweder aus einem Umriss (`boundary`) oder aus einem Punkt im Raum
(`point`). Mit `point` sucht der Kern den geschlossenen Bereich zwischen den Wänden des Geschosses
(eigene Wände aus `wall.create` und Wände der Referenzschicht). Der Umriss liegt exakt auf den
Wandflächen (Raster 10 mm, Ecken an die Wandkanten eingerastet).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `architektur`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `level`: Geschoss, z. B. `level:EG`.
  - genau eines von `boundary` (3–500 PointRef nach C §6.0, ohne Wiederholung des ersten Punkts)
    oder `point` (PointRef im Raum).
  - `name`, `number?` (eindeutig im Projekt), `height?` (lichte Höhe ab FBOK; ohne Angabe bis
    FBOK des nächsten Geschosses).
- Nutzung (SIA 2024) setzt später `space.set_usage` (I2).
- Antwort: `id`, `name`, `number`, `level`, `area` (m², 2 Stellen), `perimeter`, `height`,
  `volume` (m³), `corners`, `boundary` (gegen den Uhrzeigersinn), `source` (`boundary`/`point`).

## Fehler

- `E_SPACE_NOT_CLOSED`: keine Wände, Punkt ausserhalb, oder der Bereich ist offen; die Meldung
  nennt die ungefähre Lage der Lücke.
- `E_VALIDATION`: kein Geschoss, Punkt in einer Wand, Umriss überschneidet sich, beides oder
  keines von `boundary`/`point`, Raumnummer doppelt, Höhe fehlt im obersten Geschoss.
- `E_UNIT`: Länge ohne Einheit.

## Beispiele

```json
→ space_create {"level": "level:3.OG", "name": "Technik", "number": "3.001", "height": "2600 mm", "boundary": [{"xyz": ["0 mm", "0 mm", "0 mm"]}, {"xyz": ["4000 mm", "0 mm", "0 mm"]}, {"xyz": ["4000 mm", "3000 mm", "0 mm"]}, {"xyz": ["0 mm", "3000 mm", "0 mm"]}]}
← {"ok": true, "result": {"id": "RM-0001", "name": "Technik", "number": "3.001", "level": "3.OG", "area": {"value": 12.0, "unit": "m2"}, "perimeter": "14000 mm", "height": "2600 mm", "volume": {"value": 31.2, "unit": "m3"}, "corners": 4, "source": "boundary"}}
```
