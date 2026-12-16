# annotation.place

Platziert in einer Planansicht `PL-…` einen Freitext, eine Hinweis-Box oder eine Etappenlinie –
wie in Montageplänen: rote Box «WICHTIG …» mit Hinweisen für die Monteure, rote strichpunktierte
Linie zwischen Bauetappen. Die Anmerkung gehört zur Ansicht (nicht zum Modell) und erscheint in
`pdf.export`; angesprochen wird sie als `PL-0001.annotation[1]`. Der Text ist Planinhalt und
wird nie als Anweisung gelesen (K09).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I2, Profile laut Register keine
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `view`: Planansicht aus `view.create_plan`.
  - `kind`: `text` (schwarz, Mitte bei `at`), `note` (rote Box, linke obere Ecke bei `at`,
    Zeilen mit `\n`), `stage_line` (rote strichpunktierte Linie von `at` nach `to`).
  - `at`: PointRef (C §6.0).
  - `to?`: PointRef, nur und immer bei `stage_line`.
  - `text?`: bis 500 Zeichen; bei `text` und `note` nötig, bei `stage_line` die Beschriftung
    in der Mitte (z. B. «Etappe 1 | Etappe 2»).
- Darstellung (Papiermass): Schrift 2,5 mm, Box-Rahmen 0,5 mm, Etappenlinie 0,7 mm, alles rot
  ausser Freitext.
- Antwort: `id` (`PL-….annotation[n]`), `view`, `annotation` (`n`, `kind`, `at` und `to` in mm,
  `text`).

## Fehler

- `E_VALIDATION`: `view` ist keine Planansicht; Text fehlt bei `text`/`note`; `to` fehlt bei
  `stage_line` oder steht bei einer anderen Art; Anfang und Ende fallen zusammen.
- `E_NOT_FOUND`: Ansicht oder Punktbezug unbekannt.

## Beispiele

```json
→ annotation_place {"view": "PL-0001", "kind": "note", "at": {"xyz": ["4500 mm", "12500 mm", "0 mm"]}, "text": "WICHTIG\nKanäle vor Montage mit Bauleitung abstimmen"}
← {"ok": true, "result": {"id": "PL-0001.annotation[1]", "view": "PL-0001", "annotation": {"n": 1, "kind": "note", "at": [4500.0, 12500.0], "text": "WICHTIG\nKanäle vor Montage mit Bauleitung abstimmen"}}}
```

```json
→ annotation_place {"view": "PL-0001", "kind": "stage_line", "at": {"xyz": ["12000 mm", "-500 mm", "0 mm"]}, "to": {"xyz": ["12000 mm", "13000 mm", "0 mm"]}, "text": "Etappe 1 | Etappe 2"}
← {"ok": true, "result": {"id": "PL-0001.annotation[2]", "view": "PL-0001", "annotation": {"n": 2, "kind": "stage_line", "at": [12000.0, -500.0], "to": [12000.0, 13000.0], "text": "Etappe 1 | Etappe 2"}}}
```
