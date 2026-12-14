# history.undo

Letztes eigenes übernommenes Changeset rückgängig machen (inverses Changeset, B-4.13). Agenten nennen
das Changeset ausdrücklich (`changeset`, aus `result.undo` von `proposal_accept`); fremde Changesets
→ `E_PERMISSION`. Hat inzwischen jemand anderes die Elemente geändert, wird nichts still
zurückgenommen (`E_PROPOSAL_CONFLICT`).

- Stufe uebernehmen, Seiteneffekt Modell, Meilenstein I1, Profil `admin`

## Fehler

- `E_NOT_FOUND` (nichts rückgängig zu machen), `E_PERMISSION`, `E_PROPOSAL_CONFLICT`, `E_VALIDATION`

## Beispiele

```json
→ history_undo {}
← {"ok": true, "result": {"revision_after": 3}}
```
