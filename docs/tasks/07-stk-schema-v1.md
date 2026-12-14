# Paket 7: `.stk` Schema v1

Status: zur Prüfung (PR)
Woche (Vollzeit): 3

## Inhalt

**`.stk` Schema v1:** Tabellen nach B-4.8 (`entity`, `component`, `relation`, `changeset` mit `reads`, `changeset_touch`, `snapshot`, `calc_run`, `calc_read`, `undo_stack`, `audit`), Migrationsrahmen, WAL, `synchronous=FULL`, Sperrdatei

## Abnahme

Kill-Test: 1'000 Übernahmen mit zufälligem `SIGKILL` ohne verlorenes übernommenes Changeset; zweite Instanz liest

## Übergabenotiz (2026-12-14)

**Fertig**
- `crates/stk-store/src/schema_v1.sql`: alle Tabellen aus B-4.8 (zusätzlich `meta`, `schema_registry`, `variant`, `blob`, `project_data`, `short_id_seq`/`short_id_map`, `idempotency`).
- `Store::create/open`: `application_id` «STRK», `user_version` als Formatversion, vorwärts gerichtete Migrationen (`MIGRATIONS`), WAL, `synchronous=FULL`, `foreign_keys`. Zu neue Dateien → `TooNew`, fremde → `NotAStkFile`.
- Sperrdatei `<datei>.lock` (`pid@host`): zweiter Schreiber → `Lock::Held`, Leser (`Mode::Read`, `query_only`) jederzeit. Verwaiste Sperre auf demselben Rechner wird übernommen.
- Audit mit BLAKE3-Hash-Kette über kanonisches JSON (K09), `verify_audit` findet Manipulation.
- Kill-Test `tests/kill.rs` + Hilfsprogramm `stk-store-killtest`: 1'000 Übernahmen, geseedete zufällige SIGKILL, nach jedem Abbruch liest eine zweite Instanz; kein gemeldetes Changeset fehlt, `integrity_check` ok, Audit-Kette intakt.

**Nicht fertig / Annahmen**
- Erkennung verwaister Sperren nur unter Linux (`/proc`). Unter Windows gilt eine fremde Sperre vorerst immer als gehalten → Nachtrag beim Windows-Build (Paket mit Tauri), Prozessprüfung über `OpenProcess`.
- Der Kill-Test läuft lokal im tmp-Verzeichnis; auf einem echten Datenträger dauert er länger (Grenze 300 s).
- Inhalt von `ops`/`reads`/`inverse` ist hier nur ein BLOB; Bedeutung und Format kommen in Paket 8.
- `at` im Audit wird von aussen übergeben (keine Systemuhr im Kern).

**Prüfen**: `cargo test -p stk-store --release` (Kill-Test), `cargo xtask check-fast`.
