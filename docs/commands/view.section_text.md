# view.section_text

Schnitt entlang einer Linie als Text: je geschnittenem Objekt ein Band mit Station entlang der
Linie und Höhen. So sieht ein Agent ohne Bild, was über und neben einem Kanal liegt.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profile `lueftung_planen`, `architektur`,
  `plan`, `platzieren`
- Felder (von Claude am 15.12.2026 im Auftrag festgelegt): `from`, `to` (`PointRef`, nur die Lage
  zählt), `depth` (Sichttiefe je Seite, Standard 0 mm = nur Geschnittenes).
- Antwort: `length`, `depth`, `items[]` (`ref`, `category`, `layer` = `reference` oder `model`,
  `s` = Station von–bis in mm ab `from`, `z` = UK/OK in mm ab Projektnull, `kote` ab FBOK des
  Geschosses) und `text[]` (eine Zeile je Band). Sortiert nach Station, dann Höhe.
- Gerechnet auf Hüllquadern (Referenzobjekte aus der Geometrie, Kanäle aus Achse und Ø,
  Formstücke und Bauteile aus ihren Ports); Polygone der echten Kontur folgen.

## Fehler

- `E_VALIDATION`: Schnittlinie kürzer als 1 mm.
- `E_NOT_FOUND`: Achse oder Bezug unbekannt.

## Beispiele

```json
→ view_section_text {"from": {"xyz": ["0 mm", "2000 mm", "0 mm"]}, "to": {"xyz": ["3000 mm", "2000 mm", "0 mm"]}}
← {"ok": true, "result": {"length": 3000.0, "depth": 0.0, "items": [{"ref": "DE-0001", "category": "slab", "layer": "reference", "s": [0.0, 3000.0], "z": [13400.0, 13650.0], "kote": ["+2'900", "+3'150"]}, {"ref": "EL-0001", "category": "duct", "layer": "model", "s": [875.0, 1125.0], "z": [12875.0, 13125.0], "kote": ["+2'375", "+2'625"]}], "text": ["DE-0001 slab: s 0–3000 mm, UK +2'900 OK +3'150", "EL-0001 duct: s 875–1125 mm, UK +2'375 OK +2'625"]}}
```
