# library.get

Katalogtyp vollständig lesen (A25): Spalten und Grössenreihe bzw. Raster (`size_mode`), Winkel
(`angle_mode`), Port-Schablonen (Form, Dimension, Verbindungsart `joint`, Steckrichtung `gender`,
Einstecktiefe `insertion`, Überstand `overhang`, Lage), Lieferlänge, Biegbarkeit, Montage- und
Wartungsfreiräume, Einbauebene, Formstücke je Rolle und Herkunft (`catalog` mit Version, Vertrauen,
Inhalts-Hash, Quelle).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `platzieren`
- Herstellertexte stehen in `untrusted` (K09).

## Wann verwenden

Wenn Masse, Ports oder Formstücke eines Typs gebraucht werden, z. B. vor `connector_connect`.

## Fehler

- `E_TYPE_NOT_FOUND`: Typ gibt es nicht (`suggested_calls`: `library_search`).
- `E_VALIDATION`: `type` beginnt nicht mit `lib:`.
- `E_NOT_FOUND`: keine Bürobibliothek eingerichtet.

## Beispiele

```json
→ library_get {"type": "lib:test.rund.bogen"}
← {"ok": true, "result": {"type": "lib:test.rund.bogen", "category": "fitting", "fitting_kind": "bend", "angle_mode": {"mode": "series", "angles": [15, 30, 45, 60, 90]}}}
```
