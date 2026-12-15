# Paket 41 (Welle D): `network.rebuild_topology` – Verbindungen neu aufbauen

Status: fertig zur Prüfung

## Inhalt

`network.rebuild_topology {system?, remove_stale?}` (Felder von Claude am 15.12.2026 im Auftrag
«alles selber» festgelegt). Verbindet freie Ports, die direkt passen (gleicher Punkt, gegeneinander,
gleicher Ø, male/female nach A13); meldet veraltete Verbindungen (Ports auseinander oder nicht mehr
gegeneinander) und löst sie mit `remove_stale`. Paare, die ein Formstück brauchen, stehen unter
`skipped` mit Grund.

## Abnahme

- Frei gesetzte Klappe am Kanalende → eine neue Verbindung; zweiter Lauf ändert nichts; Replay
  bitgleich.
- Kanalende per `entity.set` 100 mm versetzt → `stale` mit `gap` 100; mit `remove_stale` gelöst.
- Zwei Kanäle Ende an Ende (female/female) → `skipped` mit Hinweis Nippel.
- Kein Teilsystem → `E_VALIDATION`; unbekannt → `E_NOT_FOUND`.

Tests: `crates/stk-place/tests/topology.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Verbindungen zu Elementen ausserhalb des gewählten Teilsystems bleiben unberührt. Topologie aus IFC
(`network.reconstruct`) ist ein eigener Befehl (I2).
