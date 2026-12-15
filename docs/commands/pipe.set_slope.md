# pipe.set_slope

Gefälle eines bestehenden Rohrzugs setzen. Der Zug ist die Kette aus geraden Rohren, Bögen und
Nippeln, die über Verbindungen an `element` hängt. Die Höhe am Bezugspunkt bleibt; die übrigen
Ecken fallen bzw. steigen mit der waagrechten Lauflänge. Die Elemente behalten ID und Kurz-ID;
Achsen, Ports und Bogenlagen rechnet dieselbe Kette wie `pipe.create_polyline` neu.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `platzieren`, `hlk`
- Felder (Claude, Auftrag «alles selber», 15.12.2026): `element` (ein Rohr oder Formstück des
  Zugs), `slope` (`SlopeSpec` aus C §6.0: `value`, `anchor`, `direction`).
- `anchor`: `start` (port[a] des ersten Rohrs), `end` (port[b] des letzten Rohrs) oder einer dieser
  beiden Anschlüsse als `ConnectorRef`.
- Verbindungen nach aussen sind nur am Bezugspunkt erlaubt; dort bleibt die Lage.
- Vorerst nur einfache Ketten gleicher Richtung (wie aus einem `pipe.create_polyline`).
  Mindestgefälle nach Regelsatz (`W_SLOPE_BELOW_MIN`) folgt mit `slope_rules`.
- Antwort: `elements` (in Zugrichtung), `slope` {`value`, `ratio`, `anchor`, `direction`, `drop`},
  `vertices` (Achskoten der Ecken ab FBOK), `lengths`.

## Fehler

- `E_VALIDATION`: kein Rohr bzw. Rohrformstück, Zug mit Abzweig oder gemischter Richtung, Zug endet
  an einem Formstück (`/element`); Anker ist kein Zugende (`/slope/anchor`); Gefälle ausserhalb
  0 … 50 % (`/slope/value`).
- `E_UNIT`: Gefälle nicht lesbar.
- `E_ENUM`: `to_drain_point` (Entleerungspunkte fehlen noch).
- `E_PORT_INCOMPATIBLE`: ein Ende ausserhalb des Bezugspunkts ist angeschlossen
  (`suggested_calls`: `connector.disconnect`).
- `E_DOES_NOT_FIT`: mit dem Gefälle bräuchte der Zug andere Formstücke.

## Beispiele

```json
→ pipe_set_slope {"element": "EL-0001", "slope": {"value": "1 %", "anchor": "start", "direction": "to_end"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"elements": ["EL-0001", "EL-0003", "EL-0002"], "slope": {"value": "1 %", "ratio": 0.01, "anchor": "start", "direction": "to_end", "drop": {"value": 60.0, "unit": "mm"}}}}
```
