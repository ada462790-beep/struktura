# duct.resize

Querschnitt eines geraden Kanals aus der Grössenreihe seines Typs ändern. An verbundenen Enden,
deren Gegenport den alten Ø behält, setzt der Befehl eine Reduktion aus dem Katalog: Der Kanal
wird um die Baulänge der Reduktion kürzer, die Reduktion sitzt zwischen Kanal und Nachbar.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `lueftung_planen`, `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `element`, `size` (SizeSpec), `scope`
  (`element` Standard, `run` = ganzer Zug gleicher Grösse), `fittings` (FittingPolicy: `mode`,
  `prefer_types` für die Wahl der Reduktion).
- Reduktion: erster Typ mit `fitting_kind: reducer` (zuerst `prefer_types`, sonst alle runden
  Reduktionen nach Schlüssel), Grösse `<gross>/<klein>`, gerade und konzentrisch, beide Enden nach
  A13 direkt steckbar (Nachbar male → Reduktionsende female; Kanalende female → male). Gibt es die
  Grösse nur mit unpassenden Enden, braucht es eine Muffe → `E_NO_FITTING`.
- Umfang Paket 30: `scope: element`, runde Kanäle. `scope: run` folgt (Bögen und Nippel
  mitändern).
- Antwort: `element`, `size`, `fittings` (gesetzte Reduktionen mit `at` = Gegenport),
  `lengths`.

## Fehler

- `E_VALIDATION`: kein gerader Kanal, gleiche Grösse (`/size`), `scope: run` (`/scope`).
- `E_SIZE_NOT_IN_SERIES`, `E_TYPE_NOT_FOUND`: Grösse bzw. Typ fehlt.
- `E_NO_FITTING`: keine passende Reduktion, Muffe nötig, `fittings.mode: none` bei Bedarf.
- `E_DOES_NOT_FIT`: Kanal zu kurz für die Reduktionen.

## Beispiele

```json
→ duct_resize {"element": "EL-0001", "size": "200", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"element": "EL-0001", "size": "200", "fittings": [{"id": "EL-0004", "kind": "reduction", "type": "lib:test.formstueck.reduktion_muffe", "size": "250/200", "article": null, "at": "EL-0003.port[a]", "rule": "Ø 250 → Ø 200 am verbundenen Ende → Reduktion", "auto": true}], "lengths": [{"element": "EL-0001", "axis": {"value": 11530.0, "unit": "mm"}}]}}
```
