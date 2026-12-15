# check.list_findings

Hinweise `HW-…` eines Prüflaufs `PF-…` lesen, seitenweise.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `run` (ohne Angabe
  der jüngste Prüflauf), `severity` (`error` oder `warning`); dazu die gemeinsamen Felder `limit`
  (Standard 50) und `cursor` (aus `next_cursor`, gilt nur für denselben Stand).
- Antwort: `run`, `checker`, `total`, `returned`, `items` (nach HW-Nummer), `next_cursor`.

## Fehler

- `E_NOT_FOUND`: noch kein Prüflauf (Folgeaufruf `check.run`).
- `E_VALIDATION`: `run` ist kein Prüflauf; Cursor unlesbar.
- `E_CURSOR_STALE`: Cursor stammt von einem anderen Stand.

## Beispiele

```json
→ check_list_findings {"severity": "warning", "limit": 1}
← {"ok": true, "result": {"run": "PF-0001", "checker": "topology", "total": 2, "returned": 1, "items": [{"id": "HW-0001", "code": "TOPO_OPEN_END", "severity": "warning", "refs": ["EL-0001.port[a]"], "message": "Offenes Ende EL-0001.port[a] (Ø 250)", "run": "PF-0001", "status": "open"}], "next_cursor": "c6-1"}}
```
