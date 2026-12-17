# audit.verify

Prüft die Hash-Kette des Audits (K09): Jeder Eintrag enthält den Hash seines Vorgängers. Wer das
Audit ausserhalb von Struktura ändert, bricht die Kette; `audit.verify` findet die erste
Bruchstelle.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `admin`
- Felder (Claude, Auftrag «alles selber», 16.12.2026): keine.
- Antwort: `intact` (Kette lückenlos), `entries` (Anzahl Einträge), `checked` (Einträge bis vor
  den Bruch), `broken_at` (Laufnummer des ersten falschen Eintrags oder `null`), bei Bruch `hint`.
- Ein Bruch ist ein Befund, kein Fehler des Befehls: Die Antwort ist `ok: true` mit
  `intact: false`.

## Fehler

- `E_VALIDATION`: unbekanntes Feld (Schema).
- `E_INTERNAL`: Audit-Tabelle nicht lesbar (beschädigte Datei).

## Beispiele

```json
→ audit_verify {}
← {"ok": true, "result": {"intact": true, "entries": 2, "checked": 2, "broken_at": null}}
```
