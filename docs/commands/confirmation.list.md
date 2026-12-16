# confirmation.list

Bestätigungsanfragen `BS-…` auflisten: der Posteingang der UI. Eine Anfrage entsteht, wenn ein
Agent einen bestätigungspflichtigen Befehl mit `apply` ruft (bisher Dateiexporte, Z14 d).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, kein MCP-Profil (UI)
- Felder (Claude, Auftrag «alles selber», 16.12.2026): `status?` (`pending` Vorgabe, `granted`,
  `denied`, `expired`, `all`).
- Offene Anfragen gelten nach 24 h als `expired` (Z41).
- Antwort: `status`, `count`, `items` (je `confirmation`, `kind`, `command`, `status`, `reasons`,
  `input` (gebundene Parameter), `requested_by`, `created_at`, `expires_at`, `decided_by`,
  `comment`, `export`).

## Fehler

- `E_VALIDATION`: unbekannter Status (Schema).

## Beispiele

```json
→ confirmation_list {}
← {"ok": true, "result": {"status": "pending", "count": 0, "items": []}}
```
