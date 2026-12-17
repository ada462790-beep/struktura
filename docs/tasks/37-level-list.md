# Paket 37 (Welle D): `level.list` – Geschosse lesen

Status: fertig zur Prüfung

## Inhalt

`level.list` ohne Eingabefelder (Claude am 15.12.2026 im Auftrag «alles selber» festgelegt). Liefert
alle Geschosse von unten nach oben mit FBOK/RBOK (mm ab Projektnull), Bodenaufbau, Bindung
(fix/verkettet), Geschosshöhe bis zum nächsten, UK abgehängte Decke, benannten Höhen und Kote.
Nutzt `level_elevations()` aus `model.summary`.

## Abnahme

- UG1 (fix −3000), EG (fix 0, Bodenaufbau 120, benannte Höhe), 1.OG (verkettet 3200): Reihenfolge,
  Höhen, Bindung, Kote «−3.00».
- Unbekanntes Feld → `E_VALIDATION`.

Tests: `crates/stk-core/tests/level_list.rs` (3).

## Übergabenotiz

Kein Filter und keine Seiten: Projekte haben wenige Geschosse. Referenz-Geschosse (aus IFC)
erscheinen hier nicht; dafür kommt `ref_model.map_levels`.
