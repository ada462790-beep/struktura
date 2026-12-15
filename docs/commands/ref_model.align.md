# ref_model.align

Referenzmodell lagerichtig ausrichten (B-9.13.2). Die Transformation steht am Referenzmodell
(`ref_model.transform`): p_Projekt = R_z(rotation) · p_Datei + translation. Referenzentitäten und
Meshes bleiben unverändert in Dateikoordinaten (A20).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `interop`
- Eingabefelder freigegeben vom Auftraggeber am 14.12.2026 (docs/tasks/13).
- `mode`:
  - `by_origin`: Ursprung der Datei = Projektnull, ohne Drehung.
  - `by_offset`: `offset` (x, y, z; fehlende Achsen = 0) und `rotation` (Grad um z, z. B. `"12.5°"`).
  - `by_points`: `pairs` mit 2–3 Punktpaaren `{"from": {"xyz": […]}, "to": {"xyz": […], "crs": "project"}}`;
    Drehung um z und Versatz nach kleinsten Quadraten, Restabweichungen je Paar in mm.
    Fang- und Achsbezüge als Punkt folgen mit `model.snap_points` (Paket 18).
  - `by_georef`: aus der IfcMapConversion der Datei; das erste so ausgerichtete Modell legt die
    Projektgeoreferenz fest (bis I2).
- Antwort: `transform` (`translation` in mm, `rotation` in Grad, `residuals` in mm) und `max_residual`.

## Fehler

- `E_VALIDATION`: kein Referenzmodell (`/ref_model`), Feld passt nicht zum `mode`, keine
  IfcMapConversion bei `by_georef` (`/mode`), Punkt nicht als `xyz` (`/pairs/<i>/from`).
- `E_UNIT`: Länge oder Winkel nicht lesbar.
- `E_NOT_FOUND`: Referenzmodell gibt es nicht.

## Beispiele

```json
→ ref_model_align {"ref_model": "ref_model:leitbeispiel", "mode": "by_offset", "offset": {"x": "1200 mm", "y": "-300 mm"}, "rotation": "90°"}
← {"ok": true, "proposal": {"id": "VS-0003", "status": "pending"}, "result": {"ref_model": "leitbeispiel", "transform": {"mode": "by_offset", "translation": ["1200 mm", "-300 mm", "0 mm"], "rotation": "90°", "residuals": []}, "max_residual": null}}
```
