# ifc.import

IFC-Datei als schreibgeschützte Referenzschicht importieren (`mode: "reference"`, A20). Je
IFC-Objekt entsteht eine Referenzentität mit Kategorie nach R11 (z. B. `IfcSlab` → `slab`, Kurz-ID
`DE-…`; `IfcBeam` → `beam`, `TR-…`; `IfcWall` → `wall`, `WD-…`), der Komponente `provenance`
(GlobalId, IFC-Klasse, Name, Geschoss, Psets als Blob, `source_hash`) und, wo vorhanden,
`ref_geometry` (Mesh als Blob in der `.stk`, Hüllquader in mm). Raster bekommen `grid_axes`. Das
Referenzmodell selbst ist eine Entität `ref_model:<dateiname>`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Job ja, Meilenstein I1, Profile `lueftung_rechnen`, `interop`
- Felder nach C §6.6. `mode: "native"` ist noch nicht gebaut (`E_VALIDATION` auf `/mode`).
- Die UUID einer Referenzentität ist aus Referenzmodell-ID und GlobalId abgeleitet; dieselbe
  GlobalId in zwei Referenzmodellen ergibt zwei Entitäten.
- Referenzentitäten sind schreibgeschützt: `entity.set` und `entity.delete` antworten
  `E_READ_ONLY_REFERENCE`. Eigene Angaben gehören in eigene Entitäten mit `refers_to`.
- `options.level_mapping` (`auto` = erst Name, dann Höhe) ordnet IFC-Geschosse eigenen Geschossen zu;
  die Zuordnung steht in `levels[].mapped_to` und am Referenzmodell.
- Texte aus der Datei (`header.application`, Geschossnamen, Beispiele im Bericht) stehen in
  `untrusted` (K09).
- Job-Muster C §1.7: Dauert der Import länger als 5 s, kommt `status: "running"` mit `job_id`;
  dann `job_status` und `job_result`.

## Wann verwenden

Architektur- oder Statikmodell als Grundlage zum Platzieren laden; danach `ref_model.align` und
`ref_model.map_levels`.

## Fehler

- `E_VALIDATION`: Referenzmodell mit diesem Namen gibt es schon (`/path`), `mode: "native"` (`/mode`).
- `E_NOT_FOUND`, `E_PERMISSION`: Datei fehlt oder liegt ausserhalb der freigegebenen Ordner.
- `E_IMPORT_FAILED`: Datei ist keine lesbare IFC-Datei.
- `E_WORKER_UNAVAILABLE`: IFC-Worker fehlt, hängt oder ist abgestürzt.
- `E_JOB_FAILED`: Job ohne Ergebnis beendet.

## Beispiele

```json
→ ifc_import {"path": "leitbeispiel.ifc", "discipline": "architecture"}
← {"ok": true, "proposal": {"id": "VS-0002", "status": "pending"}, "result": {"ref_model": "leitbeispiel", "header": {"schema": "IFC4"}, "counts": {"IfcBeam": 1, "IfcSlab": 1, "IfcWall": 1}, "levels": [{"ifc_name": "3.OG", "elevation": {"value": 10500, "unit": "mm"}, "mapped_to": "GE-0001"}], "unit_scale": 0.001}}
```
