# library.import

Bauteilkatalog im Struktura-Katalogformat v0 (JSON) in die Bürobibliothek `library.stklib`
importieren (A25). Jeder Typ wird entweder importiert oder mit Grund abgewiesen; nur ein fehlerhafter
Kopf weist den ganzen Katalog ab. Herstellerdaten bleiben `untrusted` (K09).

- Stufe verwalten, Seiteneffekt Modell (laut Register), Job, Meilenstein I1, Profil `admin`
- Ohne `apply`: nur der Bericht, nichts wird geschrieben (Entscheid Auftraggeber 15.12.2026).
- Mit `apply` (und ohne `dry_run`): schreibt in die Bürobibliothek. Kein Changeset und kein
  Vorschlag, weil die Bibliothek ausserhalb der `.stk` liegt; deshalb gibt es auch kein Undo, ein
  erneuter Import ersetzt den Katalog als Ganzes.
- Eingabe: `path`, Katalogdatei in einem freigegebenen Ordner (Entwurf, docs/tasks/16).
- Antwort: `catalog`, `source_hash`, `trust`, `imported` (Typschlüssel), `articles`, `rejected`
  (`index`, `key`, `articles`, `reasons` mit `pointer` im Original und `message`),
  `articles_rejected`; mit `apply` zusätzlich `applied` (`library_hash`, `types`, `articles`).
  `imported`, `rejected` und `catalog` sind `untrusted`.

## Fehler

- `E_VALIDATION`: Pfad ausserhalb der freigegebenen Ordner (`/path`), unbekanntes Feld.
- `E_IMPORT_FAILED`: Datei nicht lesbar, kein JSON, Kopf verletzt Format v0, Datei hat sich
  zwischen Bericht und Schreiben geändert (`/path`).
- `E_NOT_FOUND`: keine Bürobibliothek eingerichtet (`STK_LIBRARY`).
- `E_PERMISSION`: Stufe unter verwalten.

## Beispiele

```json
→ library_import {"path": "kataloge/trox-vfr.json"}
← {"ok": true, "proposal": null, "result": {"catalog": "trox.vfr", "imported": ["trox.vfr.a2.e01", "…"], "articles": 120, "rejected": [], "articles_rejected": 0}, "next": ["library_import"]}
```

```json
→ library_import {"path": "kataloge/trox-vfr.json", "apply": true}
← {"ok": true, "proposal": null, "result": {"catalog": "trox.vfr", "articles": 120, "rejected": [], "applied": {"types": 12, "articles": 120}}}
```
