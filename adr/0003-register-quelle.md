# ADR-0003 Register-Quelle

Status: vorgeschlagen (Paket 3, Freigabe Auftraggeber offen)

Einzige maschinenlesbare Befehlsquelle ist `register/commands.toml` (A28). Daraus prüft das Makro
`#[command]` beim Build Name, Stufe, Seiteneffekt, Meilenstein und Profile; `cargo xtask regen` erzeugt
die Tabellen von C als Markdown. Erstbefüllung per Skript aus `docs/konzept/C-befehlsregister.md`;
danach ist `commands.toml` führend und C wird daraus erzeugt.
