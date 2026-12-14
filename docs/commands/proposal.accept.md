# proposal.accept

Vorschlag ganz übernehmen; ein Changeset = ein Undo-Schritt (C §6.5). Agenten im Modus Vorschlagen
brauchen eine Bestätigung (Z14): in der UI durch den Menschen, headless durch eine Test-Policy
(B-12.11, nur Test-Builds). Die Antwort nennt unter `result.undo` den Aufruf zum Zurücknehmen.

- Stufe uebernehmen, Seiteneffekt Modell, Meilenstein I1, Profil `core`

## Fehler

- `E_NOT_FOUND`, `E_PROPOSAL_CLOSED`, `E_PROPOSAL_CONFLICT`, `E_STALE_REVISION`,
  `E_CONFIRMATION_REQUIRED`, `E_CONFIRMATION_REJECTED`, `E_PERMISSION`

## Beispiele

```json
→ proposal_accept {"proposal": "VS-0002", "reason": "1.OG nach Schnitt A-A"}
← {"ok": true, "result": {"proposal": "VS-0002", "status": "accepted", "revision_after": 2}}
```
