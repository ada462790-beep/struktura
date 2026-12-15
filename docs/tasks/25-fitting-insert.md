# Paket 25 (Welle B): `fitting.insert` – Formstück gezielt setzen

Status: fertig zur Prüfung; offen nur Normwerte und echte Herstellerkataloge

## Inhalt

`fitting.insert` nach C §6.0.7 (Schema wortgleich), Platzierung `connector` (Treiberport, A23):

- `bend`: Winkel aus der Winkelreihe des Typs (±0,01°), sonst `E_NO_FITTING` mit den verfügbaren
  Winkeln (Beispiel C: 37° bei Reihe 15/30/45/60/90). Radius nur der Katalogradius. Richtung über
  `orientation.outlet_towards` (Punkt oder Linie wie `grid:1`, `WD-….seite.a`) oder
  `orientation.rotation` um die Anschlussachse (0° = oben, 90° = rechts in Flussrichtung).
- `reduction`, `end_cap`, `nipple`: Lage aus der Port-Schablone (A25), `port[a]` gegen den
  Anschluss.
- Verbindung nach A13 (male in female direkt), `part_of` das Teilsystem des Anschlusselements,
  `connects` Treiberport ↔ `port[a]`.
- Testkatalog `fixtures/catalogs/test-formstuecke.json` (Reduktion 250/160, 250/200, 315/250;
  Endkappe 160, 250, 315; erfundene Masse, `untrusted`).

## Abnahme

- Bogen 45° an einem Kanalende, Drehung 90°: Ausgang bei Scheitel + t in Richtung (sin 45°, cos 45°, 0),
  t = r·tan(22,5°) + Einstecktiefe; Replay bitgleich.
- Bogen 90° mit `outlet_towards` auf einen tieferen Punkt zeigt nach unten.
- 37° → `E_NO_FITTING`, Feld `/params/angle`, nennt 30° und 45°.
- Reduktion 250/160 (Ausgang 200 mm weiter, Ø 160) und Endkappe (kein offener Port mehr).
- Jeder genannte Fehlercode hat einen auslösenden Test; die Doku-Beispiele laufen wie gezeigt.

Tests: `crates/stk-place/tests/fitting.rs` (6, brauchen den IFC-Worker).

## Offene Fragen

1. Golden-Fall erst mit echten Katalogdaten (Herstellerkatalog bzw. SN EN 1506).

## Übergabenotiz

Fertig: Befehl, Doku `docs/commands/fitting.insert.md`, Tests, `generated/catalog.json`.
`place.rs`: Port-Schablonen als `port_templates` herausgelöst (gemeinsam mit `part.place`).

Nicht fertig bzw. bewusst weggelassen:
- Platzierung `point` und `insert_into` (→ `E_VALIDATION` auf `/placement`).
- Arten `offset`, `offset_piece`, `tee`, `saddle`, `wye`, `cross`, `transition`, `coupling`,
  `access_door`, `joint_adapter`, `flex` (→ `E_VALIDATION` auf `/kind`; Sattel über
  `connector.connect`, Etage über `duct.offset`).
- Bögen mit stetigem Winkel (`angle_mode continuous`), eckige Ports, Dämmung, Kollision des
  Formstücks, Muffe bei male an male.

Annahmen: `port[a]` ist der erste Port der Schablone. Der Bogen wird wie bei
`duct.create_polyline` gerechnet (Scheitel, t = r·tan(α/2) + Einstecktiefe), nicht über die
winkelabhängige Port-Schablone.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test fitting`.
