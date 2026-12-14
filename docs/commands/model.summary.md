# model.summary

Deterministische Textzusammenfassung je Projekt oder Geschoss (B-5.8.2, Detailstufen 1 und 2). Der
Text kommt aus Vorlagen des Kerns, nie aus einem Sprachmodell; der Stand steht in der letzten Zeile.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Anlagen als `scope` folgen mit den Anlagen (`system.*`).

## Wann verwenden

Zur Orientierung, bevor einzelne Entitäten mit `model_query` oder `model_get` gelesen werden.

## Fehler

- `E_NOT_FOUND`: Geschoss unbekannt.
- `E_VALIDATION`: `scope` ist weder `project` noch ein Geschoss.

## Beispiele

```json
→ model_summary {"scope": "project"}
← {"ok": true, "result": {"text": "Projekt: 1 Entitäten, 0 Beziehungen\nGeschosse: GE-0001 EG ±0.00\nInhalt: level 1\nStand 1"}}
```

```json
→ model_summary {"scope": "level:EG"}
```
