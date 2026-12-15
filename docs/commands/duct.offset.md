# duct.offset

Einen geraden Kanal abschnittweise in Höhe und/oder Seite versetzen, z. B. unter einem Unterzug
durch. Die Etage besteht aus zwei Bögen gleichen Winkels und einem schrägen Rohr dazwischen
(`FittingPolicy.offset`, C §6.0.1). Kollision und Abstand rechnen auf der Montagehülle (A26, F16).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Eingabefelder freigegeben vom Auftraggeber am 15.12.2026: `element` (gerader Kanal), `from` und
  `to` als Achsstationen `"<EL>.achse.at[mm=…]"` (mm ab `port[a]`), `height` (HeightSpec),
  `lateral` (LateralSpec), `fittings` (FittingPolicy, wirksam ist `offset`). `height` oder
  `lateral` muss angegeben sein.
- `from` und `to` begrenzen den Abschnitt, der **ganz in der neuen Lage** liegt. Die Etagen liegen
  davor bzw. danach, also ausserhalb von `from … to`. Ohne `to` liegt der Kanal ab `from` bis zum
  Ende in der neuen Lage; das geht nur, wenn `port[b]` frei ist.
- `fittings.offset`: `flattest` (Standard) = flachster Winkel der Winkelreihe, der in die
  verfügbare Länge vor `from` und nach `to` passt; `15°` … `90°` = fester Winkel aus der Reihe.
  `offset_piece` (Etagenstück) gibt es im Katalog noch nicht.
- Das Element wird gekürzt, nicht ersetzt; neue Kanäle und Bögen kommen dazu. Eine Verbindung an
  `port[b]` des Elements wandert an das neue Endstück.
- Umfang Paket 22: Kanal rund und waagrecht, ein Versatz je Aufruf.
- Antwort: `element`, `elements` (Element zuerst, dann die neuen Kanäle in Fliessrichtung),
  `offset` (`delta`, `angle`, `etagen`, `length_per_etage`, `rule`), `fittings`, `connectors`,
  `ports_open`, `heights` (Kote des verschobenen Abschnitts ab FBOK), `lengths`; `warnings` mit
  `W_CLASH`/`W_CLEARANCE` für alle Stücke.
- Katalogdaten ohne `confirmed_by_review` sind `untrusted` (`/fittings`).

## Fehler

- `E_VALIDATION`: Element ist kein gerader Kanal (`/element`), Station falsch geschrieben oder auf
  einem anderen Element (`/from`, `/to`), `to` nicht nach `from`, kein Versatz (`/height`,
  `/lateral`), Kanal nicht waagrecht.
- `E_OUT_OF_RANGE`: Station liegt nicht auf der Achse des Elements.
- `E_DOES_NOT_FIT`: zu wenig Länge vor `from` bzw. nach `to` (mit Längenbedarf) oder Versatz so
  klein, dass zwischen den Bögen kein Rohr Platz hat.
- `E_NO_FITTING`: Winkel nicht in der Winkelreihe, kein Bogentyp, `offset_piece`.
- `E_PORT_INCOMPATIBLE`: ohne `to`, aber `port[b]` ist verbunden.
- `E_ENUM`: unbekannte Kante.

## Beispiele

```json
→ duct_offset {"element": "EL-0001", "from": "EL-0001.achse.at[mm=5750]", "to": "EL-0001.achse.at[mm=6250]", "height": {"edge": "top", "envelope": "mounting", "datum": "TR-0001.uk", "offset": "-50 mm"}, "fittings": {"offset": "flattest"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"element": "EL-0001", "elements": ["EL-0001", "EL-0004", "EL-0005", "EL-0006", "EL-0007"], "offset": {"delta": {"value": 200, "unit": "mm"}, "angle": "15°", "etagen": 2, "length_per_etage": {"value": 892.24, "unit": "mm"}, "rule": "Versatz 200 mm → Etagenbogen aus 2 Bögen 15° (flachster Winkel, der passt)"}, "ports_open": [], "heights": [{"element": "EL-0005", "edge": "top", "envelope": "mounting", "z": {"value": 2650, "unit": "mm"}, "binding": "OK (Montagehülle) = UK TR-0001 −50 mm"}]}, "warnings": [], "notes": ["OK (Montagehülle) = UK TR-0001 −50 mm → +2'650 (gebunden)"], "next": ["model_get", "connector_connect"]}
```
