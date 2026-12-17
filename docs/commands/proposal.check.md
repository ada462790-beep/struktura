# proposal.check

Vorschlag gegen den aktuellen Stand prüfen, ohne ihn zu übernehmen. Liefert Auffälligkeiten
(`anomalies[]`) mit Risiko `high`, `medium` oder `low` (A06, Review-Vertrag). Vorschläge mit
einer Auffälligkeit `high` gehen im Modus Ausführen in den Posteingang (K08).

- Stufe lesen, Seiteneffekt keiner, Job, Meilenstein I1, Profil `core`
- Felder (von Claude am 15.12.2026 im Auftrag des Auftraggebers festgelegt): `proposal` (`VS-…`).
- Kern-Prüfungen: Stand veraltet (`stale_base`, low), Schreibschutz der Referenzschicht
  (`read_only_reference`, high), Löschen bestehender Entitäten (`deletion`, medium), nicht
  anwendbar (`conflict`, high).
- Fachprüfung auf dem Ergebnisstand, nur für berührte Entitäten: `model.validate` (relations,
  short_ids, connections, systems, geometry; Fehler = high, Warnung = medium) und Kollision bzw.
  Abstand der berührten geraden Kanäle (`clash_body` high, `clash_mounting` medium,
  `clearance` low).
- Antwort: `proposal`, `base_revision`, `checked_against`, `ops`, `checks`, `risk` (höchstes
  Risiko oder `none`), `anomalies` [{kind, risk, refs, message}], nach Risiko sortiert.

## Fehler

- `E_NOT_FOUND`: Vorschlag gibt es nicht.
- `E_PROPOSAL_CLOSED`: Vorschlag ist nicht mehr offen.
- `E_VALIDATION`: Kennung hat nicht die Form `VS-…`.

## Beispiele

```json
→ proposal_check {"proposal": "VS-0002"}
← {"ok": true, "result": {"proposal": "VS-0002", "base_revision": 1, "checked_against": 1, "ops": 1, "checks": [], "risk": "none", "anomalies": []}}
```
