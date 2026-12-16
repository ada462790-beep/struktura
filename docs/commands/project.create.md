# project.create

Legt ein neues Projekt (`.stk`) im freigegebenen Projektordner an und öffnet es gleich. Läuft über
den Host des Zugangs, nicht über eine Sitzung, weil vorher kein Projekt offen sein muss.

- Stufe vorschlagen, Seiteneffekt Datei, Meilenstein I1, Profile `architektur`, `admin`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `path`: Zieldatei `.stk`, relativ zum Projektordner; darf noch nicht bestehen.
  - `name`: Projektname.
  - `number?`: Projektnummer des Büros.
  - `template?`: Vorlage, vorerst nur `leer` (Vorgabe).
- Einheiten: Längen in mm (A08). Normpakete aktiviert später `norm.activate`.
- Ohne `apply` nur Bericht, mit `apply` wird die Datei angelegt. Eine neue Datei im
  freigegebenen Projektordner gilt nicht als Export (Z14): keine Bestätigung nötig.
- Antwort: `path`, `project` (`PR-0001`), `name`, `number`, `template`, `units`, `opened`.

## Fehler

- `E_VALIDATION`: Datei gibt es schon, falsche Endung, unbekannte Vorlage.
- `E_NOT_FOUND`: Ordner gibt es nicht.
- `E_PERMISSION`: Pfad ausserhalb des Projektordners, Stufe zu tief.
- `E_EXPORT_FAILED`: Datei nicht schreibbar.

## Beispiele

```json
→ project_create {"path": "mfh-rebberg.stk", "name": "MFH Rebberg", "number": "24-017"}
← {"ok": true, "result": {"path": "/projekte/mfh-rebberg.stk", "project": "PR-0001", "name": "MFH Rebberg", "number": "24-017", "template": "leer", "units": {"length": "mm"}, "opened": false}}
```
