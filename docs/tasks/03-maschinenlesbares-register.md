# Paket 3: Maschinenlesbares Register

Status: offen
Woche (Vollzeit): 1

## Inhalt

**Maschinenlesbares Register:** `register/commands.toml` mit allen 86 I1-Befehlen und den rund 20 G4a-Befehlen, `errors.toml` (C §4/§4.1), Profile als Feld je Befehl (C §5.1); Generator `xtask regen` erzeugt die C-Tabellen als Markdown

## Abnahme

Diff des erzeugten Markdowns gegen C ohne inhaltliche Abweichung, sonst Abweichungsliste an den Auftraggeber; Profil-Lint (≤ 60 Tools) grün
