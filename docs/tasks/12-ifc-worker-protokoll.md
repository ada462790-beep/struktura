# Paket 12: IFC-Worker-Protokoll

Status: zur Prüfung (PR)
Woche (Vollzeit): 5

## Inhalt

**IFC-Worker-Protokoll:** `workers/stk-ifcd` (Python, gepinntes IfcOpenShell), JSON-Lines über stdio, Supervisor mit Deadline, `ifc.inspect`

## Abnahme

Absturz-Injektion ergibt `E_WORKER_UNAVAILABLE` und Neustart; `ifc.inspect` auf drei buildingSMART-Beispielen

## Offene Frage

C nennt für `ifc.inspect` nur den Zweck (C §5, Zeile «IFC-Datei lesen ohne Import (Schema, Statistik,
Geschosse, Psets)»), aber kein Ein- und Ausgabeschema. Umgesetzt ist der Vorschlag unten; er lehnt
sich an `ifc.import` (C §6.6) an.

**Entscheid 14.12.2026:** vom Auftraggeber freigegeben wie vorgeschlagen.

| Feld | Vorschlag | Herkunft |
|---|---|---|
| Eingabe `path` (Pflicht) | Pfad relativ zum Projektordner oder absolut, nur freigegebene Ordner | wie `ifc.import.path` |
| `header` | `schema`, `view_definitions[]`, `application`, `preprocessor`, `author[]`, `organization[]`, `timestamp`, `file_name`, `file_size` | `ifc.import.header` erweitert |
| `counts` | Anzahl je IFC-Klasse (alle `IfcRoot`) | wie `ifc.import.counts` |
| `levels[]` | `ifc_name`, `global_id`, `elevation` (mm, nach Höhe sortiert) | `ifc.import.levels` ohne `mapped_to` |
| `psets[]` | `name`, `count`, nach Häufigkeit | neu (Zweck nennt Psets) |
| `georef` | `kind` = `map_conversion` (Eastings, Northings, …, `crs`) oder `site_reference` (Breite/Länge in Dezimalgrad, Höhe); sonst `null` | neu (B-10.1) |
| `unit_scale` | Faktor Datei → Meter | wie `ifc.import.unit_scale` |

Freigegebene Ordner: vorerst nur der Ordner der `.stk`-Datei. Weitere Ordner gibt später der Mensch
frei (eigener Befehl, nicht Teil dieses Pakets).

## Übergabenotiz

**Fertig**

- `workers/stk-ifcd/stk_ifcd.py`: Worker, Protokoll v1 (JSON-Lines über stdio, `ready`-Zeile mit
  Protokoll- und IfcOpenShell-Version), Methoden `ping` und `inspect`; `__crash`/`__hang` nur mit
  `STK_IFCD_TEST=1`. `requirements.lock` pinnt IfcOpenShell 0.9.0.post1 und alle Abhängigkeiten.
- `crates/stk-ifc/src/worker.rs`: Supervisor `IfcWorker` (startet beim ersten Aufruf, Frist je Anfrage
  60 s, `STK_IFCD_DEADLINE_S`; Start-Frist 30 s). Absturz, EOF oder Frist → Prozess beenden,
  `E_WORKER_UNAVAILABLE` (wiederholbar), nächster Aufruf startet neu.
- `crates/stk-ifc/src/inspect.rs`: `ifc.inspect` mit Texten aus der Datei in `untrusted` (K09).
- Kern: `stk_catalog::Services` (freigegebene Ordner, Hilfsprozesse als `Extension`) im `Context`,
  `Context::mark_untrusted` füllt `untrusted` der Hülle; `Session::services` setzt den Projektordner.
- CLI (`call`, `mcp`) hängt den Worker über `stk_adapters::attach_workers` an.
- CI installiert Python 3.13 mit `requirements.lock` und setzt `STK_REQUIRE_IFCD=1`.
- Fixtures: drei unveränderte Beispiele aus buildingSMART/Sample-Test-Files (CC BY 4.0) mit Lizenz und
  Herkunft in `fixtures/ifc/bsi/`.

**Nicht fertig**

- Abschalten nach Leerlauf (5 min): Der Worker läuft, bis die Sitzung endet. `IfcWorker::shutdown`
  ist da; der Zeitgeber folgt mit `ifc.import` (Jobs).
- Eigener CGAL-freier Build von IfcOpenShell (A14): Für den Spike läuft das PyPI-Wheel.
- Mitgeliefertes Python für Windows-Releases (Paket 19).

**Annahmen**

- Ausgabefelder siehe «Offene Frage».
- Layercheck: `stk-ifc` darf `stk-catalog` direkt nutzen (Richtung D-2 bleibt gewahrt; nötig für
  `#[command]`).
- Längen aus der Datei auf 0.01 mm gerundet (A17), als String `"… mm"` (A08).

**Prüfen**

```
python3 -m venv .venv-ifcd && .venv-ifcd/bin/pip install -r workers/stk-ifcd/requirements.lock
STK_IFCD_PYTHON=$PWD/.venv-ifcd/bin/python STK_REQUIRE_IFCD=1 cargo test -p stk-ifc
```

Tests: drei Beispiele, Absturz-Injektion, Hänger mit Frist, von aussen beendeter Worker in der
Sitzung (Wiederholungsaufruf in `suggested_calls`), Fehlerpfade (`E_NOT_FOUND`, `E_PERMISSION`,
`E_IMPORT_FAILED`, `E_VALIDATION`, ohne Worker), fehlendes Python, Kontrakttest der Doku-Beispiele.
Ohne `STK_REQUIRE_IFCD=1` und ohne IfcOpenShell werden die Worker-Tests lokal übersprungen.

**CLAUDE.md fehlt**

- Wie Python-Worker lokal eingerichtet werden (venv + `STK_IFCD_PYTHON`).
