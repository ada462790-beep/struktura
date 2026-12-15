# system.create_subsystem

Teilsystem einer Lüftungsanlage anlegen (ZUL/ABL/AUL/FOL/UML; B-8.2.2). Kurz-ID `SY-…`, Beziehung
`part_of` zur Anlage. Platzierbefehle nehmen das Teilsystem als `system`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `lueftung_rechnen`,
  `lueftung_planen`, `hlk`
- Eingabefelder freigegeben vom Auftraggeber am 15.12.2026: `system` (Anlage), `kind`
  (`ZUL`, `ABL`, `AUL`, `FOL`, `UML`), `name` (eindeutig), optional `design_temp` (z. B. `"20 °C"`)
  und `tightness` (Dichtheitsklasse `A`–`D`).
- Nur Anlagen mit Medium `air`; Vorlauf/Rücklauf für Wasser folgen mit dem Fachmodul Heizung.
- Antwort: `id`, `name`, `system`.

## Fehler

- `E_VALIDATION`: keine Anlage (`/system`), Anlage nicht Medium `air` (`/kind`), Name gibt es
  schon (`/name`).
- `E_NOT_FOUND`: Anlage gibt es nicht.
- `E_UNIT`: Temperatur nicht lesbar (`/design_temp`).
  Unbekannte Art oder Dichtheitsklasse ist `E_VALIDATION` (Schema).

## Beispiele

```json
→ system_create_subsystem {"system": "AN-0001", "kind": "ZUL", "name": "ZUL-1", "design_temp": "18 °C", "tightness": "C"}
← {"ok": true, "proposal": {"id": "VS-0004", "status": "pending"}, "result": {"id": "SY-0001", "name": "ZUL-1", "system": "AN-0001"}, "next": ["proposal_accept", "duct_create_polyline"]}
```
