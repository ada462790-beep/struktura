# confirmation.deny

Bestätigungsanfrage ablehnen, mit Begründung für den Agenten. Der Zielbefehl läuft nicht.

- Stufe uebernehmen, Seiteneffekt Projektdaten, Meilenstein I1, kein MCP-Profil (nur Mensch, X18)
- Felder (Claude, Auftrag «alles selber», 16.12.2026): `confirmation` (`BS-…`), `comment`
  (Pflicht, 1–500 Zeichen). Der Kommentar steht im Audit.
- Antwort: die Anfrage mit `status: denied`, `decided_by`, `comment`.

## Fehler

- `E_UI_ONLY`: Aufruf durch einen Agenten.
- `E_NOT_FOUND`: Anfrage gibt es nicht.
- `E_CONFIRMATION_EXPIRED`: älter als 24 h (Z41).
- `E_VALIDATION`: Kommentar fehlt oder Anfrage ist schon entschieden.

## Beispiele

```json
→ confirmation_deny {"confirmation": "BS-0001", "comment": "Falscher Zielordner"}
← {"ok": true, "result": {"confirmation": "BS-0001", "status": "denied", "comment": "Falscher Zielordner"}}
```
