# Paket 7: `.stk` Schema v1

Status: offen
Woche (Vollzeit): 3

## Inhalt

**`.stk` Schema v1:** Tabellen nach B-4.8 (`entity`, `component`, `relation`, `changeset` mit `reads`, `changeset_touch`, `snapshot`, `calc_run`, `calc_read`, `undo_stack`, `audit`), Migrationsrahmen, WAL, `synchronous=FULL`, Sperrdatei

## Abnahme

Kill-Test: 1'000 Übernahmen mit zufälligem `SIGKILL` ohne verlorenes übernommenes Changeset; zweite Instanz liest
