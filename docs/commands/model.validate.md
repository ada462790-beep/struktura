# model.validate

Datenkonsistenz des Modells prüfen, ohne etwas zu ändern: verwaiste Beziehungen, doppelte
Kurz-IDs, kaputte Verbindungen, Netzelemente ohne Teilsystem, Katalogelemente ohne Geometrie.

- Stufe lesen, Seiteneffekt keiner, Job, Meilenstein I1, Profil `admin`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `checks` (Auswahl aus
  `relations`, `short_ids`, `connections`, `systems`, `geometry`; ohne Angabe alle).
- Prüfungen:
  - `relations` (Fehler): Beziehung zeigt auf eine fehlende Entität.
  - `short_ids` (Fehler): Kurz-ID mehrfach vergeben.
  - `connections` (Fehler): Verbindung ohne oder mit unbekanntem Port, Port mehrfach verbunden,
    verbundene Ports mehr als 0,5 mm auseinander, nicht gegeneinander gerichtet oder mit anderem Ø.
  - `systems` (Warnung): Element mit Ports und Katalogtyp in keinem oder mehreren Teilsystemen.
  - `geometry` (Warnung): Element mit Katalogtyp ohne Platzierung.
  Referenzmodelle (IFC-Import) werden bei `systems` und `geometry` übersprungen.
- Antwort: `valid` (keine Fehler), `checks`, `summary` {errors, warnings, entities, relations},
  `findings` [{check, severity, refs, message}], Fehler zuerst, sortiert.

## Fehler

- `E_VALIDATION`: leere Auswahl oder unbekannte Prüfung.

## Beispiele

```json
→ model_validate {"checks": ["connections"]}
← {"ok": true, "result": {"valid": true, "checks": ["connections"], "summary": {"errors": 0, "warnings": 0, "entities": 12, "relations": 9}, "findings": []}}
```
