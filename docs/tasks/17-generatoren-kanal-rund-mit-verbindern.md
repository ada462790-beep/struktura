# Paket 17: Generatoren Kanal rund mit Verbindern

Status: zur Prüfung (PR)
Woche (Vollzeit): 8–9

## Inhalt

**Generatoren Kanal rund mit Verbindern:** gerader Kanal, Bogen (gepresst mit Winkelreihe), Reduktion, `gen:verbinder` (Nippel, Muffe) mit Ports (A13) aus Katalogmassen; Schnittlänge aus Einstecktiefe; Manifold-Körper

## Abnahme

Property-Tests B-12.6 (geschlossen, Port-Lage Z42, Normalen entgegengesetzt); Verbinder-Regel female+female → Nippel, male+male → Muffe an 10 Fällen; Port-Tabelle generiert und eingefroren

## Offene Frage

Die Port-Tabelle soll «eingefroren» werden. Eingefroren heisst Erwartungswerte festschreiben; dafür
fehlen die freigegebenen Katalogmasse (Einstecktiefen, Biegeradien, Nippellängen nach SN EN 1506), die
in Paket 15 offen sind. Bis dahin prüft der Test nur, dass die Tabelle deterministisch erzeugt wird,
mit Testmassen. Frage an den Auftraggeber: Tabelle einfrieren, sobald die Normmasse freigegeben sind?

## Übergabenotiz (14.12.2026)

**Fertig**
- `stk-geom`: `port` (Port mit Lage, Aussennormale, Querschnitt, Verbindungsart, Geschlecht,
  Einstecktiefe), `body` (Dreiecksnetz, Prüfung geschlossen/mannigfaltig, Volumen, Übergabe an
  Manifold), `generators` (`duct_round`, `bend_round`, `reducer_round`, `connector_round` für Nippel
  und Muffe, `cut_length`), `connect` (`connector_for` = Verbinder-Regel, `mate` = Port an Port
  setzen, `port_table` = CSV).
- Abhängigkeiten: `libm 0.2` (MIT/Apache), `manifold3d =0.5.1` (Apache-2.0, baut C++ über cmake).
- Tests `crates/stk-geom/tests/generators.rs`: Property-Tests B-12.6 (geschlossen, keine entarteten
  Dreiecke, Manifold nimmt an, Volumen exakt bzw. nach Pappus, Port-Lage < 1e-5 m, verbundene Ports
  Normalen entgegengesetzt, Transformation mit LV95-Verschiebung kommutiert), Verbinder-Regel an 10
  Fällen, Schnittlänge, Port-Tabelle deterministisch.

**Nicht fertig**
- Port-Tabelle nicht eingefroren (siehe Offene Frage).
- Generatoren lesen ihre Masse noch nicht aus dem Katalog (`library.get`); Anbindung folgt mit den
  Platzierbefehlen.

**Annahmen**
- Rohr hat female Enden, Formstücke male Stutzen (Wickelfalzrohr-System); Nippel male, Muffe female.
- Tessellierung: Segmentzahl aus Sehnentoleranz 0,5 mm.

**Prüfen**: `cargo test -p stk-geom` (8 Tests, ca. 2 s nach Build).
