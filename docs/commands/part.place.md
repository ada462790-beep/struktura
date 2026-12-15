# part.place

Bauteil aus dem Katalog setzen (C §6.0.5): in einen Kanal einsetzen, an einen offenen Port
stecken oder frei an einen Punkt mit Höhe. Die Lage der Ports kommt aus der Port-Schablone des
Katalogtyps (A25), Verbinder nach A13.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Eingabeschema wortgleich C §6.0.5: `category`, `type`, `size`, `system`, `placement`
  (`point` | `connector` | `insert_into`, dazu `height`, `host`, `rotation`, `roll`), `design`,
  `insulation`, `fittings`.
- `insert_into {element, at, anchor}` teilt den Kanal an der Stelle: Der Kanal wird gekürzt, der
  Rest wird ein neues Element, das Bauteil sitzt dazwischen. `at` = `<EL>.achse.at[mm=…]` oder
  `{"along": "<EL>.achse", "from": "start" | "end", "distance"}`; `anchor` `center` (Standard),
  `port_a`, `port_b`. Male Bauteil in female Rohr wird direkt gesteckt, female an female bekommt
  einen Nippel aus `system.nipple` des Kanaltyps. Verbindungen am alten Kanalende wandern an das
  Reststück.
- `connector` steckt den ersten Port des Bauteils an einen offenen Port (gleiche Regeln).
  `rotation` dreht das Bauteil um die Anschlussachse.
- `point` setzt den Bezugspunkt des Typs (Ursprung der Port-Schablone) an den Punkt. Höhe:
  `edge` `bottom` = Ursprung; `top` und `axis` brauchen die Bauhöhe (Spalte `h`). `rotation` um
  die Senkrechte. `host` steht als Feld `placement.host` (EntityId) am Bauteil, auch für Objekte
  der Referenzschicht (A20).
- Kurz-ID nach R11: `DL` Luftdurchlass, `BK` Brandschutzklappe, `VR` Volumenstromregler, `SD`
  Schalldämpfer, sonst `AR` Armatur.
- Umfang Paket 24: runde Ports. Noch nicht drin: `anchor: install_reference`, Dämmung an
  Bauteilen, Kollisionsprüfung des Bauteilkörpers, `W_STRAIGHT_RUN`.
- Antwort: `id`, `placement`, `elements` (neues Reststück bei `insert_into`), `connectors`,
  `ports` (Weltlage), `ports_open`.

## Fehler

- `E_VALIDATION`: Katalogtyp passt nicht zur `category`, Element ist kein gerader Kanal, Stelle
  nicht auf dem Element, Höhe fehlt (`/placement/height`), Kante ohne Bauhöhe
  (`/placement/height/edge`), `install_reference`, Dämmung, `system` ist kein Teilsystem.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ bzw. Grösse fehlt im Katalog.
- `E_DOES_NOT_FIT`: Bauteil passt an der Stelle nicht in den Kanal.
- `E_PORT_INCOMPATIBLE`: Durchmesser verschieden, Port belegt, Nippel nötig bei `connectors: none`.
- `E_NO_FITTING`: male an male (Muffe) oder kein Nippeltyp.
- `E_NOT_FOUND`, `E_ENUM`, `E_UNIT`: Referenz, Aufzählungswert bzw. Winkel unklar.

## Beispiele

```json
→ part_place {"category": "damper", "type": "lib:test.bauteil.klappe", "size": "250", "system": "SY-0001", "placement": {"insert_into": {"element": "EL-0001", "at": {"along": "EL-0001.achse", "from": "start", "distance": "2000 mm"}}}, "design": {"flow": "600 m3/h"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"id": "AR-0001", "placement": "insert_into", "elements": ["EL-0002"], "connectors": [], "ports": [{"name": "AR-0001.port[a]", "position": [1000, 2850, 13000], "normal": [0, -1, 0], "d": 250}, {"name": "AR-0001.port[b]", "position": [1000, 3150, 13000], "normal": [0, 1, 0], "d": 250}], "ports_open": []}, "next": ["connector_connect", "network_open_ends"]}
```

```json
→ part_place {"category": "terminal", "type": "lib:test.bauteil.durchlass", "size": "400/160", "system": "SY-0001", "placement": {"point": {"intersect": ["grid:B", "grid:2"]}, "host": "DE-0001", "height": {"edge": "bottom", "datum": "DE-0001.uk", "offset": "-600 mm"}}, "design": {"flow": "125 m3/h"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"id": "DL-0001", "placement": "point", "ports_open": ["DL-0001.port[a]"]}, "notes": ["UK = DE-0001 UK −600 mm → +2'300 (gebunden)"]}
```
