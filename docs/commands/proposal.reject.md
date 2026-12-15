# proposal.reject

Offenen Vorschlag verwerfen, mit Begründung. Das ist eine Geste des Menschen im Review-Panel
(X18); ein Agent zieht eigene Vorschläge mit `proposal.withdraw` zurück.

- Stufe uebernehmen, Seiteneffekt Vorschlag, Meilenstein I1, kein MCP-Profil
- Felder: `proposal` (`VS-…`), `reason` (Pflicht, 1–500 Zeichen, C §1.4). Die Begründung steht im
  Audit-Eintrag `proposal.reject`.
- Das Modell bleibt unverändert; der Vorschlag hat danach den Status `rejected`.
- Antwort: `proposal`, `status`, `author` (wer den Vorschlag gemacht hat), `reason`.

## Fehler

- `E_NOT_FOUND`: Vorschlag gibt es nicht.
- `E_PROPOSAL_CLOSED`: Vorschlag ist schon übernommen, zurückgezogen oder verworfen.
- `E_VALIDATION`: Begründung fehlt oder ist leer.
- `E_PERMISSION`: Aufruf durch einen Agenten (Hinweis auf `proposal.withdraw`) oder zu tiefe Stufe.

## Beispiele

```json
→ proposal_reject {"proposal": "VS-0002", "reason": "Geschosshöhe laut Schnitt 3200 mm"}
← {"ok": true, "proposal": {"id": "VS-0002", "status": "rejected"}, "result": {"proposal": "VS-0002", "status": "rejected", "author": "claude", "reason": "Geschosshöhe laut Schnitt 3200 mm"}}
```
