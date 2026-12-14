# proposal.withdraw

Eigenen offenen Vorschlag zurückziehen (Zustand `withdrawn`). Rückweg des Agenten neben
`history.undo` für eigene übernommene Changesets (A05).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `core`

## Fehler

- `E_NOT_FOUND`, `E_PROPOSAL_CLOSED`, `E_PERMISSION` (fremder Vorschlag)

## Beispiele

```json
→ proposal_withdraw {"proposal": "VS-0002"}
← {"ok": true, "proposal": {"id": "VS-0002", "status": "withdrawn"}}
```
