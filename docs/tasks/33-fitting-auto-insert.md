# Paket 33 (Welle C): `fitting.auto_insert` – Formstücke automatisch setzen

Status: fertig zur Prüfung

## Inhalt

`fitting.auto_insert {system?, elements?, fittings?}` (Felder vom Auftraggeber am 15.12.2026
freigegeben): offene Ports am selben Punkt (≤ 0,01 mm) paarweise schliessen:

- male/female, gleicher Ø, gegenläufig → direkt verbinden;
- female/female auf einer Achse → Nippel (`system.nipple`), ein Kanal um die Nippellänge kürzer;
- Knick zwischen zwei geraden Kanälen gleicher Grösse → Bogen (`system.bend`, Winkelreihe),
  beide Kanäle um t kürzer;
- Ø-Wechsel auf einer Achse → Reduktion (`duct.resize`-Suche, A13), passender Kanal gekürzt.

Was nicht geht, landet mit Grund in `skipped`. `resize.rs`: `find_reducer` gemeinsam genutzt.

## Abnahme

- Vier Situationen in einem Lauf: Bogen 90° (Kanäle um 290 mm kürzer), Nippel (80 mm), Reduktion
  250/200 (200er Kanal 150 mm kürzer), Bogen-Ausgang an Rohranfang direkt; 8 offene Enden weniger;
  zweiter Lauf ohne Änderung; Replay bitgleich.
- 37°-Knick → `skipped` mit Grund; `mode: none` → `skipped`; Fehler `/system`, `E_NOT_FOUND`.

Tests: `crates/stk-place/tests/auto.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Abzweige (T-Stück/Sattel, wenn ein Kanalende auf einer Achse endet), Knick mit
Ø-Wechsel, Ports, die nur nahe beieinander liegen (Fangtoleranz), eckige Kanäle.

Annahme: Beim Nippel wird der zweite Kanal (nach Kurz-ID) gekürzt, bei der Reduktion zuerst der
zweite, sonst der erste, je nachdem, wo die Steckenden passen.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test auto`.
