# Paket 3: Maschinenlesbares Register

Status: zur Freigabe (PR), 14.12.2026
Woche (Vollzeit): 1

## Inhalt

**Maschinenlesbares Register:** `register/commands.toml` mit allen 86 I1-Befehlen und den rund 20 G4a-Befehlen, `errors.toml` (C §4/§4.1), Profile als Feld je Befehl (C §5.1); Generator `xtask regen` erzeugt die C-Tabellen als Markdown

## Abnahme

Diff des erzeugten Markdowns gegen C ohne inhaltliche Abweichung, sonst Abweichungsliste an den Auftraggeber; Profil-Lint (≤ 60 Tools) grün

## Übergabenotiz

- `register/commands.toml` (395 Befehle, 86 Domänen; I1 86, I2 219, I3 72, I4 18) und `register/errors.toml` (46 Fehler-, 21 Warnungscodes) per `scripts/import_register_from_c.py` aus C v2.2 erzeugt.
- `cargo xtask regen` prüft Namen, Stufen, Meilensteine, Eindeutigkeit (auch der MCP-Namen), Profilgrenze 60 und erzeugt `generated/befehlstabellen.md` und `generated/register.json`.
- `cargo xtask regen --check` (in CI und in `check-fast`): `generated/` aktuell und jede Befehlszeile gleich C. Ergebnis: 0 Abweichungen.
- Profilgrössen je Meilenstein stimmen mit der Tabelle in C §5 überein (z. B. `platzieren` 56 bei I1, 60 im Zielbild).
- Noch nicht drin: `numbers.toml` (Z-Werte) und die «G4a-Befehle»; Fehlercodes je Befehl (Spalte fehlt in C §3, kommt mit Paket 6).

## Offene Frage

- Freigabe des Registers durch den Auftraggeber (CODEOWNERS). Danach ist `commands.toml` führend und C §3 wird daraus erzeugt.
