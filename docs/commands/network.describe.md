# network.describe

Netz eines Teilsystems als Text: Baum von Teilstrecken vom Gerät bzw. Anfang bis zu den
Endpunkten, mit Längen, Grössen und Volumenströmen.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profile `lueftung_rechnen`, `lueftung_planen`,
  `hlk`, `platzieren`
- Felder (von Claude am 15.12.2026 im Auftrag festgelegt): `system` (Teilsystem oder Anlage),
  `from` (Startelement; ohne Angabe das erste Gerät, sonst das erste Element mit offenem Ende).
- Eine Teilstrecke (`TS-n`, nur in dieser Antwort nummeriert) ist eine Folge von Elementen ohne
  Verzweigung; sie endet an einem Abzweig (`branch`), einem Endpunkt (`terminal`), einem offenen
  Ende (`open`) oder einer Endkappe (`cap`).
- Volumenströme aus `design.flow` der Bauteile (m³/h oder l/s), stromaufwärts summiert. Das ist
  eine Bilanz, keine Berechnung: Druckverlust und Geschwindigkeit liefert später `calc.run`.
- Antwort: `system`, `root`, `segments[]` (`id`, `parent`, `elements`, `length` mm, `sizes`,
  `parts`, `flow`, `end`, `children`), `lines[]` (eingerückter Baum), `open_ends`, `unreached`
  (getrennte Teile), `cycle`, `total_flow`.

## Fehler

- `E_VALIDATION`: `system` ist kein Teilsystem bzw. keine Anlage; `from` gehört nicht zum Netz.
- `E_NOT_FOUND`: Referenz unbekannt.

## Beispiele

```json
→ network_describe {"system": "SY-0001"}
← {"ok": true, "result": {"system": "SY-0001", "root": "EL-0001", "segments": [{"id": "TS-1", "parent": null, "elements": ["EL-0001"], "length": 2000.0, "sizes": ["250"], "parts": [], "flow": null, "end": "open", "children": []}], "lines": ["SY-0001 ab EL-0001: 1 Teilstrecken, 1 Elemente", "TS-1 EL-0001 · Ø 250 · 2.00 m · – m³/h → offen"], "open_ends": 2, "unreached": [], "cycle": false, "total_flow": null}}
```
