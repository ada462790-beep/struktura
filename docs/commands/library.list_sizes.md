# library.list_sizes

Grössen eines Katalogtyps lesen (A25): bei einer Reihe die Zeilen mit allen Spaltenwerten und
Artikelnummern, bei einem Raster (`size_mode: grid`, eckig, werkstattgefertigt) jedes Mass B x H im
Raster innerhalb der Herstellergrenzen. Filter: `range` (Nennmass von/bis in mm, bei Raster für
Breite und Höhe) und `connects_to` (nur Grössen, deren erster Port an diese Dimension passt).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `platzieren`
- `limit` Standard 100, höchstens 500; gekürzt mit `hint`.
- Nur Grössen aus dieser Liste sind Reihenmasse; sonst `E_SIZE_NOT_IN_SERIES` beim Platzieren.

## Wann verwenden

Nach `library_search`, bevor eine Grösse in einen Platzierbefehl geht, und nach
`E_SIZE_NOT_IN_SERIES`.

## Fehler

- `E_TYPE_NOT_FOUND`: Typ gibt es nicht.
- `E_VALIDATION`: `range` oder `connects_to` nicht lesbar.
- `E_NOT_FOUND`: keine Bürobibliothek eingerichtet.

## Beispiele

```json
→ library_list_sizes {"type": "lib:test.rund.rohr", "range": {"from": "160", "to": "250"}}
← {"ok": true, "result": {"type": "lib:test.rund.rohr", "total": 3, "returned": 3, "sizes": [{"key": "160"}, {"key": "200"}, {"key": "250"}]}}
```

```json
→ library_list_sizes {"type": "lib:test.eckig.kanal", "range": {"from": "400", "to": "450"}}
```
