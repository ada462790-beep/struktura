# Paket 60: wall.create

Status: fertig (PR)

## Ziel

`wall.create` aus C (I1, vorschlagen, Profil architektur): eigene Wand zwischen zwei Punkten mit
Dicke und Höhenbezug, fangbar wie eine Referenzwand. Vorstufe für `space.create`.

## Abnahme

- Wand aus zwei PointRef, Höhe ab FBOK; Antwort mit Koten und Seitennamen.
- Fang `wall_face` liefert `WD-….seite.a` der neuen Wand; `{"along": "WD-….achse"}` als Punkt.
- Ausrichtung `side_a`/`side_b` verschiebt die Achse um die halbe Dicke.
- Fehler: oberstes Geschoss ohne Höhe, gleiche Punkte, kein Geschoss, Dicke, Einheit.

## Übergabenotiz

- **Fertig:** `crates/stk-place/src/wall.rs`; Fang-Index nimmt eigene Wände auf (Komponente
  `geometry` wie `ref_geometry`, Geschossfilter über das eigene Geschoss, Achse `WD-….achse`);
  Tests `crates/stk-place/tests/wall.rs` (4), Doku.
- **Annahmen:** Felder nach Auftrag «alles selber». Seite a/b bestimmt wie bei Referenzwänden der
  Fang aus dem Netz (`features::wall`); `alignment` richtet sich danach, damit Fang und Eingabe
  dieselbe Fläche meinen. `type` ist vorerst eine Bezeichnung, weil es keinen Wandtyp-Katalog
  gibt. Wände erscheinen noch nicht in `ifc.export` und `view.render_svg` (folgt mit
  `view.create_plan`).
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test wall`.
