# duct.update

Höhenbezug, Seitenbezug, Dämmung oder Typ eines geraden Kanals ändern. Die Lage wird mit den
Typen aus C §6.0 neu gerechnet und gebunden, wie bei `duct.create_polyline`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `element`, `height` (HeightSpec),
  `lateral` (LateralSpec), `roll` (Angle), `insulation` (InsulationSpec; `null` entfernt die
  Dämmung), `type` (TypeRef, gleiche Grösse), `fittings` (FittingPolicy).
- Ändern Dämmung oder Typ die Hülle, wird eine gespeicherte Höhenbindung (`run.height`) neu
  gerechnet: «OK Dämmung 50 mm unter UK Rohdecke» bleibt so, die Achse wandert.
- Verbundene Enden bleiben, wo sie sind: würde ein verbundener Port verschoben, lehnt der Befehl
  ab (Etage im Zug: `duct.offset`; sonst zuerst `connector.disconnect`). Ein neuer Typ muss an
  verbundenen Enden denselben Ø und dasselbe Steckende haben.
- Umfang Paket 29: waagrechte runde Kanäle. Noch nicht drin: `roll` (eckige Kanäle),
  `fittings`, Dämmung nach Regel (`"rule"`), senkrechte Kanäle.
- Antwort: `element`, `changed` (geänderte Felder), `ports` (neue Lage, mm), `heights`.
  Kollision und Abstand wie bei den Platzierbefehlen als Warnungen.

## Fehler

- `E_VALIDATION`: kein gerader Kanal, nichts zu ändern, `roll`, `fittings`, `"rule"`, Hülle
  «insulation» ohne Dämmung, Kanal nicht waagrecht.
- `E_PORT_INCOMPATIBLE`: verbundener Port würde verschoben, neuer Typ passt nicht an den Gegenport.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ fehlt bzw. hat die Grösse nicht.
- `E_NOT_FOUND`, `E_ENUM`, `E_UNIT`: Referenz, Aufzählungswert bzw. Länge unklar.

## Beispiele

```json
→ duct_update {"element": "EL-0001", "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"element": "EL-0001", "changed": ["height"], "ports": [{"name": "EL-0001.port[a]", "position": [1000.0, 1000.0, 13225.0]}, {"name": "EL-0001.port[b]", "position": [1000.0, 5000.0, 13225.0]}], "heights": [{"element": "EL-0001", "edge": "top", "envelope": "body", "z": {"value": 2850.0, "unit": "mm"}}]}, "notes": ["Achse auf +2'725 (ab FBOK)"]}
```
