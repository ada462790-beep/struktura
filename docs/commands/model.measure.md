# model.measure

Abstand, Achslänge oder lichte Höhe messen.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profile `lueftung_planen`, `architektur`,
  `platzieren`
- Felder (von Claude am 15.12.2026 im Auftrag festgelegt): `a`, `b`, `kind` (`distance` Standard,
  `length`, `clear_height`). Punkte als `PointRef` (C §6.0.1), als Port (`EL-0001.port[a]`) oder
  als Höhenbezug (`DE-0001.uk`, `level:"3.OG".ffb`), der nur eine Höhe liefert.
- `distance`: räumlich, wenn beide Punkte Lage und Höhe haben; in der Ebene, wenn eine Höhe fehlt
  (z. B. Achsschnitt); senkrecht zwischen Höhenbezügen. Antwort `distance`, `mode`, `dx`, `dy`,
  `dz`, `horizontal`, `text` (mm).
- `length`: Achslänge eines Kanals oder Rohrs (`a` = Element).
- `clear_height`: an einem Punkt mit Lage und Höhe von der Oberkante darunter (Decke bzw. FBOK des
  Geschosses) bis zur Unterkante der nächsten Decke, des Unterzugs oder Dachs darüber. Gerechnet auf
  den Hüllquadern der Referenzobjekte; bei geneigten Flächen ist das eine Näherung.

## Fehler

- `E_VALIDATION`: `b` fehlt beim Abstand, Element ohne Achse, Punkt ohne Höhe bei `clear_height`,
  unbekanntes `kind`.
- `E_NOT_FOUND`: Port oder Bezug unbekannt, keine Decke über dem Punkt.

## Beispiele

```json
→ model_measure {"a": "level:\"3.OG\".ffb", "b": "DE-0001.uk"}
← {"ok": true, "result": {"kind": "distance", "distance": 2900.0, "mode": "senkrecht", "dx": null, "dy": null, "dz": 2900.0, "horizontal": null, "text": "Abstand senkrecht 2900 mm"}}
```
