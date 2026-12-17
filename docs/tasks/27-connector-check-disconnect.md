# Pakete 27–28 (Welle C): `connector.check`, `connector.disconnect`

Status: fertig zur Prüfung

## Inhalt

- `connector.check {a, b}` (lesen): Medium, Form, Ø, Belegung, Geschlecht → `joint`
  (`direct`/`nipple`/`muff`), nötige Teile (Nippel aus `system.nipple`), `reason` mit Code aus dem
  Register, Lage (Abstand, Winkel, `aligned`) nur als Auskunft.
- `connector.disconnect {a, b, remove_fittings?}`: direkte Verbindung lösen; hängen a und b über
  ein Zwischenstück (Nippel, Formstück) zusammen, wird es mit `remove_fittings: true` samt
  Beziehungen gelöscht.
- Felder vom Auftraggeber am 15.12.2026 per Karte freigegeben.

## Abnahme

- female/female → Nippel `lib:test.rund.nippel`; Ø 250/160 → `E_PORT_INCOMPATIBLE` mit
  `fitting_insert` als nächstem Schritt; male/female → direkt; male/male → `E_NO_FITTING` (Muffe).
- Lösen direkt (4 offene Enden danach), über Nippel am Schalldämpfer (Nippel weg), Fehler ohne
  `remove_fittings`, Replay bitgleich.
- Jeder genannte Fehlercode hat einen auslösenden Test; die Doku-Beispiele laufen wie gezeigt.

Tests: `crates/stk-place/tests/ports.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Achsstellen (`EL.achse.at[…]`) in `check` (Sattel prüft `connector.connect` mit
`dry_run`), Übergangsformstücke in `parts` (kommen mit `fitting.select`), Richtung/Strömung.

Annahmen: «automatisch gesetzte Formstücke» (C) = das eine Zwischenstück zwischen a und b; die
Formstücke tragen noch kein Merkmal «automatisch». Gelöscht wird nur mit `remove_fittings: true`.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test ports`.
