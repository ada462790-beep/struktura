# entity.delete

Entitäten löschen. Beziehungen werden im selben Vorschlag gelöst; Abhängige stehen in
`result.dependents`. Geschosse nur leer oder mit `policy: "move_to:GE-…"`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `core`

## Fehler

- `E_NOT_FOUND`: Referenz nicht auflösbar.
- `E_VALIDATION`: Geschoss nicht leer und keine `policy`.

## Beispiele

```json
→ entity_delete {"refs": ["GE-0001"]}
← {"ok": true, "proposal": {"id": "VS-0003", "status": "pending"}, "diff": {"created": 0, "modified": 0, "deleted": 1}}
```
