# system.create

Anlage anlegen (Lüftung, Heizung, Kälte, Sanitär; B-8.2.2). Kurz-ID `AN-…`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `lueftung_rechnen`,
  `lueftung_planen`, `hlk`
- Eingabefelder freigegeben vom Auftraggeber am 15.12.2026: `name` (eindeutig), `medium`
  (`air`, `water`, `glycol`, `refrigerant`, `wastewater`, `drinking_water`), `classification`
  (optional, Codes nach F09, z. B. `{"bkp": "244"}`).
- Antwort: `id`, `name`. Ansprache danach mit der Kurz-ID oder `system:<Name>`.

## Fehler

- `E_VALIDATION`: Name gibt es schon (`/name`), unbekanntes Feld oder Medium.

## Beispiele

```json
→ system_create {"name": "Lüftung", "medium": "air", "classification": {"bkp": "244"}}
← {"ok": true, "proposal": {"id": "VS-0003", "status": "pending"}, "result": {"id": "AN-0001", "name": "Lüftung"}, "next": ["proposal_accept", "system_create_subsystem"]}
```
