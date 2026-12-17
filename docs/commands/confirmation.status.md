# confirmation.status

Status einer Bestätigungsanfrage mit Export-Handle. Ein Agent fragt damit nach, nachdem er
`E_CONFIRMATION_REQUIRED` mit `confirmation_id` bekommen hat.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Felder: `confirmation` (`BS-…`), `wait_s?` (0–30). Der Kern antwortet sofort (deterministisch,
  ohne Warten); das Warten übernimmt der Adapter.
- Antwort wie ein Eintrag aus `confirmation.list`; `export` ist nach dem Entscheid
  `{"state": "done", "result": …}` oder `{"state": "failed", "error": {code, message}}`.

## Fehler

- `E_NOT_FOUND`: Anfrage gibt es nicht (Folgeaufruf `confirmation.list`).
- `E_VALIDATION`: `confirmation` passt nicht zum Muster `BS-0001` (Schema).

## Beispiele

```json
→ confirmation_status {"confirmation": "BS-0001", "wait_s": 30}
← {"ok": true, "result": {"confirmation": "BS-0001", "kind": "export", "command": "ifc.export", "status": "pending", "reasons": ["file_export"]}}
```
