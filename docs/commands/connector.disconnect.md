# connector.disconnect

Verbindung zweier Ports lösen. Hängen die beiden über ein Zwischenstück zusammen (Nippel,
Formstück), wird es mit `remove_fittings: true` samt seinen Verbindungen entfernt.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `a`, `b` (Ports `<Kurz-ID>.port[<name>]`),
  `remove_fittings` (Standard `false`).
- Direkt verbunden: die Beziehung `connects` wird gelöst, beide Elemente bleiben.
- Über ein Zwischenstück (Kategorie `fitting` oder `connector`, mit `a` und `b` verbunden): ohne
  `remove_fittings` Fehler mit Vorschlag; mit `remove_fittings: true` wird das Zwischenstück
  gelöscht. War es noch mit weiteren Ports verbunden, sind diese danach offen (`notes`).
- Antwort: `disconnected` (`[a, b]`), `removed` (gelöschte Zwischenstücke), `ports_open`.

## Fehler

- `E_VALIDATION`: nicht verbunden (`/b`), Zwischenstück ohne `remove_fittings`
  (`/remove_fittings`), Achsstelle statt Port.
- `E_NOT_FOUND`: Element oder Port gibt es nicht.

## Beispiele

```json
→ connector_disconnect {"a": "EL-0001.port[b]", "b": "EL-0002.port[b]", "dry_run": true}
← {"ok": false, "error": {"code": "E_VALIDATION", "message": "EL-0001.port[b] und EL-0002.port[b] sind nicht miteinander verbunden", "field": "/b"}}
```
