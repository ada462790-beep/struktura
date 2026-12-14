# model.get

Eine oder mehrere Entitäten mit ihren Komponenten lesen (B-5.8.1, Detailstufe 4). `format:
"detailed"` ergänzt UUID, Komponentenversionen und Referenzmodell; `fields` beschränkt die Ausgabe.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`

## Wann verwenden

Wenn die Referenzen bekannt sind (z. B. aus `model_query`) und Details gebraucht werden.

## Fehler

- `E_NOT_FOUND`: Referenz unbekannt (`field` zeigt auf den Eintrag in `refs`).
- `E_AMBIGUOUS_REF`: Name passt auf mehrere Entitäten; Kurz-ID verwenden.

## Beispiele

```json
→ model_get {"refs": ["GE-0001"], "fields": ["/id", "/name", "/level/order"]}
← {"ok": true, "result": {"items": [{"id": "GE-0001", "name": "EG", "level": {"order": 0}}]}}
```

```json
→ model_get {"refs": ["level:EG"], "format": "detailed"}
```
