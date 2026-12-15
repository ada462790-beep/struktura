# library.load

Katalogtypen versioniert aus der Bürobibliothek ins Projekt laden. Das Projekt hält den geladenen
Stand (Katalog, Version, Hash, Typdaten). Ein neuerer Stand in der Bibliothek ändert nichts still:
er wird als `outdated` gemeldet und nur mit `update: true` übernommen, wie jede Änderung als
Vorschlag (A25).

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `types` (Liste von
  `TypeRef`, 1–200), `update` (Standard `false`).
- Katalogtypen haben kein Kurz-ID-Präfix (R11); im Projekt heisst der geladene Typ wie in der
  Bibliothek (`test.rund.rohr`), angesprochen mit `type:"test.rund.rohr"`.
- Antwort: `loaded` (neu geladen: `type`, `version`, `hash`), `unchanged` (gleicher Hash),
  `outdated` bzw. `updated` (`type`, `project_version`, `library_version`, `used_by` = Anzahl
  Bauteile mit diesem Typ). Nicht freigegebene Katalogdaten (`trust` ≠ `confirmed_by_review`)
  stehen unter `untrusted`.
- Platzierbefehle lesen ihre Massdaten vorerst weiter direkt aus der Bibliothek; der Wechsel auf
  den Projektstand folgt mit dem Katalogabgleich (siehe docs/tasks/43-library-load.md).

## Fehler

- `E_TYPE_NOT_FOUND`: Typ nicht in der Bibliothek (`field` = `/types/<n>`).
- `E_VALIDATION`: leere Liste, unbekanntes Feld, keine Bibliothek geöffnet.

## Beispiele

```json
→ library_load {"types": ["lib:test.rund.rohr"], "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"loaded": [{"type": "lib:test.rund.rohr", "version": "0.1", "hash": "…"}], "unchanged": [], "updated": [], "outdated": []}}
```
