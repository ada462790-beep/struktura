# fitting.insert

Ein Formstück oder einen Verbinder aus dem Katalog gezielt an einen Anschluss setzen (C §6.0.7),
zum Beispiel einen Bogen 45° in eine bestimmte Richtung, eine Reduktion oder eine Endkappe. Der
Anschluss ist der Treiberport (DrivenBy, A23): Das Formstück folgt ihm.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `lueftung_planen`, `platzieren`
- Eingabeschema wortgleich C §6.0.7: `kind`, `type`, `size`, `params`, `placement`,
  `orientation` (`outlet_towards`, `rotation`), `insulation`.
- `placement.connector` = offener Port, an den das Formstück mit seinem `port[a]` gesteckt wird.
  Gleicher Durchmesser, Verbindung nach A13: male in female direkt; female an female braucht einen
  Nippel (`kind: nipple`), male an male eine Muffe (folgt).
- `kind: bend`: `params.angle` muss in der Winkelreihe des Typs liegen (±0,01°), sonst
  `E_NO_FITTING` mit den verfügbaren Winkeln. `params.radius` darf nur den Katalogradius nennen.
  Lage: Scheitel um `t = r·tan(α/2) + Einstecktiefe` vor dem Anschluss, Ausgang um `t` weiter in
  der neuen Richtung. Die Richtung kommt aus `orientation.outlet_towards` (Punkt oder Linie wie
  `grid:1`; der Bogen biegt in der Ebene aus Anschlussachse und Zielpunkt zu ihm hin) oder aus
  `orientation.rotation` (0° = nach oben, 90° = nach rechts gesehen in Flussrichtung, Drehung um
  die Anschlussachse).
- `kind: reduction`, `end_cap`, `nipple`: Lage aus der Port-Schablone des Typs (A25),
  `port[a]` gegen den Anschluss; `rotation` dreht um die Anschlussachse.
- Kurz-ID `EL` (R11), Kategorie `fitting`, `part_of` das Teilsystem des Anschlusselements.
- Umfang Paket 25: runde Ports, `placement.connector`, Arten `bend`, `reduction`, `end_cap`,
  `nipple`. Noch nicht drin: `point` und `insert_into`, die übrigen Arten (Abzweige über
  `connector.connect`, Etagen über `duct.offset`), Dämmung, Kollisionsprüfung des Formstücks.
- Antwort: `fittings` (`id`, `kind`, `angle`, `rule`, `type`, `size`, `article`, `auto: false`),
  `ports` (Weltlage), `ports_open`.

## Fehler

- `E_VALIDATION`: Art noch nicht umgesetzt (`/kind`), Typ passt nicht zur Art (`/type`),
  Winkel fehlt (`/params/angle`), andere Platzierung als `connector` (`/placement`), Dämmung.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ bzw. Grösse fehlt im Katalog.
- `E_NO_FITTING`: Winkel nicht in der Reihe, anderer Radius.
- `E_PORT_INCOMPATIBLE`: Durchmesser verschieden, Port belegt, male an male bzw. female an female.
- `E_AMBIGUOUS_REF`: Zielpunkt liegt auf der Anschlussachse.
- `E_NOT_FOUND`, `E_UNIT`: Referenz bzw. Winkel unklar.

## Beispiele

```json
→ fitting_insert {"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "45°"}, "placement": {"connector": "EL-0001.port[b]"}, "orientation": {"rotation": "90°"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"fittings": [{"id": "EL-0002", "kind": "bend", "angle": "45°", "rule": "Bogen 45° gezielt gesetzt (Winkelreihe des Typs) – Katalogdaten nicht freigegeben", "type": "lib:test.rund.bogen", "size": "250", "article": null, "auto": false}], "ports_open": ["EL-0002.port[b]"]}, "next": ["duct_create_polyline", "connector_connect"]}
```

```json
→ fitting_insert {"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "params": {"angle": "37°"}, "placement": {"connector": "EL-0001.port[b]"}, "dry_run": true}
← {"ok": false, "error": {"code": "E_NO_FITTING", "message": "Kein Bogen 37° in lib:test.rund.bogen (Winkelreihe)", "field": "/params/angle"}}
```
