# network.rebuild_topology

Verbindungen (`connects`) aus der Lage der Ports neu aufbauen: freie Ports, die zusammenliegen,
verbinden; Verbindungen, deren Ports auseinanderliegen, melden oder lösen.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profile `lueftung_planen`,
  `platzieren`
- Felder (von Claude am 15.12.2026 im Auftrag festgelegt): `system` (Teilsystem oder Anlage; ohne
  Angabe das ganze Modell), `remove_stale` (Standard `false`: veraltete Verbindungen nur melden).
- Verbunden wird nur, was direkt passt: gleicher Punkt (0,01 mm), gegeneinander gerichtet,
  gleicher Ø, male an female (A13). Alles andere steht unter `skipped` mit Grund; Formstücke setzt
  `fitting.auto_insert`.
- Antwort: `added`, `stale` (`a`, `b`, `gap` mm, `facing`), `removed`, `skipped`, `kept`.

## Fehler

- `E_VALIDATION`: `system` ist kein Teilsystem bzw. keine Anlage.
- `E_NOT_FOUND`: Referenz unbekannt.

## Beispiele

```json
→ network_rebuild_topology {"system": "SY-0001", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"added": [{"a": "EL-0001.port[b]", "b": "AR-0001.port[a]"}], "stale": [], "removed": [], "skipped": [], "kept": 0}}
```
