# part.update

Typ, Grösse, Drehung oder Auslegungswerte eines gesetzten Bauteils ändern (Klappe, Regler,
Durchlass, Schalldämpfer …). Die Lage bleibt am Bezug der ursprünglichen Platzierung; angrenzende
gerade Kanäle werden nachgeführt.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `element`, `type`, `size`, `rotation`,
  `design` (Namen wie bei `part.place`, C §6.0.5). `null` in `design` entfernt einen Wert.
- Bezug: frei gesetzt (`point`) → Ursprung bleibt, `rotation` dreht um die Senkrechte; an einen
  Port gesteckt (`connector`) → der gesteckte Port bleibt, `rotation` dreht um seine Achse; in einen
  Kanal eingesetzt (`insert_into`) → der Anker (Mitte, `port_a`, `port_b`) bleibt, `rotation` ist
  die Drehung um die Kanalachse.
- Verbundene Ports müssen Ø, Richtung und Geschlecht behalten (A13). Verschiebt sich ein
  verbundener Port nur entlang seiner Achse und ist der Gegenport das Ende eines geraden Kanals ohne
  Abzweige, wird der Kanal verlängert bzw. gekürzt (`adjusted`). Sonst lehnt der Befehl ab.
- Antwort: `element`, `changed`, `ports` (neue Lage), `adjusted` (nachgeführte Kanäle),
  `ports_open`.

## Fehler

- `E_VALIDATION`: nichts zu ändern, Element ist kein mit `part.place` gesetztes Bauteil, Typ passt
  nicht zur Kategorie.
- `E_PORT_INCOMPATIBLE`: ein verbundener Port würde Ø, Richtung oder Geschlecht ändern oder sich
  verschieben, ohne dass ein gerades Kanalende folgen kann.
- `E_DOES_NOT_FIT`: ein nachgeführter Kanal würde zu kurz.
- `E_TYPE_NOT_FOUND`, `E_SIZE_NOT_IN_SERIES`: Typ fehlt bzw. hat die Grösse nicht.

## Beispiele

```json
→ part_update {"element": "AR-0001", "type": "lib:test.bauteil.regler", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"element": "AR-0001", "changed": ["type"], "ports": [{"name": "AR-0001.port[a]", "position": [1000.0, 2800.0, 13000.0], "normal": [0.0, -1.0, 0.0], "d": 250.0}, {"name": "AR-0001.port[b]", "position": [1000.0, 3200.0, 13000.0], "normal": [0.0, 1.0, 0.0], "d": 250.0}], "adjusted": ["EL-0001", "EL-0002"], "ports_open": []}}
```
