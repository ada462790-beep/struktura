# proposal.list

Offene und entschiedene Vorschläge mit Titel, Autor, Status und Umfang (erzeugt, geändert, gelöscht),
sortiert nach Kurz-ID, paginiert (C §1.6).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`

## Wann verwenden

Um eigene offene Vorschläge wiederzufinden, bevor ein neuer geöffnet wird.

## Fehler

- `E_VALIDATION`: unbekannter Status.
- `E_CURSOR_STALE`: Stand hat sich seit dem Cursor geändert.

## Beispiele

```json
→ proposal_list {"status": "pending"}
← {"ok": true, "result": {"total": 1, "items": [{"id": "VS-0002", "title": "level.create", "status": "pending", "created": 1}]}}
```
