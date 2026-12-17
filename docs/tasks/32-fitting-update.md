# Paket 32 (Welle C): `fitting.update` – Bogen ändern

Status: fertig zur Prüfung

## Inhalt

`fitting.update {element, params?: {angle, radius}, type?}` (Felder vom Auftraggeber am
15.12.2026 freigegeben): Bogenwinkel aus der Winkelreihe, Katalogradius, Typwechsel gleicher
Grösse. Der Bogen bleibt am verbundenen Ende und in seiner Ebene; nur mit freiem Ausgang.
`fitting.rs`: `fit_kit()` für Katalogdaten eines Formstücks.

## Abnahme

- Bogen 90° nach +x auf 45°: Ausgang wie bei `fitting.insert` 45° (gleiche Formel), Eingang
  bleibt, Replay bitgleich.
- 37° und R 375 → `E_NO_FITTING`; beide Enden verbunden → `E_PORT_INCOMPATIBLE`; kein Bogen,
  nichts zu ändern, Typ fehlt.

Tests: `crates/stk-place/tests/fitupdate.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: andere Arten (Reduktion, T-Stück, Übergang), Mitziehen des Folgezugs bei verbundenem
Ausgang (bewusst nicht: freigegeben ist «nur wenn Ausgang frei»), segmentierte Bögen.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test fitupdate`.
