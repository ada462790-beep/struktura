# duct.create

Ein gerades Kanalstück zwischen zwei Punkten bzw. Anschlüssen anlegen. Schema wie
`duct.create_polyline` (C §6.0.4), aber mit genau zwei Punkten; Höhe über `route.height`
(`HeightSpec`), Seite über `route.lateral`, Verbinder nach A13.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `lueftung_planen`, `platzieren`
- Felder aus C §6.0.4: `type`, `size`, `system`, `route` (zwei Punkte), `roll`, `insulation`,
  `fittings`.
- Antwort: gemeinsame Ausgabe der Platzierbefehle (C §6.0.3): `elements`, `fittings`,
  `connectors`, `ports_open`, `heights`, `lengths`.
- Mehr als zwei Punkte: `duct.create_polyline` verwenden.

## Fehler

- `E_VALIDATION`: nicht genau zwei Punkte (`/route/points`).
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ fehlt bzw. hat die Grösse nicht.
- Übrige Fehler wie `duct.create_polyline` (z. B. `E_PORT_INCOMPATIBLE` an einem Anschluss).

## Beispiele

```json
→ duct_create {"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001", "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["1000 mm", "4000 mm", "0 mm"]}], "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-400 mm"}}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"elements": ["EL-0001"], "lengths": [{"element": "EL-0001", "axis": {"value": 3000.0, "unit": "mm"}, "cut": {"value": 3000.0, "unit": "mm"}, "joints_estimated": 0}]}}
```
