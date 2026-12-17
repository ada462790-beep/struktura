# pipe.create

Ein gerades Rohrstück zwischen zwei Punkten bzw. Anschlüssen anlegen. Schema wie
`pipe.create_polyline` (C §6.0.4 mit `slope`), aber mit genau zwei Punkten.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `hlk`, `platzieren`
- Felder aus C §6.0.4: `type`, `size`, `system`, `route` (zwei Punkte), `insulation`,
  `fittings`, `slope`.
- Antwort: gemeinsame Ausgabe der Platzierbefehle (C §6.0.3) plus `slope`.
- Mehr als zwei Punkte: `pipe.create_polyline` verwenden.

## Fehler

- `E_VALIDATION`: nicht genau zwei Punkte (`/route/points`), Typ ist kein Rohr (`/type`),
  Teilsystem ist kein Rohrnetz (`/system`).
- `E_UNIT`, `E_ENUM`, `E_DOES_NOT_FIT`: Gefälle wie `pipe.create_polyline`.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ fehlt bzw. hat die Grösse nicht.

## Beispiele

```json
→ pipe_create {"type": "lib:test.press.rohr", "size": "32", "system": "SY-0002", "route": {"points": [{"xyz": ["1000 mm", "5000 mm", "0 mm"]}, {"xyz": ["4000 mm", "5000 mm", "0 mm"]}], "height": {"edge": "bottom", "datum": "DE-0001.uk", "offset": "-300 mm"}}, "slope": {"value": "5 ‰", "anchor": "end", "direction": "to_start"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"elements": ["EL-0001"], "fittings": [], "slope": {"value": "5 ‰", "ratio": 0.005, "anchor": "end", "direction": "to_start", "drop": {"value": 15.0, "unit": "mm"}}}}
```
