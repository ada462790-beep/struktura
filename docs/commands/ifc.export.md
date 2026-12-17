# ifc.export

Eigene Elemente als IFC4-Datei exportieren (Profil `ch-koordination-ifc4-rv`, B-10.3). Der Kern
bereitet Klassen, Typen, Ports, Systeme und Körper auf; der IFC-Worker schreibt nur die Datei
(A14). Objekte der Referenzschicht (fremde GlobalIds) werden nie exportiert (A07, A20).

- Stufe vorschlagen, Seiteneffekt Datei, Job, Meilenstein I1, Profile `lueftung_rechnen`, `interop`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `path` (Zieldatei
  `.ifc`, relativ zum Projektordner; der Ordner muss existieren und freigegeben sein), `profile`
  (ab I1 nur `ch-koordination-ifc4-rv`; die übrigen Profile aus B-10.3.2 antworten mit `E_ENUM`),
  `system` (nur dieses Teilsystem bzw. diese Anlage).
- Ohne `apply` nur der Bericht, mit `apply: true` wird geschrieben. Für Agenten braucht das
  Schreiben eine Bestätigung (Z14 d): ohne Bestätigung `E_CONFIRMATION_REQUIRED`; headless kann
  eine Policy mit Grund `file_export` bestätigen (K07).
- Abbildung nach B-10.3.3: Kanal `IfcDuctSegment` RIGIDSEGMENT, Bogen `IfcDuctFitting` BEND,
  Sattel/T JUNCTION, Reduktion TRANSITION, Endkappe OBSTRUCTION, Nippel/Muffe CONNECTOR, Klappe
  `IfcDamper`, Brandschutzklappe FIREDAMPER, Durchlass `IfcAirTerminal`, VSR `IfcAirTerminalBox`,
  Schalldämpfer `IfcDuctSilencer`, Ventil `IfcValve`. Je Katalogtyp ein Typobjekt mit
  `Pset_ManufacturerTypeInformation`, je Element `STK_Herkunft` (Kennung, ProjectId, Katalogtyp,
  Artikel, Grösse). Ports als `IfcDistributionPort` (DUCT, VENTILATION) über `IfcRelNests`,
  Verbindungen als `IfcRelConnectsPorts`, Teilsysteme als `IfcDistributionSystem` VENTILATION mit
  `IfcRelAssignsToGroup` und `IfcRelServicesBuildings`. Körper als `IfcTriangulatedFaceSet` in mm.
- Rohre (Paket 53): Rohr `IfcPipeSegment` RIGIDSEGMENT, Formstücke in Rohrnetz-Teilsystemen
  (VL/RL/KON) `IfcPipeFitting` mit denselben PredefinedTypes, Ports PIPE. Systemart aus Teilsystem
  und Medium der Anlage: KON → DRAINAGE, Luft → VENTILATION, Abwasser → WASTEWATER, Trinkwasser →
  DOMESTICCOLDWATER, Kältemittel → REFRIGERATION; Wasser und Glykol → NOTDEFINED (ob geheizt oder
  gekühlt wird, sagt das Modell noch nicht).
- GlobalIds: Elemente aus der eigenen UUID, abgeleitete Objekte (Ports, Typen, Beziehungen) als
  UUIDv5 aus Eltern-UUID und benannter Rolle. Gleicher Stand → gleicher Dateiinhalt (fester Kopf).
- Antwort: `path`, `profile`, `schema`, `elements`, `types`, `systems`, `ports`, `connections`,
  `state`, `model_hash`, `tmp` (Ablage bis zum Schreiben, je Aufruf eigen), `report.entries[]`; nach dem Schreiben zusätzlich `applied` {path, bytes,
  hash, entities, validation {errors, sample}} (Schemaprüfung IfcOpenShell, blockiert nicht).

## Fehler

- `E_VALIDATION`: Endung nicht `.ifc`, `system` kein Teilsystem.
- `E_ENUM`: Profil erst ab I2.
- `E_PERMISSION`: Ziel ausserhalb der freigegebenen Ordner.
- `E_NOT_FOUND`: Zielordner fehlt.
- `E_CONFIRMATION_REQUIRED`: Agent will schreiben ohne Bestätigung.
- `E_WORKER_UNAVAILABLE`, `E_EXPORT_FAILED`: Worker fehlt bzw. Schreiben gescheitert.

## Beispiele

```json
→ ifc_export {"path": "export/lueftung.ifc"}
← {"ok": true, "result": {"path": "/projekt/export/lueftung.ifc", "profile": "ch-koordination-ifc4-rv", "schema": "IFC4", "elements": 5, "types": 3, "systems": 1, "ports": 10, "connections": 4, "state": "3f9c…", "model_hash": "…", "report": {"entries": []}}}
```
