# Paket 57: permission.describe

Status: fertig (PR)

## Ziel

`permission.describe` aus C (I1, lesen): eigene Stufe, Modus, Policy und Bestätigungsregeln.

## Abnahme

- Agent im Modus vorschlagen: Regeln `accept_in_mode_vorschlagen` und `file_export` gelten.
- Mensch: keine Regel gilt, entscheidet Bestätigungen.
- Doku-Beispiel läuft als Kontrakttest.

## Übergabenotiz

- **Fertig:** Sitzungs-Lesebefehl, Tests `crates/stk-core/tests/permission_describe.rs` (3), Doku.
- **Annahmen:** Felder nach Auftrag «alles selber». Die Regeln sind die drei, die der Kern heute
  prüft (Übernahme im Modus vorschlagen, > 20 Löschungen, Dateiexport). Taint ist noch nicht
  umgesetzt (`tainted: false`, wie `session.info`).
- **Prüfen:** `cargo test -p stk-core --test permission_describe`.
