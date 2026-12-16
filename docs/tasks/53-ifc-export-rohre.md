# Paket 53 (Welle G): Rohre im `ifc.export`

Status: fertig zur Prüfung

## Inhalt

- `ifcexport.rs`: Rohre bekommen einen Körper entlang der Achse (auch geneigt), Formstücke in
  Rohrnetz-Teilsystemen werden `IfcPipeFitting`, Ports PIPE. Systemart je Teilsystem aus Art und
  Medium (`system_kind`); Wasser/Glykol bleiben NOTDEFINED statt geraten.
- Worker `export`: Porttyp und Systemart kommen aus dem Exportmodell (Vorgabe DUCT/VENTILATION).
- Welle G und Zuordnung von Claude im Auftrag «alles selber» gewählt.

## Abnahme

- Kondensatleitung (KON, Abwasser) mit 1 % Gefälle: 2 `IfcPipeSegment` + 1 `IfcPipeFitting`
  BEND, Ports `.PIPE.,.DRAINAGE.`, System «KON-1», Schemaprüfung 0 Fehler, kein IfcDuct.
- Lüftung unverändert (`.DUCT.,.VENTILATION.`, keine IfcPipe*); bisheriger Exporttest grün.

Tests: `crates/stk-place/tests/ifcexport.rs` (3, IFC-Worker).

## Übergabenotiz

Nicht drin: Heizen/Kühlen-Unterscheidung bei Wasser (braucht Anlagenart), Dämmung im Export,
Gefälle als Eigenschaft (Pset) am Rohr.
