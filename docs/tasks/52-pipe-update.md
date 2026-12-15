# Paket 52 (Welle F): `pipe.update`

Status: fertig zur Prüfung

## Inhalt

- `pipe.rs`: `pipe.update {element, height?, lateral?, insulation?, type?, size?, fittings?}`
  (Felder von Claude im Auftrag «alles selber»). Ohne `size` läuft die Logik von `duct.update`,
  mit `size` die von `duct.resize`, jeweils mit Kategorie `pipe`. `size` geht nur allein.
- `update.rs`/`resize.rs`: `plan_update`/`plan_resize` nehmen die Kategorie und laden den Typ mit
  `load_kit_cat`; `resize` übernimmt die Verbindungsart des Typs statt fest `push`.
- Geneigte Rohre: Höhe/Seite → `E_VALIDATION` mit Verweis auf `pipe.set_slope`.

## Abnahme

- Höhe UK −400 mm → Achse 13'011 (Ø 22 mm); Nennweite 20 → 32 ohne neue Elemente, Verbindungsart
  bleibt `press`.
- Fehler: `size` + `height` → `/size`; Grösse 21 → `E_SIZE_NOT_IN_SERIES`; Kanal → `/element`;
  geneigtes Rohr → Hinweis auf `pipe.set_slope`.

Tests: `crates/stk-place/tests/pipeupdate.rs` (3). Kanaltests (`update.rs`, `resize.rs`) unverändert
grün.

## Übergabenotiz

Nicht drin: Werkstoffwechsel mit Übergangsstück (braucht Kataloge mit Übergängen), Reduktionen
im Presskatalog (Nennweite an verbundenen Enden gibt deshalb `E_NO_FITTING`), Dämmregel für Rohre.
