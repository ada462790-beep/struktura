# ref_model.map_levels

Ordnet die IFC-Geschosse eines Referenzmodells den eigenen Geschossen zu. Die Zuordnung steuert,
welche Referenzobjekte in einem Geschossfilter erscheinen (z. B. Fang mit `level`). Nötig, wenn
`ifc.import` nicht eindeutig zuordnen konnte: andere Namen, gemischte Höhenbezüge (Befunde B1, B12)
oder doppelte Geschossnamen (B5).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `interop`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `ref_model`: Referenzmodell, z. B. `ref_model:arch`.
  - `mode?`: `auto` (erst Name, dann Höhe = FBOK), `by_name`, `by_elevation`, `keep` (bisherige
    Zuordnung behalten). Ohne Angabe `auto`, wenn keine `pairs` kommen, sonst `keep`.
  - `pairs?`: bis 200 Einträge `{ifc_level, level}`; `ifc_level` = Name in der Datei oder GlobalId,
    `level` = eigenes Geschoss (`level:3.OG`, `GE-0002`) oder `null` (Zuordnung aufheben). Paare
    gelten nach der Automatik.
- Die Zuordnung steht am Referenzmodell (Komponente `ref_model`, Feld `levels`); die
  Referenzentitäten bleiben unverändert (A20).
- Antwort: `ref_model`, `mode`, `levels` (je `global_id`, `ifc_name` (untrusted), `elevation`,
  `mapped_to`, `level_name`), `changed`, `unmapped`, `notes` (ohne Zuordnung, mehrere
  IFC-Geschosse auf demselben Geschoss). Ohne Änderung entsteht kein Changeset.

## Fehler

- `E_NOT_FOUND`: Referenzmodell oder IFC-Geschoss unbekannt (`field` `/pairs/<i>/ifc_level`,
  Hinweis mit den vorhandenen Namen), Referenzmodell ohne Geschosse.
- `E_AMBIGUOUS_REF`: Geschossname kommt mehrfach vor; Hinweis nennt die GlobalIds.
- `E_VALIDATION`: `ref_model` ist kein Referenzmodell, `level` ist kein Geschoss.

## Beispiele

```json
→ ref_model_map_levels {"ref_model": "ref_model:arch", "pairs": [{"ifc_level": "2.OG", "level": "level:3.OG"}]}
← {"ok": true, "result": {"ref_model": "arch", "mode": "keep", "changed": 1, "unmapped": 3, "levels": [{"ifc_name": "2.OG", "mapped_to": "GE-0002", "level_name": "3.OG"}]}}
```
