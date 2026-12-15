# connector.connect

Zwei Ports verbinden oder an einer Abzweigstelle eines Kanals einen Sattel setzen und von dort zu
einem Port verbinden (C §6.0.6). Formstücke und Verbinder kommen nur aus dem Katalog (A13, A23).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Eingabeschema wortgleich C §6.0.6: `a` (Treiberseite, Port oder `<EL>.achse.at[mm=…]`), `b`
  (Port), `fittings` (FittingPolicy), `fitting` (ausdrücklich gewähltes Formstück).
- Zwischen den Ports entsteht höchstens eine **gerade, L- oder Z-Verbindung** (≤ 2 Bögen in einer
  Ebene). Die Z-Verbindung nimmt den Winkel nach `fittings.offset` (`flattest` = flachster, der
  passt). Female an female bekommt einen Nippel, male an female wird direkt gesteckt. Mehr als
  das ist `E_DOES_NOT_FIT` mit dem Vorschlag `duct_create_polyline`.
- Abzweig: `a` = `<EL>.achse.at[mm=…]` setzt einen **Sattel**, der den Kanal nicht teilt. Der Kanal
  bekommt den Port `port[abzweig_<n>]`, der Sattelstutzen zeigt quer zur Achse zu `b`. Den Satteltyp
  liefern `fitting`, ein Sattel in `fittings.prefer_types` oder `system.saddle` des Kanaltyps.
- Neue Kanäle haben den Typ des Kanals an `a` (sonst an `b`, sonst den ersten aus
  `prefer_types`) in der Grösse des Ports.
- Umfang Paket 23: rund, gleicher Durchmesser an beiden Enden; T-Stück, Hosenstück, Reduktion und
  Flexschlauch (`terminal_link: "flex"`) folgen.
- Antwort: `fittings`, `elements`, `connectors`, `ports_open`, `connection` (`direkt`, `gerade`,
  `L`, `Z`), `lengths`; `warnings` mit `W_CLASH`/`W_CLEARANCE` der neuen Kanäle.
- Katalogdaten ohne `confirmed_by_review` sind `untrusted` (`/fittings`, `/connectors`).

## Fehler

- `E_VALIDATION`: `b` als Abzweigstelle, `a` und `b` am selben Element, Abzweig nicht auf einem
  geraden Kanal, Kanaltyp unklar, Flexschlauch, T-Stück/Hosenstück.
- `E_NOT_FOUND`: Element oder Port gibt es nicht.
- `E_PORT_INCOMPATIBLE`: Port schon verbunden, Sattel passt nicht zu den Durchmessern.
- `E_DOES_NOT_FIT`: mehr als L/Z nötig, Schnittpunkt hinter einem Port, zu wenig Länge für die
  Z-Verbindung, Ports liegen aufeinander ohne passende Steckrichtung.
- `E_NO_FITTING`: kein Bogen, Nippel oder Sattel im Katalog, Reduktion nötig, `offset_piece`.
- `E_OUT_OF_RANGE`: Abzweig liegt nicht ganz auf dem Kanal.
- `E_AMBIGUOUS_REF`: `b` liegt auf der Kanalachse (Richtung des Abzweigs unklar).
- `E_SIZE_NOT_IN_SERIES`: der Kanaltyp hat die Grösse des Ports nicht.

## Beispiele

```json
→ connector_connect {"a": "EL-0001.port[b]", "b": "EL-0002.port[a]", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"fittings": [{"id": "EL-0005", "kind": "bend", "angle": "90°", "radius": {"value": 250, "unit": "mm"}, "rule": "Richtungswechsel 90° → Bogen R = 1,0·d (Typregel)", "type": "lib:test.rund.bogen", "size": "250", "article": null, "auto": true}], "elements": ["EL-0003", "EL-0004"], "connectors": [{"id": "EL-0006", "kind": "nipple", "between": ["EL-0001", "EL-0003"], "article": null}, {"id": "EL-0007", "kind": "nipple", "between": ["EL-0002", "EL-0004"], "article": null}], "ports_open": [], "connection": "L"}, "warnings": [], "next": ["network_open_ends", "part_place"]}
```
