# confirmation.grant

Bestätigungsanfrage bestätigen. Der Kern führt danach den Zielbefehl mit genau den gebundenen
Parametern aus (Hash über Befehl und Eingabe, C §1.8) und legt das Ergebnis als Export-Handle ab.

- Stufe uebernehmen, Seiteneffekt wie Ziel, Meilenstein I1, kein MCP-Profil (nur Mensch, X18)
- Felder (Claude, Auftrag «alles selber», 16.12.2026): `confirmation` (`BS-…`), `comment?`.
- Headless entscheidet die signierte Policy schon bei der Anfrage (K07, Grund `file_export`);
  dann entsteht keine Anfrage.
- Anfrage und Entscheid stehen im Audit (`confirmation.request`, `confirmation.grant`).
- Antwort: die Anfrage mit `status: granted`, `decided_by`, `export`.

## Fehler

- `E_UI_ONLY`: Aufruf durch einen Agenten.
- `E_NOT_FOUND`: Anfrage gibt es nicht.
- `E_CONFIRMATION_EXPIRED`: älter als 24 h (Z41); der Agent stellt den Befehl neu.
- `E_VALIDATION`: Anfrage ist schon entschieden.

## Beispiele

```json
→ confirmation_grant {"confirmation": "BS-0001", "comment": "Export für Koordinationssitzung"}
← {"ok": true, "result": {"confirmation": "BS-0001", "status": "granted", "decided_by": "u:test", "export": {"state": "done"}}}
```
