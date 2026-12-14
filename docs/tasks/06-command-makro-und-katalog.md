# Paket 6: `#[command]`-Makro und Katalog

Status: zur Prüfung (PR)
Woche (Vollzeit): 2–3

## Inhalt

**`#[command]`-Makro und Katalog:** serde/schemars, Prüfung gegen `commands.toml` beim Build, Export `catalog.json`, Envelope und Fehler-Envelope (K03/K04), `catalog.search`/`catalog.describe`; `schemas/place/v1.json` aus C §6.0.2 eingecheckt

## Abnahme

Befehl ohne Registereintrag ist ein Compile-Fehler; `catalog.json` validiert; Kontrakttest-Generator erzeugt Tests (1) und (2) aus B-12.2.1; die Beispiele aus C §6.0 validieren gegen das Platzier-Schema

## Übergabenotiz (2026-12-14)

**Fertig**
- `stk-catalog-macros`: `#[command(name, level, side_effect, milestone, profiles, job?, version?, output)]` liest beim Build `register/commands.toml`; fehlender Eintrag oder Abweichung → Compile-Fehler mit deutscher Meldung (Unit-Tests + zwei `compile_fail`-Doctests in `stk-catalog`). Der Zweck kommt aus dem Register. `register_errors!()` erzeugt `ErrorCode`/`WarningCode` aus `register/errors.toml`; andere Codes gibt es im Code nicht.
- `stk-catalog`: `CommandSpec`/`Execute`, Registrierung über `inventory`, `run()` als einziger Ausführungsweg (Schema-Validierung → `E_VALIDATION` mit `field`, `hint`, `suggested_calls`; Hülle nach C §1.5; Fehler-Envelope nach K04).
- `catalog.search` (Volltext über Name und Zweck aller 395 Registereinträge, `mcp_name` je Profil, `implemented`) und `catalog.describe` (Register + Schemas + Beispiele; `E_NOT_FOUND` mit Alternativen). Doku mit Beispielen in `docs/commands/`.
- `schemas/place/v1.json` aus C §6.0.2 (Test: identisch mit C). Alle Beispiele aus C §6.0 validieren gegen die Eingabeschemas aus C §6.0.4–6.0.7; ein v2.1-Dialekt wird abgewiesen.
- Kontrakttest-Generator `contract::run_all`: Fälle (1) und (2) aus B-12.2.1 für jeden implementierten Befehl; fehlende Doku oder Beispiele sind ein Fehler.
- `generated/catalog.json` (alle Befehle, implementierte mit Schemas); `cargo xtask regen` erzeugt es über `struktura catalog export`, ein Test prüft Aktualität und dass alle Schemas übersetzbar sind.
- CLI: `struktura catalog search|describe|export`.

**Annahmen / Offene Frage**
- `schemas/common/write/v1.json`, `common/read/v1.json` und `ref/entity.json` sind aus den Tabellen C §1.3/§1.4 übertragen; C §6.0 verweist darauf, enthält sie aber nicht als JSON. **Offene Frage an den Auftraggeber:** Sollen diese drei Schemas als JSON in C §6.0.2 aufgenommen werden (dann prüft der Test sie wie `place/v1`)?
- `pipe.create_polyline` wird gegen das Schema von `duct.create_polyline` geprüft (C §6.0.4: «gleiches Schema mit `slope`»).
- `catalog.search` nimmt `query` und `top_k` (B-5.5.4 zeigt `limit`; `limit` ist in C §1.4 der Paginierungsparameter von ReadCommon und deshalb hier nicht doppelt belegt).
- Suche: einfache deutsche Stammbildung; Synonyme (B-5.2.2) folgen mit den Doku-Metadaten.

**Nicht fertig**
- `cargo xtask new-command` und `cargo xtask dod` (CLAUDE.md) – eigenes Paket.
- Kontraktfälle (3)–(8), `command.execute`, Profile als MCP-Toollisten (Paket 9 ff.).
- `deny.toml`/`cargo vet` gibt es noch nicht; neue Crates: syn, quote, proc-macro2, schemars, inventory, jsonschema (alle MIT/Apache-2.0).

**Prüfen**: `cargo test -p stk-catalog-macros -p stk-catalog`, `cargo xtask check-fast`, `struktura catalog search "Kanalzug"`.

**CLAUDE.md fehlt**: Hinweis, dass `generated/catalog.json` über `cargo xtask regen` entsteht.
