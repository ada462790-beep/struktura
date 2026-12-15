# Paket 51 (Welle F): `pipe.set_slope`

Status: fertig zur Prüfung

## Inhalt

- `stk-place/src/setslope.rs`: Zug sammeln (gerade Rohre, Bögen, Nippel über `connects`),
  in Zugrichtung ordnen (port[a] → port[b]), Ecken aus Achsen, Bogenscheiteln und Nippelmitten,
  neue Höhen ab Bezugspunkt. Die Kette von `pipe.create_polyline` rechnet Achsen, Ports und Bögen
  neu; die alten Kurz-IDs werden der Reihe nach vergeben und die Ergebnisse als Änderungen
  (`Set`) an die bestehenden Elemente geschrieben. IDs, Kurz-IDs und Verbindungen bleiben.
- `polyline.rs`: Bei Rohren mit Gefälle wählt die Kette den Bogen nach dem Winkel im Grundriss.
  Die Abweichung im Raum (etwa r² rad, 2 % → 0,02°) nimmt die Verbindung auf, höchstens 1°.
- Testkatalog `test-press.json`: Testkugelhahn (`valve`) ergänzt.
- Felder `{element, slope}` von Claude im Auftrag «alles selber» festgelegt.

## Abnahme

- 2 % auf einem Zug Rohr–Bogen–Rohr: 0 neu, 3 geändert, Anfang bleibt, Ende 120 mm tiefer,
  Bogenports decken sich mit den Rohrenden, `model.validate connections` ohne Befund.
- Anker als Anschluss am Ende, `to_start`: Ende bleibt, Anfang 30 mm tiefer.
- Zug mit angehängtem Nippel + Rohr: alle 5 Elemente folgen (90 mm auf 9 m).
- Fehler: Decke → `/element`; `"flach"` → `E_UNIT`; `to_drain_point` → `E_ENUM`; Anker mitten im
  Zug → `/slope/anchor`; Kugelhahn am freien Ende → `E_PORT_INCOMPATIBLE` mit
  `connector.disconnect`; am Bezugspunkt bleibt er (Hinweis).

Tests: `crates/stk-place/tests/setslope.rs` (5).

## Übergabenotiz

Nicht drin: Züge mit Abzweigen oder gemischter Richtung (`E_VALIDATION`), `to_drain_point`,
Mindestgefälle `W_SLOPE_BELOW_MIN` (Regelsatz `slope_rules` fehlt), Kollisionsprüfung der neuen
Lage (Hinweis auf `check.run`). Am Bezugspunkt angeschlossene Teile bleiben in Lage; ihre
Anschlussrichtung weicht um atan(r) ab (Hinweis in `notes`).
