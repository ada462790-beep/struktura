# fitting.select

Passende Formstücktypen und -grössen aus dem Katalog für einen offenen Port oder für die
Situation zwischen zwei Ports (A13). Ändert nichts; das gewählte Teil setzt danach
`fitting.insert` (bzw. den Weg `connector.connect`).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `a` (Port), `b` (zweiter Port, optional),
  `kind` (Art wie in `fitting.insert`), `fittings` (FittingPolicy; ausgewertet wird
  `prefer_types` als Filter).
- Ein Kandidat passt, wenn ein Port des Typs denselben Ø wie `a` hat und nach A13 direkt
  steckt (male/female; Sattel: neutral). Mit `b` muss ein anderer Port an `b` passen; für Bögen
  steht dann der nötige Winkel (`angle_needed`) und ob er in der Winkelreihe liegt (`exact`).
- Antwort: `count`, `candidates` sortiert nach Typschlüssel und Grösse mit `kind`, `type`,
  `size`, `article`, `port_to_a`, `port_to_b`, `trust`, bei Bögen `angles`; `notes` mit
  Richtungsänderung und Abstand a → b.
- Umfang Paket 31: runde Typen. Muffen und Übergänge rund/eckig kommen mit dem Katalog.

## Fehler

- `E_VALIDATION`: `a` gleich `b`, Achsstelle statt Port, unbekannte Art.
- `E_NOT_FOUND`: Element oder Port gibt es nicht.

## Beispiele

```json
→ fitting_select {"a": "EL-0001.port[b]", "b": "EL-0002.port[a]"}
← {"ok": true, "result": {"count": 2, "candidates": [{"kind": "bend", "type": "lib:test.rund.bogen", "size": "250", "article": null, "port_to_a": "port[a]", "port_to_b": "port[b]", "trust": "untrusted", "angles": [15.0, 30.0, 45.0, 60.0, 90.0], "angle_needed": "90°", "exact": true}, {"kind": "nipple", "type": "lib:test.rund.nippel", "size": "250", "article": null, "port_to_a": "port[a]", "port_to_b": "port[b]", "trust": "untrusted"}], "notes": ["a → b: Richtungsänderung 90°, Abstand 2236.07 mm"], "next": ["fitting_insert", "connector_connect"]}}
```
