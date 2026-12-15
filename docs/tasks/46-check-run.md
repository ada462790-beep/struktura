# Paket 46 (Welle E): `check.run` + `check.list_findings`

Status: fertig zur Prüfung

## Inhalt

- `check.run {checker, system?, refs?}` (Planer in `stk-place/src/check.rs`): Prüfer `topology`,
  `clash`, `clearance` nach C 3.48a; übrige Werte `E_ENUM` «ab I2». Lauf = Entität `check_run`
  (`PF-…`), Hinweise = Entitäten `finding` (`HW-…`, Komponente mit `run`, `code`, `severity`,
  `refs`, `message`, `status: open`). Keine Beziehung HW → PF, damit `part_of`-Auswertungen der
  Netze unberührt bleiben; die Zuordnung steht im Feld `run`.
- `check.list_findings {run?, severity?}` als Kern-Leser (`stk_core::reads`), weil `limit`/`cursor`
  gemeinsame Felder sind und nur der Kern-Lesepfad sie sieht. Cursor-Format wie `model.query`.
- `align::straight_any()` herausgelöst (auch schräge/senkrechte gerade Kanäle).
- Felder von Claude im Auftrag «alles selber» festgelegt.

## Abnahme

- topology auf SY-0001 (Leitzug): 2 offene Enden, PF-0001, HW-0001/2; Liste seitenweise; Replay
  bitgleich.
- clash: EL-0001 × TR-0001 `CLASH_BODY`; Hinweis in `notes`, dass der Bogen nicht geprüft ist.
- clearance: Kanal 10 mm unter UK TR-0001 → `CLEARANCE`.
- Fehler: kein Lauf `E_NOT_FOUND`, `fire` `E_ENUM`, System falsch `E_VALIDATION`, alter Cursor
  `E_CURSOR_STALE`, `run` kein Prüflauf `E_VALIDATION`.

Tests: `crates/stk-place/tests/check.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Formstücke/Bauteile in clash/clearance (Hüllen fehlen noch als Funktion),
`check.set_finding_status` (I2), BCF-Export. Montagehülle gegen eigene Kanäle prüft nur den
Körper. `clearance_rules` als Regelsatz gibt es noch nicht; Sollabstand ist die freigegebene
Konstante 30 mm.
