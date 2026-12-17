# fitting.update

Winkel, Radius oder Typ eines gesetzten Bogens ändern. Der Bogen bleibt am verbundenen Ende
(Treiberport) und in seiner Ebene; der freie Ausgang wandert mit.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `element`, `params` (`angle`, `radius`),
  `type` (anderer Bogentyp gleicher Grösse).
- Der Winkel muss in der Winkelreihe des Typs liegen, der Radius ist der Katalogradius; sonst
  `E_NO_FITTING` mit den verfügbaren Werten.
- Nur mit freiem Ausgang: Sind beide Enden verbunden, lehnt der Befehl ab.
- Umfang Paket 32: Bögen (rund). Andere Arten (Reduktion, T-Stück, Übergang) folgen.
- Antwort: `element`, `changed`, `angle`, `ports_open` (der freie Ausgang), `outlet` (neue Lage
  und Richtung).

## Fehler

- `E_VALIDATION`: nichts zu ändern, Element ist kein Bogen.
- `E_NO_FITTING`: Winkel nicht in der Reihe, anderer Radius.
- `E_PORT_INCOMPATIBLE`: beide Enden verbunden.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ fehlt bzw. hat die Grösse nicht.

## Beispiele

```json
→ fitting_update {"element": "EL-0002", "params": {"angle": "45°"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"element": "EL-0002", "changed": ["angle"], "angle": "45°", "ports_open": ["EL-0002.port[b]"], "outlet": {"position": [1101.51, 5245.06, 13000.0], "normal": [0.707106781, 0.707106781, 0.0]}}}
```
