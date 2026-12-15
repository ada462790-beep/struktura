# connector.list

Ports einer oder mehrerer Entitäten mit Form, Dimension, Verbindungsart, Geschlecht, Medium,
Lage und Status (offen oder verbunden mit welchem Gegenport).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `refs` (mindestens eine Entität: Kurz-ID,
  `kategorie:name` oder UUID), `status` (`all` Standard, `open`, `connected`).
- Antwort: `count`, `items` in der Reihenfolge von `refs` und der Ports am Element, je Port
  dieselben Felder wie bei `network.open_ends` (`port`, `element`, `category`, `shape`, `d`,
  `joint`, `gender`, `medium`, `position`, `normal`, `level`, `kote`, `system`, `status`,
  `connected_to` = «EL-0001.port[b]» oder `null`).

## Fehler

- `E_VALIDATION`: `refs` leer, `status` unbekannt.
- `E_NOT_FOUND`: Referenz gibt es nicht, oder die Entität hat keine Anschlüsse (`/refs/<i>`).

## Beispiele

```json
→ connector_list {"refs": ["EL-0003"]}
← {"ok": true, "result": {"count": 2, "items": [{"port": "EL-0003.port[a]", "element": "EL-0003", "category": "fitting", "shape": "round", "d": 250, "joint": "push", "gender": "male", "medium": "air", "position": [6300, 11710, 13225], "normal": [0, -1, 0], "level": "3.OG", "kote": "+2'725", "system": "SY-0001", "status": "connected", "connected_to": "EL-0001.port[b]"}, {"port": "EL-0003.port[b]", "element": "EL-0003", "category": "fitting", "shape": "round", "d": 250, "joint": "push", "gender": "male", "medium": "air", "position": [6590, 12000, 13225], "normal": [1, 0, 0], "level": "3.OG", "kote": "+2'725", "system": "SY-0001", "status": "connected", "connected_to": "EL-0002.port[a]"}]}}
```
