# Paket 13: Referenzschicht-Import (G4b)

Status: zur Prüfung (PR)
Woche (Vollzeit): 6–7

## Inhalt

**Referenzschicht-Import (G4b):** `ifc.import {mode: "reference"}` nach A20, Meshes als Blobs, `ref_model.align`, Messung auf Z01

## Abnahme

Zeit, Speicher und Entitätszahl für 150 MB gemessen gegen Z02/Z03; Föderationstest ohne doppelte GlobalIds

## Entscheid 14.12.2026: Eingabefelder `ref_model.align`

Vom Auftraggeber freigegeben wie vorgeschlagen: `ref_model` (Referenz), `mode`
(`by_georef`, `by_origin`, `by_points`, `by_offset`), `pairs` (2–3 Punktpaare), `offset` (x, y, z)
und `rotation`. Die Antwort enthält die Transformation und die Restabweichungen in mm. `by_grid`
folgt, sobald es eigene Achsen gibt.

## Messung (14.12.2026, Cloud-Container mit 4 Kernen, Release-Build)

Synthetisches Modell nach Z01 «Mittel» (`fixtures/ifc/z01/make_z01.py --target-mb 150`, nicht
eingecheckt): 152,6 MB, 8 Geschosse, 400 Räume, 51'754 IFC-Objekte (davon 50'010 Möbel als
Dreiecksnetze).

| Grösse | Ziel | gemessen |
|---|---|---|
| Import 150 MB (`ifc.import`, gesamt) | Z03 < 90 s | 42,5 s (Worker 29 s, Kern 13 s) |
| Öffnen warm + `model.summary` | Z02 < 5 s | 0,4 s |
| Speicher (Spitze, Kern + Worker) | – | 1,6 GB (Worker 1,2 GB) |
| Entitäten | – | 51'755 (1 Referenzmodell + je IFC-Objekt eine) |
| `.stk` nach Import | – | 339 MB (Meshes als Blobs) |

Vor dem schnellen Weg für reine Dreiecksnetze (Ecken direkt transformieren statt Geometriekern)
dauerte der Import 193 s bei 3,9 GB. Der schnelle Weg ergibt dieselben Hüllquader (geprüft an 300
Objekten, Abweichung 0). **Vorbehalt:** Ein echtes Revit-Exportmodell hat mehr Extrusionen, Mapped
Items und Öffnungen, die über den Geometriekern laufen; die Messung mit realen Dateien braucht den
G2-Korpus des Auftraggebers.

## Übergabenotiz (14.12.2026)

**Fertig**
- Worker-Methode `import` (`workers/stk-ifcd/stk_ifcd.py`): Objekte als JSON-Lines mit Mesh in
  0,01 mm, Psets, Geschoss, Rasterachsen; schneller Weg für Dreiecksnetze.
- `ifc.import` (Modus `reference`, C §6.6) in `stk-ifc/src/import.rs`: Kategorie und Kurz-ID nach R11,
  UUID aus Referenzmodell-ID und GlobalId (A20), `provenance`, `ref_geometry` (Mesh-Blob, Hüllquader),
  `grid_axes`, Geschosszuordnung `level_mapping`, Bericht, `untrusted`.
- Kern: Job-Muster C §1.7 (`stk-core/src/jobs.rs`, `job.status`/`job.result`), externe Planer
  (`Session::planners`), Blobs mit dem Vorschlag (`Planned::blobs`, Tabelle `blob`), `Op::Create`
  mit `ref_model`, Schreibschutz `E_READ_ONLY_REFERENCE` für Befehle, Undo eines Imports.
- `ref_model.align` (`stk-core/src/align.rs`) mit den freigegebenen Feldern.
- Fixture `fx-leitbeispiel` (Paket 19) und `fixtures/ifc/leitbeispiel/` mit Erzeugungsskript.
- CLI `struktura call` wartet bei Jobs bis zum Ergebnis.
- Tests: `crates/stk-ifc/tests/import.rs` (6), `stk-core` align (2).

**Nicht fertig / Annahmen**
- `mode: "native"` antwortet `E_VALIDATION` (nicht Teil von Paket 13).
- Kategorien für IFC-Klassen ohne R11-Präfix: `ifc_object` ohne Namen (IFC-Name in `provenance`),
  damit Namen nicht mit eigenen Entitäten kollidieren. Annahme, zur Prüfung.
- Winkel (`rotation`) parse ich in `align.rs`, weil `units` (A08) keine Winkel kennt.
- `ref_model.align` nimmt Punkte nur als `xyz`; Fang- und Achsbezüge folgen mit Paket 18.
- B-10 sagt, die Übernahme von `ref_model.align` sei für Agenten «immer» bestätigungspflichtig;
  Z14 (normativ) nennt das nur für den Modus Vorschlagen (a). Umgesetzt ist Z14.
- Kurz-IDs im Leitbeispiel sind `DE-0001`/`TR-0001`, nicht `DE-0031`/`TR-0007` wie in C §6.0.

**Prüfen**: `STK_IFCD_PYTHON=.venv-ifcd/bin/python cargo test -p stk-ifc`, `cargo xtask golden`.
