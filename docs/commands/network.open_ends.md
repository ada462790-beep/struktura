# network.open_ends

Offene Enden des Netzes: alle Ports eigener Elemente (Kanäle, Formstücke, Bauteile), die mit
nichts verbunden sind. Damit findet ein Agent oder ein Mensch, wo ein Zug weitergeht oder wo
noch eine Endkappe oder ein Durchlass fehlt.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profile `lueftung_rechnen`, `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `system` (Teilsystem `SY-…` bzw.
  `subsystem:ZUL-1` oder Anlage `AN-…`), `level` (Geschoss; Zuordnung über die Höhe: das
  höchste Geschoss mit FBOK ≤ Port-Höhe).
- Antwort: `count`, `open_ends` sortiert nach Port mit `port`, `element`, `category`, `shape`,
  `d` (mm), `joint`, `gender`, `medium` (aus der Anlage), `position` (mm, Projektnull),
  `normal`, `level`, `kote` (ab FBOK des Geschosses), `system`, `status`, `connected_to`;
  `notes` nennt offene Ports an Elementen ohne Teilsystem.
- Referenzobjekte (IFC-Referenzschicht) zählen nicht; ihre Ports gehören keinem Netz.

## Fehler

- `E_VALIDATION`: `system` ist kein Teilsystem und keine Anlage, `level` ist kein Geschoss.
- `E_NOT_FOUND`: Referenz gibt es nicht.

## Beispiele

```json
→ network_open_ends {"system": "SY-0001"}
← {"ok": true, "result": {"count": 2, "open_ends": [{"port": "EL-0001.port[a]", "element": "EL-0001", "category": "duct", "shape": "round", "d": 250, "joint": "push", "gender": "female", "medium": "air", "position": [6300, 0, 13225], "normal": [0, -1, 0], "level": "3.OG", "kote": "+2'725", "system": "SY-0001", "status": "open", "connected_to": null}, {"port": "EL-0002.port[b]", "element": "EL-0002", "category": "duct", "shape": "round", "d": 250, "joint": "push", "gender": "female", "medium": "air", "position": [18000, 12000, 13225], "normal": [1, 0, 0], "level": "3.OG", "kote": "+2'725", "system": "SY-0001", "status": "open", "connected_to": null}], "notes": []}}
```
