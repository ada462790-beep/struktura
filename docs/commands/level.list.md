# level.list

Geschosse mit Höhen und Bezügen, von unten nach oben.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `architektur`
- Felder: keine (von Claude am 15.12.2026 im Auftrag festgelegt; die Liste ist immer vollständig).
- Antwort `levels[]`: `id`, `name`, `long_name` (falls gesetzt), `order`, `fbok` und `rbok` (mm ab
  Projektnull), `floor_build_up`, `binding` (`fix` oder `chained` = verkettet über Geschosshöhe),
  `storey_height` (bis zum nächsten Geschoss, beim obersten `null`), `uk_abh` (falls gesetzt,
  relativ FBOK), `named[]` (`name`, `rel_fbok`, `z` ab Projektnull) und `kote` (m, Schweizer
  Schreibweise).

## Fehler

- `E_VALIDATION`: unbekanntes Feld.

## Beispiele

```json
→ level_list {}
← {"ok": true, "result": {"levels": [{"id": "GE-0003", "name": "UG1", "order": -1, "fbok": -3000.0, "rbok": -3000.0, "floor_build_up": 0.0, "binding": "fix", "storey_height": 3000.0, "named": [], "kote": "−3.00", "long_name": "Untergeschoss"}, {"id": "GE-0001", "name": "EG", "order": 0, "fbok": 0.0, "rbok": -120.0, "floor_build_up": 120.0, "binding": "fix", "storey_height": 3200.0, "named": [{"name": "UK abgehängte Decke", "rel_fbok": 2600.0, "z": 2600.0}], "kote": "±0.00"}, {"id": "GE-0002", "name": "1.OG", "order": 1, "fbok": 3200.0, "rbok": 3200.0, "floor_build_up": 0.0, "binding": "chained", "storey_height": null, "named": [], "kote": "3.20", "uk_abh": 2700.0}]}}
```
