# check.run

Prüflauf starten. Der Lauf bekommt eine Kennung `PF-…`, jeder Hinweis eine Kennung `HW-…`. Der
Prüflauf ist ein Vorschlag wie ein CalcRun (Z14): Lauf und Hinweise werden gespeichert, das Modell
selbst ändert sich nicht.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Job, Meilenstein I1, Profil `core`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `checker` (C 3.48a),
  `system` (Teilsystem oder Anlage), `refs` (Elemente). Ohne Umfang: alle eigenen Elemente mit
  Katalogtyp.
- Prüfer ab I1:
  - `topology`: kaputte Verbindungen, verwaiste Beziehungen, Teilsystem-Zuordnung (wie
    `model.validate`) und offene Enden (`TOPO_OPEN_END`, Warnung).
  - `clash`: gerade Kanäle gegen die Referenzschicht auf Körper (`CLASH_BODY`, Fehler) und
    Montagehülle (`CLASH_MOUNTING`, Warnung), dazu eigene Kanäle untereinander (Körper; direkte
    Nachbarn und Nachbarn über ein Formstück ausgenommen).
  - `clearance`: Sollabstand der Montagehülle (30 mm) gegen die Referenzschicht (`CLEARANCE`).
  Formstücke und Bauteile prüfen `clash`/`clearance` noch nicht; die Antwort sagt das in `notes`.
- Die übrigen Werte aus C 3.48a antworten mit `E_ENUM` und dem Hinweis «ab I2».
- Antwort: `run`, `checker`, `elements`, `summary` {findings, errors, warnings}, `findings`
  (höchstens 50; alle mit `check.list_findings`), je Hinweis `id`, `code`, `severity`, `refs`,
  `message`, `run`, `status`.

## Fehler

- `E_ENUM`: Prüfer erst ab I2.
- `E_VALIDATION`: `system` ist kein Teilsystem und keine Anlage.
- `E_NOT_FOUND`: Referenz unbekannt.

## Beispiele

```json
→ check_run {"checker": "topology", "system": "SY-0001", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"run": "PF-0001", "checker": "topology", "elements": 3, "summary": {"findings": 2, "errors": 0, "warnings": 2}, "findings": [{"id": "HW-0001", "code": "TOPO_OPEN_END", "severity": "warning", "refs": ["EL-0001.port[a]"], "message": "Offenes Ende EL-0001.port[a] (Ø 250)", "run": "PF-0001", "status": "open"}]}}
```
