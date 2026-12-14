# level.create

Geschoss oder Geschossstapel anlegen (B-9.3). Gespeichert wird die Höhenquelle: `fbok` (fix ab
Projektnull) oder `storey_height` (verkettet ab dem Geschoss darunter), nie die abgeleitete Kote.
Längen nach A08: Zahl = mm oder String mit Einheit. Kurz-ID `GE-…`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `architektur`
- Eingabefelder freigegeben vom Auftraggeber am 14.12.2026 (docs/tasks/09)

## Fehler

- `E_VALIDATION`: weder oder beide von `fbok`/`storey_height`; Name oder Reihenfolge existiert schon;
  verkettete Höhe ohne Geschoss darunter.
- `E_UNIT`: Länge ohne lesbare Einheit.

## Beispiele

```json
→ level_create {"name": "1.OG", "storey_height": "3200 mm", "floor_build_up": "120 mm"}
← {"ok": true, "proposal": {"id": "VS-0003", "status": "pending"}, "result": {"levels": ["GE-0002"]}}
```

```json
→ level_create {"stack": {"from": "1.OG", "to": "3.OG", "storey_height": ["3200 mm", "3000 mm"]}, "fbok": "3200 mm", "dry_run": true}
```
