# Paket 10: MCP-Adapter (G4a)

Status: zur Prüfung (PR)
Woche (Vollzeit): 5

## Inhalt

**MCP-Adapter (G4a):** offizielles Rust-SDK, stdio + Streamable HTTP auf 127.0.0.1 mit Token, Profilfilter, `structuredContent` + `content`; rund 20 Befehle

## Abnahme

MCP Inspector listet das Profil deterministisch sortiert; Toolnamen-Lint grün; erste 10 Fälle der Konformitätssuite grün

## Offene Frage (2026-12-14, an den Auftraggeber)

«Rund 20 Befehle» verlangt zwölf Befehle mehr als die acht aus Paket 6 und 9. Für sie nennen C und B
nur Zweck, Stufe und Beispiele, aber kein vollständiges Eingabeschema. Vorschlag zur Freigabe (alle aus
`core`, Meilenstein I1; Common-Parameter nach C §1.4 kommen über `allOf` dazu):

| Befehl | Eingabe (Entwurf) | Ergebnis (`result`) | Grundlage |
|---|---|---|---|
| `session.info` | – | `session_id`, `project`, `revision`, `level`, `mode`, `profile`, `catalog_version`, `tainted`, `taint_sources[]` | C §3.1, B-5.3.2 |
| `command.execute` | `command` (kanonischer Name), `input` (Objekt) | Hülle des Zielbefehls | B-5.5.4 |
| `job.status` | `job_id`, `wait_s?` (≤ 30) | `phase`, `done`, `total`, `eta_s`, `message` | C §1.7 |
| `job.result` | `job_id` | Hülle wie synchron; vorher `E_JOB_RUNNING` | C §1.7 |
| `model.summary` | `scope` (`"project"` oder Geschoss-Referenz) | `text` (deterministisch, Stand in letzter Zeile) | B-5.8.2 |
| `model.query` | `filter {category?, ids?, level?, system?, type?, ref_model?}`, `where?` (CEL), `fields?`, `limit?`, `cursor?` | `total`, `returned`, `items[]`, `next_cursor`, `facets`, `hint` | B-4 (CEL), B-5.8.3, C §1.6 |
| `model.get` | `refs[]` (≥ 1), `fields?`, `format?` | `items[]` (Kurz-ID, Kategorie, Name, Komponenten) | B-5.8.1 |
| `model.resolve` | `ref` | `canonical`, `id`, `short_id`, `category`, `name`, `part?` | C §1.3 |
| `proposal.create` | `title`, `scope?`, `links? {bcf_topics[]}` | leerer Vorschlag `VS-…` | C §3.10, B-5.11 |
| `proposal.list` | `status?`, `author?`, `limit?`, `cursor?` | `items[] {id, title, author, status, created, modified, deleted}` | C §3.10 |
| `proposal.show` | `proposal` | Vorschlag mit Diff-Zusammenfassung und Befehlen; `units[]`, Prüfresultate und Bestätigungsgründe folgen mit den Prüfern | C §3.10 |
| `proposal.status` | `proposal`, `wait_s?` (≤ 30) | `status`, `confirmation_id`, `revision_after` | C §3.10, B-5.6.2 |

**Widerspruch:** B-5.11.1 nennt den CEL-Ausdruck bei `model.query` `cel`, B-4 (Abfrage) `where`. Vorschlag:
`where` (B-4 legt das Datenmodell fest). CEL selbst kommt mit Paket 14; bis dahin antwortet `where` mit
`E_VALIDATION` und Hinweis.

**Nicht in den Quellen:** Die «Konformitätssuite» ist nicht als Fallliste festgelegt (B-5.4.3 nennt nur
Mechanismen). Die ersten 10 Fälle leite ich aus C §1.2, §1.5, B-5.3 und B-5.5 ab (Liste unten); sie sind
Testinhalt, kein Register.

**Entscheid Auftraggeber (14.12.2026):** Eingabefelder wie oben freigegeben; CEL-Ausdruck bei
`model.query` heisst `where`.

## Konformitätssuite, erste Fälle

Abgeleitet aus C §1.2, §1.5, §1.8, B-5.3 und B-5.5; Client ist das Referenz-SDK `rmcp` (Protokoll
2026-07-28 über `server/discover`, K11 zusätzlich 2025-11-25 über `initialize`).
Datei: `crates/stk-adapters/tests/conformance.rs`.

| Fall | Prüft |
|---|---|
| K01 | `tools/list` nach Namen sortiert, byte-gleich bei Wiederholung und über zwei Server; `ttlMs` 1 h, `cacheScope: private` |
| K02 | Toolnamen-Lint über alle 395 Befehle: `_` statt `.`, ≤ 48 Zeichen, a–z/0–9/_, keine Kollision, Rückabbildung eindeutig |
| K03 | Profilfilter: nur Profil + `core`, jedes Profil ≤ 60, unbekanntes Profil abgelehnt |
| K04 | `lesen`-Zugang: nur lesende Tools; `command_execute` lesend mit Auswahlliste; Schreiben → `E_PERMISSION` |
| K05 | Alle vier Annotations explizit nach Seiteneffekt, `command_execute` destruktiv, `_meta` mit Stufe, Beschreibung ≤ 700 |
| K06 | `inputSchema` flach: kein `$ref`, `additionalProperties: false`, Common eingebettet, Doku-Beispiele bestehen |
| K07 | Erfolg: `structuredContent` = JSON des zweiten Textblocks (Schlüssel sortiert), erster Block eine Zeile |
| K08 | Fehler: `isError: true`, Code aus dem Register, `field`, `suggested_calls` |
| K09 | Nicht gelistetes Tool → `E_NOT_FOUND` mit Hinweis `command_execute`; Fallback läuft mit Regeln des Zielbefehls |
| K10 | Agent im Modus Vorschlagen: `proposal_create` + `proposal_id` bündeln, Übernahme → `E_CONFIRMATION_REQUIRED` |
| K11 | Kompatibilitätspfad 2025-11-25 (`initialize`) |
| K12 | Fremdtexte in `⟦…⟧`, `⟦ ⟧` → `[[ ]]`, unsichtbare Zeichen als `\u…`; `structuredContent` roh |
| K13 | HTTP auf Loopback: ohne/falsches Token 401, fremder `Origin` 403, mit Token arbeitet der Client; `0.0.0.0` abgelehnt |

## Übergabenotiz (2026-12-14)

**Fertig**
- `stk-catalog::mcp`: Abbildung Katalog → Tool (B-5.5.1): Name, Beschreibung ≤ 700 Zeichen aus Zweck,
  «Wann verwenden», Beispiel und Fehlercodes, flaches `inputSchema`, `outputSchema` der Hülle, vier
  Annotations, `_meta["ch.struktura/…"]`; Profilfilter mit Grenze 60 (K02) und Stufenfilter; Inhalt
  der Antwort (Zusammenfassung + sortiertes JSON, Fremdtext-Markierung K03); Toolnamen-Lint.
- `stk-adapters` Feature `mcp` mit `rmcp` 3.14 (offizielles SDK, Apache-2.0): stdio und Streamable
  HTTP auf Loopback mit Bearer-Token (Vergleich in konstanter Zeit) und `Origin`-Prüfung.
- CLI `struktura mcp --project <datei> [--token-file f] [--http 127.0.0.1:<port>] [--approver-policy f]`.
  Ohne Token: Stufe `lesen`, Profil `core`. HTTP nur mit Token.
- Zwölf neue `core`-Befehle (Felder freigegeben 14.12.): `session.info`, `command.execute`,
  `job.status`, `job.result`, `model.summary`, `model.query`, `model.get`, `model.resolve`,
  `proposal.create`, `proposal.list`, `proposal.show`, `proposal.status`; mit Doku und Kontrakttests
  (1), (2), (5) in `crates/stk-core/tests/core_reads.rs`. Zusammen 20 implementierte Befehle.
- Sitzung: `session_id` je Prozess (`ses_…`, im Audit jedes Changesets), Profile des Zugangs; fremde
  `session_id` → `E_SESSION_EXPIRED`. Lesebefehle geben `field`/`hint`/`suggested_calls` jetzt
  unverändert weiter (vorher gingen sie verloren).
- Abnahme: Konformitätsfälle K01–K13 grün; MCP Inspector 2.19.0 listet das Profil `core` (18 Tools mit
  Stufe `uebernehmen`) sortiert und byte-gleich (`scripts/mcp-inspector-check.sh`).

**Nicht fertig / Annahmen**
- Token-Datei-Format (JSON mit `token`, `principal`, `kind`, `level`, `mode`, `profiles`) ist meine
  Annahme, bis `permission.create_token` kommt.
- Jobs gibt es noch keine; `job.*` antworten mit `E_NOT_FOUND`. Long-Poll (`wait_s`) wird angenommen,
  aber nicht gewartet.
- `model.query`: `where` (CEL) → `E_VALIDATION` bis Paket 14; `at_revision` nur für den aktuellen Stand.
- Taint (K09) ist bis zum IFC-Import immer leer; `untrusted`-Markierung ist gebaut und getestet.
- `title` je Tool (Sprache des Tokens) fehlt; es gibt noch keine Titel im Register.
- Pflicht-Kopfzeilen `Mcp-Method`/`Mcp-Name` und OpenTelemetry aus `_meta` (B-5.3.2) übernimmt das SDK
  bzw. folgen mit dem Audit (B-6.6).

**CLAUDE.md fehlt**: Wird eine neue Datei `docs/commands/<name>.md` angelegt, nachdem die Crate schon
gebaut war, merkt Cargo das nicht (der Makro bindet sie mit `include_str!` nur ein, wenn sie existiert).
Abhilfe: die Quelldatei des Befehls berühren. `xtask new-command` (Paket 6/19) sollte das erledigen.

**Prüfen**: `cargo test -p stk-adapters --features mcp --test conformance`,
`cargo test -p stk-core --test core_reads`, `cargo xtask check-fast`,
`scripts/mcp-inspector-check.sh <datei.stk> <token.json>`.
