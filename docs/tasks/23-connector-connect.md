# Paket 23 (Welle B): `connector.connect` – Ports verbinden, Sattel setzen

Status: fertig zur Prüfung; offen nur der Golden-Fall (Normwerte)

## Inhalt

`connector.connect` nach C §6.0.6 (Schema wortgleich, keine neuen Feldnamen):

- Port an Port: gerade, L- oder Z-Verbindung (≤ 2 Bögen in einer Ebene) mit der
  Formstück-Automatik aus Paket 21 (`build_chain`). Die Z-Verbindung wählt den Winkel nach
  `fittings.offset` mit der Etagen-Geometrie aus Paket 22. Nippel bei female an female (A13).
- Abzweig: `a` = `<EL>.achse.at[mm=…]` setzt einen Sattel. Der Kanal wird nicht geteilt (A23),
  er bekommt nur den Port `port[abzweig_<n>]`. Vom Sattelstutzen geht es wie oben zum Port `b`.
- Testkatalog `fixtures/catalogs/test-abzweig.json` mit einem Sattel (erfundene Testmasse,
  `untrusted`). `test-rund.json` bleibt unverändert, damit der Golden-Hash von fx-katalog gleich
  bleibt.

## Abnahme

- Gerade: zwei Rohre in einer Flucht → Rohr 1840 mm und zwei Nippel; Ports liegen aufeinander;
  Replay bitgleich; ein zweiter Aufruf scheitert mit `E_PORT_INCOMPATIBLE`.
- L: Bogen 90° im Achsschnittpunkt. Z: 500 mm Versatz auf 3000 mm → 2 Bögen 15° (flachster),
  mit `offset: "45°"` zwei Bögen 45°.
- Sattel Ø 160 auf Ø 250 bei 1000 mm: Hauptkanal bleibt ein Element (1 geändert), Sitz auf
  x = 1125, Stutzen auf x = 1185; zweiter Abzweig über `prefer_types` bekommt `port[abzweig_2]`.
- Jeder genannte Fehlercode hat einen auslösenden Test; das Doku-Beispiel läuft wie gezeigt.

Tests: `crates/stk-place/tests/connect.rs` (5, brauchen den IFC-Worker), Einheitstest in
`connect.rs`.

## Offene Fragen

1. Golden-Fall erst mit den Normwerten SN EN 1506 (Sattelmasse inbegriffen).

## Übergabenotiz

Fertig: Befehl, Doku `docs/commands/connector.connect.md`, Tests, `generated/catalog.json`.

Nicht fertig bzw. bewusst weggelassen:
- T-Stück und Hosenstück (teilen den Kanal), Reduktion bei verschiedenen Durchmessern,
  Flexschlauch (`terminal_link: "flex"`): klare Fehlermeldung mit Feld.
- Sattelwahl nach Flächenverhältnis (`fitting_rules`) gibt es noch nicht: `auto` nimmt den Sattel
  aus `fitting`, `prefer_types` oder `system.saddle`.
- Abstand zwischen zwei Abzweigen auf demselben Kanal wird nicht geprüft.
- Grösse der neuen Kanäle: Zeile des Kanaltyps mit dem Durchmesser des Ports (`size_for_d`).

Annahmen: Der Sattelsitz-Port am Kanal hat `gender: neutral`; die Stutzenrichtung ist die
Senkrechte von der Kanalachse zu `b`.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place`.
