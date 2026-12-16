# Paket 58: ref_model.map_levels

Status: fertig (PR)

## Ziel

`ref_model.map_levels` aus C (I1, vorschlagen, Profil interop): IFC-Geschosse eines
Referenzmodells eigenen Geschossen zuordnen. Anlass: Befunde B1, B5 und B12 (Paket 20), wo
`ifc.import` nicht eindeutig zuordnen kann.

## Abnahme

- `auto` ordnet nach Name, dann nach Höhe (FBOK); zweiter Lauf ohne Änderung erzeugt kein
  Changeset.
- `pairs` überschreiben die Automatik, `level: null` hebt eine Zuordnung auf, `keep` behält den
  Rest.
- Fehler: unbekanntes IFC-Geschoss (`E_NOT_FOUND`), doppelter Name (`E_AMBIGUOUS_REF` mit
  GlobalIds), Ziel kein Geschoss bzw. kein Referenzmodell (`E_VALIDATION`).
- Doku-Beispiel läuft als Kontrakttest.

## Übergabenotiz

- **Fertig:** `crates/stk-core/src/maplevels.rs` (Kernbefehl wie `ref_model.align`), Tests
  `crates/stk-ifc/tests/map_levels.rs` (5, mit IFC-Worker), Doku.
- **Annahmen:** Felder nach Auftrag «alles selber»: `ref_model`, `mode?`, `pairs?`. Die Zuordnung
  bleibt am Referenzmodell (wie `ifc.import` sie anlegt), damit Fang und Geschossfilter
  unverändert lesen. Höhenversatz eines IFC-Geschosses (B12) gehört nicht hierher, sondern zu
  `ref_model.align` bzw. Offener Frage 2 in Paket 20.
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-ifc --test map_levels`.
