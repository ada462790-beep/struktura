# Paket 10: MCP-Adapter (G4a)

Status: offen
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
