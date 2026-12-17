# Paket 49 (Welle E): `ifc.export` – IFC4 der eigenen Elemente

Status: fertig zur Prüfung

## Inhalt

- `stk-place/src/ifcexport.rs`: Planer ausserhalb des Modells (wie `library.import`). `plan`
  bereitet das Exportmodell (Format `struktura-ifc-export` v1) auf: Geschosse, Typen, Elemente mit
  Körpern (Schlauch entlang Achse bzw. Bézier durch den Bogenscheitel, parallel mitgeführter
  Rahmen), Ports, Verbindungen, Teilsysteme. `commit` lässt den Worker die Datei schreiben.
- Worker `export` (workers/stk-ifcd): IFC4, RV-Kopf, keine OwnerHistory, fester Zeitstempel,
  Objekte in fester Reihenfolge, GlobalIds aus UUID bzw. UUIDv5 (Rolle); danach Schemaprüfung.
- Kern: `Services::allowed_write` (Zielordner freigegeben, Endung), `Services::project_id`;
  Z14 (d) in der Sitzung: Agent + Seiteneffekt Datei + apply → `E_CONFIRMATION_REQUIRED`, ausser
  eine Policy bestätigt `file_export`.
- Felder von Claude im Auftrag «alles selber» festgelegt.

## Abnahme

- Leitzug + Klappe: 5 Elemente, 1 System, ≥ 3 Verbindungen; ohne apply keine Datei; mit apply
  IFC4 mit Segment, Bogen (BEND), Klappe, Ports, RelConnectsPorts, DistributionSystem «ZUL-1»,
  TriangulatedFaceSet, STK_Herkunft; Schemaprüfung 0 Fehler; keine Wand/Decke/Unterzug.
- Zweimal exportiert: Datenteil identisch (EXP-02).
- Geometrie mit IfcOpenShell geprüft: OK Kanal 13,35 m (= UK 13,4 − 50 mm), Klappe 300 mm inline.
- Agent: Bericht ja, Schreiben `E_CONFIRMATION_REQUIRED`; Endung, Pfad ausserhalb, Ordner fehlt,
  Profil, System → `E_VALIDATION`/`E_PERMISSION`/`E_NOT_FOUND`/`E_ENUM`/`E_VALIDATION`.

Tests: `crates/stk-place/tests/ifcexport.rs` (2, IFC-Worker). Mit `STK_IFC_OUT=<ordner>` legt der
erste Test die Datei zum Ansehen ab.

## Übergabenotiz

Nicht drin: Bestätigungsablauf mit `confirmation_id` (`BS-…`, `confirmation.*` folgt), buildingSMART-
Validator (nur IfcOpenShell-Schemaprüfung), `STK_Luftmenge`/`STK_Druckverlust` (braucht calc.run),
Dämmung, Rohre, IFC4.3. Kopf nennt den Stand als Hash-Präfix, nicht als Revisionsnummer (der Planer
kennt die Nummer nicht). Enum-Prüfung gegen EXPRESS (B-10.3.3) erledigt indirekt die Schemaprüfung
des Workers; ein eigener CI-Test gegen alle Enum-Werte fehlt noch.
