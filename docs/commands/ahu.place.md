# ahu.place

Setzt ein Lüftungsgerät aus dem Katalog frei an einen Punkt und ordnet seine Anschlüsse den
Teilsystemen zu (Aussenluft, Fortluft, Zuluft, Abluft). Körper und Anschlüsse kommen aus dem
Katalogtyp (Kategorie `equipment`), z. B. aus einem Hersteller-IFC, das
`struktura library from-ifc` in einen Katalog umgewandelt hat. Ursprung des Geräts ist die Mitte
des Grundrisses an der Unterkante.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I2, Profil `lueftung_planen`
- Felder (Claude, Auftrag «alles selber», 16.12.2026; C nennt für `ahu.place` keine Felder):
  - `type`: TypeRef (C §6.0) eines Katalogtyps der Kategorie `equipment`.
  - `size`: SizeSpec, bei Geräten der Grössenschlüssel des Typs (z. B. `"160"`).
  - `placement`: Placement mit `point`, `height` (Kante `bottom` = Unterkante Gerät, `top` braucht
    Spalte `h`), `rotation` (Grad um die Hochachse) und optional `host`; `insert_into` und
    `connector` gibt es für Geräte nicht.
  - `systems?`: Anschluss → Teilsystem, z. B. `{"port[a]": "subsystem:AUL-1"}`. Die Zuordnung
    steht je Anschluss in der Komponente `ahu.systems` (EntityId-Felder), weil ein Gerät zu
    mehreren Teilsystemen gehört.
  - `design?`: Auslegungswerte, z. B. `{"flow": "350 m3/h"}`.
- Kurz-ID `GR-…` (A-Register, Kurz-IDs). Im Plan erscheint das Gerät als grauer Grundriss Breite ×
  Tiefe (Spalten `b` und `t`), die Stutzen als Doppelkreis mit Mittelkreuz in der Farbe des
  zugeordneten Teilsystems (ZUL rot, ABL gelb, AUL grün, FOL blau), daneben ein Kasten
  «Lüftungsgerät / Fabrikat / Typ / Volumenstrom»; in der Positionstabelle als Art «Gerät».
- Kanäle anschliessen: Kanal unter der Decke legen (`duct.create`/`duct.create_polyline`), dann
  `connector.connect {"a": "GR-0001.port[a]", "b": "<EL>.port[a]"}` – der Kern setzt das
  senkrechte Stück, den Bogen und den Nippel aus dem Katalog (L-Verbindung).
- Der Beschriftungskasten sucht sich im Plan einen freien Platz (rechts, unten, links, oben).
- Antwort wie `part.place`: `id`, `placement` (`point`), `ports` (Lage, Normale, Ø), `ports_open`.

## Fehler

- `E_VALIDATION`: Lage nicht als `point`; Katalogtyp ist kein Gerät (`/category`); Anschluss gibt
  es im Typ nicht (`/systems/port[x]`, Hinweis nennt die Anschlüsse); Bezug ist kein Teilsystem.
- `E_NOT_FOUND`: Katalogtyp, Teilsystem oder Punktbezug unbekannt.

## Beispiele

```json
→ ahu_place {"type": "lib:test.hersteller.tg_350_r", "size": "160", "placement": {"point": {"xyz": ["22000 mm", "1500 mm", "12900 mm"]}, "rotation": 90}, "systems": {"port[b]": "subsystem:ZUL-1"}}
← {"ok": true, "result": {"id": "GR-0001", "placement": "point", "elements": [], "connectors": [], "ports_open": ["GR-0001.port[a]", "GR-0001.port[b]", "GR-0001.port[c]", "GR-0001.port[d]", "GR-0001.port[rohr_1]", "GR-0001.port[rohr_2]"]}}
```
