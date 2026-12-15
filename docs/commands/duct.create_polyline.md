# duct.create_polyline

Kanalzug aus einer Route anlegen (C §6.0.4). Punkte, Höhen- und Seitenbezug nach dem kanonischen
Platzier-Schema (C §6.0.1); Bögen und Nippel setzt die Formstück-Automatik aus dem Katalog (A13,
A23). Kollision und Abstand rechnen auf der Montagehülle (A26, F16).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Eingabeschema wortgleich C §6.0.4 (ohne `slope`, das nur für `pipe.*` gilt).
- Umfang Paket 21: Kanal rund, waagrechter Zug auf einer Höhe. Höhenwechsel an einem Punkt
  (Etagenbogen) folgt mit `duct.offset`, eckig mit den Generatoren eckig, Dämmung nach Regelsatz
  (`"insulation": "rule"`) mit `insulation_rules`.
- Punkte: `{"intersect"}`, `{"xyz"}`, `{"along"}`, `{"base", "offset"}`; erster bzw. letzter Punkt
  auch `{"connector": "<EL>.port[<name>]"}` an einem offenen Port eines eigenen Elements.
- Höhe: `datum` = `<Decke>.uk`/`.uk_min`/`.ok`, `<Unterzug>.uk`, `level:"<Name>".ffb`/`.rb`,
  ein Port oder `{"z": …}`; `offset` positiv nach oben; `edge` top/bottom/axis, `envelope`
  body/insulation/mounting (mounting unten = UK Traverse mit `support_allowance` des Typs).
- Seite: `datum` = Achse (`grid:C`) oder Wandteil (`<WD>.seite.a`, `.seite.b`, `.achse`; vorerst a/b statt innen/aussen, Entscheid
  15.12.2026); jeder
  Abschnitt parallel zum Bezug wird auf `distance` gelegt, die Seite ergibt sich aus der Lage.
- Formstücke: Richtungswechsel → Bogen aus `system.bend` des Typs, Winkel aus der Winkelreihe,
  Radius nach Typregel; zwei Rohre in einer Flucht oder Rohr an Rohr am Anschluss → Nippel aus
  `system.nipple` (female + female, A13). Bogenstutzen und Nippel greifen um die Einstecktiefe in
  das Rohr: Zuschnitt = Achslänge + Einstecktiefen.
- Antwort nach C §6.0.3: `elements`, `fittings`, `connectors`, `ports_open`, `heights` (Kote der
  gebundenen Kante ab FBOK des Geschosses, in dem der Zug liegt; ohne Geschoss ab Projektnull;
  Entscheid Auftraggeber 15.12.2026), `lengths` (`axis`, `cut`, `joints_estimated` nach Lieferlänge);
  `warnings` mit `W_CLASH` (`envelope` body bzw. mounting, `overlap`) und `W_CLEARANCE` (`gap`,
  Sollabstand 30 mm nach C §6.0.4, bestätigt 15.12.2026); `notes` mit dem Höhenbezug als Kote.
- Katalogdaten ohne `confirmed_by_review` sind `untrusted` (`/fittings`, `/connectors`).

## Fehler

- `E_VALIDATION`: kein Teilsystem (`/system`), weniger als zwei Punkte, Zug ohne Höhe
  (`/route/height`), Höhenwechsel an einem Punkt, Fang-ID statt Referenz, Seite ohne parallelen
  Abschnitt, Ellbogen nicht nach Typregel (`/fittings/elbow`), Dämmung nach Regel, Sondermass.
  Verstösse gegen das Schema (z. B. unbekannte Kante) sind ebenfalls `E_VALIDATION`.
- `E_NOT_FOUND`: Achse, Bezugsobjekt, Element oder Port gibt es nicht.
- `E_AMBIGUOUS_REF`: Achse mehrfach, Zug liegt auf der Bezugslinie des Seitenbezugs.
- `E_TYPE_NOT_FOUND`: Katalogtyp oder Bürobibliothek fehlt.
- `E_SIZE_NOT_IN_SERIES`: Grösse nicht in der Reihe des Typs (mit nächstgelegenen Grössen).
- `E_NO_FITTING`: kein Bogen dieses Winkels bzw. kein Bogen- oder Nippeltyp im Katalog.
- `E_DOES_NOT_FIT`: Abschnitt zu kurz für die Formstücke, Anschluss nicht auf Zughöhe.
- `E_PORT_INCOMPATIBLE`: Port belegt, Durchmesser oder Steckrichtung passt nicht, Formstück nötig
  bei `mode`/`connectors` = none.

## Beispiele

```json
→ duct_create_polyline {"type": "lib:test.rund.rohr", "size": "250", "system": "subsystem:ZUL-1", "route": {"points": [{"intersect": ["grid:C", "grid:1"]}, {"intersect": ["grid:C", "grid:3"]}, {"intersect": ["grid:D", "grid:3"]}], "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"}, "lateral": {"edge": "axis", "datum": "WD-0001.achse", "distance": "300 mm"}}, "insulation": null, "fittings": {"mode": "auto", "connectors": "auto"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"elements": ["EL-0001", "EL-0002"], "fittings": [{"id": "EL-0003", "kind": "bend", "angle": "90°", "radius": {"value": 250, "unit": "mm"}, "rule": "Richtungswechsel 90° → Bogen R = 1,0·d (Typregel)", "type": "lib:test.rund.bogen", "size": "250", "article": null, "auto": true}], "connectors": [], "ports_open": ["EL-0001.port[a]", "EL-0002.port[b]"], "heights": [{"element": "EL-0001", "edge": "top", "envelope": "body", "z": {"value": 2850, "unit": "mm"}, "binding": "OK = UK DE-0001 −50 mm"}], "lengths": [{"element": "EL-0001", "axis": {"value": 11710, "unit": "mm"}, "cut": {"value": 11750, "unit": "mm"}, "joints_estimated": 3}]}, "warnings": [{"code": "W_CLASH", "entities": ["EL-0001", "TR-0001"], "envelope": "body", "overlap": {"value": 150, "unit": "mm"}}], "notes": ["OK = UK DE-0001 −50 mm → +2'850 (gebunden)", "Achse 300 mm vor WD-0001.achse (gebunden)"], "next": ["duct_offset", "connector_connect", "part_place"]}
```

```json
→ duct_create_polyline {"type": "lib:test.rund.rohr", "size": "250", "system": "SY-0001", "route": {"points": [{"connector": "EL-0002.port[b]"}, {"xyz": ["9000 mm", "5500 mm", "0 mm"]}], "height": {"edge": "axis", "datum": "EL-0002.port[b]", "offset": "0 mm"}}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"elements": ["EL-0004"], "fittings": [], "connectors": [{"id": "EL-0005", "kind": "nipple", "between": ["EL-0002", "EL-0004"], "article": null}], "ports_open": ["EL-0004.port[b]"]}}
```
