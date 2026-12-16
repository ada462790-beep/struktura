# Paket 55 (Welle G): `confirmation.*` – Bestätigungsanfragen für Dateiexporte

Status: fertig zur Prüfung

## Inhalt

- Kern: Ein Agent, der einen Befehl mit Seiteneffekt Datei mit `apply` ruft, bekommt
  `E_CONFIRMATION_REQUIRED` mit `confirmation_id` (`BS-…`) und `confirmation_reasons` in der Hülle.
  Die Anfrage liegt in `project_data` (Art `confirmation`) mit den gebundenen Parametern und deren
  Hash; Audit `confirmation.request`.
- `confirmation.list {status?}`, `confirmation.status {confirmation, wait_s?}` (Session-Lesebefehle),
  `confirmation.grant {confirmation, comment?}` (führt den Zielbefehl mit genau den gebundenen
  Parametern aus, Export-Handle `done`/`failed`), `confirmation.deny {confirmation, comment}`.
- Nur Mensch (`E_UI_ONLY` für Agenten); Ablauf nach 24 h (Z41, `E_CONFIRMATION_EXPIRED`).
- Felder von Claude im Auftrag «alles selber» festgelegt.

## Abnahme

- Agent-Export → `BS-0001`, keine Datei; Agent sieht Status, kann nicht bestätigen (`E_UI_ONLY`).
- Mensch bestätigt → Datei geschrieben, Schemaprüfung 0 Fehler, Audit Anfrage + Entscheid.
- Ablehnen braucht Kommentar; 25 h später → `expired`, Bestätigen `E_CONFIRMATION_EXPIRED`.

Tests: `crates/stk-place/tests/confirmation.rs` (3, IFC-Worker).

## Übergabenotiz

Nicht drin: Bestätigungen für Vorschläge (`proposal.status` nennt noch `confirmation_id: null`),
Netzbefehle nach Fremdinhalten (`E_UNTRUSTED_CONTEXT`, die Hülle trägt die ID schon), echtes
Long-Poll (der Adapter wartet), einmaliger Bestätigungslink (Z41, 10 min) für die UI.
