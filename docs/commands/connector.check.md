# connector.check

Zwei Ports auf Verträglichkeit prüfen (A13), ohne etwas zu ändern: Medium, Form, Dimension,
Belegung, Geschlecht und Lage. Die Antwort sagt, wie die beiden zusammenkommen (direkt, mit
Nippel, mit Muffe) und welche Teile aus dem Katalog dafür nötig sind, oder warum es nicht geht.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `platzieren`
- Felder (vom Auftraggeber am 15.12.2026 freigegeben): `a`, `b` als ConnectorRef (C §6.0.1),
  hier nur `<Kurz-ID>.port[<name>]`.
- Antwort: `compatible`, `joint` (`direct` male/female, `nipple` female/female, `muff` male/male;
  `null` wenn unverträglich), `parts` (nötige Verbinder aus dem Katalog: Nippel aus
  `system.nipple` des Kanaltyps), `reason` (`code` aus dem Fehlerregister und Meldung, sonst
  `null`), `connected` (die beiden sind schon miteinander verbunden), `checks` je Kriterium
  (`medium`, `shape`, `dimension`, `free`, `gender`, `position` mit Abstand `gap`, Winkel
  zwischen den Richtungen und `aligned`), `notes`, `next`.
- Die Lage macht nichts unverträglich: Liegen die Ports nicht aufeinander, legt
  `connector.connect` den Weg dazwischen.
- Muffen und Flanschpaare gibt es im Katalog noch nicht: male an male ergibt `E_NO_FITTING`.

## Fehler

- `E_VALIDATION`: `a` gleich `b`, Achsstelle statt Port (`/a`, `/b`).
- `E_NOT_FOUND`: Element oder Port gibt es nicht.
- In `reason`: `E_PORT_INCOMPATIBLE` (Medium, Form, Ø, belegt), `E_NO_FITTING` (Muffe, Nippel fehlt).

## Beispiele

```json
→ connector_check {"a": "EL-0001.port[b]", "b": "EL-0002.port[b]"}
← {"ok": true, "result": {"compatible": true, "joint": "nipple", "parts": [{"kind": "nipple", "type": "lib:test.rund.nippel", "size": "250", "article": null, "length": {"value": 80.0, "unit": "mm"}}], "reason": null, "connected": false, "checks": {"medium": {"ok": true, "a": "air", "b": "air"}, "shape": {"ok": true, "a": "round", "b": "round"}, "dimension": {"ok": true, "a": 250.0, "b": 250.0}, "free": {"ok": true, "a": null, "b": null}, "gender": {"a": "female", "b": "female", "joint": "nipple"}, "position": {"gap": {"value": 2000.0, "unit": "mm"}, "angle": "180°", "aligned": false}}, "notes": ["Ports liegen nicht aufeinander: connector.connect legt den Weg dazwischen"], "next": ["connector_connect"]}}
```
