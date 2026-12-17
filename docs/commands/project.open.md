# project.open

Öffnet eine Projektdatei und setzt die Dateisperre; ein vorher offenes Projekt des Zugangs wird
geschlossen und entsperrt. Über MCP nur headless (stdio) oder in der Kommandozeile; bei einer
HTTP-Verbindung gehört das Projekt zum Token (`E_PERMISSION`).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `admin`
- Felder (Claude, Auftrag «alles selber», 16.12.2026): `path` (`.stk` im Projektordner).
- Antwort: `path`, `project`, `name`, `number`, `revision`, `entities`, `levels`, `locked`.

## Fehler

- `E_NOT_FOUND`: Datei gibt es nicht.
- `E_LOCKED`: Ein anderer Zugang hat das Projekt offen.
- `E_PERMISSION`: ausserhalb des Projektordners oder über HTTP.
- `E_VALIDATION`: falsche Endung.

## Beispiele

```json
→ project_open {"path": "mfh-rebberg.stk"}
← {"ok": true, "result": {"path": "/projekte/mfh-rebberg.stk", "project": "PR-0001", "name": "MFH Rebberg", "number": "24-017", "revision": 0, "entities": 0, "levels": 0, "locked": true}}
```
