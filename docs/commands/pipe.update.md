# pipe.update

Ein gerades Rohr ändern: Höhenbezug, Seitenbezug, Dämmung, Typ oder Nennweite. Höhe, Seite,
Dämmung und Typ rechnet dieselbe Logik wie `duct.update`, die Nennweite dieselbe wie
`duct.resize` (an verbundenen Enden mit anderem Ø eine Reduktion aus dem Katalog).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `hlk`, `platzieren`
- Felder (Claude, Auftrag «alles selber», 15.12.2026): `element`, `height?` (`HeightSpec`),
  `lateral?` (`LateralSpec`), `insulation?` (`InsulationSpec`, `null` = entfernen), `type?`,
  `size?` (`SizeSpec`, allein angeben), `fittings?` (`FittingPolicy`).
- Höhe und Seite nur an waagrechten Rohren; geneigte Züge mit `pipe.set_slope`.
- Verschiebt die Änderung ein verbundenes Ende, lehnt der Befehl ab.
- Antwort: wie `duct.update` bzw. `duct.resize`.

## Fehler

- `E_VALIDATION`: kein gerades Rohr (`/element`), geneigtes Rohr bei Höhe/Seite, `size` zusammen
  mit anderen Änderungen (`/size`), nichts zu ändern.
- `E_SIZE_NOT_IN_SERIES`, `E_TYPE_NOT_FOUND`: Nennweite bzw. Typ fehlt im Katalog.
- `E_PORT_INCOMPATIBLE`: verbundenes Ende würde sich verschieben.
- `E_NO_FITTING`: keine passende Reduktion im Katalog.

## Beispiele

```json
→ pipe_update {"element": "EL-0001", "height": {"edge": "axis", "datum": "DE-0001.uk", "offset": "-300 mm"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"element": "EL-0001", "changed": ["height"], "heights": [{"element": "EL-0001", "edge": "axis", "envelope": "body", "z": {"value": 2600.0, "unit": "mm"}}]}}
```
