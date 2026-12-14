# entity.set

Komponentenwerte oder den Namen einer oder mehrerer Entitäten ändern. Je Komponente ein JSON Merge
Patch (RFC 7396): Felder ersetzen, `null` entfernt ein Feld, Listen werden ganz ersetzt.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `core`

## Fehler

- `E_NOT_FOUND`: Referenz nicht auflösbar.
- `E_VALIDATION`: nichts zu ändern.

## Beispiele

```json
→ entity_set {"refs": ["GE-0001"], "set": {"level": {"long_name": "Erdgeschoss"}}}
← {"ok": true, "proposal": {"id": "VS-0003", "status": "pending"}, "diff": {"created": 0, "modified": 1, "deleted": 0}}
```

```json
→ entity_set {"refs": ["level:EG"], "name": "EG", "set": {"level": {"floor_build_up": 0.1}}, "reason": "Bodenaufbau nach Plan"}
```
