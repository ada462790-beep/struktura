# Paket 45 (Welle E): `model.validate` – Datenkonsistenz prüfen

Status: fertig zur Prüfung

## Inhalt

`model.validate {checks?}` als Leser in `stk-place` (`validate.rs`), Felder von Claude im Auftrag
«alles selber» festgelegt. Fünf Prüfungen: relations, short_ids, connections, systems, geometry.
`validate::findings()` ist `pub(crate)` und wird von `proposal.check` (Paket 47) mitbenutzt.

## Abnahme

- Leitbeispiel: `valid`, keine Befunde.
- Port b von EL-0001 per `entity.set` 5 mm verschoben → Fehler `connections` «5.0 mm», andere
  Prüfungen ohne Befund.
- Leere Auswahl / unbekannte Prüfung → `E_VALIDATION`.

Tests: `crates/stk-place/tests/validate.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Läuft synchron (Leserpfad), obwohl das Register `job = true` nennt; bei grossen Modellen auf den
Job-Pfad umstellen. Toleranz 0,5 mm wie `network.rebuild_topology` (A17-Quantisierung beachtet).
Komponentenschemas gibt es noch nicht zentral, darum keine Schemaprüfung der Komponenten (folgt,
wenn die Komponentenschemas im Register stehen). `systems` und `geometry` sind nur indirekt
abgedeckt (Leitbeispiel ohne Befund).
