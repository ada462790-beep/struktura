# fitting.auto_insert

Offene Ports, die am selben Punkt liegen, verbinden und die fehlenden Formstücke setzen. Damit
werden einzeln gezeichnete Kanäle zu einem Netz: Knick → Bogen, zwei Rohrenden auf einer Achse →
Nippel, Ø-Wechsel → Reduktion, male an female → direkt gesteckt.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `system` (Teilsystem oder Anlage),
  `elements` (nur diese Elemente), `fittings` (FittingPolicy: `mode`, `connectors`,
  `prefer_types` für Reduktionen). Ohne `system` und `elements` gilt das ganze Modell.
- Regeln (A13): gleiche Lage (≤ 0,01 mm). Gleicher Ø und gegenläufig: male/female direkt,
  female/female Nippel aus `system.nipple` (ein Kanal wird um die Nippellänge kürzer). Knick
  zwischen zwei geraden Kanälen: Bogen aus `system.bend`, Winkel muss in der Reihe liegen, beide
  Kanäle werden um `t = r·tan(α/2) + Einstecktiefe` kürzer. Ø-Wechsel auf einer Achse: Reduktion
  wie bei `duct.resize`, der Kanal mit dem passenden Ende wird gekürzt.
- Was nicht geht, steht mit Grund in `skipped` (kein Bogen in der Reihe, Kanal zu kurz, Muffe
  nötig, Knick mit Ø-Wechsel, `mode: none`). Der Befehl bricht dafür nicht ab.
- Antwort: `connected` (direkt verbundene Paare), `fittings` (gesetzte Formstücke mit `between`),
  `skipped`.

## Fehler

- `E_VALIDATION`: `system` ist kein Teilsystem und keine Anlage.
- `E_NOT_FOUND`: Referenz in `system` oder `elements` gibt es nicht.

## Beispiele

```json
→ fitting_auto_insert {"system": "SY-0001", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"connected": [], "fittings": [{"id": "EL-0003", "kind": "bend", "angle": "90°", "type": "lib:test.rund.bogen", "size": "250", "between": ["EL-0001.port[b]", "EL-0002.port[a]"], "auto": true}], "skipped": []}}
```
