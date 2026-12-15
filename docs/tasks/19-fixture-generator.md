# Paket 19: Fixture-Generator

Status: in Arbeit (Entwurfs-PR)
Woche (Vollzeit): 9–10

## Inhalt

**Fixture-Generator:** `fx-mini` und `fx-katalog` als Befehlsfolge (JSONL) inkl. Leitbeispiel-Geometrie (UK Rohdecke +2'900, UK Unterzug +2'700), `xtask golden` erzeugt `.stk` und vergleicht den Hash

## Abnahme

Erzeugung in CI deterministisch auf Linux; Hash eingecheckt

## Offene Fragen (14.12.2026)

Die Leitbeispiel-Geometrie (UK Rohdecke DE-0031 +2'900, UK Unterzug TR-0007 +2'700) braucht Decke,
Unterzug, Achsen und Wand im Modell. Keiner der dafür nötigen Befehle ist gebaut, und Paket 19 nennt
keinen. Laut C §6.6 ist der Unterzug eine Referenz. Vorschlag: `ifc.import` im Modus `reference` nach
C §6.6 bauen und ein kleines Leitbeispiel-IFC als Fixture-Quelle erzeugen. Alternative: `grid.create`,
`wall.create`, `slab.create`, `beam.create` minimal bauen (Felder zur Freigabe). Frage an den Auftraggeber
gestellt.

Zweite Frage: Golden-Hashes entstehen nie automatisch. `cargo xtask golden` zeigt die erzeugten Werte;
eingecheckt werden sie erst nach Freigabe durch den Auftraggeber (`fixtures/golden/`, CODEOWNERS).

## Übergabenotiz (14.12.2026, Zwischenstand)

**Fertig**
- `stk_adapters::fixture::generate`: spielt `fixtures/<name>.cmds.jsonl` über `Session::call` in eine
  neue `.stk` ab, mit festem Takt (2027-01-01, +1 s) und Seed 19; prüft danach Replay Ebene 1.
  Zeilen: `{"call", "input", "expect_error"?}` oder `{"library_import": [...]}`; `#` = Kommentar.
- CLI `struktura fixture <cmds.jsonl> <datei.stk>` gibt die Golden-Zeilen aus.
- `cargo xtask golden`: jede Fixture zweimal erzeugen, vergleichen, gegen `fixtures/golden/<name>.hash`.
- `fx-mini` (EG, 1.–3.OG, Geschosshöhe 3'500 als Annahme) und `fx-katalog` (dazu Testkataloge).
- Tests `crates/stk-adapters/tests/fixture.rs` (Determinismus, Katalogimport, Fehler mit Zeile).

**Nicht fertig**
- Leitbeispiel-Geometrie (Decke DE-0031, Unterzug TR-0007): wartet auf die Offene Frage oben.
- Golden-Hashes fx-mini und fx-katalog eingecheckt, CI-Schritt `cargo xtask golden` aktiv (Freigabe 15.12.2026).

**Prüfen**: `cargo xtask golden`, `cargo test -p stk-adapters --test fixture`.

**Entscheid 14.12.2026 (Auftraggeber):** Leitbeispiel über IFC-Referenz (`ifc.import`, Modus
`reference`, C §6.6). Das baut Paket 13; danach kommt das Leitbeispiel-IFC in `fx-katalog`/`fx-mini`.

## Entscheid 15.12.2026: Golden-Hashes eingecheckt

Der Auftraggeber hat die offenen Entscheide an Claude übergeben («mach 1-4 was du denkst»). Die Hashes
von fx-mini und fx-katalog sind wie erzeugt eingecheckt (zweimal gleich erzeugt). Neue Normmasse
ändern die Kataloghashes; das geht dann sichtbar über eine neue Freigabe.
