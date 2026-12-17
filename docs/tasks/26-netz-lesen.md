# Paket 26 (Welle C): Netz lesen – `network.open_ends`, `connector.list`

Status: fertig zur Prüfung

## Inhalt

- `network.open_ends {system?, level?}`: offene Ports eigener Elemente, sortiert, mit Lage, Ø,
  Geschlecht, Medium, Geschoss, Kote ab FBOK und Teilsystem.
- `connector.list {refs, status?}`: Ports der genannten Entitäten mit Status und Gegenport.
- Felder vom Auftraggeber am 15.12.2026 per Karte freigegeben (C nennt keine).
- `stk_place::readers()` liefert alle Leser des Platzier-Kerns; CLI/MCP und Fixture-Lauf hängen
  sie über die Schleife ein (statt einzeln `model.snap_points`).

## Abnahme

- Leitbeispiel-Zug: offen sind genau `EL-0001.port[a]` und `EL-0002.port[b]`; Filter Teilsystem,
  Anlage und Geschoss liefern dasselbe; nach `part.place` am Ende ist der Port der Klappe offen.
- `connector.list` am Bogen: beide Ports verbunden mit den richtigen Gegenports; Filter
  `open`/`connected`.
- Jeder genannte Fehlercode hat einen auslösenden Test; die Doku-Beispiele laufen wie gezeigt.

Tests: `crates/stk-place/tests/netz.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Fertig: beide Befehle, Doku, Tests, `generated/catalog.json`.

Nicht drin: offene Enden über Netzgraph (`network.rebuild_topology`, später), Endpunkte ohne
Ports (Durchlässe ohne Anschluss aus IFC), Paginierung (`ReadCommon.limit/cursor`; bei
Lüftungsnetzen im I1 nicht nötig).

Annahmen: Geschoss eines Ports = höchstes Geschoss mit FBOK ≤ Port-Höhe (wie die Koten der
Platzierbefehle). Medium kommt aus der Anlage (`plant.medium`).

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test netz`.
