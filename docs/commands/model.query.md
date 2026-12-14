# model.query

Entitäten per JSON-Vorfilter suchen, paginiert mit Facetten (C §1.6, B-5.8.3). Vorfilter: `category`,
`ids`, `level` (über `contained_in`), `system` (über `part_of`, auch mittelbar), `type` (über
`type_of`), `ref_model` (`"own"` = eigene Entitäten). Ausgabe sortiert nach Kategorie und Kurz-ID.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- `where` (CEL-Nachfilter, B-4) folgt mit Arbeitspaket 14; bis dahin `E_VALIDATION`.
- `fields` beschränkt jede Zeile auf JSON-Pointer, z. B. `["/id", "/name", "/level/order"]`.
- Cursor sind an den Stand gebunden; nach einer Übernahme `E_CURSOR_STALE`.

## Wann verwenden

Für Mengen («alle Geschosse», «alle Kanäle im 3.OG»). Für einzelne bekannte Referenzen `model_get`.

## Fehler

- `E_NOT_FOUND`: Referenz im Filter unbekannt.
- `E_CURSOR_STALE`: Stand hat sich seit dem Cursor geändert.
- `E_VALIDATION`: unbekannter Filter oder `where` (noch nicht verfügbar).

## Beispiele

```json
→ model_query {"filter": {"category": "level"}, "fields": ["/id", "/name"], "limit": 20}
← {"ok": true, "result": {"total": 1, "returned": 1, "items": [{"id": "GE-0001", "name": "EG"}], "next_cursor": null}}
```
