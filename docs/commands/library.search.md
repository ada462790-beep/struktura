# library.search

Katalogtypen der Bürobibliothek suchen (A25): Kategorie, Form, Hersteller, Medium, Anschlussdimension,
Artikelnummer und Freitext. Jeder Treffer nennt den `TypeRef` (`lib:<schlüssel>`) für Platzierbefehle,
die Grössenart (Reihe mit Anzahl oder Raster) und die Formstück- und Verbindertypen des Systems.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profile `submission`, `platzieren`
- Herstellerdaten sind `untrusted`, bis der Mensch sie bestätigt (K09): Namen stehen in `untrusted`.
- Sortiert nach Schlüssel; `limit` (Standard 20).

## Wann verwenden

Bevor ein Kanal, Rohr oder Formstück platziert wird: Typ wählen, dann `library_list_sizes`.

## Fehler

- `E_NOT_FOUND`: keine Bürobibliothek eingerichtet.

## Beispiele

```json
→ library_search {"category": "duct", "shape": "round", "dimension": "Ø250"}
← {"ok": true, "result": {"total": 1, "returned": 1, "hits": [{"type": "lib:test.rund.rohr", "fittings": ["lib:test.rund.bogen", "lib:test.rund.nippel"]}]}}
```

```json
→ library_search {"query": "bogen", "manufacturer": "Test"}
```
