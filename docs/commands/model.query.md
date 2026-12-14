# model.query

Entitäten per JSON-Vorfilter suchen, paginiert mit Facetten (C §1.6, B-5.8.3). Vorfilter: `category`,
`ids`, `level` (über `contained_in`), `system` (über `part_of`, auch mittelbar), `type` (über
`type_of`), `ref_model` (`"own"` = eigene Entitäten). Ausgabe sortiert nach Kategorie und Kurz-ID.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- `where`: CEL-Nachfilter nach `stk-cel v1` (B-4.5, ADR-0004) auf den Treffern des Vorfilters, z. B.
  `has(e.segment) && e.segment.flow > q('500 m3/h')`. Grössen mit `q("…")`, Referenzen mit
  `ref("…")`, fehlende Komponenten mit `has(…)` abfangen. Kostengrenze 10'000 Einheiten je Entität.
- `fields` beschränkt jede Zeile auf JSON-Pointer, z. B. `["/id", "/name", "/level/order"]`.
- Cursor sind an den Stand gebunden; nach einer Übernahme `E_CURSOR_STALE`.

## Wann verwenden

Für Mengen («alle Geschosse», «alle Kanäle im 3.OG»). Für einzelne bekannte Referenzen `model_get`.

## Fehler

- `E_NOT_FOUND`: Referenz im Filter unbekannt.
- `E_CURSOR_STALE`: Stand hat sich seit dem Cursor geändert.
- `E_VALIDATION`: unbekannter Filter; `where` mit Syntax-, Einheiten- oder Kostenfehler (Meldung mit
  Spalte) oder Laufzeitfehler bei einer Entität (Meldung mit Kurz-ID).

## Beispiele

```json
→ model_query {"filter": {"category": "level"}, "fields": ["/id", "/name"], "limit": 20}
← {"ok": true, "result": {"total": 1, "returned": 1, "items": [{"id": "GE-0001", "name": "EG"}], "next_cursor": null}}
```

```json
→ model_query {"filter": {"category": "level"}, "where": "e.name != 'EG'", "fields": ["/id", "/name"]}
```
