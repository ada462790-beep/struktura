# Paket 29 (Welle C): `duct.update` – Kanal ändern

Status: fertig zur Prüfung

## Inhalt

`duct.update {element, height?, lateral?, roll?, insulation?, type?, fittings?}` (Felder vom
Auftraggeber am 15.12.2026 freigegeben, Typen aus C §6.0):

- Höhe und Seite neu binden (wie `duct.create_polyline`), Laufdaten `run` nachführen.
- Dämmung setzen/entfernen; ändern Dämmung oder Typ die Hülle, wird die gespeicherte
  Höhenbindung neu gerechnet.
- Typ wechseln bei gleicher Grösse (`catalog_item.type`, Artikel).
- Placement über `build_chain` mit `reuse_first` (wie `duct.offset`), Kollision als Warnung.

## Abnahme

- Freier Kanal: «OK 50 mm unter UK Rohdecke» → Achse +13'225 (OK +2'850 ab FBOK 3.OG).
- Dämmung 30 mm mit Hülle «insulation» → Achse 30 mm tiefer; Dämmung entfernen bei Bindung an die
  Dämmung → Fehler `/height/envelope`. Replay bitgleich.
- Verbundener Kanal im Leitbeispiel: Höhenänderung → `E_PORT_INCOMPATIBLE` mit `duct.offset`;
  Dämmung ohne Lageänderung erlaubt.
- Jeder genannte Fehlercode hat einen auslösenden Test; das Doku-Beispiel läuft wie gezeigt.

Tests: `crates/stk-place/tests/update.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: `roll` (eckige Kanäle), `fittings`, Dämmung nach Regel, senkrechte Kanäle, Mitziehen
verbundener Nachbarn (bewusst: Etagen macht `duct.offset`).

Annahme: Fehlt `lateral.edge`, gilt wie bei `duct.create_polyline` die Achse (Schema-Default
`side_near` wird dort ebenfalls noch nicht ausgewertet → Offene Frage für ein späteres Paket,
gilt für alle Platzierbefehle gleich).

## Offene Frage

1. LateralSpec hat im Schema `default: side_near`, der Code (seit Paket 21) nimmt ohne `edge` die
   Achse. Soll der Schema-Default gelten? Betrifft `duct.create_polyline`, `duct.offset`,
   `duct.update`.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test update`.
