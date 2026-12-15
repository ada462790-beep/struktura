# proposal.create

Leeren, benannten Vorschlag öffnen. Folgebefehle hängen sich mit `proposal_id` an; so entsteht ein
Vorschlag je Aufgabe statt vieler Ein-Befehl-Vorschläge (K11).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `core`
- `apply: true` ist nicht erlaubt (ein leerer Vorschlag wird nicht übernommen).

## Wann verwenden

Als erster Schritt jeder Aufgabe, die mehr als einen schreibenden Befehl braucht.

## Fehler

- `E_VALIDATION`: `title` fehlt oder `apply: true`.
- `E_PERMISSION`: Stufe `lesen`.

## Beispiele

```json
→ proposal_create {"title": "Geschosse Neubau", "scope": "project"}
← {"ok": true, "proposal": {"id": "VS-0003", "status": "pending"}, "result": {"proposal": "VS-0003", "title": "Geschosse Neubau"}}
```
