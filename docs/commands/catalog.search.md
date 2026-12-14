# catalog.search

Befehle per Volltext suchen. Durchsucht Name und Zweck aller Befehle aus dem Register, auch solche,
die noch nicht implementiert sind (`implemented: false`). Ein Suchwort trifft auch als Teil eines
längeren Worts («Kanal» findet «Kanalzug»).

- Stufe: lesen, Seiteneffekt: keiner, Meilenstein I1, Profil `core`
- `mcp_name` ist `null`, wenn der Befehl nicht im Profil des Zugangs liegt; dann über
  `catalog_describe` → `command_execute` aufrufen (B-5.5.4).

## Wann verwenden

Wenn das passende Werkzeug nicht in der Werkzeugliste steht oder unklar ist, welcher Befehl eine
Aufgabe erledigt. Liegt ein Treffer im Profil, das Werkzeug direkt verwenden.

## Fehler

- `E_VALIDATION`: `query` fehlt oder ist leer, `top_k` ausserhalb 1–50.

## Beispiele

```json
→ catalog_search {"query": "Kanalzug entlang Achse platzieren", "top_k": 3}
← {"ok": true, "result": {"hits": [
     {"command": "duct.create_polyline", "mcp_name": null, "summary": "…", "level": "vorschlagen",
      "effect": "Vorschlag", "milestone": "I1", "implemented": false, "input_schema": null}]}}
```

```json
→ catalog_search {"query": "Befehl beschreiben"}
```
