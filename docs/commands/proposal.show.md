# proposal.show

Vorschlag mit Titel, Status, Basis, Befehlen und Diff-Zusammenfassung. Freigabe-Einheiten
(`units[]`), Prüfresultate und Bestätigungsgründe kommen mit den Prüfern und der UI dazu.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`

## Wann verwenden

Vor `proposal_accept` oder nach `E_PROPOSAL_CLOSED`, um den Inhalt zu prüfen.

## Fehler

- `E_NOT_FOUND`: Vorschlag unbekannt.

## Beispiele

```json
→ proposal_show {"proposal": "VS-0002"}
← {"ok": true, "result": {"id": "VS-0002", "status": "pending", "diff": {"created": 1, "modified": 0, "deleted": 0}}}
```
