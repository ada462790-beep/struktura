# Paket 38 (Welle D): `model.measure` – messen

Status: fertig zur Prüfung

## Inhalt

`model.measure {a, b?, kind?}` (Felder von Claude am 15.12.2026 im Auftrag «alles selber»
festgelegt): `distance` (räumlich, in der Ebene oder senkrecht, je nachdem was die Punkte liefern),
`length` (Achslänge Kanal/Rohr), `clear_height` (lichte Höhe zwischen Oberkante darunter bzw. FBOK
und Unterkante Decke/Unterzug/Dach darüber). Punkte: `PointRef`, Port oder Höhenbezug.

## Abnahme

- Port zu Port 3000 mm räumlich; FBOK 3.OG bis UK DE-0001 = 2900 mm senkrecht; Achsschnitte in der
  Ebene; Achslänge 3000 mm.
- Lichte Höhe bei (9000, 2000, 11000): oben DE-0001.uk +13'400.
- Fehler: `b` fehlt, keine Achse, Punkt ohne Höhe, `kind` unbekannt → `E_VALIDATION`; kein Port,
  keine Decke → `E_NOT_FOUND`.

Tests: `crates/stk-place/tests/measure.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Fläche (C nennt sie im Zweck; braucht Räume, kommt mit `space.create`), Abstand
zwischen Körpern (nur Punkte). Lichte Höhe rechnet auf Hüllquadern (Näherung bei geneigten
Flächen). Geschossnamen mit Punkt brauchen Anführungszeichen: `level:"3.OG".ffb` (C §1.3).
