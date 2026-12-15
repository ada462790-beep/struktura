# Paket 39 (Welle D): `view.section_text` – Schnitt als Text

Status: fertig zur Prüfung

## Inhalt

`view.section_text {from, to, depth?}` (Felder von Claude am 15.12.2026 im Auftrag «alles selber»
festgelegt). Je geschnittenem Objekt ein Band: Station von–bis entlang der Linie, UK/OK (mm ab
Projektnull) und Kote ab FBOK; Referenzobjekte und eigene Elemente; eine Textzeile je Band.

## Abnahme

- Schnitt y = 2000 über 12 m: Kanal EL-0001 s 875–1125, z 12875–13125 (Kote +2'375/+2'625), Decke
  DE-0001 UK 13400.
- Schnitt neben dem Kanal: ohne Tiefe nicht dabei, mit 1000 mm Tiefe dabei.
- Linie < 1 mm → `E_VALIDATION`; unbekannte Achse → `E_NOT_FOUND`.

Tests: `crates/stk-place/tests/section.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Bänder aus Hüllquadern, keine echten Polygone der Schnittkontur (C nennt «Polygonliste»; Polygone
folgen, wenn die Geometrie-Schnitte über stk-geom laufen). Formstücke/Bauteile ohne Körper werden
aus ihren Ports ± Ø/2 genähert.
