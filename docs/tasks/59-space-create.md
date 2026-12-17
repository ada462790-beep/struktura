# Paket 59: space.create

Status: fertig (PR)

## Ziel

`space.create` aus C (I1, vorschlagen, Profil architektur): Raum aus Umriss oder Punkt.

## Abnahme

- `point` zwischen vier Wänden (Achsrechteck 4200 × 3200, Dicke 200): Fläche genau 12,00 m²,
  Umfang 14'000 mm, vier Ecken auf den Wandflächen.
- Fehlt eine Wand: `E_SPACE_NOT_CLOSED` mit Lage der Lücke.
- `boundary`: Fläche aus dem Umriss; Selbstüberschneidung, Punkt in Wand, weder/beides,
  doppelte Raumnummer, fehlende Höhe im obersten Geschoss → `E_VALIDATION`.
- Doku-Beispiel läuft als Kontrakttest.

## Übergabenotiz

- **Fertig:** `crates/stk-place/src/space.rs`, Tests `crates/stk-place/tests/space.rs` (4), Doku.
  Planer laden jetzt auch Netze eigener Wände (`geometry`) vor, nicht nur `ref_geometry`.
- **Annahmen:** Felder nach Auftrag «alles selber». Bereichssuche über ein Raster (10 mm, bei
  grossen Geschossen gröber, höchstens 4000 Zellen je Richtung), Umriss mit Douglas-Peucker
  vereinfacht und an Wandkanten eingerastet; Wände zählen, wenn ihre Höhe FBOK + 0,2 … 1,0 m
  schneidet. Freistehende Wände oder Stützen im Raum (Löcher) werden nicht abgezogen. Nutzung
  folgt mit `space.set_usage` (I2).
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test space`.
