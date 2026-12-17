# Paket 34 (Welle C): `part.update` – Bauteil ändern

Status: fertig zur Prüfung

## Inhalt

`part.update {element, type?, size?, rotation?, design?}` (Felder vom Auftraggeber am 15.12.2026
freigegeben, Namen wie `part.place`). Die Lage bleibt am Bezug der ursprünglichen Platzierung
(`point` Ursprung, `connector` gesteckter Port, `insert_into` Anker). Verbundene Ports behalten Ø,
Richtung und Geschlecht; verschiebt sich ein verbundener Port nur entlang seiner Achse an ein
gerades Kanalende ohne Abzweige, wird der Kanal nachgeführt. `design` als Merge-Patch (`null`
entfernt). `place.rs`: `load_part_kit()` für Katalogdaten eines Bauteils.

Testkatalog `test-bauteile.json`: neuer Typ `test.bauteil.regler` (250, Baulänge 400 mm,
erfunden) für den Typwechsel mit anderer Baulänge. Kein Golden betroffen.

## Abnahme

- Klappe (300 mm) mittig bei 3000 mm → Regler (400 mm): Ports 2800/3200, beide Kanäle je 50 mm
  kürzer, `design` gemischt und mit `null` entfernt, Replay bitgleich.
- Durchlass frei um 90° gedreht (design neu angelegt); am Port gesteckt um 45° gedreht, Port bleibt.
- Grösse 160 an verbundenen 250er-Ports → `E_PORT_INCOMPATIBLE`; Kanal statt Bauteil, nichts zu
  ändern → `E_VALIDATION`; Typ/Grösse fehlt; Kanalkopf zu kurz → `E_DOES_NOT_FIT`.

Tests: `crates/stk-place/tests/partupdate.rs` (5, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Lage ändern (dafür `entity.move`, Paket 35), Nachführen über Nippel oder Formstücke
hinweg (nur gerade Kanalenden), Sondermasse (`size.custom`), Dämmung an Bauteilen. Annahme:
`rotation` ist absolut wie bei `part.place` (bei `insert_into` die Drehung um die Kanalachse).

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test partupdate`.
