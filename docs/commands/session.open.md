# session.open

Öffnet eine neue Arbeitssitzung `ses_…` desselben Zugangs (K09). Jeder Aufruf kann sie mit
`session_id` angeben; ohne Angabe gilt die Standardsitzung des Zugangs. Die Sitzung trägt keinen
Projekt- oder Variantenzustand, sie ordnet Changesets im Audit zu.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, in keinem Profil: Der Agent-Host öffnet
  Sitzungen beim Verbindungsaufbau; das Modell erreicht den Befehl nur über `command_execute`.
- Felder (Claude, Auftrag «alles selber», 16.12.2026): `label?` (Bezeichnung, z. B. der
  Gesprächsabschnitt).
- Lebensdauer Z40: Ende nach 8 h ohne Aufruf, spätestens 24 h nach `session.open`; danach
  `E_SESSION_EXPIRED`. Die Standardsitzung läuft nicht ab.
- Antwort: `session_id`, `label`, `idle_timeout`, `max_lifetime`, `expires_ms`, `project`.
  `session.info` zeigt zusätzlich `label` und `expires_ms`.

## Fehler

- `E_SESSION_EXPIRED`: spätere Aufrufe mit abgelaufener oder unbekannter `session_id`.

## Beispiele

```json
→ session_open {"label": "Lüftung 3.OG"}
← {"ok": true, "result": {"session_id": "ses_…", "label": "Lüftung 3.OG", "idle_timeout": "8 h", "max_lifetime": "24 h"}}
```
