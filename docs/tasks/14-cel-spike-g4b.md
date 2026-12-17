# Paket 14: CEL-Spike (G4b)

Status: zur Prüfung (PR)
Woche (Vollzeit): 6

## Inhalt

**CEL-Spike (G4b):** CEL-Implementierung in Rust mit 30 Fällen aus Abfrage, Prüfregel und Port-Schablone; Kostenmodell

## Abnahme

Entscheid A09 bestätigt oder Rückfall, als ADR

## Offene Frage

ADR-0004 empfiehlt, A09 zu bestätigen (CEL mit cel-rust 0.16.1, eigener Grössentyp, eigene
Kompilierprüfung und eigenes Kostenmodell). Ob A09 im Register von H auf E geht, entscheidet der
Auftraggeber; `docs/konzept/` ist nicht geändert.

## Übergabenotiz

**Fertig**

- `crates/stk-core/src/cel.rs`: `stk-cel v1` nach B-4.5 mit `e`, Komponentenfeldern, `q`, `ref`,
  `level_of`, `system_of`, `related`, `is_reference`, `calc` (null), `round_up`, `min`, `max`, `abs`;
  Grössentyp `stk.Quantity`; Prüfung beim Kompilieren mit Spalte; Kostenmodell; Meldungsschablonen.
- `model.query` wertet `where` aus (vorher `E_VALIDATION`), Doku nachgeführt.
- `crates/stk-core/tests/cel_spike.rs`: 30 Fälle, 10 Kompilierfehler, Laufzeitfehler, Kostenmodell,
  Messung 10'000 Entitäten (`--ignored`, Release).
- `adr/0004-cel-spike.md` mit Messwerten und Grenzen.

**Nicht fertig**

- Statische Dimensionsprüfung für Komponentenfelder (braucht Feldtypen in den Schemas).
- `within`/`intersects` (Paket 17), `calc` mit echten CalcRuns.
- Lesemenge der Regeln wird als Funktionsliste (`Compiled::reads`) erfasst, aber noch nicht als
  Einträge je Entität aufgezeichnet (kommt mit dem inkrementellen Prüfer).

**Annahmen**

- Strings mit Zahl und bekannter Einheit in Komponentendaten gelten als Grössen.
- Laufzeitfehler im `where` brechen die Abfrage ab (statt die Entität auszulassen).
- `deny.toml` gibt es noch nicht; Lizenzen der neuen Abhängigkeiten von Hand geprüft: cel MIT,
  antlr4rust BSD-3-Clause, nom MIT, typed-arena MIT, lazy_static, minimal-lexical und murmur3
  MIT/Apache-2.0, byteorder Unlicense/MIT. Keine GPL/AGPL.

**Prüfen**

```
cargo test -p stk-core --test cel_spike
cargo test --release -p stk-core --test cel_spike -- --ignored --nocapture   # Messung
```

**CLAUDE.md fehlt**

- `deny.toml` wird in CLAUDE.md genannt, existiert aber nicht (Paket 19?).
