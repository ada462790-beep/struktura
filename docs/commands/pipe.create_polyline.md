# pipe.create_polyline

Einen Rohrzug aus `route` anlegen. Schema wie `duct.create_polyline` (C §6.0.4) plus Gefälle
`slope` (`SlopeSpec`). Bögen, Nippel, Schnittlängen und Kollision rechnet dieselbe Kette wie bei
den Kanälen; der Katalogtyp muss Kategorie `pipe` haben, die Elemente bekommen Kategorie `pipe`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `platzieren`, `hlk`
- Felder aus C §6.0.4: `type`, `size`, `system`, `route`, `insulation`, `fittings`, `slope`.
  `roll` gibt es bei Rohren nicht.
- `system` ist ein Rohrnetz-Teilsystem (`VL`, `RL`, `KON`); Luft-Teilsysteme werden abgewiesen.
- Gefälle: `slope.value` als `"1 %"` oder `"10 ‰"` (grösser 0, höchstens 50 %). Die Höhenbindung
  aus `route.height` gilt am Bezugspunkt `anchor` (`start`, `end` oder Anfangs-/Endanschluss);
  die übrigen Punkte fallen (`to_end`, `flow`) bzw. steigen (`to_start`) mit der waagrechten
  Lauflänge. `flow` nimmt vorerst die Zugrichtung als Fliessrichtung an (Hinweis in `notes`).
  Liegt ein angeschlossener Port nicht auf der Gefällelinie: `E_DOES_NOT_FIT`.
- Antwort: gemeinsame Ausgabe der Platzierbefehle (C §6.0.3) plus `slope` {`value`, `ratio`,
  `anchor`, `direction`, `drop`}.

## Fehler

- `E_VALIDATION`: Typ ist kein Rohr (`/type`), Teilsystem ist kein Rohrnetz (`/system`),
  Gefälle ausserhalb 0 … 50 % (`/slope/value`), Anker ist kein Endanschluss (`/slope/anchor`).
- `E_UNIT`: Gefälle nicht lesbar (`/slope/value`).
- `E_ENUM`: `to_drain_point` (braucht Entleerungspunkte, folgt mit `pipe.set_slope`).
- `E_DOES_NOT_FIT`: Anschluss liegt nicht auf der Gefällelinie.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES` und die übrigen Fehler wie `duct.create_polyline`.

## Beispiele

```json
→ pipe_create_polyline {"type": "lib:test.press.rohr", "size": "20", "system": "SY-0002", "route": {"points": [{"xyz": ["1000 mm", "1000 mm", "0 mm"]}, {"xyz": ["5000 mm", "1000 mm", "0 mm"]}, {"xyz": ["5000 mm", "3000 mm", "0 mm"]}], "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-200 mm"}}, "slope": {"value": "1 %", "anchor": "start", "direction": "to_end"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"elements": ["EL-0001", "EL-0002"], "fittings": [{"id": "EL-0003", "kind": "bend", "angle": "90°", "type": "lib:test.press.bogen", "size": "20"}], "slope": {"value": "1 %", "ratio": 0.01, "anchor": "start", "direction": "to_end", "drop": {"value": 60.0, "unit": "mm"}}}}
```
