# wall.create

Legt eine eigene Wand zwischen zwei Punkten an: Dicke, Höhe ab FBOK des Geschosses, Lage der
Punkte (Achse oder Seite). Die Wand ist sofort fangbar wie eine Referenzwand: Seitenflächen
`WD-….seite.a`/`.seite.b` (Fang `wall_face`, Seitenbezug von Kanälen) und Achse `WD-….achse`
(auch als Linie für `{"along": …}`).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `architektur`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `level`: Geschoss, z. B. `level:EG`.
  - `start`, `end`: PointRef nach C §6.0 (`intersect`, `along`, `xyz`, `base`+`offset`); z wird
    ignoriert.
  - `thickness`: 10–3000 mm.
  - `height?`: 50 mm bis 50 m; ohne Angabe bis FBOK des nächsten Geschosses (fehlt es:
    `E_VALIDATION`).
  - `base_offset?`: Unterkante relativ zur FBOK, positiv nach oben (z. B. `"-120 mm"`).
  - `alignment?`: `axis` (Vorgabe), `side_a`, `side_b` (Punkte auf dieser Seitenfläche, wie der
    Fang sie benennt).
  - `type?`: Wandtyp als Bezeichnung (Katalog für Wandtypen folgt), `name?`.
- Antwort: `id`, `level`, `length`, `thickness`, `height`, `bottom`/`top` (Kote ab FBOK), `axis`
  (`start`/`end` auf UK), `sides`.

## Fehler

- `E_VALIDATION`: kein Geschoss (`/level`), Punkte < 10 mm auseinander (`/end`), Dicke oder Höhe
  ausserhalb, Höhe fehlt im obersten Geschoss (`/height`).
- `E_UNIT`: Länge ohne Einheit.
- `E_NOT_FOUND`: Achse bzw. Wandachse unbekannt.

## Beispiele

```json
→ wall_create {"level": "level:3.OG", "start": {"intersect": ["grid:C", "grid:1"]}, "end": {"intersect": ["grid:C", "grid:3"]}, "thickness": "150 mm", "height": "2600 mm", "alignment": "side_a"}
← {"ok": true, "result": {"id": "WD-0002", "level": "3.OG", "thickness": "150 mm", "height": "2600 mm", "bottom": "+0", "top": "+2'600", "sides": {"a": "WD-0002.seite.a", "b": "WD-0002.seite.b"}}}
```
