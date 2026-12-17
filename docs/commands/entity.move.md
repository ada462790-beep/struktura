# entity.move

Kanäle, Formstücke und Bauteile um einen Versatz verschieben. Verbindungen innerhalb der Auswahl
bleiben, weil alle Ports um denselben Versatz wandern.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `architektur`, `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `refs`, dazu entweder `offset` `[x, y, z]`
  (Längen) oder `from` + `to` (`PointRef`, C §6.0.1). Haben nicht beide Punkte ein z, wird nur in
  der Ebene verschoben.
- Verbindungen nach aussen müssen frei sein: Ist ein Port der Auswahl mit einem Element ausserhalb
  verbunden, lehnt der Befehl ab (mitverschieben oder zuerst `connector.disconnect`).
- Höhenbindung: Wird ein Kanal senkrecht verschoben, wird seine gebundene Höhe (`run.height`)
  gelöst; ein frei gesetztes Bauteil erhält die neue Lage als Punkt, seine Höhenbindung wird
  gelöst (`unbound`).
- Umfang Paket 35: Kanäle, Formstücke und Bauteile (mit Generator `gen:*`). Wände, Decken und
  Objekte aus Referenzmodellen folgen bzw. sind schreibgeschützt. Kollisionen der neuen Lage werden
  noch nicht geprüft.
- Antwort: `moved`, `offset` (mm), `unbound`.

## Fehler

- `E_VALIDATION`: weder bzw. beides von `offset` und `from`/`to`, Versatz null, Objekt aus einem
  Referenzmodell, Kategorie nicht verschiebbar.
- `E_PORT_INCOMPATIBLE`: Verbindung nach aussen.
- `E_NOT_FOUND`: Referenz unbekannt.

## Beispiele

```json
→ entity_move {"refs": ["EL-0001", "EL-0003", "EL-0002"], "offset": ["0 mm", "500 mm", "0 mm"], "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"moved": ["EL-0001", "EL-0003", "EL-0002"], "offset": [0.0, 500.0, 0.0], "unbound": []}}
```
