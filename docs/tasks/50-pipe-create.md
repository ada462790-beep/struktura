# Paket 50 (Welle F): `pipe.create`, `pipe.create_polyline` mit Gefälle

Status: fertig zur Prüfung

## Inhalt

- `stk-place/src/pipe.rs`: beide Befehle (Schema C §6.0.4 mit `slope`, ohne `roll`), Planer
  übersetzt auf die Kette von `duct.create_polyline` und lädt den Typ mit Kategorie `pipe`.
- `polyline.rs`: Kit kennt Kategorie und Verbindungsart (aus `ports[0].joint` des Typs);
  Elemente bekommen die Kategorie des Typs; Gefälle `SlopeSpec` (Anker start/end/Endanschluss,
  Richtung to_end/flow fallend, to_start steigend); Port auf dem Zug muss auf der Gefällelinie
  liegen; Teilsystem muss zur Kategorie passen (Rohr → VL/RL/KON, Kanal → Luftarten).
- `system.create_subsystem`: neue Arten `VL`, `RL`, `KON` für Anlagen mit Medium ≠ `air`.
- Testkatalog `fixtures/catalogs/test-press.json` (erfundenes Pressfitting-System: Rohr, Bogen
  r = 1,5·d, Nippel; nur Testdaten, `untrusted`).
- Felder und Arten von Claude im Auftrag «alles selber» festgelegt.

## Abnahme

- Zug mit 1 % zum Ende: 60 mm Fall auf 6 m, Bogen aus dem Pressfitting-Katalog, Kategorie `pipe`.
- Zwei Punkte mit 5 ‰ steigend, Anker am Ende: Anfang 15 mm tiefer.
- Fehler: Kanaltyp → `E_VALIDATION /type`; Kanal mit `slope` → Schema; `"steil"` → `E_UNIT`;
  60 % → `E_VALIDATION`; `to_drain_point` → `E_ENUM`; Rohr in ZUL bzw. Kanal in VL →
  `E_VALIDATION /system`; drei Punkte bei `pipe.create` → `/route/points`.
- Doku-Beispiele laufen als Kontrakttests.

Tests: `crates/stk-place/tests/pipe.rs` (5).

## Übergabenotiz

Nicht drin: `to_drain_point` und `slope_rules` (Gefälleregeln je Medium), `bendable` (gebogen
statt Formstück), Rohre im IFC-Export, Dämmregel für Rohre, echte Rohrkataloge (Normwerte fehlen).
Der Bogen zwischen zwei geneigten Strängen wird über den räumlichen Winkel gewählt (bei 1 % liegt
er unter 0,01° neben 90°). `flow` nimmt die Zugrichtung als Fliessrichtung an, bis Teilsysteme eine
Fliessrichtung kennen.
