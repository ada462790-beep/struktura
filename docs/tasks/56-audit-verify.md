# Paket 56: audit.verify

Status: fertig (PR)

## Ziel

`audit.verify` aus C (I1, lesen, Profil admin): Hash-Kette des Audits prüfen.

## Abnahme

- Intakte Kette: `intact: true`, Anzahl Einträge; ein Agent mit Stufe lesen darf prüfen.
- Manipulierter Eintrag: `intact: false`, `broken_at` = erste falsche Laufnummer.
- Doku-Beispiel läuft als Kontrakttest.

## Übergabenotiz

- **Fertig:** Befehl als Sitzungs-Lesebefehl auf `Store::verify_audit`, Tests
  `crates/stk-core/tests/audit_verify.rs` (3), Doku.
- **Annahmen:** Felder ohne Freigabe nach Auftrag «alles selber»; ein Bruch ist ein Befund
  (`ok: true`), kein Fehlercode, weil `errors.toml` keinen eigenen Code dafür hat.
- **Prüfen:** `cargo test -p stk-core --test audit_verify`.
