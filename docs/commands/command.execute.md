# command.execute

Beliebigen Katalogbefehl per Name ausführen, auch ausserhalb des eigenen Profils (B-5.5.4).
Validierung, Stufe, Bestätigung und Audit sind die des Zielbefehls; die Antwort ist seine Hülle.

- Stufe lesen (massgebend ist der Zielbefehl), Seiteneffekt wie Zielbefehl, Meilenstein I1, Profil `core`
- Als MCP-Tool immer `destructiveHint: true`.

## Wann verwenden

Nur wenn `catalog_search` einen Befehl mit `mcp_name: null` liefert. Liegt der Befehl im Profil, das
Werkzeug direkt verwenden.

## Fehler

- `E_NOT_FOUND`: Befehl unbekannt oder noch nicht implementiert.
- `E_VALIDATION`: Eingabe des Zielbefehls ungültig (`field` beginnt mit `/input`).
- `E_PERMISSION`: Stufe reicht für den Zielbefehl nicht.

## Beispiele

```json
→ command_execute {"command": "model.get", "input": {"refs": ["GE-0001"]}}
← {"ok": true, "command": "model.get", "result": {"items": [{"id": "GE-0001", "category": "level", "name": "EG"}]}}
```
