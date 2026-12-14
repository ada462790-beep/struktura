# catalog.describe

Vollständige Beschreibung eines Befehls: Zweck, Stufe, Seiteneffekt, Meilenstein, Profile,
Ein- und Ausgabeschema und Beispiele. Nimmt den Befehlsnamen (`duct.create_polyline`) oder den
MCP-Toolnamen (`duct_create_polyline`).

- Stufe: lesen, Seiteneffekt: keiner, Meilenstein I1, Profil `core`
- Für noch nicht implementierte Befehle sind `input_schema`, `output_schema` und `version` `null`.

## Fehler

- `E_VALIDATION`: `command` fehlt.
- `E_NOT_FOUND`: unbekannter Befehl; `hint` nennt ähnliche Befehle, `suggested_calls` enthält
  `catalog_describe` für die ähnlichsten und `catalog_search`.

## Beispiele

```json
→ catalog_describe {"command": "catalog.search"}
← {"ok": true, "result": {"command": "catalog.search", "mcp_name": "catalog_search", "implemented": true}}
```

```json
→ catalog_describe {"command": "duct_create_polyline"}
```
