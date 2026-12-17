# Paket 47 (Welle E): `proposal.check` – Vorschlag prüfen ohne Übernahme

Status: fertig zur Prüfung

## Inhalt

- Kern: `proposal.check {proposal}` als Sitzungs-Lesebefehl. Die Ops des Vorschlags werden im
  Speicher auf den aktuellen Stand angewendet; Kern-Auffälligkeiten `stale_base`,
  `read_only_reference`, `deletion`, `conflict`.
- Fachprüfung: Die Sitzung ruft, falls registriert, den Leser `proposal.check` (aus
  `stk-place/src/propcheck.rs`) mit dem Ergebnisstand und den berührten Entitäten auf:
  `model.validate`-Befunde der berührten Elemente und clash/clearance der berührten geraden
  Kanäle (`check::geometry` jetzt `pub(crate)`).
- Felder von Claude im Auftrag «alles selber» festgelegt; Risiken: Fehler high, Warnung medium,
  Sollabstand low, Löschen medium.

## Abnahme

- Leitzug als Vorschlag: Risiko high, `clash_body` EL-0001 × TR-0001, Modell und Status
  unverändert.
- Löschen von EL-0002 auf älterem Stand: `deletion` (medium) und `stale_base`.
- Kern ohne Fachprüfung: Doku-Beispiel `risk: none`; Geschoss löschen → medium.
- Fehler: unbekannt `E_NOT_FOUND`, zurückgezogen `E_PROPOSAL_CLOSED`, Form `E_VALIDATION`.

Tests: `crates/stk-place/tests/propcheck.rs` (3, IFC-Worker), `crates/stk-core/tests/proposal_check.rs` (2).

## Übergabenotiz

Nicht drin: IDS und Regelpakete (I2), `units[]`/`scope` des Review-Vertrags (I2), Auswertung der
Anomalien in der Ausführen-Policy (K08: high → Posteingang) und die CalcRun-Regel aus K07
(Vorschläge nur mit Prüfläufen sofort übernehmen); beides gehört in den Approver und ist ein
eigenes Paket. Läuft synchron, obwohl `job = true`.
