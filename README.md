# Struktura

KI-native BIM/CAD-Software für die Gebäudetechnik (Arbeitstitel). Erster Kern: echte Kanäle, Rohre,
Formstücke und Bauteile exakt platzieren, durch den Menschen in der UI und durch Claude über denselben
Befehlskatalog (MCP).

- Konzept (normativ): `docs/konzept/A-register.md`, `docs/konzept/C-befehlsregister.md`, Startpaket `docs/konzept/D-startpaket.md`
- Arbeitsweise mit Claude Code: `CLAUDE.md`
- Arbeitspakete: `docs/tasks/`

```
cargo xtask check-fast   # fmt, clippy, Tests, Layercheck
cargo run -p struktura-cli
```

Proprietär, alle Rechte vorbehalten.
