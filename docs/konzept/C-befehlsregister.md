# Struktura Konzept v2.2 – C Befehlsregister (normativ)

Stand 14.12.2026, Fassung v2.2 (v2.1: Einarbeitung Reviews Runde 2, Änderungen in A «Änderungsprotokoll v2 → v2.1» und hier §9; Nachtrag «Solo mit Claude, Platzieren zuerst», A V58–V72, hier §9.5; **v2.2:** Schlussprüfung `../reviews-v3/r1`, `r2`, A V73–V95, hier §6.0 und §9.6). Dieses Dokument ist die **einzige Quelle für Befehlsnamen**, Fehler-Codes und Tool-Profile. Das Hauptdokument (`B-*.md`, sieben Teile), Skills, Evals und Prompts verwenden nur Namen, die hier stehen. Entscheide, Begriffe, Zahlen, Meilensteine, Kurz-ID-Präfixe und Berechtigungsstufen stehen in `A-register.md` und werden hier nur angewendet, nicht neu festgelegt. Verweise wie «A05», «K07», «Z14» oder «R11» beziehen sich auf das Register A.

**Pflege-Regel:** Ein neuer Befehl kommt zuerst in dieses Register (Name, Zweck, Stufe, Seiteneffekt, Job, Meilenstein, Profile), dann in den Code. **Im Repo ist `register/commands.toml` die einzige maschinenlesbare Quelle** für Name, Domäne, Zweck, Stufe, Seiteneffekt, Job, Meilenstein, Profile und Fehlercodes (A28); das `#[command]`-Makro prüft beim Build gegen diese Datei (fehlender Eintrag oder abweichende Stufe, Profil bzw. Meilenstein = Compile-Fehler), und die Tabellen §2, §3, §4, §4.1 und §5 werden mit `cargo xtask regen` daraus erzeugt. Dieses Dokument ist bis zur Übernahme in `commands.toml` (Arbeitspaket 3, D-startpaket) die Vorgabe; danach ist es eine generierte Sicht plus Prosa, und Änderungen laufen nur noch über `commands.toml`. Ein CI-Lint über die Konzept- und Doku-Markdowns meldet jeden Backtick-Namen der Form `domäne.verb`, der hier fehlt (Vorschlag R7/B4, R4/B5). Beantragte Befehle werden vor der Aufnahme gegen bestehende Anträge dedupliziert; den Namen entscheidet die Register-Redaktion. B-Autoren beantragen neue Zahlen nur mit Platzhalter «Z-neu-<Kürzel>», die Nummer vergibt Register A.

**Umfang:** 395 Befehle in 86 Domänen, alle Stränge des Zielbilds v1.0 (I4). Davon 86 ab I1, 219 ab I2, 72 ab I3 und 18 ab I4. I1 enthält nur die Befehle des Integrationsfadens mit Platzier-Kern (R2.2, A26): Kanäle, Rohre, Formstücke, Bauteile, Katalog, Fang, Ausrichtung, Anschlüsse, Kollision, dazu der dünne Rest für IFC, Rechnen eines Strangs, Vorschlag/Undo, PDF und Audit; alle übrigen Befehle stehen ab I2 (§9.2, §9.5). Die Zahl ist eine Planungsgrösse. Zusammenlegen und Ergänzen geschieht nur über dieses Register.

---

## 1 Konventionen

### 1.1 Namensregeln

| Regel | Festlegung | Beispiel |
|---|---|---|
| Grundform | `domäne.verb` oder `domäne.verb_objekt` | `wall.create`, `space.set_usage`, `airflow.compute` |
| Unterobjekte | `domäne.objekt.verb`, nur wenn eine Domäne eigenständige Unterobjekte hat | `bcf.topic.create`, `tender.offer.import`, `commissioning.measurement.record` |
| Sprache | englische Bezeichner, `snake_case`, nur `[a-z0-9_.]`. Domäne im Singular. Titel, Beschreibungen und Fehlermeldungen gibt es zusätzlich in DE/FR/IT/EN (Z16). | `fire_damper`, nicht `fire.dampers` |
| Keine Arten im Namen | Varianten einer Berechnung oder Prüfung sind ein Parameter (`kind`, `checker`), kein eigener Befehl. Das hält die Profile klein und vermeidet mehrdeutige Unterstriche. | `calc.run {kind: "pressure_drop"}` statt `calc.pressure_drop.run` |
| Eine Bedeutung je Domäne | `catalog` = Befehlskatalog. Produkte, Bauteilkatalog (Typen mit Grössenreihen, A25) und Herstellerdaten liegen in `library`, `vdi3805` und `datasheet`. `connector` = Ports und Verbindungen (medienneutral), `part` = Bauteil mit Ports aus dem Katalog, Art als `category`. `system` = Anlage/Teilsystem (medienneutral), `network` = Netzgraph, `segment` = Teilstrecke (Rechnungseinheit), `duct` = Kanal-Element mit Geometrie. `space` = Raum (nie `room`). | – |
| Kein `list_all` | Grosse Mengen werden über `model.query` gelesen. `list`/`list_*` gibt es nur für kleine, begrenzte Mengen (Geschosse, Varianten, Profile) oder mit Paginierung. | `model.query {filter: {category: "duct"}}` |
| Nie umbenennen | Ein veröffentlichter Name bleibt. Inkompatible Schemaänderungen erhöhen die Befehlsversion (`version` im Makro). Abgelöste Namen werden `deprecated` mit `replaced_by` und laufen mindestens zwei Minor-Releases weiter. | – |

**Feste Verbliste** (gleiche Bedeutung in allen Domänen):

| Verb | Bedeutung |
|---|---|
| `get`, `describe`, `list`, `query`, `trace`, `graph` | lesen, nie schreibend |
| `create`, `place`, `insert`, `route` | neue Entitäten erzeugen (als Vorschlag) |
| `update`, `set`, `set_*`, `assign` | Werte ändern; `set_*` ändert ein bestimmtes Feld ohne Topologieänderung |
| `delete`, `remove` | entfernen (`remove` für Verknüpfungen, Referenzen, Plugins) |
| `move`, `copy`, `transform`, `align`, `split`, `join`, `connect`, `disconnect`, `resize`, `offset` | geometrische/topologische Änderung |
| `compute`, `run` | rechnen/prüfen; Ergebnis ist ein CalcRun (`CR-…`) bzw. ein Prüflauf mit Hinweisen (`HW-…`), keine Änderung an Bauteilen |
| `apply`, `apply_*` | Ergebnis einer Berechnung oder Messung als Vorschlag ins Modell schreiben (z. B. Dimensionen) |
| `check` | lesende Plausibilitäts- oder Gegenprüfung ohne gespeicherten Prüflauf |
| `select`, `select_*`, `suggest_*` | Auswahlliste liefern, schreibt nichts |
| `import`, `export` | Datei lesen bzw. schreiben |
| `accept`, `accept_partial`, `reject`, `merge` | Vorschläge bzw. Varianten übernehmen oder verwerfen |

### 1.2 MCP-Toolnamen

- MCP-Name = kanonischer Name mit `_` statt `.` (K02): `duct.route` → `duct_route`, `bcf.topic.create` → `bcf_topic_create`.
- Die Rückabbildung geschieht **nicht per Regel, sondern per Lookup-Tabelle** aus der Registry, weil Unterstriche auch im Verb vorkommen (R4/W2). CI prüft: keine zwei Befehle mit demselben MCP-Namen (heute 0 Kollisionen) und MCP-Name ≤ 48 Zeichen, damit mit Client-Präfix (`mcp__struktura__`, 16 Zeichen) die 64-Zeichen-Grenze hält. Längster Name heute: `commissioning_measurement_record` (32 Zeichen).
- Ein optionales Präfix `stk_` ist je Verbindung zuschaltbar (Parallelbetrieb mit anderen MCP-Servern), standardmässig aus.

### 1.3 Referenzen, Kurz-IDs, Einheiten

- **Referenzen** (A07, A13): Jede Entität ist per UUIDv7 oder Kurz-ID `<präfix>-<laufnummer>` (Präfixe R11, z. B. `RM-0042`, `TS-0108`) ansprechbar. Kurz-IDs tragen keine Geschoss-Semantik. Zusätzlich gelten `kategorie:name` (`level:3.OG`, `grid:C`, `system:ZUL-1`) und benannte Teile (`TS-0108.port[a]`, `WD-0012.achse.ende`). Zusammengesetzte Angaben (Achsschnitt, Punkt auf Linie, Versatz, Höhen- und Seitenbezug) gibt es nur als Objekt mit Schema nach §6.0 (`PointRef`, `HeightSpec`, `LateralSpec`), z. B. `{"intersect": ["grid:C", "grid:4"]}` oder `{"along": "WD-0012.achse", "from": "start", "distance": "900 mm"}`. Rohkoordinaten nur als `{"xyz": ["12400 mm", "3550 mm", "2650 mm"], "crs": "project"}`. `model.resolve` liefert die kanonische Form zurück.
- Präfixe gelten nur nach R11 (seit v2.1 u. a. `DE` Decke, `DA` Dach, `ST` Stütze, `TR` Träger, `TP` Treppe, `OE` Öffnung, `TU` Tür, `FE` Fenster, `AD` abgehängte Decke; `WD` nur noch Wand; `EL` Kanal-/Rohrelement, `KN` Netzknoten, `ZO` Zone). Ansichten, Listen und Typen ohne Präfix werden über `kategorie:name` angesprochen.
- **Grammatik (A13):** Namen mit `.`, `[`, `]` oder Leerzeichen stehen in Anführungszeichen (`level:"3.OG"`, `type:"IW Backstein 12.5"`). Ports und Teile ohne führenden Punkt nach der Entität: Schlüssel in eckigen Klammern nur für benannte Instanzen einer Familie (`TS-0108.port[a]`, `WD-0012.schicht[kern]`), Unterteile mit Punkt (`WD-0012.seite.aussen`), parametrische Stellen nur als `at[t=…]` oder `at[mm=…]`. Das Port-Vokabular je Generator wird vor I1 als generierte Tabelle eingefroren.
- **Referenzschicht (A20):** Objekte eines Referenzmodells sind schreibgeschützte Entitäten mit eigener Zugehörigkeit `ref_model`. Sie sind über UUID, Kurz-ID und IFC-GlobalId (`{"global_id": "…", "ref_model": "…"}`) ansprechbar; Schreibbefehle auf sie liefern `E_READ_ONLY_REFERENCE`.
- **Einheiten** (A08): Feldnamen tragen keine Einheiten-Suffixe (`dp`, nicht `dp_pa`). Jede Grösse darf als String mit Einheit kommen (`"350 m3/h"`, `"125 mm"`, `"1'200 m3/h"`). Reine Zahlen gelten in der Feld-Standardeinheit (mm, m³/h als Normvolumenstrom nach F10, Pa, m/s, m², °C, Winkel °, Leistung W, Schallpegel dB). Ausgaben enthalten immer die Einheit (`{"value": 350, "unit": "m3/h"}`). Die Interpretation eines Strings wird in `notes` zurückgemeldet.

### 1.4 Standard-Parameter

Alle schreibenden Befehle (Seiteneffekt Vorschlag, Modell, Datei, Netz) betten den Block `WriteCommon` ein, alle lesenden `ReadCommon`. Die Namen sind überall gleich.

| Parameter | Typ | Standard | Bedeutung |
|---|---|---|---|
| `session_id` | `ses_…` | Standardsitzung des Zugangs | Arbeitssitzung (1.8, K09); gilt auch für alle lesenden Befehle. Unbekannt oder abgelaufen → `E_SESSION_EXPIRED`. |
| `proposal_id` | `VS-…` | – | Änderung einem offenen Vorschlag anfügen. Fehlt er, entsteht ein Ein-Befehl-Vorschlag. |
| `dry_run` | bool | `false` | Vollständig rechnen und validieren, nichts speichern. Liefert dieselbe Rückgabe mit `"dry_run": true` (A05). |
| `idempotency_key` | String ≤ 64 | – | Wiederholung mit gleichem Schlüssel und gleicher Eingabe liefert die gespeicherte Antwort (`replayed: true`); gleiche Schlüssel, andere Eingabe → `E_IDEMPOTENCY_REUSED`. Gültig 24 h (Z13), gebunden an `(Prinzipal, Schlüssel)`. Python-SDK und CLI erzeugen ihn automatisch. |
| `base_revision` | Integer | – | Stand, auf dem der Aufrufer aufbaut. Ist der Ziel-Stand weiter und sind betroffene Entitäten geändert → `E_STALE_REVISION` (optimistische Sperre). |
| `reason` | String ≤ 500 | – | Begründung; landet im Changeset, im Audit und in der Rotstift-Ansicht. Pflicht bei `airflow.set_override`, `check.set_finding_status`, `proposal.reject`. |
| `apply` | bool | `false` | Vorschlag sofort übernehmen. In die Hauptlinie nur mit Stufe `uebernehmen`; für Agenten gilt Z14 (Bestätigung in der Struktura-UI oder durch signierte Policy). In eine vom selben Prinzipal angelegte Variante genügt `vorschlagen`, bestätigungsfrei. Die UI setzt `apply: true` für direkte Gesten des Menschen. |
| `variant` | String | Hauptlinie | Ziel-Variante (A06). |

| Lese-Parameter | Typ | Standard | Bedeutung |
|---|---|---|---|
| `session_id` | `ses_…` | Standardsitzung | wie bei `WriteCommon` |
| `at_revision` | Integer | aktueller Stand | historisch lesen |
| `fields` | Liste JSON-Pointer | befehlsabhängig | Ausgabe auf Felder beschränken |
| `format` | `concise` \| `detailed` | `concise` | `detailed` enthält UUIDs, Herkunft und alle Komponenten |
| `limit`, `cursor` | Integer, String | 50 (K03), max. 500 | Paginierung (1.6) |

### 1.5 Standard-Rückgabe

Jede Antwort steht in `structuredContent` und als gleiches JSON plus 1-Zeilen-Zusammenfassung in `content` (K03).

```json
{
  "ok": true,
  "command": "segment.create", "command_version": 1,
  "revision": {"variant": "main", "base": 4812, "after": null},
  "session": {"id": "ses_01JF3K…", "tainted": false},
  "proposal": {"id": "VS-0031", "status": "pending", "requires_confirmation": false,
               "confirmation_id": null, "confirmation_reasons": []},
  "calc_run": null,
  "result": {"...": "befehlsspezifisch"},
  "diff": {"created": 1, "modified": 2, "deleted": 0,
           "summary": "+1 Teilstrecke TS-0108 (ZUL-1), 2 Knoten angepasst"},
  "calc_stale": ["CR-0017"],
  "warnings": [],
  "notes": ["\"160 mm\" als Durchmesser 160 mm interpretiert"],
  "next": ["calc_run"],
  "untrusted": []
}
```

- **Vorschlag-ID `VS-…`**: jede schreibende Antwort nennt den Vorschlag, dem die Änderung angehört, mit Status `pending` \| `awaiting_confirmation` \| `accepted` \| `rejected` \| `withdrawn`.
- **Bestätigung `BS-…`**: Jede Antwort mit `requires_confirmation: true` (auch Exporte und Netzbefehle, die keine Vorschläge sind) nennt `confirmation_id`. Status und Export-Handle liefert `confirmation.status` (1.8).
- **Diff-Zusammenfassung**: Zählung plus ein Satz. Der Feld-Diff steht in `proposal.diff`.
- **CalcRun `CR-…`**: rechnende Befehle (`airflow.compute`, `calc.run`) liefern `calc_run: {"id": "CR-…", "status": "valid", "input_hash": "…", "calculator_version": "…", "norm_package": "…"}`. `calc_stale` listet CalcRuns, die durch die Änderung veraltet sind (A10).
- **`next`** sind Hinweise auf typische Folgebefehle (aus `related` und Zustand), keine Anweisungen.
- **`untrusted`** listet JSON-Pointer auf Fremdtexte (IFC, BCF, PDF, Datenblatt) mit Quelle (K09). `structuredContent` enthält Fremdtexte roh. Im JSON-Textblock von `content` (das sieht das Modell) stehen sie in `⟦…⟧`; die Zeichen ⟦ ⟧ in Fremdtexten werden vorher durch `[[` `]]` ersetzt, Steuer- und unsichtbare Unicode-Zeichen als `\u…` maskiert (K03). Die Menschen-UI zeigt keine Klammern, sondern eine dezente Markierung mit Quelle.
- Fehler kommen als Tool-Ergebnis mit `isError: true` und dem Envelope aus K04: `{"ok": false, "error": {code, message, field, hint, retryable, suggested_calls[]}}`. Codes nur aus §4.

### 1.6 Paginierung

Jede Liste liefert `total`, `returned`, `next_cursor` (oder `null`) und bei Kürzung einen `hint`, wie gezielter gefragt werden kann, sowie `facets` (Verteilung nach Geschoss, Anlage, Kategorie). Cursor sind an den Stand gebunden; nach Standwechsel → `E_CURSOR_STALE` mit `suggested_calls` für die Fortsetzung auf neuem Stand. Antworten über 25'000 Token werden nie ungekürzt geliefert.

### 1.7 Job-Muster

Befehle mit «Job ja» antworten nach höchstens 5 s. Ist der Lauf bis dahin fertig, kommt das Ergebnis direkt. Sonst kommt:

```json
{"ok": true, "status": "running", "job_id": "job_01JF3K…",
 "progress": {"phase": "import", "done": 12000, "total": 48210},
 "poll": "job_status"}
```

- `job.status {job_id}` liefert Phase, Fortschritt, ETA und Meldung (≤ 80 Zeichen); Long-Poll mit `wait_s` ≤ 30.
- `job.result {job_id}` liefert dieselbe Hülle wie ein synchroner Aufruf; vor Abschluss `E_JOB_RUNNING` (retryable).
- `job.cancel {job_id}` bricht ab; Teilergebnisse werden verworfen, der Vorschlag bleibt unverändert.
- Unterstützt der Client die MCP-Tasks-Extension, läuft derselbe Befehl zusätzlich als Task (K05). Das Modell braucht die Tasks-Extension aber nie.
- Ein Job-Handle gilt bis 24 h nach Abschluss.

### 1.8 Stufen, Seiteneffekte, Bestätigung, Sitzung

| Stufe (K07) | darf |
|---|---|
| `lesen` | alle lesenden Befehle; `command.execute` mit lesenden Zielbefehlen. Ein Zugang mit `lesen` (Modus Fragen) rechnet und prüft nicht. |
| `vorschlagen` | Vorschläge und Varianten erzeugen, eigene Vorschläge zurückziehen, CalcRuns und Prüfläufe speichern, in eine selbst angelegte Variante übernehmen, Dateien exportieren (mit Bestätigung nach Z14) |
| `uebernehmen` | Vorschläge in die Hauptlinie übernehmen, Undo/Redo, Varianten mergen |
| `verwalten` | Projekt-/Büro-Einstellungen, Normpakete, Policies, Zugänge, Plugins |

Die Stufen gelten für Agenten und für Menschen (K07). Die Spalte «Stufe» in §3 nennt immer die **Mindeststufe** ohne `apply`. Bei `command.execute` gelten Stufe, Seiteneffekt und Bestätigung des Zielbefehls; für einen `lesen`-Zugang wird `command_execute` mit `readOnlyHint: true` und einer Auswahlliste lesender Zielbefehle gelistet.

| Seiteneffekt | Bedeutung | Bestätigung |
|---|---|---|
| keiner | liest nur | nie |
| Vorschlag | schreibt ein ausstehendes Changeset (`VS-…`) oder in eine Variante; der Stand der Hauptlinie ändert sich nicht | nie; Übernahme separat (Z14) |
| Modell | ändert den übernommenen Stand, Projekt- oder Büro-Einstellungen | nach Z14 |
| Datei | schreibt eine Datei ausserhalb der `.stk` | für Agenten nach Z14 (d) |
| Netz | spricht einen Server oder ein Fremdsystem an | für Agenten nach Z14 (e), sonst nach Policy |
| Darstellung | gespeicherte Ansichtsdefinitionen (Massstab, Filter, Überschreibungen, Sichtbarkeit von Referenzmodellen); persistent und auditiert, kein Stand, kein Visum, eigenes Undo | nie |
| Projektdaten | BCF-Themen, Kommentare, Visa, Labels von Ständen, Entscheide über Bestätigungsanfragen; eigener Speicher in der `.stk`, Audit (K09), kein Stand, kein Undo über `history.*` | nie (eine Policy kann sie für Agenten verlangen) |
| wie Ziel / wie Zielbefehl | übernimmt den Seiteneffekt des bestätigten bzw. aufgerufenen Befehls | wie Ziel |

**Bestätigung (Wortlaut = Z14):** Bestätigung in der Struktura-UI (headless: signierte Policy als Policy-Approver, K07) brauchen Aufrufe von Agenten bei: (a) jeder Übernahme in die Hauptlinie im Modus Vorschlagen, ausgenommen Vorschläge, die ausschliesslich CalcRun- oder Prüflauf-Entitäten enthalten; (b) jeder Übernahme mit Löschungen > 20 Entitäten, auch im Modus Ausführen; (c) jedem `variant.merge` einer Agenten-Variante; (d) jedem Befehl mit Seiteneffekt Datei, ausgenommen eine neue Projektdatei im freigegebenen Projektordner; (e) jedem Befehl mit Seiteneffekt Netz nach Lesen fremder Inhalte in der Sitzung (K09). Bestätigungsfrei sind Übernahmen in eine vom selben Prinzipal angelegte Variante sowie die Seiteneffekte Darstellung und Projektdaten. Für Menschen ist die Geste in der UI die Bestätigung.

**CalcRun-Regel: Vorschläge, die ausschliesslich CalcRun- oder Prüflauf-Entitäten enthalten, werden in den Modi Vorschlagen und Ausführen sofort ohne Bestätigung übernommen; im Modus Fragen entstehen keine CalcRuns und keine Prüfläufe.**

**Ablauf und Export-Handle:** Ein bestätigungspflichtiger Aufruf eines Agenten liefert `E_CONFIRMATION_REQUIRED` (nach Fremdinhalten `E_UNTRUSTED_CONTEXT`) mit `confirmation_id` (`BS-…`) und `confirmation_reasons`. Die Anfrage erscheint im Posteingang der UI (`confirmation.list`). Der Mensch entscheidet mit `confirmation.grant` oder `confirmation.deny`; headless entscheidet die signierte Policy als Policy-Approver, und zwar nur für Fälle, die ihre Regeln abdecken (z. B. Exporte in freigegebene Pfade), nie für Netzbefehle nach Fremdinhalten. Die Bestätigung ist an den `ops_hash` des Vorschlags bzw. an den Hash der Export-Parameter gebunden; geänderte Parameter brauchen eine neue Anfrage. Nach `confirmation.grant` führt der Kern den Export mit den bestätigten Parametern aus (als Job, falls nötig). `confirmation.status` liefert den Status der Anfrage und das Export-Handle (`running`, `done` mit Pfad, `failed` mit Code, `job_id`). Gültigkeit der Anfrage: Z41. `proposal.status` bleibt als Abkürzung für Vorschläge erhalten.

**Modus Ausführen** (K08): Ein Agent darf eigene Vorschläge im Rahmen der Admin-Policy der Sitzung selbst übernehmen, z. B. nur Raumdaten. Ausgenommen sind Fälle nach Z14 (b) bis (e) und Vorschläge mit einer Auffälligkeit des Risikos `high` (`proposal.check`); diese gehen in den Posteingang. «Löschen» ist in der Standard-Policy nur für Entitäten erlaubt, die derselbe Prinzipal im selben Vorschlag erzeugt hat.

**Sitzung: Eine Arbeitssitzung ist ein Handle `session_id` (`ses_…`), den `session.open` liefert und den jeder Aufruf als Parameter mitgeben kann; ohne Angabe gilt die Standardsitzung des Zugangs (Token). Beim eingebauten Assistenten ist die Assistent-Sitzung (`assistant.start`) die Arbeitssitzung; sie öffnet der Agent-Host, nie das Modell. Eine Sitzung endet mit `session.close` oder nach Z40. An der Sitzung hängen der Taint (Liste der gelesenen Fremdquellen, sichtbar in `session.info`), die Ausführen-Policy (K08, höchstens für die Dauer der Sitzung) und die Zuordnung im Audit. Ein Taint geht auf jede neue Sitzung desselben Zugangs über, bis die belastete Sitzung nach Z40 abgelaufen ist, auch wenn sie vorher geschlossen wurde; zurücksetzen kann ihn nur der Mensch (`permission.reset_taint`). Sitzungen tragen keinen Projekt- oder Variantenzustand: Das Projekt gehört zum Zugang, die Variante ist ein Parameter.**

**Nur Mensch (Ausnahmeliste):** `permission.create_token`, `permission.revoke_token`, `permission.set_policy`, `permission.reset_taint`, `plugin.install`, `assistant.set_mode`, `assistant.set_budget`, `tender.set_prices`, `datasheet.confirm`, `confirmation.grant`, `confirmation.deny` (headless zusätzlich die signierte Policy), `signoff.create`, `signoff.revoke`, `proposal.acknowledge`. Diese Befehle sind im Katalog (Funktionsparität, die UI ruft sie auf), werden über MCP/CLI-Agentenzugänge abgelehnt (`E_UI_ONLY`) und stehen in keinem Tool-Profil. Preise darf ein Agent nur vorschlagen (`tender.propose_prices`); übernommen werden sie durch den Menschen (F12).

### 1.9 Legende der Befehlstabellen

- **Stufe**: Mindeststufe (1.8). **Seiteneffekt**: keiner / Vorschlag / Modell / Datei / Netz / Darstellung / Projektdaten / wie Ziel(befehl) (1.8).
- **Job**: «ja» = kann länger als 5 s laufen und folgt dem Job-Muster (1.7).
- **MS**: Meilenstein, ab dem der Befehl im Katalog stabil ist (I1–I4, R2.2), mit voller Definition of Done (B-2.1). I1 enthält ausschliesslich die Befehle des Integrationsfadens. Vorher kann ein Befehl als `preview` vorhanden sein. Für `calc.run` und `check.run` gilt der Meilenstein je Parameterwert (Untertabellen 3.47a, 3.48a).
- **Tool-Profile**: Profile, in denen der Befehl als eigenes MCP-Tool gelistet ist (§5). «–» heisst: nur über `catalog.search` + `command.execute` erreichbar (bzw. nur UI).

---

## 2 Domänen-Übersicht

| Domäne | Zweck | Strang | ab | Befehle |
|---|---|---|---|---|
| `session` | Sitzung (`session_id`), Kontext, Ereignisse für Agenten | S-KI | I1 | 7 |
| `catalog` | Befehlskatalog: Suche und Beschreibung (nicht Produktkatalog) | S-KI | I1 | 3 |
| `command` | Generischer Aufruf und Bündelung | S-KI | I1 | 2 |
| `job` | Lange Läufe (K05) | S-KI | I1 | 3 |
| `project` | Projekt, Standort, Phasen | S-ARC | I1 | 9 |
| `model` | Lesesicht auf das Modell (K06), Fangkandidaten (A26) | S-KERN | I1 | 9 |
| `entity` | Generische Änderungen an Entitäten, Ausrichten (A26) | S-KERN | I1 | 8 |
| `component` | Typisierte Komponenten | S-KERN | I2 | 3 |
| `relation` | Typisierte Beziehungen | S-KERN | I2 | 3 |
| `proposal` | Vorschläge = ausstehende Changesets (A06) | S-KERN | I1 | 15 |
| `variant` | Varianten = Branches mit Drei-Wege-Merge (A06) | S-KERN | I2 | 9 |
| `history` | Stände, Undo/Redo (A05) | S-KERN | I1 | 6 |
| `level` | Geschosse (GE) | S-ARC | I1 | 3 |
| `grid` | Achsen | S-ARC | I2 | 4 |
| `wall` | Wände | S-ARC | I1 | 8 |
| `slab` | Decken/Böden | S-ARC | I2 | 3 |
| `ceiling` | Abgehängte Decken (Hohlraum für TGA) | S-ARC | I2 | 1 |
| `roof` | Dächer | S-ARC | I3 | 2 |
| `opening` | Türen, Fenster, Aussparungen in Hosts | S-ARC | I2 | 3 |
| `column` | Stützen | S-ARC | I2 | 1 |
| `beam` | Träger/Unterzüge | S-ARC | I2 | 1 |
| `space` | Räume SIA 416, Raumbuch | S-ARC | I1 | 12 |
| `zone` | Zonen, Brandabschnitte, Nutzungseinheiten | S-ARC | I2 | 3 |
| `stair` | Treppen | S-ARC | I3 | 2 |
| `ref_model` | IFC-Referenzmodelle: schreibgeschützte Referenzschicht (A07, A20) | S-IO | I1 | 11 |
| `view` | Ansichten, Textsichten | S-ARC | I1 | 14 |
| `sheet` | Pläne (PL) | S-ARC | I1 | 10 |
| `annotation` | Beschriftung, Texte, Symbole | S-ARC | I2 | 5 |
| `dimension` | Bemassung | S-ARC | I2 | 2 |
| `schedule` | Listen/Tabellen | S-ARC | I2 | 6 |
| `type` | Bauteiltypen | S-ARC | I2 | 6 |
| `library` | Bauteilkatalog: Typen mit Grössenreihen, Herstellern, Artikelnummern (A25) | S-IO | I1 | 7 |
| `classification` | Klassifikation eBKP-H, BKP (F09) | S-IO | I2 | 3 |
| `system` | Anlage (AN) und Teilsystem (SY), medienneutral | S-LUE | I1 | 7 |
| `network` | Netzgraph (F01) | S-LUE | I1 | 6 |
| `node` | Knoten (KN): Verzweigung, Endpunkt, Gerät | S-LUE | I2 | 3 |
| `segment` | Teilstrecke (TS): gleiche Luftmenge/Querschnitt | S-LUE | I1 | 5 |
| `duct` | Kanal-Elemente (EL) mit Geometrie | S-LUE | I1 | 7 |
| `fitting` | Formstücke (Kanal und Rohr) | S-LUE | I1 | 4 |
| `terminal` | Luftdurchlässe (DL) | S-LUE | I2 | 2 |
| `part` | Armaturen und Bauteile aus dem Katalog (ersetzt `damper`) | S-LUE | I1 | 2 |
| `fire_damper` | Brandschutzklappen (BK, F07) | S-LUE | I2 | 2 |
| `silencer` | Schalldämpfer (SD) | S-LUE | I3 | 1 |
| `vav` | Volumenstromregler (VR) | S-LUE | I2 | 1 |
| `ahu` | Lüftungsgerät (GR) und Luftaufbereitung (F05) | S-LUE | I2 | 3 |
| `airflow` | Luftmengen SIA 382/1, 382/5 | S-LUE | I1 | 5 |
| `calc` | Berechnungen (CalcRun CR, A10/A11) | S-LUE | I1 | 8 |
| `check` | Prüfer (HW) | S-KERN | I1 | 7 |
| `penetration` | Durchbrüche (DB) | S-LUE | I3 | 5 |
| `schematic` | Strangschema | S-LUE | I2 | 2 |
| `takeoff` | Ausmass (AM, F06) | S-LUE | I2 | 6 |
| `tender` | Submission: NPK, SIA 451, Offerten, Abgebot | S-LUE | I2 | 12 |
| `commissioning` | Inbetriebnahme, Einregulierung (F08) | S-LUE | I3 | 6 |
| `pipe` | Rohre (Heizung, Kälte, Sanitär, Kondensat) mit DN-Reihen und Gefälle (F15) | S-HLK | I1 | 5 |
| `heating` | Heizung SIA 384/2 | S-HLK | I3 | 4 |
| `plumbing` | Sanitär | S-HLK | I4 | 2 |
| `cooling` | Kälte | S-HLK | I4 | 3 |
| `electrical` | Elektro-Koordination | S-HLK | I4 | 4 |
| `ifc` | IFC (IfcOpenShell-Worker, A14) | S-IO | I1 | 6 |
| `ids` | Information Delivery Specification | S-IO | I2 | 4 |
| `bcf` | BIM Collaboration Format | S-IO | I2 | 10 |
| `dxf` | DXF | S-IO | I2 | 2 |
| `dwg` | DWG | S-IO | I3 | 2 |
| `pdf` | PDF | S-IO | I1 | 3 |
| `vdi3805` | Herstellerdaten VDI 3805 | S-IO | I3 | 1 |
| `gbxml` | gbXML | S-IO | I3 | 2 |
| `revit_bridge` | Revit-Brücke (B04) | S-IO | I3 | 3 |
| `datasheet` | Digitalisierung von Datenblättern (untrusted) | S-IO | I2 | 3 |
| `norm` | Normpakete (F03, R9) | S-LUE | I1 | 6 |
| `assistant` | Eingebauter Assistent (K10) | S-KI | I2 | 8 |
| `permission` | Berechtigungen und Policies (K07) | S-KI | I1 | 6 |
| `audit` | Manipulationserkennbares Audit-Log (K09) | S-KI | I1 | 3 |
| `settings` | Einstellungen | S-UX | I2 | 3 |
| `server` | Projektserver (A19) | S-SRV | I3 | 3 |
| `lock` | Sperren | S-SRV | I3 | 4 |
| `sync` | Abgleich Server/Echtzeit | S-SRV | I3 | 4 |
| `plugin` | Plugins WASM (A18) | S-KERN | I4 | 4 |
| `script` | Starlark für parametrische Typen (A18) | S-KERN | I2 | 3 |
| `confirmation` | Bestätigungsanfragen für Übernahmen, Exporte und Netzbefehle (K07, Z14) | S-KI | I1 | 4 |
| `signoff` | Visum/Freigabe durch den verantwortlichen Menschen (A21) | S-KERN | I3 | 3 |
| `support` | Support und Diagnose | S-QS | I2 | 1 |
| `license` | Lizenzstatus (B02) | S-SRV | I2 | 1 |
| `fabrication` | Werkstatt und Vorfertigung (F14) | S-LUE | I4 | 3 |
| `connector` | Anschlüsse (Ports) und Verbindungen, medienneutral (A13) | S-KERN | I1 | 4 |
| `insulation` | Dämmung regelbasiert zuweisen, medienneutral (F16) | S-LUE | I2 | 1 |
| `hanger` | Aufhängungen und Befestigungen als Elemente (F17) | S-LUE | I2 | 2 |
| **Summe** | | | | **395** |

Neu in v2.1: `confirmation`, `signoff`, `support`, `license`, `fabrication` (Abschnitte 3.79–3.83, angehängt, damit die Nummern 3.1–3.78 aus v2 gültig bleiben). Nachtrag 14.12.2026 (Platzieren zuerst, A25/A26): `connector` neu (3.84); Abschnitt 3.41 heisst `part` und ersetzt `damper` (§9.5). v2.2: `insulation` (3.85, ersetzt `duct.set_insulation`) und `hanger` (3.86) neu (§9.6). Die Domänen `view`, `sheet`, `annotation`, `dimension` und `schedule` gehören zu S-ARC (R2.1); S-UX liefert die Bedienung.

---

## 3 Befehlstabellen je Domäne

### 3.1 `session` – Sitzung (`session_id`), Kontext, Ereignisse für Agenten

Strang S-KI, ab I1, 7 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `session.info` | Sitzungskontext: `session_id`, Projekt, Stand, Stufe, Modus, Profil, Katalogversion, Taint mit Quellen | lesen | keiner | nein | I1 | core |
| `session.events` | Ereignisse seit Cursor abholen (Polling; Stand weitergerückt, Vorschlag entschieden, Auswahl) | lesen | keiner | nein | I2 | core |
| `session.get_selection` | Aktuelle Auswahl des Menschen in der UI als Liste von Kurz-IDs | lesen | keiner | nein | I2 | lueftung_rechnen, lueftung_planen, architektur, plan |
| `session.export_script` | Befehlsfolge einer Sitzung (`session_id`), eines Zeitraums oder eines Vorschlags als wiederabspielbares Skript (JSON) exportieren | vorschlagen | Datei | nein | I3 | admin |
| `session.open` | Sitzung öffnen; liefert `session_id` (Lebensdauer Z40). Taint und Ausführen-Policy hängen an der Sitzung (K09) | lesen | keiner | nein | I1 | – |
| `session.close` | Sitzung beenden; ein bestehender Taint gilt für neue Sitzungen desselben Zugangs bis zum Ablauf nach Z40 weiter | lesen | keiner | nein | I2 | – |
| `session.highlight` | Elemente in der UI hervorheben und Ausschnitt setzen (nur Anzeige, nichts gespeichert) | lesen | keiner | nein | I2 | core |

### 3.2 `catalog` – Befehlskatalog: Suche und Beschreibung (nicht Produktkatalog)

Strang S-KI, ab I1, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `catalog.search` | Befehle per Volltext/Synonym suchen, liefert Top-k mit Eingabeschema | lesen | keiner | nein | I1 | core |
| `catalog.describe` | Vollständige Beschreibung eines Befehls (Schema, Beispiele, Fehler, verwandte Befehle) | lesen | keiner | nein | I1 | core |
| `catalog.list_profile` | Befehle eines Tool-Profils auflisten | lesen | keiner | nein | I2 | – |

### 3.3 `command` – Generischer Aufruf und Bündelung

Strang S-KI, ab I1, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `command.execute` | Beliebigen Katalogbefehl per Name ausführen (Fallback ausserhalb des Profils); wirksam sind Stufe, Seiteneffekt und Bestätigungsregel des Zielbefehls | lesen | wie Zielbefehl | nein | I1 | core |
| `command.batch` | Mehrere Befehle in einem Aufruf ausführen, Ergebnis ist ein gemeinsamer Vorschlag | vorschlagen | Vorschlag | ja | I2 | – |

### 3.4 `job` – Lange Läufe (K05)

Strang S-KI, ab I1, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `job.status` | Fortschritt eines Jobs (Phase, erledigt/gesamt, ETA) | lesen | keiner | nein | I1 | core |
| `job.result` | Ergebnis eines abgeschlossenen Jobs (gleiche Hülle wie synchroner Aufruf) | lesen | keiner | nein | I1 | core |
| `job.cancel` | Job abbrechen; Teilergebnisse werden verworfen, ein bereits bestehender Vorschlag bleibt unverändert | vorschlagen | keiner | nein | I2 | core |

### 3.5 `project` – Projekt, Standort, Phasen

Strang S-ARC, ab I1, 9 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `project.create` | Neues Projekt (.stk) mit Vorlage, Einheiten und Normpaket anlegen; neue Datei im freigegebenen Projektordner gilt nicht als Export (Z14) | vorschlagen | Datei | nein | I1 | architektur, admin |
| `project.open` | Projektdatei öffnen und Dateisperre setzen; über MCP nur headless (stdio), sonst gehört das Projekt zum Zugang | lesen | keiner | nein | I1 | admin |
| `project.get` | Projektdaten (Name, Adresse, Normpakete, Einheiten, Koordinatensystem) | lesen | keiner | nein | I2 | – |
| `project.update` | Projektdaten ändern (Name, Adresse, Bauherr, Projektnummer) | vorschlagen | Vorschlag | nein | I2 | admin |
| `project.set_georeference` | Georeferenz (LV95, Höhe, Projektnord) setzen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `project.import_terrain` | Gelände aus swisstopo-/DTM-Datei als Referenz importieren | vorschlagen | Vorschlag | ja | I3 | – |
| `project.create_phase` | Bauphase anlegen (Bestand, Abbruch, Neu) | vorschlagen | Vorschlag | nein | I3 | – |
| `project.compact` | Op-Log verdichten und Schnappschuss schreiben (Dateigrösse) | verwalten | Modell | ja | I2 | admin |
| `project.duplicate` | Projekt als neue Identität kopieren: neue Projekt-ID und UUIDs, Kurz-IDs bleiben, alte ID in der Herkunft (A07) | verwalten | Datei | ja | I2 | admin |

### 3.6 `model` – Lesesicht auf das Modell (K06)

Strang S-KERN, ab I1, 9 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `model.summary` | Deterministische Textzusammenfassung je Projekt, Geschoss oder Anlage | lesen | keiner | nein | I1 | core |
| `model.query` | Entitäten per JSON-Filter + CEL-Ausdruck suchen (paginiert, Facetten) | lesen | keiner | nein | I1 | core |
| `model.get` | Eine oder mehrere Entitäten mit gewählten Komponenten lesen | lesen | keiner | nein | I1 | core |
| `model.resolve` | Referenz (Kurz-ID, Name, benanntes Teil) prüfen und kanonisch zurückgeben | lesen | keiner | nein | I1 | core |
| `model.aggregate` | Gruppieren und summieren (z. B. Länge je Geschoss und Anlage) | lesen | keiner | nein | I2 | – |
| `model.dependencies` | Abhängigkeiten einer Entität (Host, Beziehungen, abgeleitete Geometrie, CalcRuns) | lesen | keiner | nein | I2 | – |
| `model.validate` | Datenkonsistenz prüfen (verwaiste Beziehungen, Schemaverletzungen) | lesen | keiner | ja | I1 | admin |
| `model.measure` | Abstand, Länge, Fläche oder lichte Höhe zwischen Referenzen messen | lesen | keiner | nein | I1 | lueftung_planen, architektur, platzieren |
| `model.snap_points` | Fangkandidaten um eine Position oder entlang einer Linie: Achsen, Wandflächen/-achsen, UK/OK Decken (`uk`, `uk_min`), Unterzüge, Abhangdecken, Öffnungen der Referenzschicht und eigener Bauteile, Ports und Achsen platzierter Elemente; je Kandidat `snap_id` und kanonische Referenz (A13, A26, §6.0.8), gleich für UI und Agent | lesen | keiner | nein | I1 | platzieren |

### 3.7 `entity` – Generische Änderungen an Entitäten

Strang S-KERN, ab I1, 8 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `entity.set` | Felder/Komponentenwerte einer oder mehrerer Entitäten ändern | vorschlagen | Vorschlag | nein | I1 | core |
| `entity.delete` | Entitäten löschen (Abhängige werden im Diff ausgewiesen) | vorschlagen | Vorschlag | nein | I1 | core |
| `entity.move` | Entitäten verschieben (Versatz oder Referenz) | vorschlagen | Vorschlag | nein | I1 | architektur, platzieren |
| `entity.copy` | Entitäten kopieren (mit neuen Kurz-IDs) | vorschlagen | Vorschlag | nein | I2 | architektur |
| `entity.transform` | Entitäten drehen oder spiegeln (Achse/Punkt) | vorschlagen | Vorschlag | nein | I2 | – |
| `entity.set_pinned` | Entitäten fixieren oder Fixierung aufheben (Aufheben: uebernehmen) | vorschlagen | Vorschlag | nein | I2 | – |
| `entity.set_phase` | Bauphase einer Entität setzen (Bestand/Abbruch/Neu) | vorschlagen | Vorschlag | nein | I3 | – |
| `entity.align` | Elemente an Referenz ausrichten: parallel, bündig (`flush`) oder mit Abstand (`offset_from`), z. B. Kanal-OK 50 mm unter UK Rohdecke, Achse 300 mm vor Wand; Parameter `height`/`lateral` nach §6.0 (A26) | vorschlagen | Vorschlag | nein | I1 | platzieren |

### 3.8 `component` – Typisierte Komponenten

Strang S-KERN, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `component.list_types` | Verfügbare Komponenten-Typen mit JSON-Schema | lesen | keiner | nein | I2 | – |
| `component.add` | Komponente an Entität anfügen | vorschlagen | Vorschlag | nein | I2 | – |
| `component.remove` | Komponente von Entität entfernen | vorschlagen | Vorschlag | nein | I2 | – |

### 3.9 `relation` – Typisierte Beziehungen

Strang S-KERN, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `relation.list` | Beziehungen einer Entität (Host, enthält, verbunden, versorgt) | lesen | keiner | nein | I2 | – |
| `relation.create` | Beziehung anlegen | vorschlagen | Vorschlag | nein | I2 | – |
| `relation.delete` | Beziehung entfernen | vorschlagen | Vorschlag | nein | I2 | – |

### 3.10 `proposal` – Vorschläge = ausstehende Changesets (A06)

Strang S-KERN, ab I1, 15 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `proposal.create` | Leeren, benannten Vorschlag öffnen (optional `scope`, `links.bcf_topics`); Folgebefehle mit proposal_id bündeln | vorschlagen | Vorschlag | nein | I1 | core |
| `proposal.list` | Offene und entschiedene Vorschläge (Autor, Status, Umfang) | lesen | keiner | nein | I1 | core |
| `proposal.show` | Vorschlag mit Diff-Zusammenfassung, Freigabe-Einheiten (`units[]`, `group_by`), Prüfresultaten und Bestätigungsgründen | lesen | keiner | nein | I1 | core |
| `proposal.diff` | Detaillierter Diff (Feldebene, Rotstift-Daten) eines Vorschlags | lesen | keiner | nein | I2 | – |
| `proposal.check` | Vorschlag gegen Basis prüfen (Regeln, Kollision, IDS) ohne zu übernehmen; liefert `anomalies[]` mit Risiko | lesen | keiner | ja | I1 | core |
| `proposal.status` | Status eines Vorschlags inkl. `confirmation_id`; Long-Poll bis 30 s (Abkürzung zu `confirmation.status`) | lesen | keiner | nein | I1 | core |
| `proposal.accept` | Vorschlag ganz übernehmen (ein Undo-Schritt) | uebernehmen | Modell | nein | I1 | core |
| `proposal.accept_partial` | Ausgewählte Operationen, Entitäten oder Freigabe-Einheiten übernehmen; der übernommene Teil erhält `split_from` | uebernehmen | Modell | nein | I2 | – |
| `proposal.reject` | Vorschlag verwerfen (mit Begründung); eigene Vorschläge zieht ein Agent mit `proposal.withdraw` zurück | uebernehmen | Vorschlag | nein | I1 | – |
| `proposal.rebase` | Vorschlag auf aktuellen Stand neu abspielen; Konflikte einzeln melden | vorschlagen | Vorschlag | nein | I2 | – |
| `proposal.withdraw` | Eigenen offenen Vorschlag zurückziehen (Zustand `withdrawn`); Rückweg des Agenten in I1 neben `history.undo` für eigene übernommene Changesets (A05) | vorschlagen | Vorschlag | nein | I1 | core |
| `proposal.undo_last` | Letzte Befehlsgruppe aus einem eigenen offenen Vorschlag entfernen (Rückgängig im Arbeitsvorschlag) | vorschlagen | Vorschlag | nein | I2 | – |
| `proposal.acknowledge` | Auffälligkeit eines Vorschlags als gesehen abhaken (Audit); nur Mensch | uebernehmen | Projektdaten | nein | I2 | – |
| `proposal.comment` | Kommentar an einen Vorschlag oder eine Freigabe-Einheit | vorschlagen | Projektdaten | nein | I2 | – |
| `proposal.request_review` | Vorschlag einer Person zur Prüfung vorlegen (über Projektserver, A19) | vorschlagen | Projektdaten | nein | I3 | – |

### 3.11 `variant` – Varianten = Branches mit Drei-Wege-Merge (A06)

Strang S-KERN, ab I2, 9 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `variant.create` | Variante ab aktuellem Stand anlegen | vorschlagen | Vorschlag | nein | I2 | lueftung_planen, submission, admin |
| `variant.list` | Varianten mit Basis, Autor, Abstand zur Hauptlinie | lesen | keiner | nein | I2 | admin |
| `variant.switch` | Arbeitskontext der UI auf eine Variante wechseln (nur UI; Agenten geben `variant` als Parameter) | lesen | keiner | nein | I2 | – |
| `variant.compare` | Zwei Varianten vergleichen (Diff, Kennzahlen, CalcRuns) | lesen | keiner | ja | I2 | lueftung_planen, submission, admin |
| `variant.merge_preview` | Merge-Ergebnis und Konflikte vorab berechnen | lesen | keiner | ja | I2 | lueftung_planen |
| `variant.resolve_conflict` | Merge-Konflikt auf Feldebene auflösen | vorschlagen | Vorschlag | nein | I2 | – |
| `variant.merge` | Variante in Hauptlinie zusammenführen | uebernehmen | Modell | nein | I2 | admin |
| `variant.delete` | Variante löschen (Historie bleibt im Audit) | uebernehmen | Modell | nein | I2 | – |
| `variant.update` | Variante auf den aktuellen Stand der Hauptlinie nachziehen (Drei-Wege-Merge Hauptlinie → Variante) | vorschlagen | Vorschlag | nein | I2 | admin |

### 3.12 `history` – Stände, Undo/Redo (A05)

Strang S-KERN, ab I1, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `history.undo` | Letztes eigenes übernommenes Changeset rückgängig machen (inverses Changeset); Agenten nur eigene mit `changeset`; keine stille Kaskade (A05) | uebernehmen | Modell | nein | I1 | admin |
| `history.redo` | Rückgängig gemachtes Changeset wiederherstellen | uebernehmen | Modell | nein | I2 | – |
| `history.log` | Stände mit Autor, Begründung, Umfang (paginiert) | lesen | keiner | nein | I2 | admin |
| `history.diff` | Diff zwischen zwei Ständen | lesen | keiner | nein | I2 | – |
| `history.revert` | Stand rückgängig machen als neuer Vorschlag | vorschlagen | Vorschlag | nein | I2 | core |
| `history.set_label` | Stand benennen; benannte Stände sind vor Kompaktierung geschützt | vorschlagen | Projektdaten | nein | I2 | admin |

### 3.13 `level` – Geschosse (GE)

Strang S-ARC, ab I1, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `level.create` | Geschoss(e) mit Höhe und Bezug (FBOK/RBOK) anlegen, optional Stapel mit Regelhöhe | vorschlagen | Vorschlag | nein | I1 | architektur |
| `level.list` | Geschosse mit Höhen und Bezügen | lesen | keiner | nein | I1 | architektur |
| `level.update` | Geschosshöhe, Name oder Bezug ändern | vorschlagen | Vorschlag | nein | I2 | – |

### 3.14 `grid` – Achsen

Strang S-ARC, ab I2, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `grid.create` | Achse oder Achsraster (kind: axis, rect, radial) anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `grid.list` | Achsen mit Lage und Beschriftung | lesen | keiner | nein | I2 | – |
| `grid.update` | Achsabstände oder Beschriftung ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `grid.detect_from_reference` | Achsen aus IFC-Referenz oder DXF-Unterlage erkennen | vorschlagen | Vorschlag | nein | I3 | – |

### 3.15 `wall` – Wände

Strang S-ARC, ab I1, 8 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `wall.create` | Wand zwischen zwei Referenzen/Punkten mit Typ und Höhenbezug | vorschlagen | Vorschlag | nein | I1 | architektur |
| `wall.create_polyline` | Wandzug aus Punktfolge anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `wall.create_from_trace` | Wände aus Referenzmodell oder Unterlage nachzeichnen | vorschlagen | Vorschlag | ja | I3 | – |
| `wall.update` | Wandgeometrie, Typ, Höhe oder Bezug ändern | vorschlagen | Vorschlag | nein | I2 | architektur |
| `wall.join` | Wände verbinden (Ecke, T-Stoss) oder Verbindung lösen (mode) | vorschlagen | Vorschlag | nein | I2 | architektur |
| `wall.split` | Wand an Position teilen | vorschlagen | Vorschlag | nein | I2 | – |
| `wall.attach_top` | Wandoberkante an Decke/Dach anschliessen | vorschlagen | Vorschlag | nein | I2 | – |
| `wall.free_segments` | Freie Abschnitte für Öffnungen abfragen | lesen | keiner | nein | I2 | architektur |

### 3.16 `slab` – Decken/Böden

Strang S-ARC, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `slab.create` | Decke/Boden aus Umriss oder Raumgrenzen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `slab.update` | Deckenumriss, Typ oder Höhe ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `slab.set_slope` | Gefälle setzen (Promille oder Prozent) | vorschlagen | Vorschlag | nein | I3 | – |

### 3.17 `ceiling` – Abgehängte Decken (Hohlraum für TGA)

Strang S-ARC, ab I2, 1 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ceiling.create` | Abgehängte Decke mit Höhe in Räumen anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |

### 3.18 `roof` – Dächer

Strang S-ARC, ab I3, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `roof.create` | Dach aus Grundriss (Flach-, Pult-, Satteldach) | vorschlagen | Vorschlag | nein | I3 | architektur |
| `roof.update` | Dachneigung, Typ oder Traufe ändern | vorschlagen | Vorschlag | nein | I3 | – |

### 3.19 `opening` – Türen, Fenster, Aussparungen in Hosts

Strang S-ARC, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `opening.place` | Tür/Fenster/Aussparung in Host (Wand, Decke, Dach) platzieren | vorschlagen | Vorschlag | nein | I2 | architektur |
| `opening.update` | Grösse, Typ, Brüstung oder Anschlag ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `opening.list_in_host` | Öffnungen eines Hosts mit Position | lesen | keiner | nein | I2 | – |

### 3.20 `column` – Stützen

Strang S-ARC, ab I2, 1 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `column.create` | Stütze an Referenz oder an allen Schnittpunkten einer Achsauswahl | vorschlagen | Vorschlag | nein | I2 | architektur |

### 3.21 `beam` – Träger/Unterzüge

Strang S-ARC, ab I2, 1 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `beam.create` | Träger zwischen Referenzen anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |

### 3.22 `space` – Räume SIA 416, Raumbuch

Strang S-ARC, ab I1, 12 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `space.create` | Raum aus Begrenzung oder Punkt anlegen | vorschlagen | Vorschlag | nein | I1 | architektur |
| `space.create_all` | Räume aller geschlossenen Bereiche eines Geschosses anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `space.import_from_reference` | Räume aus IFC-Referenzmodell als eigene Räume übernehmen | vorschlagen | Vorschlag | ja | I2 | lueftung_rechnen |
| `space.import_program` | Raumprogramm/Raumbuch (Excel/CSV) einlesen und zuordnen | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `space.update` | Raumname, Nummer, Höhen, Personen ändern | vorschlagen | Vorschlag | nein | I2 | architektur |
| `space.set_usage` | Nutzung (SIA 2024 / 382/5) und Belegung setzen | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen, hlk |
| `space.suggest_usage` | Nutzung aus Raumname regelbasiert vorschlagen (Liste, kein Schreiben) | lesen | keiner | nein | I2 | lueftung_rechnen |
| `space.compute_areas` | Flächen nach SIA 416 berechnen (HNF, NNF, VF, FF, KF) | lesen | keiner | nein | I2 | architektur |
| `space.graph` | Raumgraph als Text (Nachbarschaft, Türen, Fassaden, Zonen) | lesen | keiner | nein | I2 | lueftung_rechnen, lueftung_planen, architektur |
| `space.vertical_profile` | Höhenprofil je Raum: FBOK, UK Rohdecke, UK Unterzug, UK Abhangdecke, freie Höhe | lesen | keiner | nein | I2 | lueftung_planen, hlk |
| `space.create_separator` | Raumtrennlinie ohne Wand anlegen | vorschlagen | Vorschlag | nein | I2 | – |
| `space.renumber` | Fachliche Raumnummern nach Regel neu vergeben; Kennungen (Kurz-IDs) bleiben | vorschlagen | Vorschlag | nein | I2 | – |

### 3.23 `zone` – Zonen, Brandabschnitte, Nutzungseinheiten

Strang S-ARC, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `zone.create` | Zone anlegen (Brandabschnitt, Wohnung, Lüftungszone) | vorschlagen | Vorschlag | nein | I2 | architektur |
| `zone.assign` | Räume einer Zone zuordnen | vorschlagen | Vorschlag | nein | I2 | – |
| `zone.list` | Zonen mit Räumen und Kennwerten | lesen | keiner | nein | I2 | – |

### 3.24 `stair` – Treppen

Strang S-ARC, ab I3, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `stair.create` | Treppe (gerade, gewendelt, Podest) zwischen Geschossen | vorschlagen | Vorschlag | nein | I3 | architektur |
| `stair.update` | Steigungsverhältnis, Breite, Lauf ändern | vorschlagen | Vorschlag | nein | I3 | – |

### 3.25 `ref_model` – IFC-Referenzmodelle: schreibgeschützte Referenzschicht (A07, A20)

Strang S-IO, ab I1, 11 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ref_model.list` | Verknüpfte Referenzmodelle mit Quelle, Datum, Stand | lesen | keiner | nein | I2 | interop |
| `ref_model.get` | Referenzmodell-Details (Geschosse, Statistik, Pset-Übersicht) | lesen | keiner | nein | I2 | – |
| `ref_model.reload` | Neue Fassung einlesen und Änderungen als Bericht liefern | vorschlagen | Vorschlag | ja | I2 | interop |
| `ref_model.diff` | Unterschiede zwischen zwei Fassungen eines Referenzmodells | lesen | keiner | ja | I2 | lueftung_planen, interop |
| `ref_model.align` | Referenzmodell lagerichtig ausrichten (Versatz, Drehung, Georeferenz) | vorschlagen | Vorschlag | nein | I1 | interop |
| `ref_model.map_levels` | Referenz-Geschosse eigenen Geschossen zuordnen | vorschlagen | Vorschlag | nein | I1 | interop |
| `ref_model.set_visibility` | Sichtbarkeit/Filter des Referenzmodells in Ansichten | vorschlagen | Darstellung | nein | I2 | – |
| `ref_model.adopt` | Referenzobjekte als eigene, bearbeitbare Entitäten übernehmen (neue GlobalId) | vorschlagen | Vorschlag | ja | I2 | interop |
| `ref_model.remove` | Referenzmodell entfernen | vorschlagen | Vorschlag | nein | I2 | – |
| `ref_model.export_results` | Ergebnisse zu Referenzobjekten als Tabelle (XLSX/CSV) und BCF mit Fremd-GlobalId als Schlüssel; nie als IFC (A07, A20) | vorschlagen | Datei | ja | I2 | interop |
| `ref_model.assign_property` | Eigene Zuordnung eines Merkmals (z. B. Feuerwiderstand, Brandabschnitt) zu Referenzentitäten nach Filter (Wandtyp, Geschoss, Pset-Wert) als eigene Entitäten mit `refers_to` vorschlagen (A20, F07) | vorschlagen | Vorschlag | nein | I2 | interop |

### 3.26 `view` – Ansichten, Textsichten

Strang S-ARC, ab I1, 14 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `view.create_plan` | Grundriss oder Deckenspiegel (kind) für Geschoss anlegen | vorschlagen | Vorschlag | nein | I1 | plan |
| `view.create_section` | Schnitt-Ansicht entlang Linie anlegen | vorschlagen | Vorschlag | nein | I2 | plan |
| `view.create_3d` | 3D-Ansicht mit Kamera/Schnittbox anlegen | vorschlagen | Vorschlag | nein | I2 | – |
| `view.list` | Ansichten mit Typ, Massstab, Vorlage | lesen | keiner | nein | I2 | plan |
| `view.describe` | Inhalt einer Ansicht (Kategorien, Filter, Massstab, Ausschnitt) | lesen | keiner | nein | I2 | plan |
| `view.update` | Massstab, Ausschnitt, Detaillierung ändern | vorschlagen | Darstellung | nein | I2 | plan |
| `view.apply_template` | Ansichtsvorlage anwenden | vorschlagen | Darstellung | nein | I2 | plan |
| `view.set_filter` | Ansichtsfilter (CEL) setzen | vorschlagen | Darstellung | nein | I2 | plan |
| `view.set_override` | Darstellung je Kategorie/Filter überschreiben | vorschlagen | Darstellung | nein | I2 | – |
| `view.render_svg` | 2D-Ausschnitt als vereinfachtes SVG mit Kurz-IDs | lesen | keiner | nein | I1 | core |
| `view.render_text` | Grundriss als Polygonliste (Text) mit Kurz-IDs | lesen | keiner | nein | I2 | lueftung_rechnen, lueftung_planen, architektur |
| `view.section_text` | Schnitt entlang Linie als Polygonliste mit Höhenbändern | lesen | keiner | nein | I1 | lueftung_planen, architektur, plan, platzieren |
| `view.screenshot` | PNG der Ansicht mit ID-Legende (nur ergänzend) | lesen | keiner | nein | I2 | – |
| `view.save_template` | Ansichtseinstellungen als Vorlage speichern | vorschlagen | Darstellung | nein | I2 | plan |

### 3.27 `sheet` – Pläne (PL)

Strang S-ARC, ab I1, 10 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `sheet.create` | Plan mit Rahmen und Plankopf anlegen | vorschlagen | Vorschlag | nein | I2 | plan |
| `sheet.create_set` | Plansatz für Geschosse/Anlagen erzeugen | vorschlagen | Vorschlag | ja | I3 | plan |
| `sheet.place_view` | Ansicht auf Plan platzieren | vorschlagen | Vorschlag | nein | I2 | plan |
| `sheet.update` | Plankopf, Format, Massstab ändern | vorschlagen | Vorschlag | nein | I2 | plan |
| `sheet.set_status` | Planstatus setzen: nur «Entwurf» oder «zur Prüfung»; «freigegeben» entsteht nur über `signoff.create` (A21) | uebernehmen | Vorschlag | nein | I3 | plan |
| `sheet.add_revision` | Planstand-Index setzen; Revisionswolken aus `history.diff` seit dem letzten Index erzeugen; veraltete Rechenwerte als Auffälligkeit melden | vorschlagen | Vorschlag | nein | I3 | plan |
| `sheet.list` | Pläne mit Status und Revision | lesen | keiner | nein | I2 | plan |
| `sheet.preview` | Plan als SVG-Vorschau | lesen | keiner | nein | I2 | plan |
| `sheet.compare` | Zwei Planstände vergleichen; Änderungen als Daten für Revisionswolken | lesen | keiner | ja | I3 | plan |
| `sheet.import_title_block` | Plankopf aus DXF/DWG/PDF als Vorlage importieren | vorschlagen | Vorschlag | nein | I3 | – |

### 3.28 `annotation` – Beschriftung, Texte, Symbole

Strang S-ARC, ab I2, 5 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `annotation.tag` | Element beschriften (Etikett mit Vorlage) | vorschlagen | Vorschlag | nein | I2 | plan |
| `annotation.tag_all` | Alle Elemente einer Kategorie in Ansicht beschriften | vorschlagen | Vorschlag | nein | I2 | plan |
| `annotation.place` | Freitext oder Symbol (Nordpfeil, Schnittmarke, Höhenkote) platzieren | vorschlagen | Vorschlag | nein | I2 | – |
| `annotation.arrange` | Überlappende Beschriftungen automatisch anordnen | vorschlagen | Vorschlag | nein | I3 | plan |
| `annotation.check_overlaps` | Überlappungen von Beschriftungen melden | lesen | keiner | nein | I3 | plan |

### 3.29 `dimension` – Bemassung

Strang S-ARC, ab I2, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `dimension.create` | Masslinie zwischen Referenzen anlegen | vorschlagen | Vorschlag | nein | I2 | plan |
| `dimension.create_auto` | Automatische Bemassung (Achsen, Öffnungen, Wände) | vorschlagen | Vorschlag | nein | I3 | plan |

### 3.30 `schedule` – Listen/Tabellen

Strang S-ARC, ab I2, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `schedule.create` | Liste (Raumliste, Klappenliste, Durchlassliste) definieren | vorschlagen | Vorschlag | nein | I2 | plan, submission |
| `schedule.update` | Spalten, Filter, Sortierung ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `schedule.get_rows` | Listeninhalt lesen (paginiert) | lesen | keiner | nein | I2 | plan |
| `schedule.edit_cells` | Werte in Liste ändern (schreibt in Entitäten) | vorschlagen | Vorschlag | nein | I2 | – |
| `schedule.export` | Liste als XLSX/CSV exportieren | vorschlagen | Datei | nein | I2 | plan, submission |
| `schedule.import` | Tabelle aus XLSX/CSV zurücklesen; Änderungen als Vorschlag | vorschlagen | Vorschlag | nein | I2 | – |

### 3.31 `type` – Bauteiltypen

Strang S-ARC, ab I2, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `type.list` | Typen einer Kategorie | lesen | keiner | nein | I2 | architektur |
| `type.get` | Typdefinition mit Parametern und Formeln (CEL) | lesen | keiner | nein | I2 | – |
| `type.create` | Neuen Typ anlegen (Parameter, Schichtaufbau, Starlark-Generator) | vorschlagen | Vorschlag | nein | I2 | architektur |
| `type.update` | Typparameter ändern (wirkt auf alle Exemplare) | vorschlagen | Vorschlag | nein | I2 | – |
| `type.assign` | Typ von Elementen wechseln | vorschlagen | Vorschlag | nein | I2 | architektur |
| `type.purge_unused` | Nicht verwendete Typen entfernen | vorschlagen | Vorschlag | nein | I3 | – |

### 3.32 `library` – Bauteilkatalog: Typen mit Grössenreihen, Herstellern, Artikelnummern (A25)

Strang S-IO, ab I1, 7 Befehle. Katalogtypen nach A25; `catalog` bleibt der Befehlskatalog (1.1).

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `library.search` | Katalogtypen suchen (Kategorie, Hersteller, Produktlinie, Artikelnummer, Kennwerte, Medium, Dimension; A25) | lesen | keiner | nein | I1 | submission, platzieren |
| `library.get` | Katalogtyp lesen: Grössenreihe bzw. Raster (`size_mode`), Winkelreihe (`angle_mode`), Port-Schablone (Medium, Form, Dimension, Verbindungsart, Geschlecht, Einstecktiefe, Flanschüberstand), Biegeradien, Montage-/Wartungsfreiräume, Masse, Artikelnummern, Rechenwerte mit Quelle (A25) | lesen | keiner | nein | I1 | platzieren |
| `library.load` | Katalogtyp (versioniert) aus der Bürobibliothek ins Projekt laden; ein Katalog-Update ändert Bauteile nie still, sondern als Vorschlag (A25) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `library.import_bmecat` | Herstellerkatalog BMEcat importieren | vorschlagen | Vorschlag | ja | I3 | interop |
| `library.publish_type` | Projekttyp in Bürobibliothek veröffentlichen | verwalten | Modell | nein | I3 | admin |
| `library.import` | Bauteilkatalog im Struktura-Katalogformat (JSON/CSV: Typen, Grössenreihen, Port-Schablonen, Hersteller, Artikelnummern, Quelle) in die Bürobibliothek importieren; Herstellerdaten `untrusted` bis zur Bestätigung (A25) | verwalten | Modell | ja | I1 | admin |
| `library.list_sizes` | Grössenreihe eines Katalogtyps lesen (Nennmasse, Aussen-/Innenmasse, Längen, Radien, Artikelnummern), gefiltert nach Bereich oder Anschlussdimension | lesen | keiner | nein | I1 | platzieren |

### 3.33 `classification` – Klassifikation eBKP-H, BKP (F09)

Strang S-IO, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `classification.assign` | Klassifikationscode (eBKP-H, BKP) zuweisen | vorschlagen | Vorschlag | nein | I2 | interop, submission |
| `classification.suggest` | Code regelbasiert vorschlagen (Liste, kein Schreiben) | lesen | keiner | nein | I2 | submission |
| `classification.check` | Fehlende/inkonsistente Codes melden | lesen | keiner | nein | I2 | – |

### 3.34 `system` – Anlage (AN) und Teilsystem (SY), medienneutral

Strang S-LUE, ab I1, 7 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `system.create` | Anlage anlegen (Lüftung, Heizung, Kälte, Sanitär) | vorschlagen | Vorschlag | nein | I1 | lueftung_rechnen, lueftung_planen, hlk |
| `system.create_subsystem` | Teilsystem (ZUL/ABL/AUL/FOL/UML bzw. Vorlauf/Rücklauf) anlegen | vorschlagen | Vorschlag | nein | I1 | lueftung_rechnen, lueftung_planen, hlk |
| `system.list` | Anlagen und Teilsysteme mit Kennwerten | lesen | keiner | nein | I2 | – |
| `system.get` | Anlage mit Teilsystemen, Gerät, Summen, CalcRun-Status | lesen | keiner | nein | I2 | – |
| `system.update` | Name, Medium, Auslegungswerte ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `system.assign_spaces` | Räume einem Teilsystem zuordnen | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen, hlk |
| `system.assign_elements` | Elemente einem Teilsystem zuordnen | vorschlagen | Vorschlag | nein | I2 | – |

### 3.35 `network` – Netzgraph (F01)

Strang S-LUE, ab I1, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `network.describe` | Netz als Text: Baum Gerät → Teilstrecken → Endpunkte mit Volumenströmen | lesen | keiner | nein | I1 | lueftung_rechnen, lueftung_planen, hlk, platzieren |
| `network.trace` | Pfad zwischen zwei Knoten bzw. stromauf/stromab | lesen | keiner | nein | I2 | lueftung_rechnen, lueftung_planen |
| `network.open_ends` | Offene Enden und nicht angeschlossene Endpunkte | lesen | keiner | nein | I1 | lueftung_rechnen, platzieren |
| `network.rebuild_topology` | Netzgraph aus Elementen neu aufbauen | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `network.reconstruct` | Netz aus IFC-Geometrie (Revit/Nova-Export) rekonstruieren | vorschlagen | Vorschlag | ja | I2 | lueftung_planen, interop |
| `network.critical_path` | Ungünstigsten Strang (höchster Druckverlust) bestimmen | lesen | keiner | nein | I2 | lueftung_rechnen |

### 3.36 `node` – Knoten (KN): Verzweigung, Endpunkt, Gerät

Strang S-LUE, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `node.create` | Knoten anlegen (Verzweigung, Endpunkt, Geräteanschluss, Verteilkasten `manifold`) | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `node.update` | Knotenart, Lage oder zugeordnetes Element ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `node.place_manifold` | Verteilkasten (Schalldämpfer-Verteiler mit n Stutzen, Produkt mit Kennlinie je Stutzen) als Knoten platzieren (F13) | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |

### 3.37 `segment` – Teilstrecke (TS): gleiche Luftmenge/Querschnitt

Strang S-LUE, ab I1, 5 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `segment.create` | Teilstrecke zwischen zwei Knoten mit Länge, Querschnitt und ζ-Einbauten | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `segment.update` | Länge, Querschnitt, Rauigkeit, Einbauten ändern | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `segment.split` | Teilstrecke an Position teilen (neuer Knoten) | vorschlagen | Vorschlag | nein | I2 | – |
| `segment.set_size` | Querschnitt festlegen (sperrt automatische Dimensionierung) | vorschlagen | Vorschlag | nein | I2 | – |
| `segment.list` | Teilstrecken mit Volumenstrom, Geschwindigkeit, Δp (aus gültigem CalcRun) | lesen | keiner | nein | I1 | – |

### 3.38 `duct` – Kanal-Elemente (EL) mit Geometrie

Strang S-LUE, ab I1, 7 Befehle. Dämmung ist Parameter `insulation` der Platzierbefehle (F16); die regelbasierte Zuweisung über viele Elemente macht `insulation.apply` (3.85).

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `duct.route` | Kanalstrang automatisch von Quelle zu Zielen führen (Baum); `mode: "cast_in"` führt Einlegerohre in der Rohdecke (`embedded_in`, F13) | vorschlagen | Vorschlag | ja | I2 | lueftung_planen |
| `duct.create` | Kanalstück rund/eckig mit Katalogtyp und Grösse aus der Grössenreihe zwischen zwei Punkten/Anschlüssen anlegen; Höhenbezug `height`, Dämmung `insulation`, Verbinder nach A13; Abstand/Kollision live auf der Montagehülle im `dry_run` (A26, F16; Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `duct.create_polyline` | Kanalzug aus `route` (Punkte, Anschlüsse, Höhen- und Seitenbezug) anlegen; Bögen, Reduktionen, Übergänge, Etagen und Verbinder nach Formstück-Automatik (A23), Grösse aus der Grössenreihe, Dämmung als Parameter (Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `duct.update` | Kanalachse, Höhenbezug, Seitenbezug, Verdrehung (`roll`), Dämmung, Lage oder Typ ändern; verbundene Formstücke und Verbinder werden nachgeführt (§6.0) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `duct.resize` | Querschnitt aus der Grössenreihe ändern; Formstücke (Reduktion/Übergang) werden nach Formstück-Automatik angepasst (A23) | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `duct.offset` | Kanalabschnitt in Höhe/Seite versetzen (mit Etagenbogen) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `duct.place_access_openings` | Revisionsöffnungen nach Hygiene-Regelpaket setzen | vorschlagen | Vorschlag | ja | I3 | – |

### 3.39 `fitting` – Formstücke (Kanal und Rohr)

Strang S-LUE, ab I1, 4 Befehle. Medienneutral für Kanal und Rohr (A23).

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `fitting.insert` | Formstück oder Verbinder aus Katalog gezielt einfügen (Bogen, Etagenstück, T-Stück, Sattel, Hosenstück, Kreuzstück, Reduktion, Übergang, Nippel, Muffe, Endkappe, Revisionsöffnung, Verbindungsart-Adapter, Flexschlauch), Platzierung oder Treiberport (A23, Schema §6.0.7) | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `fitting.auto_insert` | Fehlende Formstücke an Knickpunkten, Abzweigen und Querschnittswechseln nach Formstück-Automatik ergänzen (A23); ohne passendes Katalogteil `E_NO_FITTING` | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `fitting.update` | Formstück-Parameter ändern (Radius/Segmente, Winkel, Länge Übergang, Abzweigart T/Sattel/Hosenstück) innerhalb der Katalogvarianten bzw. der Herstellergrenzen bei `angle_mode`/`size_mode` stetig (A25) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `fitting.select` | Passende Formstück-Typen und -Grössen aus dem Katalog für eine Anschlusssituation (zwei Ports oder Port + Richtung) liefern (Liste, kein Schreiben) | lesen | keiner | nein | I1 | platzieren |

### 3.40 `terminal` – Luftdurchlässe (DL)

Strang S-LUE, ab I2, 2 Befehle. Einzelne Durchlässe setzt `part.place {category: "terminal"}`.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `terminal.place_in_space` | Durchlässe im Raum nach Luftmenge und Raster verteilen | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `terminal.select_product` | Produkt nach Volumenstrom, Wurfweite, Schall auswählen (Liste) | lesen | keiner | nein | I2 | lueftung_planen |

### 3.41 `part` – Armaturen und Bauteile aus dem Katalog (ersetzt `damper`)

Strang S-LUE, ab I1, 2 Befehle. Ein Befehl für alle Bauteile mit Ports aus dem Katalog (A25), medienneutral für Kanal und Rohr: Regel-/Absperrklappe, Brandschutzklappe, Volumenstromregler, Schalldämpfer, Luftdurchlass, Ventil, Messstelle. Die Art ist der Parameter `category` (Namensregel 1.1); fachliche Zusatzbefehle bleiben in ihren Domänen (`fire_damper.place_auto`, `terminal.place_in_space`, `vav.configure`, `silencer.select`). Kurz-ID nach Kategorie (`DL`, `BK`, `VR`, `SD`, sonst `AR`, R11).

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `part.place` | Bauteil aus dem Katalog (`category`, Typ, Grösse) über `placement` in einen Zug einsetzen (`insert_into`: teilt das Element, verbindet Ports, setzt Verbinder) oder an Anschluss, Fangpunkt bzw. Host setzen; Brandschutzklappe mit `install_reference` in der Wandebene; Auslegungswerte in `design`; Abstand/Kollision und Geradstrecken live (A26, Schema §6.0.5) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `part.update` | Typ, Grösse, Lage, Drehung oder Auslegungswerte eines Bauteils ändern; Ports und angrenzende Elemente werden nachgeführt | vorschlagen | Vorschlag | nein | I1 | platzieren |

### 3.42 `fire_damper` – Brandschutzklappen (BK, F07)

Strang S-LUE, ab I2, 2 Befehle. Einzelne Klappen setzt `part.place {category: "fire_damper"}`.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `fire_damper.place_auto` | Klappen an allen Durchdringungen von Brandabschnitten vorschlagen | vorschlagen | Vorschlag | ja | I2 | lueftung_rechnen |
| `fire_damper.list` | Klappenliste: Pflicht/Vorhanden/Fehlt je Durchdringung | lesen | keiner | nein | I2 | lueftung_rechnen |

### 3.43 `silencer` – Schalldämpfer (SD)

Strang S-LUE, ab I3, 1 Befehle. Einsetzen über `part.place {category: "silencer"}`.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `silencer.select` | Schalldämpfer nach Einfügungsdämpfung und Δp auswählen (Liste) | lesen | keiner | nein | I3 | lueftung_planen |

### 3.44 `vav` – Volumenstromregler (VR)

Strang S-LUE, ab I2, 1 Befehle. Einsetzen über `part.place {category: "vav"}`.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `vav.configure` | Vmin/Vmax/Vnenn und Regelart setzen | vorschlagen | Vorschlag | nein | I2 | – |

### 3.45 `ahu` – Lüftungsgerät (GR) und Luftaufbereitung (F05)

Strang S-LUE, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ahu.place` | Lüftungsgerät platzieren und mit Teilsystemen verbinden | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `ahu.import_design` | Herstellerauslegung (PDF/Excel/Datenblatt) als strukturierte Werte übernehmen | vorschlagen | Vorschlag | ja | I2 | lueftung_rechnen |
| `ahu.check` | Gerät gegen Netz prüfen (Pressung, Volumenstrom, SFP-Grenzwert) | lesen | keiner | nein | I2 | lueftung_rechnen |

### 3.46 `airflow` – Luftmengen SIA 382/1, 382/5

Strang S-LUE, ab I1, 5 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `airflow.compute` | Luftmengen je Raum nach Normpaket berechnen (erzeugt CalcRun) | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `airflow.set_override` | Luftmenge eines Raums manuell festlegen (mit Begründung) | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `airflow.balance` | Zu-/Abluft je Zone/Wohnung bilanzieren und Überström vorschlagen | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `airflow.check` | Luftmengen auf Plausibilität und Normgrenzen prüfen | lesen | keiner | nein | I2 | lueftung_rechnen |
| `airflow.list` | Raumluftmengen mit Quelle (Norm/manuell) und CalcRun | lesen | keiner | nein | I2 | – |

### 3.47 `calc` – Berechnungen (CalcRun CR, A10/A11)

Strang S-LUE, ab I1, 8 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `calc.run` | Berechnung starten; Art über `kind` (Untertabelle 3.47a mit Meilenstein je Wert); vor dem Meilenstein `E_ENUM` mit Hinweis | vorschlagen | Vorschlag | ja | I1 | lueftung_rechnen, lueftung_planen, hlk, platzieren |
| `calc.get` | Ergebnisse eines CalcRuns (paginiert, je Teilstrecke/Raum) | lesen | keiner | nein | I1 | lueftung_rechnen, lueftung_planen, hlk |
| `calc.explain` | Rechenweg für ein Element/Ergebnis (Formeln, Werte, Quellen, Normstand) | lesen | keiner | nein | I1 | lueftung_rechnen, hlk, platzieren |
| `calc.status` | Gültig/veraltet je CalcRun inkl. geänderter Eingaben | lesen | keiner | nein | I1 | lueftung_rechnen |
| `calc.list` | CalcRuns eines Projekts/Systems | lesen | keiner | nein | I2 | – |
| `calc.compare` | Zwei CalcRuns vergleichen (Abweichungen) | lesen | keiner | nein | I2 | – |
| `calc.apply` | Ergebnisse (Dimensionen, Einstellwerte) als Vorschlag ins Modell schreiben | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen, hlk |
| `calc.report` | Rechenprotokoll als PDF/XLSX ausgeben | vorschlagen | Datei | nein | I2 | – |

**3.47a Werte von `kind` (normativ; vor dem Meilenstein liefert `calc.run` `E_ENUM` mit `hint: "ab I…"`).** Mindestumfang der Referenzfälle je Art: Z30.

| Wert | Zweck | MS | Strang |
|---|---|---|---|
| `pressure_drop` | Druckverlust im Gesamtdruck je Teilstrecke und Pfad (F02); in I1 auf dem Netzgraph eines platzierten Kanalstrangs mit Volumenströmen aus den Bauteilen (`part.place`) | I1 | S-LUE |
| `sizing` | Dimensionierung nach Geschwindigkeits- bzw. Druckgefällekriterium | I2 | S-LUE |
| `balancing` | Abgleich, Einstellwerte von Klappen/VR/Ventilen | I2 | S-LUE |
| `sfp` | spezifische Ventilatorleistung (Definition im Normpaket: je Ventilator/Gerät, Volumenstrombezug, Filterzustand) | I2 | S-LUE |
| `tender_calc` | Kalkulation der Submission (`tender.calculate`, F12) | I2 | S-LUE |
| `leakage` | Leckluft und Dichtheitsklasse | I3 | S-LUE |
| `acoustics` | Schall (SIA 181, LSV), Lastfälle Tag/Nacht | I3 | S-LUE |
| `air_treatment` | Luftaufbereitung (h,x, WRG, Register; ersetzt `ahu.compute_treatment`, F05) | I3 | S-LUE |
| `heat_load` | Heizlast SIA 384/2 | I3 | S-HLK |
| `pipe_network` | Rohrnetz Heizung (Kreise mit gepaarten Teilstrecken) | I3 | S-HLK |
| `cooling_load` | Kühllast | I4 | S-HLK |
| `drainage` | Sanitär Entwässerung | I4 | S-HLK |
| `water_supply` | Sanitär Wasserversorgung | I4 | S-HLK |

### 3.48 `check` – Prüfer (HW)

Strang S-KERN, ab I1, 7 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `check.run` | Prüfung starten; Art über `checker` (Untertabelle 3.48a); Prüflauf `PF-…` mit Hinweisen `HW-…`, übernommen wie ein CalcRun (Z14) | vorschlagen | Vorschlag | ja | I1 | core |
| `check.list_findings` | Hinweise/Fehler (HW) eines Prüflaufs, paginiert | lesen | keiner | nein | I1 | core |
| `check.explain` | Hinweis erklären (Regel, Werte, Fundstelle, Korrekturvorschläge) | lesen | keiner | nein | I2 | lueftung_rechnen |
| `check.set_finding_status` | Hinweis als akzeptiert/irrelevant markieren (mit Begründung) | vorschlagen | Vorschlag | nein | I2 | – |
| `check.list_rules` | Aktive Regelsätze und Regeln | lesen | keiner | nein | I2 | – |
| `check.create_rule` | Büroregel (CEL) als Entwurf anlegen | vorschlagen | Vorschlag | nein | I3 | admin |
| `check.export_report` | Prüfbericht als PDF/BCF ausgeben | vorschlagen | Datei | nein | I2 | lueftung_rechnen |

**3.48a Werte von `checker` (normativ; vor dem Meilenstein `E_ENUM` mit `hint: "ab I…"`).** Ein Prüflauf hat die Kennung `PF-…`, seine Hinweise `HW-…`.

| Wert | Zweck | MS | Strang |
|---|---|---|---|
| `topology` | Netz- und Modelltopologie, inkl. Zuordnung Element ↔ Teilstrecke (`TS_ELEMENT_ASSIGNMENT`, F11) | I1 | S-KERN |
| `rules` | eingebaute Regelpakete; Büroregeln (CEL, `check.create_rule`) ab I3 | I2 | S-KERN |
| `ids` | IDS-Prüfung mit IfcTester auf abgeschlossenem Teilexport (A14) | I2 | S-IO |
| `clash` | Kollision gegen Referenzschicht und eigene Elemente (exakt nur mit `exact: true`); live im `dry_run` als `W_CLASH` (A26, Z47) | I1 | S-GEO |
| `clearance` | Mindestabstände nach Regelsatz `clearance_rules` (Wand, Decke, Nachbarleitung, Dämmung, Montageraum; F15); live als `W_CLEARANCE` | I1 | S-GEO |
| `fire` | Brandschutzklappen-Prüfung (F07, Prüfhilfe) | I2 | S-LUE |
| `plausibility` | Plausibilität Lüftung; Teile Schall und Heizung ab I3 | I2 | S-LUE |
| `assumptions` | Annahmen und Ersatzwerte offenlegen (Herkunft je Eingabe) | I2 | S-KI |
| `geometry` | asynchrone Geometriefehler als Befunde (A24) | I2 | S-GEO |
| `cast_in` | Einlegerohre: `CASTIN_SPACING`, `CASTIN_SLAB_RATIO`, `CASTIN_MAX_LENGTH`, `CASTIN_STRUCT_ZONE` (F13) | I2 | S-LUE |
| `acoustics_382_5` | vereinfachter Schallprüfer Wohnungslüftung: Eigengeräusch Ventil/Verteilkasten gegen Grenzwert Schlafraum (F13) | I2 | S-LUE |

### 3.49 `penetration` – Durchbrüche (DB)

Strang S-LUE, ab I3, 5 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `penetration.generate` | Durchbrüche aus Kollisionen TGA × Tragwerk/Wand vorschlagen | vorschlagen | Vorschlag | ja | I3 | lueftung_planen |
| `penetration.list` | Durchbrüche mit Status, Grösse, Bauteil | lesen | keiner | nein | I3 | lueftung_planen |
| `penetration.update` | Grösse, Lage, Status eines Durchbruchs ändern | vorschlagen | Vorschlag | nein | I3 | – |
| `penetration.sync` | Durchbrüche nach Modelländerung prüfen; Anpassungen als Vorschlag, nie still | vorschlagen | Vorschlag | ja | I3 | lueftung_planen |
| `penetration.export_list` | Durchbruchliste als XLSX/PDF | vorschlagen | Datei | nein | I3 | – |

### 3.50 `schematic` – Strangschema

Strang S-LUE, ab I2, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `schematic.generate` | Strangschema aus Netzgraph erzeugen | vorschlagen | Vorschlag | ja | I2 | – |
| `schematic.check` | Schema gegen Modell abgleichen | lesen | keiner | nein | I3 | – |

### 3.51 `takeoff` – Ausmass (AM, F06)

Strang S-LUE, ab I2, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `takeoff.run` | Ausmass nach Messregeln erzeugen (Positionen mit Element-Bezug) | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen, submission |
| `takeoff.list` | Ausmasspositionen (paginiert, gruppiert) | lesen | keiner | nein | I2 | submission |
| `takeoff.get_rules` | Aktive Messregeln | lesen | keiner | nein | I2 | submission |
| `takeoff.set_rules` | Messregeln ändern (z. B. Formstück = 1 m) | verwalten | Modell | nein | I2 | admin |
| `takeoff.diff` | Ausmass zwischen zwei Ständen vergleichen | lesen | keiner | nein | I2 | submission |
| `takeoff.export` | Ausmass als XLSX exportieren | vorschlagen | Datei | nein | I2 | submission |

### 3.52 `tender` – Submission: NPK, SIA 451, Offerten, Abgebot

Strang S-LUE, ab I2, 12 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `tender.create` | Leistungsverzeichnis aus Ausmass anlegen | vorschlagen | Vorschlag | nein | I3 | submission |
| `tender.map_npk` | Ausmasspositionen NPK-Positionen zuordnen (Vorschlag) | vorschlagen | Vorschlag | nein | I3 | submission |
| `tender.update_quantities` | Mengen im LV aus aktuellem Ausmass nachführen | vorschlagen | Vorschlag | nein | I3 | submission |
| `tender.import_sia451` | LV einlesen: SIA 451 ab I2, zusätzlich XLSX (`format`), PDF ab I3 | vorschlagen | Vorschlag | nein | I2 | submission |
| `tender.export_sia451` | LV im Format SIA 451 exportieren | vorschlagen | Datei | nein | I2 | submission |
| `tender.draft_supplier_request` | Lieferantenanfrage (Positionen, Mengen) als Entwurf erzeugen | vorschlagen | Datei | nein | I3 | submission |
| `tender.offer.import` | Lieferantenofferte importieren: XLSX ab I2, PDF ab I3 (`untrusted`, Seitenbezug, Bestätigung) | vorschlagen | Vorschlag | nein | I2 | submission |
| `tender.offer.compare` | Offerten vergleichen (Preisspiegel) | lesen | keiner | nein | I2 | submission |
| `tender.set_prices` | Einheitspreise und Faktoren setzen (nur Mensch, Preis 0 unzulässig) | uebernehmen | Modell | nein | I2 | – |
| `tender.calculate` | Kalkulation (Material, Montage, Stundenansatz, Zuschläge) als CalcRun `kind: "tender_calc"` speichern (Dezimalarithmetik) | vorschlagen | Vorschlag | nein | I2 | submission |
| `tender.compute_discount` | Abgebot (Rabatt, Skonto, Pauschalen) berechnen | lesen | keiner | nein | I3 | submission |
| `tender.propose_prices` | Einheitspreise aus Preisspiegel, Offerten und Regelsatz als Vorschlag mit Herkunft je Position; Übernahme nur durch den Menschen (F12, Z14) | vorschlagen | Vorschlag | ja | I2 | submission |

### 3.53 `commissioning` – Inbetriebnahme, Einregulierung (F08)

Strang S-LUE, ab I3, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `commissioning.plan` | Messstellen und Messprogramm aus Netz ableiten | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.measurement.record` | Messwert erfassen, append-only als eigene Entität; Grössen nach `MeasQuantity` (Volumenstrom, Druck, Schall, P_el, Luftzustand, Funktionsprüfung BSK, Hygiene) | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.compare` | Soll/Ist-Vergleich mit Toleranzen | lesen | keiner | nein | I3 | submission |
| `commissioning.leakage.record` | Dichtheitsprüfung erfassen und Klasse bewerten | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.apply_actuals` | Istwerte (Einstellungen) als Vorschlag ins Modell | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.export_protocol` | Protokoll nach EN 12599 als PDF | vorschlagen | Datei | nein | I3 | submission |

### 3.54 `pipe` – Rohre (Heizung, Kälte, Sanitär, Kondensat) mit DN-Reihen und Gefälle (F15)

Strang S-HLK, ab I1, 5 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `pipe.route` | Rohrstrang automatisch führen (Routing-Solver FS2, mit Gefälle und Mindestabständen) | vorschlagen | Vorschlag | ja | I2 | hlk |
| `pipe.create` | Rohrstück mit Katalogtyp, Werkstoff und DN aus der Grössenreihe zwischen zwei Punkten/Anschlüssen anlegen; Höhenbezug, optional Gefälle und Dämmung (A26, F15, F16; Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | hlk, platzieren |
| `pipe.update` | Nennweite, Werkstoff, Lage, Höhenbezug oder Dämmung ändern; Formstücke und Verbinder werden nachgeführt (§6.0) | vorschlagen | Vorschlag | nein | I1 | hlk, platzieren |
| `pipe.create_polyline` | Rohrzug aus `route` anlegen; Bögen (bei `bendable` gebogen statt Formstück), Reduktionen und Verbinder nach Formstück-Automatik, optional Gefälle `slope` und Dämmung (Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | platzieren, hlk |
| `pipe.set_slope` | Gefälle eines Rohrzugs in ‰ oder % mit festem Bezugspunkt und Richtung setzen; Höhen der Folgeelemente werden abgeleitet, Mindestgefälle nach Regelsatz (`W_SLOPE_BELOW_MIN`, F15) | vorschlagen | Vorschlag | nein | I1 | platzieren, hlk |

### 3.55 `heating` – Heizung SIA 384/2

Strang S-HLK, ab I3, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `heating.place_radiator` | Heizkörper im Raum platzieren | vorschlagen | Vorschlag | nein | I3 | hlk |
| `heating.place_floor_loop` | Fussbodenheizkreis im Raum erzeugen | vorschlagen | Vorschlag | nein | I3 | hlk |
| `heating.place_generator` | Wärmeerzeuger platzieren | vorschlagen | Vorschlag | nein | I3 | hlk |
| `heating.select_emitter` | Heizkörper/Kreis nach Heizlast auswählen (Liste) | lesen | keiner | nein | I3 | hlk |

### 3.56 `plumbing` – Sanitär

Strang S-HLK, ab I4, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `plumbing.place_fixture` | Sanitärapparat platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `plumbing.route_drainage` | Abwasserleitung mit Gefälle führen | vorschlagen | Vorschlag | ja | I4 | hlk |

### 3.57 `cooling` – Kälte

Strang S-HLK, ab I4, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `cooling.place_unit` | Kälteerzeuger/Rückkühler platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `cooling.place_emitter` | Kühldecke/Umluftkühler platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `cooling.select_emitter` | Kühlelement nach Kühllast auswählen (Liste) | lesen | keiner | nein | I4 | – |

### 3.58 `electrical` – Elektro-Koordination

Strang S-HLK, ab I4, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `electrical.reserve_space` | Platzreserve/Trasse für Elektro anlegen | vorschlagen | Vorschlag | nein | I4 | hlk |
| `electrical.place_tray` | Kabeltrasse platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `electrical.place_equipment` | Elektro-Element (Verteilung, Anschlusspunkt) platzieren | vorschlagen | Vorschlag | nein | I4 | – |
| `electrical.list_connections` | Elektroanschlüsse der TGA-Geräte (Leistung, Lage) | lesen | keiner | nein | I4 | – |

### 3.59 `ifc` – IFC (IfcOpenShell-Worker, A14)

Strang S-IO, ab I1, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ifc.import` | IFC-Datei als schreibgeschützte Referenzschicht (`mode: "reference"`, A20) oder als eigene Entitäten importieren; Option `unit_scale`, Bericht `report.entries[]` | vorschlagen | Vorschlag | ja | I1 | lueftung_rechnen, interop |
| `ifc.export` | Modell als IFC4 ADD2 TC1 (RV) oder IFC4.3 ADD2 mit Exportprofil exportieren; nie fremde GlobalIds als eigene (A07) | vorschlagen | Datei | ja | I1 | lueftung_rechnen, interop |
| `ifc.inspect` | IFC-Datei lesen ohne Import (Schema, Statistik, Geschosse, Psets) | lesen | keiner | nein | I1 | interop |
| `ifc.validate` | IFC-Datei schema- und regelkonform prüfen | lesen | keiner | ja | I2 | interop |
| `ifc.diff` | Zwei IFC-Dateien vergleichen (GlobalId-basiert) | lesen | keiner | ja | I2 | – |
| `ifc.list_profiles` | Exportprofile (Revit, Archicad, Nova, Koordination) | lesen | keiner | nein | I2 | – |

### 3.60 `ids` – Information Delivery Specification

Strang S-IO, ab I2, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ids.load` | IDS-Datei ins Projekt laden | vorschlagen | Vorschlag | nein | I2 | interop |
| `ids.list` | Geladene IDS mit Spezifikationen | lesen | keiner | nein | I2 | – |
| `ids.create` | IDS aus Projektanforderungen erzeugen | vorschlagen | Vorschlag | nein | I3 | – |
| `ids.audit` | IDS-Datei selbst auf Fehler prüfen | lesen | keiner | nein | I2 | – |

### 3.61 `bcf` – BIM Collaboration Format

Strang S-IO, ab I2, 10 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `bcf.import` | BCF-Datei einlesen (Themen als untrusted) | vorschlagen | Projektdaten | nein | I2 | interop |
| `bcf.export` | Themen als BCF-Datei exportieren | vorschlagen | Datei | nein | I2 | interop |
| `bcf.topic.list` | BCF-Themen auflisten | lesen | keiner | nein | I2 | interop |
| `bcf.topic.get` | BCF-Thema mit Kommentaren und Viewpoints | lesen | keiner | nein | I2 | – |
| `bcf.topic.create` | BCF-Thema anlegen (z. B. aus Prüfhinweis) | vorschlagen | Projektdaten | nein | I2 | lueftung_rechnen, interop |
| `bcf.topic.update` | Status, Zuständigkeit, Frist ändern | vorschlagen | Projektdaten | nein | I2 | – |
| `bcf.comment.add` | Kommentar zu Thema hinzufügen | vorschlagen | Projektdaten | nein | I2 | – |
| `bcf.viewpoint.apply` | Viewpoint in Ansicht anwenden | lesen | keiner | nein | I2 | – |
| `bcf.sync` | Themen mit BCF-API-Server abgleichen | vorschlagen | Netz | ja | I3 | – |
| `bcf.project.get` | BCF-Projekteinstellungen und Status-Abbildung lesen | lesen | keiner | nein | I2 | interop |

### 3.62 `dxf` – DXF

Strang S-IO, ab I2, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `dxf.import` | DXF als Unterlage importieren (Layer-Zuordnung) | vorschlagen | Vorschlag | nein | I2 | interop |
| `dxf.export` | Ansicht/Plan als DXF exportieren | vorschlagen | Datei | nein | I2 | plan, interop |

### 3.63 `dwg` – DWG

Strang S-IO, ab I3, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `dwg.import` | DWG als Unterlage importieren | vorschlagen | Vorschlag | ja | I3 | – |
| `dwg.export` | Ansicht/Plan als DWG exportieren | vorschlagen | Datei | ja | I3 | – |

### 3.64 `pdf` – PDF

Strang S-IO, ab I1, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `pdf.export` | Plan, Plansatz oder Ansicht als PDF ausgeben | vorschlagen | Datei | ja | I1 | plan, interop |
| `pdf.import_underlay` | PDF- oder Rasterbild (PNG/JPG/TIFF) als Unterlage importieren; Raster mit Entzerrung `rectify` (4 Punktpaare) | vorschlagen | Vorschlag | nein | I2 | interop |
| `pdf.vectorize` | PDF-Unterlage in Linien vektorisieren | vorschlagen | Vorschlag | ja | I3 | – |

### 3.65 `vdi3805` – Herstellerdaten VDI 3805

Strang S-IO, ab I3, 1 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `vdi3805.import` | VDI-3805-Produktdaten in die Bibliothek importieren | vorschlagen | Vorschlag | ja | I3 | – |

### 3.66 `gbxml` – gbXML

Strang S-IO, ab I3, 2 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `gbxml.export` | Räume/Hülle als gbXML für Energiesimulation exportieren | vorschlagen | Datei | ja | I3 | – |
| `gbxml.import` | gbXML-Ergebnisse (Lasten je Raum) einlesen | vorschlagen | Vorschlag | nein | I4 | – |

### 3.67 `revit_bridge` – Revit-Brücke (B04)

Strang S-IO, ab I3, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `revit_bridge.status` | Verbindung zum Revit-Plugin und letzter Abgleich | lesen | keiner | nein | I3 | – |
| `revit_bridge.pull` | Änderungen aus Revit als Vorschlag holen | vorschlagen | Netz | ja | I3 | – |
| `revit_bridge.push` | Übernommene Stände an Revit senden | uebernehmen | Netz | ja | I3 | – |

### 3.68 `datasheet` – Digitalisierung von Datenblättern (untrusted)

Strang S-IO, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `datasheet.digitize` | Datenblatt (PDF/Bild) in strukturierte Kennwerte zerlegen | vorschlagen | Vorschlag | ja | I2 | interop |
| `datasheet.get` | Extrahierte Werte mit Seitenbezug und Konfidenz | lesen | keiner | nein | I2 | – |
| `datasheet.confirm` | Geprüfte Werte als Bibliothekstyp übernehmen | uebernehmen | Modell | nein | I2 | – |

### 3.69 `norm` – Normpakete (F03, R9)

Strang S-LUE, ab I1, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `norm.list` | Verfügbare Normpakete mit Version und Lizenzstatus | lesen | keiner | nein | I2 | admin |
| `norm.describe` | Inhalt eines Normpakets (Tabellen, Kennwerte, Quellen) | lesen | keiner | nein | I2 | – |
| `norm.activate` | Normpaket für Projekt aktivieren (CalcRuns werden veraltet) | verwalten | Modell | nein | I1 | admin |
| `norm.export_template` | Erfassungsvorlage mit Tabellennummern ausgeben (R9) | vorschlagen | Datei | nein | I2 | admin |
| `norm.import_values` | Büro-Werte aus Erfassungsvorlage einlesen | verwalten | Modell | nein | I2 | admin |
| `norm.diff` | Zwei Normpaket-Versionen vergleichen | lesen | keiner | nein | I2 | – |

### 3.70 `assistant` – Eingebauter Assistent (K10)

Strang S-KI, ab I2, 8 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `assistant.start` | Assistent-Sitzung mit Modus und Skill starten | vorschlagen | keiner | nein | I2 | – |
| `assistant.send` | Nachricht an Assistenten (Agent-Loop als Job) | vorschlagen | Vorschlag | ja | I2 | – |
| `assistant.status` | Zustand der Assistent-Sitzung (Schritte, offene Vorschläge, Kosten) | lesen | keiner | nein | I2 | – |
| `assistant.list_skills` | Verfügbare Skills mit Beschreibung | lesen | keiner | nein | I2 | – |
| `assistant.get_skill` | Skill-Inhalt (SKILL.md) lesen | lesen | keiner | nein | I2 | – |
| `assistant.set_mode` | Modus Fragen/Vorschlagen/Ausführen setzen (nur Mensch in UI) | verwalten | Modell | nein | I2 | – |
| `assistant.usage` | Verbrauch des Kontingents (Token, CHF) je Zeitraum und Nutzer | lesen | keiner | nein | I3 | – |
| `assistant.set_budget` | Budgetgrenze des Kontingents setzen; nur Mensch | verwalten | Modell | nein | I3 | – |

### 3.71 `permission` – Berechtigungen und Policies (K07)

Strang S-KI, ab I1, 6 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `permission.describe` | Eigene Stufe, Modus, Policy und Bestätigungsregeln | lesen | keiner | nein | I1 | – |
| `permission.list_tokens` | KI-Zugänge (Name, Stufe, Projekte, Ablauf) | verwalten | keiner | nein | I2 | admin |
| `permission.create_token` | KI-Zugang erzeugen (nur Mensch in UI) | verwalten | Modell | nein | I1 | – |
| `permission.revoke_token` | KI-Zugang widerrufen | verwalten | Modell | nein | I2 | – |
| `permission.set_policy` | Policy (Ausführen-Grenzen, Schwellen) setzen; signiert | verwalten | Modell | nein | I2 | – |
| `permission.reset_taint` | Taint einer Sitzung bzw. eines Zugangs zurücksetzen; nur Mensch, mit Audit (K09) | verwalten | Modell | nein | I2 | – |

### 3.72 `audit` – Manipulationserkennbares Audit-Log (K09)

Strang S-KI, ab I1, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `audit.query` | Audit-Einträge filtern (Autor, Befehl, Zeitraum) | lesen | keiner | nein | I2 | admin |
| `audit.verify` | Integrität der Audit-Kette prüfen | lesen | keiner | nein | I1 | admin |
| `audit.export` | Audit-Log exportieren | verwalten | Datei | nein | I2 | admin |

### 3.73 `settings` – Einstellungen

Strang S-UX, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `settings.get` | Einstellungen lesen (Benutzer, Projekt, Büro) | lesen | keiner | nein | I2 | admin |
| `settings.set` | Einstellung ändern (Projekt/Büro: verwalten) | verwalten | Modell | nein | I2 | admin |
| `settings.ai_status` | KI-Anbindung konfiguriert ja/nein (nie Schlüssel) | lesen | keiner | nein | I2 | – |

### 3.74 `server` – Projektserver (A19)

Strang S-SRV, ab I3, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `server.status` | Verbindung, Version, angemeldete Nutzer | lesen | keiner | nein | I3 | server |
| `server.connect` | Mit Projektserver verbinden | vorschlagen | Netz | nein | I3 | server |
| `server.publish_project` | Lokales Projekt auf Server veröffentlichen | verwalten | Netz | ja | I3 | server |

### 3.75 `lock` – Sperren

Strang S-SRV, ab I3, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `lock.acquire` | Elementsperre anfordern (Agenten nur weich) | vorschlagen | Netz | nein | I3 | server |
| `lock.release` | Eigene Sperre freigeben | vorschlagen | Netz | nein | I3 | server |
| `lock.list` | Sperren im Projekt | lesen | keiner | nein | I3 | server |
| `lock.force_release` | Fremde Sperre aufheben | verwalten | Netz | nein | I3 | – |

### 3.76 `sync` – Abgleich Server/Echtzeit

Strang S-SRV, ab I3, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `sync.status` | Abstand lokal/Server, ausstehende Stände | lesen | keiner | nein | I3 | server |
| `sync.pull` | Stände vom Server holen | vorschlagen | Netz | ja | I3 | server |
| `sync.push` | Übernommene Stände an Server senden | uebernehmen | Netz | ja | I3 | server |
| `sync.join_realtime` | Echtzeit-Sitzung (Loro) für Komponenten beitreten | vorschlagen | Netz | nein | I4 | – |

### 3.77 `plugin` – Plugins WASM (A18)

Strang S-KERN, ab I4, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `plugin.list` | Installierte Plugins mit Befehlen und Rechten | lesen | keiner | nein | I4 | admin |
| `plugin.request_install` | Installation bei Mensch beantragen | vorschlagen | keiner | nein | I4 | – |
| `plugin.install` | Signiertes Plugin installieren (nur Mensch) | verwalten | Modell | nein | I4 | – |
| `plugin.set_enabled` | Plugin aktivieren/deaktivieren | verwalten | Modell | nein | I4 | – |

### 3.78 `script` – Starlark für parametrische Typen (A18)

Strang S-KERN, ab I2, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `script.check` | Starlark-Typskript prüfen (Syntax, Determinismus, Grenzen) | lesen | keiner | nein | I2 | architektur |
| `script.preview` | Typskript mit Parametern ausführen und Geometrie als SVG zeigen | lesen | keiner | nein | I2 | – |
| `script.describe_api` | Verfügbare Starlark-Funktionen und Generatoren | lesen | keiner | nein | I2 | – |

### 3.79 `confirmation` – Bestätigungsanfragen für Übernahmen, Exporte und Netzbefehle (K07, Z14)

Strang S-KI, ab I1, 4 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `confirmation.list` | Offene Bestätigungsanfragen `BS-…` (Vorschlag, Export, Netz) mit Gründen; Posteingang der UI | lesen | keiner | nein | I1 | – |
| `confirmation.status` | Status einer Bestätigungsanfrage inkl. Export-Handle (`pending`, `granted`, `denied`, `expired`; Export `running`/`done`/`failed` mit Pfad und `job_id`); Long-Poll ≤ 30 s | lesen | keiner | nein | I1 | core |
| `confirmation.grant` | Anfrage bestätigen, gebunden an `ops_hash` bzw. Hash der Export-Parameter; nur Mensch in der UI oder signierte Policy als Policy-Approver (K07) | uebernehmen | wie Ziel | nein | I1 | – |
| `confirmation.deny` | Anfrage ablehnen mit Kommentar; nur Mensch in der UI oder signierte Policy | uebernehmen | Projektdaten | nein | I1 | – |

### 3.80 `signoff` – Visum/Freigabe durch den verantwortlichen Menschen (A21)

Strang S-KERN, ab I3, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `signoff.create` | Visum setzen auf CalcRun, Ausmass, LV, Plan oder Stand; nur Mensch; veraltet, sobald das Ziel veraltet (A21) | uebernehmen | Projektdaten | nein | I3 | – |
| `signoff.list` | Visa mit Ziel, Person, Datum und Gültigkeit (gültig, veraltet, widerrufen) | lesen | keiner | nein | I3 | plan, admin |
| `signoff.revoke` | Visum mit Begründung widerrufen; nur Mensch | uebernehmen | Projektdaten | nein | I3 | – |

### 3.81 `support` – Support und Diagnose

Strang S-QS, ab I2, 1 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `support.export_diagnostics` | Diagnosepaket (Version, Logs, Leistungsdaten, Audit-Auszug ohne Modellinhalte) als Datei ausgeben | vorschlagen | Datei | ja | I2 | admin |

### 3.82 `license` – Lizenzstatus (B02)

Strang S-SRV, ab I2, 1 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `license.status` | Aktive Module, Nutzer- und Floating-Plätze, Ablauf, letzte Online-Prüfung | lesen | keiner | nein | I2 | admin |

### 3.83 `fabrication` – Werkstatt und Vorfertigung (F14)

Strang S-LUE, ab I4, 3 Befehle.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `fabrication.segment` | Kanalstränge nach Werkstattregeln in Fertigungslängen teilen | vorschlagen | Vorschlag | ja | I4 | submission |
| `fabrication.number` | Teilenummern für die Fertigung vergeben | vorschlagen | Vorschlag | nein | I4 | submission |
| `fabrication.export` | Fertigungsdaten (Teileliste, Abwicklungen) exportieren | vorschlagen | Datei | ja | I4 | submission |

### 3.84 `connector` – Anschlüsse (Ports) und Verbindungen, medienneutral (A13)

Strang S-KERN, ab I1, 4 Befehle. Ersetzt `duct.connect` und `duct.disconnect` (§9.5); gilt für Kanal, Rohr, Formstück, Bauteil und Gerät.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `connector.list` | Ports einer oder mehrerer Entitäten mit Medium, Form, Dimension, Verbindungsart, Richtung, Lage und Status (offen/verbunden mit) | lesen | keiner | nein | I1 | platzieren |
| `connector.check` | Zwei Ports auf Verträglichkeit prüfen (Medium, Form, Dimension, Verbindungsart, Geschlecht, Richtung, Lage); liefert nötige Formstücke und Verbinder aus dem Katalog oder den Grund der Unverträglichkeit (A13) | lesen | keiner | nein | I1 | platzieren |
| `connector.connect` | Zwei Ports bzw. Port und Abzweigstelle verbinden (`connects`, Schema §6.0.6); höchstens L-/Z-Verbindung (≤ 2 Bögen in einer Ebene) oder Flexschlauch, sonst `E_DOES_NOT_FIT` mit `duct_create_polyline`; Verbinder (Nippel, Muffe, Flanschpaar) nach Verbindungsart (A13); Sattel teilt nie; unverträglich → `E_PORT_INCOMPATIBLE`, ohne Katalogteil → `E_NO_FITTING` | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `connector.disconnect` | Verbindung zweier Ports lösen; automatisch gesetzte Formstücke werden auf Wunsch (`remove_fittings`) mit entfernt | vorschlagen | Vorschlag | nein | I1 | platzieren |

### 3.85 `insulation` – Dämmung regelbasiert zuweisen (F16)

Strang S-LUE, ab I2, 1 Befehle. Einzelne Elemente erhalten ihre Dämmung ab I1 über den Parameter `insulation` der Platzierbefehle (§6.0); dieser Befehl ersetzt `duct.set_insulation` (§9.6).

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `insulation.apply` | Dämmung nach Regelsatz `insulation_rules` oder ausdrücklich (Typ, Dicke) auf eine Auswahl, ein Teilsystem oder ein Geschoss setzen, medienneutral für Kanal, Rohr, Formstück und Bauteil; Diff mit Kollisionsfolgen auf der Montagehülle | vorschlagen | Vorschlag | ja | I2 | hlk |

### 3.86 `hanger` – Aufhängungen und Befestigungen (F17)

Strang S-LUE, ab I2, 2 Befehle. In I1 wirken Aufhängungen nur als Freiraum `support_allowance` in der Montagehülle (A25, F17) und als Schätzung im Ausmass.

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `hanger.place_auto` | Aufhängungen (Gewindestange mit Traverse, Rohrschelle, Konsole, Wandhalter) nach Regelsatz `support_rules` (Abstand je Typ, Grösse und Werkstoff, Abstand zu Formstücken und Bauteilen, Befestigungsgrund) entlang ausgewählter Züge als Elemente vorschlagen | vorschlagen | Vorschlag | ja | I2 | hlk |
| `hanger.place` | Einzelne Aufhängung oder Befestigung aus dem Katalog an einer Stelle eines Zugs setzen (Befestigungspunkt an Decke, Unterzug oder Wand der Referenzschicht) | vorschlagen | Vorschlag | nein | I2 | – |

---

## 4 Fehler-Code-Register

Envelope nach K04: `{code, message, field, hint, retryable, suggested_calls[]}`. `message` ist lokalisiert und für Menschen, `code` ist stabil und für Maschinen. Jeder Code hat einen `hint`. Wo ein sinnvoller Folgeaufruf existiert, enthält `suggested_calls` ihn mit vorbefüllter Eingabe (Ziel: ≥ 80 % der Fehler). Neue Codes nur über dieses Register. Warnungen (nicht blockierend) haben eigene Codes `W_…` in `warnings[]`; ihr Register ist §4.1.

| Code | Bedeutung | retryable | typischer `hint` / `suggested_calls` |
|---|---|---|---|
| `E_VALIDATION` | Eingabe verletzt das Schema (Pflichtfeld, Typ, Bereich); `field` als JSON-Pointer | nein | gültiges Beispiel aus `catalog.describe`; `suggested_calls: catalog_describe` |
| `E_UNIT` | Einheit fehlt, ist unbekannt oder passt nicht zur Grösse (`"350 Pa"` für Volumenstrom) | nein | «Erwartet Volumenstrom, z. B. "350 m3/h"» |
| `E_ENUM` | Wert nicht in erlaubter Liste | nein | gültige Werte im `hint` |
| `E_NOT_FOUND` | Referenz nicht auflösbar (Kurz-ID, Name, benanntes Teil) | nein | `did_you_mean` (ähnliche Kurz-IDs/Namen); `model_resolve` |
| `E_AMBIGUOUS_REF` | Referenz passt auf mehrere Entitäten | nein | Kandidatenliste; mit Kurz-ID wiederholen |
| `E_TYPE_NOT_FOUND` | Bauteil-/Produkttyp existiert nicht im Projekt | nein | `type_list` bzw. `library_search` → `library_load` |
| `E_STALE_REVISION` | `base_revision` ist überholt und betroffene Entitäten wurden geändert | ja, nach Neulesen | Zusammenfassung der Änderungen seit Basis; `proposal_rebase` oder `model_get` |
| `E_IDEMPOTENCY_REUSED` | gleicher `idempotency_key` mit anderer Eingabe | nein | neuen Schlüssel verwenden |
| `E_PROPOSAL_CLOSED` | Vorschlag ist bereits übernommen, verworfen oder zurückgezogen (`withdrawn`) | nein | `proposal_show`; neuen Vorschlag öffnen |
| `E_PROPOSAL_CONFLICT` | Vorschlag lässt sich nicht (mehr) auf den Stand anwenden | ja, nach Rebase | `proposal_rebase`; Konflikte je Operation |
| `E_MERGE_CONFLICT` | Drei-Wege-Merge einer Variante hat Feldkonflikte | nein | `variant_merge_preview`, `variant_resolve_conflict` |
| `E_CURSOR_STALE` | Cursor gehört zu einem älteren Stand | ja | Fortsetzung auf neuem Stand per `suggested_calls` |
| `E_PERMISSION` | Stufe des Zugangs reicht nicht | nein | benötigte Stufe; `permission_describe`. Der Agent kann sich nicht selbst hochstufen. |
| `E_UI_ONLY` | Befehl steht nur dem Menschen in der Struktura-UI offen (1.8) | nein | Mensch in der UI bitten; Vorschlag statt direkter Änderung |
| `E_CONFIRMATION_REQUIRED` | Bestätigung in der Struktura-UI bzw. durch Policy nötig (Z14, K07); Envelope trägt `confirmation_id` | ja, nach Bestätigung | `confirmation_status` mit `wait_s`; Gründe in `confirmation_reasons` |
| `E_CONFIRMATION_REJECTED` | Mensch bzw. Policy hat die Bestätigung abgelehnt (`confirmation.deny`) | nein | Kommentar des Menschen im `hint`; Vorschlag überarbeiten |
| `E_UNTRUSTED_CONTEXT` | Export-/Netzbefehl nach Lesen fremder Inhalte in dieser Sitzung (K09, Z14 (e)); Envelope trägt `confirmation_id` | ja, nach Bestätigung | `confirmation_status` mit `wait_s` |
| `E_CONFIRMATION_EXPIRED` | Bestätigungsanfrage nach Z41 abgelaufen oder Parameter seither geändert | nein | Aufruf wiederholen; neue Anfrage entsteht |
| `E_SESSION_EXPIRED` | `session_id` unbekannt oder nach Z40 abgelaufen | nein | `session_open`; ein Taint des Zugangs bleibt bestehen (K09) |
| `E_MODULE_NOT_LICENSED` | Befehl gehört zu einem nicht lizenzierten Modul (B02) | nein | Modulname; keine Umgehung |
| `E_LOCKED` | Entität oder Datei ist durch anderen Nutzer/Prozess gesperrt (A19) | ja, später | Sperrinhaber und seit wann; `lock_list` |
| `E_CALC_STALE` | angeforderte Ergebnisse stammen aus veraltetem CalcRun (A10) | ja, nach Neuberechnung | geänderte Eingaben; `calc_run` mit gleichen Parametern |
| `E_CALC_INPUT_MISSING` | für die Berechnung fehlen Eingaben (Nutzung, Luftmenge, Querschnitt, ζ-Quelle) | nein | Liste der Entitäten und Felder; z. B. `space_set_usage` |
| `E_CALC_NO_CONVERGENCE` | Iteration (λ, Abgleich) konvergiert nicht | nein | betroffene Teilstrecken; Netztopologie prüfen (`network_describe`) |
| `E_OUT_OF_RANGE` | Kennlinie oder Tabellenwert müsste extrapoliert werden (F02, nie still) | nein | gültiger Bereich und Quelle; anderes Produkt/Formstück wählen |
| `E_NORM_VALUE_MISSING` | Normpaket enthält den benötigten Wert nicht (z. B. Büro-Werte nach R9 nicht erfasst) | nein | Tabellennummer; `norm_export_template` |
| `E_TOPOLOGY` | Netz oder Teilsystem ist nicht zusammenhängend, hat Zyklen oder offene Enden, wo keine erlaubt sind | nein | Knoten/Teilstrecken im `hint`; `network_describe` |
| `E_SPACE_NOT_CLOSED` | Raumbegrenzung ist nicht geschlossen | nein | Lage der Lücke; `space_create_separator` |
| `E_GEOMETRY_FAILED` | synchroner Generator, Boolean oder OCCT-Aufruf eines laufenden Befehls ist fehlgeschlagen (asynchrone Fehler: Befund `checker: "geometry"`, A24) | nein | Ursache (degeneriert, Selbstschnitt) und Entität |
| `E_READ_ONLY_REFERENCE` | Schreibversuch auf ein Objekt der Referenzschicht (A20) | nein | eigene Entität mit Beziehung `refers_to` anlegen, z. B. `space_import_from_reference` |
| `E_DEPENDENCY_CYCLE` | Beziehung oder Bindung würde einen Abhängigkeitszyklus erzeugen; Kette im `hint`, Beziehung in `field` | nein | Bindung an anderer Stelle lösen |
| `E_DOES_NOT_FIT` | Element passt nicht in Host oder Raum (Öffnung in Wand, Kanal in Hohlraum) | nein | freier Bereich; `wall_free_segments` bzw. `space_vertical_profile` |
| `E_ROUTE_NO_PATH` | Router findet keinen Weg unter den Randbedingungen | nein | Engstelle mit Lage und Höhenband; Regeln lockern |
| `E_PORT_INCOMPATIBLE` | Anschlüsse passen nicht (Form, Grösse, Medium, Verbindungsart, Richtung) | nein | Übergangsformstück aus dem Katalog vorschlagen (`connector_check`, `fitting_select`, `fitting_insert`) |
| `E_SIZE_NOT_IN_SERIES` | Dimension nicht in der Grössenreihe bzw. nicht im Raster (`size_mode: grid`) des gewählten Katalogtyps (A25) und nicht als Sondermass freigegeben | nein | nächstgelegene Grössen im `hint`; `library_list_sizes`; Sondermass nur mit `size: {"key": …, "custom": true, "reason": …}` (§6.0) |
| `E_NO_FITTING` | Für die Verbindung gibt es kein katalogkonformes Formstück (A23) | nein | Alternativen (anderer Typ, Zwischenstück, andere Grösse) im `hint`; `fitting_select` |
| `E_PRICE_INVALID` | Preis 0 ohne Positionsstatus `inbegriffen`, `nicht_offeriert`, `eventual` oder `regie`, oder fehlender Faktor (F06) | nein | Positionsstatus setzen; Preise schlägt der Agent mit `tender_propose_prices` vor, übernommen werden sie durch den Menschen |
| `E_IMPORT_FAILED` | Datei unlesbar, Schema nicht unterstützt oder Inhalt verletzt Grenzen | nein | Zeile/Objekt; `ifc_inspect` bzw. `ifc_validate` |
| `E_EXPORT_FAILED` | Export nicht möglich (Ziel nicht schreibbar, Profil ungültig) | nein | Ursache und Pfad |
| `E_WORKER_UNAVAILABLE` | Hilfsprozess (IFC-, OCCT-Worker) abgestürzt oder nicht gestartet | ja | wird neu gestartet; Aufruf wiederholen |
| `E_JOB_RUNNING` | `job.result` vor Abschluss | ja | `job_status` mit `wait_s` |
| `E_JOB_FAILED` | Job ist mit Fehler beendet; ursprünglicher Code in `cause` | nein | wie `cause` |
| `E_RESULT_TOO_LARGE` | Ergebnis überschreitet die Grenze auch mit Paginierung (z. B. ohne Filter) | nein | Filter/`fields` setzen; `model_aggregate` |
| `E_RATE_LIMITED` | zu viele Aufrufe; `retry_after_ms` im Envelope | ja | nach Wartezeit wiederholen |
| `E_NETWORK` | Server/Fremdsystem nicht erreichbar (Projektserver, BCF-API, Revit-Brücke) | ja | später wiederholen; `server_status` |
| `E_INTERNAL` | unerwarteter Fehler; `trace_id` im Envelope | ja, einmal | Fehlerbericht mit `trace_id` |

46 Codes. CLI-Exit-Codes: 0 ok, 2 Validierung (`E_VALIDATION`, `E_UNIT`, `E_ENUM`), 3 Fachfehler (u. a. `E_READ_ONLY_REFERENCE`, `E_DEPENDENCY_CYCLE`, `E_SIZE_NOT_IN_SERIES`, `E_NO_FITTING`), 4 Konflikt (`E_STALE_REVISION`, `E_*_CONFLICT`, `E_LOCKED`), 5 Berechtigung (`E_PERMISSION`, `E_UI_ONLY`, `E_MODULE_NOT_LICENSED`), 6 Bestätigung ausstehend oder abgelaufen (`E_CONFIRMATION_*`), 7 Sitzung abgelaufen, 10 intern.

### 4.1 Warnungscodes

Warnungen blockieren nicht und stehen in `warnings[]` als `{code, message, entities[], count, sample[]}`. Agenten und Evals dürfen sich auf die Codes verlassen; neue Codes nur über dieses Register.

| Code | Bedeutung | Quelle |
|---|---|---|
| `W_PORT_FALLBACK` | Port konnte nicht aus dem Generator bestimmt werden, Ersatzlage verwendet | S-GEO |
| `W_PORT_FLOW` | Strömungsrichtung am Port unklar | S-GEO, S-LUE |
| `W_GEOM_MITER_CLIPPED` | Gehrung gekappt | S-GEO |
| `W_GEOM_FALLBACK_MESH` | Mesh-Rückfall statt exakter Geometrie (Z33) | S-GEO |
| `W_ZETA_ESTIMATED` | ζ-Wert geschätzt bzw. ausserhalb der Quelle interpoliert, Quelle im Rechenweg | S-LUE |
| `W_VELOCITY_HIGH` | Geschwindigkeit über Richtwert | S-LUE |
| `W_IFC_OBJECT_SKIPPED` | IFC-Objekt nicht übernommen (Zählung, Stichprobe) | S-IO |
| `W_IFC_GEOMETRY_FALLBACK` | IFC-Geometrie nur vereinfacht übernommen | S-IO |
| `W_IFC_UNIT_SUSPECT` | Einheitenfaktor unplausibel; `unit_scale` prüfen | S-IO |
| `W_IFC_IGNORED_CLASS` | IFC-Klasse ohne Abbildung ignoriert | S-IO |
| `W_IFC_NO_SPACES` | Datei enthält keine Räume | S-IO |
| `W_EXPORT_CALC_STALE` | Export ohne Werte aus veralteten CalcRuns | S-IO |
| `W_PROPOSAL_FRAGMENTED` | Prinzipal hat mehr als drei offene Ein-Befehl-Vorschläge; `proposal_create` verwenden | S-KERN |
| `W_CLASH` | Kollision des neuen/geänderten Elements mit Referenzschicht oder eigenem Element (Gegenstück und Lage; A26) | S-GEO |
| `W_CLEARANCE` | Mindestabstand nach `clearance_rules` unterschritten (Ist/Soll, Gegenstück) | S-GEO |
| `W_SLOPE_BELOW_MIN` | Rohrgefälle unter dem Mindestgefälle des Regelsatzes (F15) | S-HLK |
| `W_SIZE_OFF_SERIES` | Sondermass ausserhalb der Grössenreihe verwendet (A25, Z45) | S-LUE |
| `W_STRAIGHT_RUN` | Geradstrecke vor bzw. nach Volumenstromregler, Messstelle oder Durchlass kürzer als `straight_runs` des Regelsatzes (Ist/Soll, B-8.7.4) | S-LUE |
| `W_FLEX_LENGTH` | Flexschlauch länger als `max_length` des Typs bzw. der Büroregel (A12, A25) | S-LUE |
| `W_DEPRECATED` | Aufgerufener Befehl oder Parameter ist `deprecated`; `replaced_by` nennt den Nachfolger (1.1) | S-KI |
| `W_FITTING_ADJUSTED` | Formstückwinkel nachgeführt: freies Folgeende um höchstens `fitting_angle_snap` gedreht bzw. Winkelspiel `angular_play` der Verbindung genutzt (B-7.3.5, B-7.7) | S-GEO |

21 Warnungscodes.

---


## 5 Tool-Profile

**K02 (Wortlaut identisch mit Register A):** Tool-Profile: Jedes Profil listet seine Befehle vollständig als einzelne MCP-Tools; jedes Fachprofil enthält `core`. Grenze je Profil: 60 Tools inklusive `core` und das Token-Budget Z21; massgebend ist die strengere Grenze. Profile im Zielbild: `core`, `platzieren`, `lueftung_rechnen`, `lueftung_planen`, `hlk`, `architektur`, `plan`, `interop`, `submission`, `admin`, `server`; Inhalte und Grössen stehen nur in C §5. Ein Zugang kann Profile kombinieren, solange beide Grenzen halten. Befehle ausserhalb des Profils erreicht der Agent nur über `catalog.search` und `command.execute` (Ziel-Fallback-Quote Z22). Jeder ausgelieferte Skill nennt seine Zielprofile; CI prüft, dass seine Befehle dort gelistet sind (höchstens zwei begründete Fallbacks je Skill). Feinschnitt per Eval E1. MCP-Toolnamen mit `_` statt `.` (`duct.route` → `duct_route`).

Weitere Regeln:

- `command_execute` ist mit `destructiveHint: true` annotiert; für `lesen`-Zugänge gilt 1.8. Ziel in Evals: Z22.
- Die Tool-Liste ist deterministisch nach Namen sortiert. Befehle, die die Stufe des Zugangs übersteigt, werden nicht gelistet (ein `lesen`-Zugang sieht z. B. `proposal_accept` und `check_run` nicht).
- Befehle «nur Mensch» (1.8) sind in keinem Profil.
- `tools/list` liefert vollständig dereferenzierte, flache Schemas: `WriteCommon`/`ReadCommon` eingebettet, `additionalProperties: false` auf jedem Objekt, keine externen `$ref`, `oneOf` nur mit Diskriminator. Die kanonischen, referenzierenden Schemas bleiben in catalog.json (§6). CI lädt jedes Profil einmal mit `strict: true` gegen die API; eine Ablehnung bricht den Build.
- Alle vier MCP-Annotations werden immer explizit gesetzt. Seiteneffekt «Vorschlag», «Darstellung», «Projektdaten»: `readOnlyHint: false, destructiveHint: false, openWorldHint: false`; «keiner»: `readOnlyHint: true`; «Modell»: `destructiveHint: true`; «Datei», «Netz»: `openWorldHint: true`.
- `description` je Tool ≤ 700 Zeichen mit einem Beispiel.
- Die Zahlen gelten für das Zielbild v1.0. Bis zu einem Meilenstein sind nur die bis dahin stabilen Befehle gelistet (Spalte «bis I1 / I2 / I3»). Der Claude-Lauf des I1-Fadens (R2.2, B-2.5.2) läuft **ohne `command_execute`** in einer Vorbereitung und zwei Abschnitten mit je eigener Sitzung: (0) Vorbereitung (Schritte 0–6: Katalog-Import, Referenz-IFC, Geschosse, Hosts, Anlage/Teilsystem) headless über die CLI (die CLI ist nicht an MCP-Profile gebunden; über MCP bräuchte die Vorbereitung mehr als 60 Tools) bzw. durch den Menschen in der UI; (1) Platzieren bis Druckverlust (Schritte 7–16) mit Profil `platzieren` (bei I1 56 Tools, enthält seit v2.2 `network_rebuild_topology`, `calc_run`, `calc_explain`) – das ist auch der Zugang für Eval EP (Z46); (2) Ändern, Undo, Plan, Export, Audit (Schritte 17–20) mit `lueftung_rechnen` + `interop` + `plan` + `admin` (bei I1 zusammen 46 Tools; `history_undo` und `model_validate` stehen seit v2.2 in `admin`). Bestätigen (`confirmation.grant`/`deny`), Verwerfen (`proposal.reject`) und den Posteingang (`confirmation.list`) bedient der Mensch in der UI; der Agent zieht eigene Vorschläge mit `proposal_withdraw` (I1, `core`) zurück. Alle Profile zusammen hätten bei I1 über 60 Tools. Stufe des Testzugangs `uebernehmen`. Ein CI-Lint prüft die Fadentabelle B-2.5.2 (Schritt → Befehl → Profil) gegen `catalog.json`.

| Profil | Zielgruppe | eigene Tools | gesamt inkl. `core` | davon bis I1 / I2 / I3 |
|---|---|---|---|---|
| `core` | jeder Zugang | 27 | 27 | 23 / 27 / 27 |
| `platzieren` | Kanäle, Rohre, Formstücke, Bauteile exakt platzieren und verbinden: Katalog, Fang, Höhenbezug, Gefälle, Ausrichtung, Anschlüsse, dazu Netz ableiten und Druckverlust des platzierten Strangs (A25, A26) – Mensch und Claude gleichwertig | 33 | 60 | 56 / 60 / 60 |
| `lueftung_rechnen` | Lüftung rechnen und prüfen: Raumbuch, Luftmengen, Netz rechnen, Klappen, Ausmass (WF1, WF4, WF6, WF7) | 33 | 60 | 33 / 60 / 60 |
| `lueftung_planen` | Lüftung modellieren: Netz, Routing, Formstücke, Durchbrüche, Varianten, vertikale Sichten (WF2, WF3, WF5, WF8) | 33 | 60 | 34 / 56 / 60 |
| `hlk` | Heizung, Sanitär, Kälte, Elektro-Koordination, Dämmung und Aufhängungen nach Regel | 27 | 54 | 33 / 44 / 48 |
| `architektur` | Architektur-BIM, Raumbuch | 33 | 60 | 31 / 58 / 60 |
| `plan` | Pläne, Beschriftung, Listen, Visa lesen | 31 | 58 | 26 / 50 / 58 |
| `interop` | IFC, IDS, BCF, DXF/DWG, PDF, Datenblätter, Ergebnisrückgabe | 26 | 53 | 29 / 52 / 53 |
| `submission` | Unternehmer/AVOR: Ausmass, Submission, Inbetriebnahme, Werkstatt | 32 | 59 | 24 / 45 / 56 |
| `admin` | Projekt, Varianten, Undo, Datenkonsistenz, Normpakete, Audit, Lizenz, Diagnose, Katalog-Import | 33 | 60 | 30 / 55 / 59 |
| `server` | Projektserver, Sperren, Abgleich | 9 | 36 | 23 / 27 / 36 |

Alle Profile halten die Grenze von 60 Tools; `platzieren`, `lueftung_rechnen`, `lueftung_planen`, `architektur` und `admin` stehen im Zielbild genau auf 60. Weitere Tools kommen dort nur im Tausch hinzu (Feinschnitt per E1, Token-Budget Z21).

### 5.1 Profil-Inhalte (MCP-Namen)

**`core`** – 27 eigene Tools; Domänen: `session`, `catalog`, `command`, `job`, `model`, `entity`, `proposal`, `history`, `confirmation`, `view`, `check`.

`session_info`, `session_events`, `session_highlight`, `catalog_search`, `catalog_describe`, `command_execute`, `job_status`, `job_result`, `job_cancel`, `model_summary`, `model_query`, `model_get`, `model_resolve`, `entity_set`, `entity_delete`, `proposal_create`, `proposal_list`, `proposal_show`, `proposal_check`, `proposal_status`, `proposal_withdraw`, `proposal_accept`, `history_revert`, `confirmation_status`, `view_render_svg`, `check_run`, `check_list_findings`

**`platzieren`** – 33 eigene Tools + 27 aus `core` = **60 Tools**; Domänen: `model`, `view`, `library`, `duct`, `pipe`, `fitting`, `part`, `connector`, `entity`, `network`, `calc`. Anlage und Teilsystem legt die Vorbereitung an (§5); Geschosse liest der Agent über `model_query`.

`model_measure`, `model_snap_points`, `view_section_text`, `library_search`, `library_get`, `library_list_sizes`, `library_load`, `duct_create`, `duct_create_polyline`, `duct_update`, `duct_resize`, `duct_offset`, `pipe_create`, `pipe_create_polyline`, `pipe_update`, `pipe_set_slope`, `fitting_insert`, `fitting_auto_insert`, `fitting_update`, `fitting_select`, `part_place`, `part_update`, `connector_connect`, `connector_disconnect`, `connector_list`, `connector_check`, `entity_move`, `entity_align`, `network_describe`, `network_open_ends`, `network_rebuild_topology`, `calc_run`, `calc_explain`

**`lueftung_rechnen`** – 33 eigene Tools + 27 aus `core` = **60 Tools**; Domänen: `space`, `session`, `view`, `system`, `network`, `airflow`, `calc`, `ahu`, `fire_damper`, `check`, `bcf`, `takeoff`, `ifc`.

`space_import_from_reference`, `space_import_program`, `space_set_usage`, `space_suggest_usage`, `space_graph`, `session_get_selection`, `view_render_text`, `system_create`, `system_create_subsystem`, `system_assign_spaces`, `network_describe`, `network_trace`, `network_open_ends`, `network_critical_path`, `airflow_compute`, `airflow_set_override`, `airflow_balance`, `airflow_check`, `calc_run`, `calc_get`, `calc_explain`, `calc_apply`, `calc_status`, `ahu_import_design`, `ahu_check`, `fire_damper_place_auto`, `fire_damper_list`, `check_explain`, `check_export_report`, `bcf_topic_create`, `takeoff_run`, `ifc_import`, `ifc_export`

**`lueftung_planen`** – 33 eigene Tools + 27 aus `core` = **60 Tools**; Domänen: `space`, `session`, `view`, `model`, `system`, `network`, `node`, `segment`, `duct`, `fitting`, `terminal`, `silencer`, `ahu`, `penetration`, `variant`, `ref_model`, `calc`.

`space_vertical_profile`, `space_graph`, `session_get_selection`, `view_render_text`, `view_section_text`, `model_measure`, `system_create`, `system_create_subsystem`, `network_describe`, `network_trace`, `network_reconstruct`, `network_rebuild_topology`, `node_create`, `node_place_manifold`, `segment_create`, `segment_update`, `duct_route`, `duct_create`, `duct_resize`, `fitting_insert`, `terminal_place_in_space`, `terminal_select_product`, `silencer_select`, `ahu_place`, `penetration_generate`, `penetration_sync`, `penetration_list`, `variant_create`, `variant_compare`, `variant_merge_preview`, `ref_model_diff`, `calc_run`, `calc_get`

**`hlk`** – 27 eigene Tools + 27 aus `core` = **54 Tools**; Domänen: `space`, `system`, `network`, `calc`, `pipe`, `insulation`, `hanger`, `heating`, `plumbing`, `cooling`, `electrical`.

`space_set_usage`, `space_vertical_profile`, `system_create`, `system_create_subsystem`, `system_assign_spaces`, `network_describe`, `calc_run`, `calc_get`, `calc_explain`, `calc_apply`, `pipe_route`, `pipe_create`, `pipe_update`, `pipe_create_polyline`, `pipe_set_slope`, `heating_place_radiator`, `heating_place_floor_loop`, `heating_place_generator`, `heating_select_emitter`, `plumbing_place_fixture`, `plumbing_route_drainage`, `cooling_place_unit`, `cooling_place_emitter`, `electrical_reserve_space`, `electrical_place_tray`, `insulation_apply`, `hanger_place_auto`

**`architektur`** – 33 eigene Tools + 27 aus `core` = **60 Tools**; Domänen: `session`, `project`, `entity`, `level`, `grid`, `wall`, `slab`, `ceiling`, `roof`, `opening`, `column`, `beam`, `space`, `zone`, `stair`, `view`, `model`, `type`, `script`.

`session_get_selection`, `project_create`, `project_set_georeference`, `entity_move`, `entity_copy`, `level_create`, `level_list`, `grid_create`, `wall_create`, `wall_create_polyline`, `wall_update`, `wall_join`, `wall_free_segments`, `slab_create`, `ceiling_create`, `roof_create`, `opening_place`, `column_create`, `beam_create`, `space_create`, `space_create_all`, `space_update`, `space_compute_areas`, `space_graph`, `zone_create`, `stair_create`, `view_render_text`, `view_section_text`, `model_measure`, `type_list`, `type_create`, `type_assign`, `script_check`

**`plan`** – 31 eigene Tools + 27 aus `core` = **58 Tools**; Domänen: `session`, `view`, `sheet`, `signoff`, `annotation`, `dimension`, `schedule`, `dxf`, `pdf`.

`session_get_selection`, `view_create_plan`, `view_create_section`, `view_list`, `view_describe`, `view_update`, `view_apply_template`, `view_set_filter`, `view_section_text`, `view_save_template`, `sheet_create`, `sheet_create_set`, `sheet_place_view`, `sheet_update`, `sheet_set_status`, `sheet_add_revision`, `sheet_list`, `sheet_preview`, `sheet_compare`, `signoff_list`, `annotation_tag`, `annotation_tag_all`, `annotation_arrange`, `annotation_check_overlaps`, `dimension_create`, `dimension_create_auto`, `schedule_create`, `schedule_get_rows`, `schedule_export`, `dxf_export`, `pdf_export`

**`interop`** – 26 eigene Tools + 27 aus `core` = **53 Tools**; Domänen: `ref_model`, `library`, `classification`, `network`, `ifc`, `ids`, `bcf`, `dxf`, `pdf`, `datasheet`.

`ref_model_list`, `ref_model_reload`, `ref_model_diff`, `ref_model_align`, `ref_model_map_levels`, `ref_model_adopt`, `ref_model_export_results`, `ref_model_assign_property`, `library_import_bmecat`, `classification_assign`, `network_reconstruct`, `ifc_import`, `ifc_export`, `ifc_inspect`, `ifc_validate`, `ids_load`, `bcf_import`, `bcf_export`, `bcf_topic_list`, `bcf_topic_create`, `bcf_project_get`, `dxf_import`, `dxf_export`, `pdf_export`, `pdf_import_underlay`, `datasheet_digitize`

**`submission`** – 32 eigene Tools + 27 aus `core` = **59 Tools**; Domänen: `tender`, `takeoff`, `library`, `classification`, `schedule`, `variant`, `commissioning`, `fabrication`.

`tender_create`, `tender_map_npk`, `tender_update_quantities`, `tender_import_sia451`, `tender_export_sia451`, `tender_draft_supplier_request`, `tender_offer_import`, `tender_offer_compare`, `tender_propose_prices`, `tender_calculate`, `tender_compute_discount`, `takeoff_run`, `takeoff_list`, `takeoff_get_rules`, `takeoff_diff`, `takeoff_export`, `library_search`, `classification_assign`, `classification_suggest`, `schedule_create`, `schedule_export`, `variant_create`, `variant_compare`, `commissioning_plan`, `commissioning_measurement_record`, `commissioning_compare`, `commissioning_leakage_record`, `commissioning_apply_actuals`, `commissioning_export_protocol`, `fabrication_segment`, `fabrication_number`, `fabrication_export`

**`admin`** – 33 eigene Tools + 27 aus `core` = **60 Tools**; Domänen: `session`, `project`, `model`, `variant`, `history`, `library`, `check`, `takeoff`, `norm`, `permission`, `audit`, `settings`, `license`, `support`, `signoff`, `plugin`.

`session_export_script`, `project_create`, `project_open`, `project_update`, `project_compact`, `project_duplicate`, `variant_create`, `variant_list`, `variant_compare`, `variant_merge`, `variant_update`, `history_undo`, `history_log`, `history_set_label`, `model_validate`, `library_publish_type`, `library_import`, `check_create_rule`, `takeoff_set_rules`, `norm_list`, `norm_activate`, `norm_export_template`, `norm_import_values`, `permission_list_tokens`, `audit_query`, `audit_verify`, `audit_export`, `settings_get`, `settings_set`, `license_status`, `support_export_diagnostics`, `signoff_list`, `plugin_list`

**`server`** – 9 eigene Tools + 27 aus `core` = **36 Tools**; Domänen: `server`, `lock`, `sync`.

`server_status`, `server_connect`, `server_publish_project`, `lock_acquire`, `lock_release`, `lock_list`, `sync_status`, `sync_pull`, `sync_push`


---

## 6 Beispiel-Definitionen

§6.0 legt das kanonische Eingabeschema der Platzierbefehle fest (normativ, A27). Die sechs Beispiele §6.1–§6.6 zeigen das Format, das für alle Befehle gilt (A02): Rust-Funktion mit `#[command]`-Makro, Ein- und Ausgabetypen mit `serde` + `schemars` (JSON Schema 2020-12, `additionalProperties: false`), Markdown-Doku `docs/<name>.md` mit Agent-Hinweisen und Beispielen. Die Beispiele aus der Doku sind Golden-Tests gegen das Fixture-Projekt. `WriteCommon`/`ReadCommon` (1.4) und die Hülle (1.5) sind in diesen kanonischen Schemas (catalog.json) nur referenziert; über `tools/list` werden sie dereferenziert und flach ausgeliefert (§5). Die Beispielantworten zeigen den Textteil `content` (Fremdtexte in `⟦…⟧`, K03); `structuredContent` enthält dieselben Werte roh. Die Makro-Felder entsprechen den Tabellenspalten in §3.

### 6.0 Kanonisches Eingabeschema der Platzierbefehle (normativ, A27)

Dieser Abschnitt ist die **einzige Quelle** für die Parameter der Platzierbefehle. B-2.5.3, B-4.9, B-5.11.5, B-7.0.3, B-8.28.1, B-11.5 und die Eval-Aufgaben EP (Z46) verwenden genau diese Feldnamen; ihre Beispiele sind Kontrakttests (B-12.2.1). Abweichende Schreibweisen aus v2.1 (`elevation`, `ref`/`face`/`edge` als Höhenbezug, `start`/`path`/`from`/`along`, `allow_custom_size`, `branch_kind`, `connector.connect {from, to}`) entfallen (§9.6). Die Typen gelten für `duct.create`, `duct.create_polyline`, `duct.update`, `pipe.create`, `pipe.create_polyline`, `pipe.update`, `pipe.set_slope`, `fitting.insert`, `fitting.select`, `part.place`, `part.update`, `connector.check`, `connector.connect`, `entity.align`, `entity.move` und `model.snap_points`. `WriteCommon`/`ReadCommon` (1.4) kommen hinzu.

#### 6.0.1 Gemeinsame Typen

| Typ | Zweck | Form (Kurzfassung) |
|---|---|---|
| `Ref` | Referenz nach 1.3 als String | `"EL-0412.port[b]"`, `"grid:C"`, `"DE-0031.uk"`, `"level:\"3.OG\".ffb"` |
| `PointRef` | ein Punkt (Lage in der Ebene, optional mit Höhe) | String `Ref` auf einen Punkt **oder** genau eine der Formen `{"snap"}`, `{"intersect"}`, `{"along"}`, `{"xyz"}`, `{"base", "offset"}` |
| `ConnectorRef` | Anschluss oder Abzweigstelle | `"<Kurz-ID>.port[<name>]"` oder, nur als Abzweigstelle für Sattel/T, `"<EL>.achse.at[mm=…]"` bzw. `{"along": "<EL>.achse", …}` |
| `HeightSpec` | Höhenbezug (A26 Punkt 2) | `{"edge", "datum", "offset", "envelope"?}` |
| `LateralSpec` | seitlicher Bezug (Abstand zu Wand/Achse) | `{"edge", "datum", "distance"}` |
| `Placement` | Lage eines Einzelteils | `{"point" \| "connector", "height"?, "lateral"?, "host"?, "rotation"?, "roll"?}` |
| `Route` | Polylinie eines Zugs | `{"points": [RoutePoint ≥ 2], "height"?, "lateral"?}` |
| `SizeSpec` | Grösse aus der Reihe des Typs | `"250"`, `"600x300"`, `"DN32"` oder `{"key", "custom"?, "reason"?}` |
| `TypeRef` | Katalogtyp | `"lib:<schlüssel>"` aus `library.search` (B-4.6 `TypeDef.key`), nie Freitext |
| `FittingPolicy` | Formstück-Automatik und Verbinder | `{"mode", "branch", "elbow", "offset", "connectors", "terminal_link", "prefer_types"}` |
| `InsulationSpec` | Dämmung (F16) | `null` \| `"rule"` \| `{"type", "thickness"}` |
| `SlopeSpec` | Gefälle (Rohr) | `{"value", "anchor", "direction"}` |

**Höhenbezug `HeightSpec` – Bezeichnung und Vorzeichen (verbindlich).**

- `edge` = **welche Kante des neuen Elements** gebunden wird: `"top"` (OK), `"bottom"` (UK), `"axis"` (Achse).
- `envelope` = **welche Hülle** diese Kante meint: `"body"` (Standard: Blech- bzw. Rohraussenkante), `"insulation"` (Aussenkante Dämmung, nur wenn `insulation` gesetzt), `"mounting"` (Montagehülle nach F16/F17: Dämmung + Flanschüberstand + Aufhängungsfreiraum `support_allowance`; `bottom`/`mounting` = UK Traverse). Bei `edge: "axis"` wird `envelope` ignoriert.
- `datum` = **Bezugsobjekt**, immer eine horizontale Fläche als `Ref`: `"<Decke>.uk"`, `"<Decke>.uk_min"`, `"<Decke>.ok"`, `"<Unterzug>.uk"`, `"<Abhangdecke>.ok"`, `"<Abhangdecke>.uk"`, `"level:\"3.OG\".ffb"` (FBOK), `"level:\"3.OG\".rb"` (RBOK), ein Port (`"EL-0412.port[b]"`, dann Achse auf Achse) oder `{"z": "+2'650 mm", "crs": "project"}` (nur ausnahmsweise, nicht bindend). Der Name `ref` wird für den Höhenbezug nicht verwendet.
- `offset` = vorzeichenbehafteter Abstand **von `datum` zur gebundenen Kante**, **positiv nach oben** (+z). «OK Kanal 50 mm unter UK Rohdecke» ist `{"edge": "top", "datum": "DE-0031.uk", "offset": "-50 mm"}`; «UK Rohr 2'400 mm über FBOK» ist `{"edge": "bottom", "datum": "level:\"3.OG\".ffb", "offset": "2400 mm"}`.
- Die Antwort nennt den Bezug in Worten und als Kote: `notes: ["OK = UK DE-0031 −50 mm → +2'850 (gebunden)"]`.

**Seitenbezug `LateralSpec`:** `edge` = `"axis"` \| `"side_near"` (dem Bezug zugewandte Seite der Hülle) \| `"side_far"`, `datum` = Fläche oder Linie (`"WD-0118.seite.innen"`, `"grid:C"`), `distance` = Abstand ≥ 0 (Seite ergibt sich aus der Lage der Punkte; bei Mehrdeutigkeit `E_AMBIGUOUS_REF`). Gespeichert als Beziehung `offset_from` bzw. `flush` (A22).

**Punkte `PointRef`:** `{"snap": "snp_…"}` (Kandidat aus `model.snap_points`, wird in die kanonische Referenz übersetzt), `{"intersect": [Ref, Ref]}` (Achs- oder Linienschnitt), `{"along": Ref-Linie, "from": "start" | "end" | PointRef, "distance": Länge}` (Punkt auf Linie, ersetzt v2.1 `{"on", "from", "offset"}`), `{"xyz": [x, y, z], "crs": "project"}` (Rohkoordinate, nicht bindbar), `{"base": PointRef, "offset": {"dx", "dy", "dz"}}`. Im Schema sind die Formen `anyOf` mit disjunktem Pflichtschlüssel; der Pflichtschlüssel gilt als Diskriminator nach §5.

**Zug `Route`:** `points` ist eine Folge von `RoutePoint` = `PointRef` \| `{"connector": ConnectorRef}` \| `{"point": PointRef, "height": HeightSpec}` (Höhenwechsel an diesem Punkt; erzeugt Etagenbögen nach `FittingPolicy.offset`). Erster und letzter Punkt dürfen Anschlüsse sein; dann bestimmen sie Lage und Höhe des Endes. `height` und `lateral` des Zugs gelten für alle Punkte ohne eigene Höhe. Ein Zug ohne `height` ist nur zulässig, wenn alle Punkte eine Höhe tragen (Anschluss, `xyz` oder eigene `height`), sonst `E_VALIDATION` mit `field: "/route/height"`.

**Grösse `SizeSpec`:** Grössenschlüssel ohne «Ø» und ohne Einheit, Schreibweise nach A08 (Parser `stk-units` akzeptiert auch `"Ø 250"`, `"250 mm"`, `"600 x 300"` und meldet die Auslegung in `notes`). Bei `size_mode: grid` des Katalogtyps (A25, Rechteckkanal) ist jedes Mass im Raster innerhalb der Herstellergrenzen ein Reihenmass. `{"key": "…", "custom": true, "reason": "…"}` erlaubt ein Sondermass (`W_SIZE_OFF_SERIES`), ohne `custom` gilt `E_SIZE_NOT_IN_SERIES`.

**Formstücke `FittingPolicy`** (Standard in Klammern): `mode` `"auto"` \| `"none"` (`auto`; `none` liefert bei Bedarf `E_PORT_INCOMPATIBLE` mit `suggested_calls`); `branch` `"auto"` \| `"tee"` \| `"saddle"` \| `"wye"` (`auto` = Regel des Typs, `fitting_rules`); `elbow` `{"radius": "type" | "<r/d>" | Länge, "make": "pressed" | "segmented" | "type"}` (`type`); `offset` `"flattest"` \| `"15°"` \| `"30°"` \| `"45°"` \| `"60°"` \| `"90°"` \| `"offset_piece"` (`flattest` = flachster Winkel, der in die verfügbare Länge passt; sonst `E_DOES_NOT_FIT` mit Längenbedarf); `connectors` `"auto"` \| `"none"` (`auto` = Nippel, Muffe, Flanschpaar oder Übergangsverbinder nach A13 setzen); `terminal_link` `"fittings"` \| `"flex"` (`fittings`; `flex` = Flexschlauch `gen:flex` nach A12 für den letzten Anschluss an ein Bauteil); `prefer_types` Liste `TypeRef` (Produktlinie der angrenzenden Elemente).

**Dämmung `InsulationSpec`** (F16): `null` = ohne; `"rule"` = Dämmtyp und Dicke aus dem Regelsatz `insulation_rules` (Teilsystemart, Medium, Lage); `{"type": TypeRef, "thickness": Länge}` = ausdrücklich (Dicke muss in der Reihe des Dämmtyps liegen). Formstücke und Verbinder, die die Automatik setzt, erben die Dämmung des treibenden Elements.

**Gefälle `SlopeSpec`:** `value` (`"1 %"`, `"10 ‰"`), `anchor` (`"start"` \| `"end"` \| `ConnectorRef`; dort gilt die Höhenbindung), `direction` (`"flow"` = fallend in Fliessrichtung, `"to_end"`, `"to_start"`, `"to_drain_point"`; Standard je Medium aus `slope_rules`, F15).

#### 6.0.2 JSON-Schema der gemeinsamen Typen

```json
{
  "$id": "struktura://schema/place/v1",
  "$defs": {
    "Ref":     {"type": "string", "minLength": 1, "description": "Referenz nach C 1.3"},
    "Length":  {"type": ["string", "number"], "description": "Länge, Zahl = mm (A08)"},
    "PointRef": {"anyOf": [
      {"$ref": "#/$defs/Ref"},
      {"type": "object", "required": ["snap"], "properties": {"snap": {"type": "string", "pattern": "^snp_"}}, "additionalProperties": false},
      {"type": "object", "required": ["intersect"], "properties": {"intersect": {"type": "array", "items": {"$ref": "#/$defs/Ref"}, "minItems": 2, "maxItems": 2}}, "additionalProperties": false},
      {"type": "object", "required": ["along", "distance"], "properties": {"along": {"$ref": "#/$defs/Ref"},
        "from": {"anyOf": [{"enum": ["start", "end"]}, {"$ref": "#/$defs/PointRef"}], "default": "start"},
        "distance": {"$ref": "#/$defs/Length"}}, "additionalProperties": false},
      {"type": "object", "required": ["xyz"], "properties": {"xyz": {"type": "array", "items": {"$ref": "#/$defs/Length"}, "minItems": 3, "maxItems": 3},
        "crs": {"enum": ["project"], "default": "project"}}, "additionalProperties": false},
      {"type": "object", "required": ["base", "offset"], "properties": {"base": {"$ref": "#/$defs/PointRef"},
        "offset": {"type": "object", "properties": {"dx": {"$ref": "#/$defs/Length"}, "dy": {"$ref": "#/$defs/Length"}, "dz": {"$ref": "#/$defs/Length"}}, "additionalProperties": false}},
        "additionalProperties": false}]},
    "ConnectorRef": {"anyOf": [
      {"type": "string", "pattern": "\\.port\\[[^\\]]+\\]$|\\.achse\\.at\\[(mm|t)=[0-9.]+\\]$"},
      {"type": "object", "required": ["along", "distance"], "properties": {"along": {"$ref": "#/$defs/Ref"},
        "from": {"enum": ["start", "end"]}, "distance": {"$ref": "#/$defs/Length"}}, "additionalProperties": false}]},
    "HeightSpec": {"type": "object", "required": ["edge", "datum", "offset"], "additionalProperties": false,
      "properties": {
        "edge": {"enum": ["top", "bottom", "axis"]},
        "envelope": {"enum": ["body", "insulation", "mounting"], "default": "body"},
        "datum": {"anyOf": [{"$ref": "#/$defs/Ref"},
          {"type": "object", "required": ["z"], "properties": {"z": {"$ref": "#/$defs/Length"}, "crs": {"enum": ["project"]}}, "additionalProperties": false}]},
        "offset": {"$ref": "#/$defs/Length", "description": "positiv = nach oben, von datum zur Kante"}}},
    "LateralSpec": {"type": "object", "required": ["datum", "distance"], "additionalProperties": false,
      "properties": {"edge": {"enum": ["axis", "side_near", "side_far"], "default": "side_near"},
        "datum": {"$ref": "#/$defs/Ref"}, "distance": {"$ref": "#/$defs/Length"}}},
    "RoutePoint": {"anyOf": [{"$ref": "#/$defs/PointRef"},
      {"type": "object", "required": ["connector"], "properties": {"connector": {"$ref": "#/$defs/ConnectorRef"}}, "additionalProperties": false},
      {"type": "object", "required": ["point", "height"], "properties": {"point": {"$ref": "#/$defs/PointRef"}, "height": {"$ref": "#/$defs/HeightSpec"}}, "additionalProperties": false}]},
    "Route": {"type": "object", "required": ["points"], "additionalProperties": false,
      "properties": {"points": {"type": "array", "items": {"$ref": "#/$defs/RoutePoint"}, "minItems": 2, "maxItems": 200},
        "height": {"$ref": "#/$defs/HeightSpec"}, "lateral": {"$ref": "#/$defs/LateralSpec"}}},
    "Placement": {"type": "object", "additionalProperties": false,
      "oneOf": [{"required": ["point"]}, {"required": ["connector"]}, {"required": ["insert_into"]}],
      "properties": {"point": {"$ref": "#/$defs/PointRef"}, "connector": {"$ref": "#/$defs/ConnectorRef"},
        "insert_into": {"type": "object", "required": ["element", "at"], "additionalProperties": false,
          "properties": {"element": {"$ref": "#/$defs/Ref"}, "at": {"$ref": "#/$defs/PointRef"},
            "anchor": {"enum": ["center", "port_a", "port_b", "install_reference"], "default": "center"}}},
        "height": {"$ref": "#/$defs/HeightSpec"}, "lateral": {"$ref": "#/$defs/LateralSpec"},
        "host": {"$ref": "#/$defs/Ref"}, "rotation": {"$ref": "#/$defs/Angle"}, "roll": {"$ref": "#/$defs/Angle"}}},
    "Angle":   {"type": ["string", "number"], "description": "Winkel, Zahl = °"},
    "SizeSpec": {"anyOf": [{"type": "string"},
      {"type": "object", "required": ["key"], "additionalProperties": false, "properties": {"key": {"type": "string"},
        "custom": {"type": "boolean", "default": false}, "reason": {"type": "string", "maxLength": 300}}}]},
    "TypeRef": {"type": "string", "pattern": "^lib:"},
    "FittingPolicy": {"type": "object", "additionalProperties": false, "properties": {
      "mode": {"enum": ["auto", "none"], "default": "auto"},
      "branch": {"enum": ["auto", "tee", "saddle", "wye"], "default": "auto"},
      "elbow": {"type": "object", "additionalProperties": false, "properties": {
        "radius": {"type": ["string", "number"], "default": "type"}, "make": {"enum": ["type", "pressed", "segmented"], "default": "type"}}},
      "offset": {"enum": ["flattest", "15°", "30°", "45°", "60°", "90°", "offset_piece"], "default": "flattest"},
      "connectors": {"enum": ["auto", "none"], "default": "auto"},
      "terminal_link": {"enum": ["fittings", "flex"], "default": "fittings"},
      "prefer_types": {"type": "array", "items": {"$ref": "#/$defs/TypeRef"}}}},
    "InsulationSpec": {"anyOf": [{"type": "null"}, {"const": "rule"},
      {"type": "object", "required": ["type", "thickness"], "additionalProperties": false,
        "properties": {"type": {"$ref": "#/$defs/TypeRef"}, "thickness": {"$ref": "#/$defs/Length"}}}]},
    "SlopeSpec": {"type": "object", "required": ["value"], "additionalProperties": false, "properties": {
      "value": {"type": "string", "description": "\"1 %\" oder \"10 ‰\""},
      "anchor": {"anyOf": [{"enum": ["start", "end"]}, {"$ref": "#/$defs/ConnectorRef"}], "default": "start"},
      "direction": {"enum": ["flow", "to_end", "to_start", "to_drain_point"]}}}
  }
}
```

**Gemeinsame Parameter und Entitätsreferenz** (Auftraggeber 14.12.2026: aus C §1.3/§1.4 übernommen, normativ; `schemas/common/write/v1.json`, `schemas/common/read/v1.json`, `schemas/ref/entity.json` müssen gleich sein):

```json
{"$id": "struktura://schema/common/write/v1", "type": "object", "properties": {"session_id": {"type": "string", "pattern": "^ses_"}, "proposal_id": {"type": "string", "pattern": "^VS-[0-9]{4,}$"}, "dry_run": {"type": "boolean", "default": false}, "idempotency_key": {"type": "string", "minLength": 1, "maxLength": 64}, "base_revision": {"type": "integer", "minimum": 0}, "reason": {"type": "string", "maxLength": 500}, "apply": {"type": "boolean", "default": false}, "variant": {"type": "string", "minLength": 1}}}
```

```json
{"$id": "struktura://schema/common/read/v1", "type": "object", "properties": {"session_id": {"type": "string", "pattern": "^ses_"}, "at_revision": {"type": "integer", "minimum": 0}, "fields": {"type": "array", "items": {"type": "string"}}, "format": {"enum": ["concise", "detailed"], "default": "concise"}, "limit": {"type": "integer", "minimum": 1, "maximum": 500, "default": 50}, "cursor": {"type": "string"}}}
```

```json
{"$id": "struktura://schema/ref/entity", "type": "string", "minLength": 1}
```

#### 6.0.3 Gemeinsame Ausgabe der Platzierbefehle

`result` aller platzierenden Befehle enthält: `elements[]` (Kurz-IDs neuer bzw. geänderter Kanal-/Rohrelemente), `fittings[]` (`{id, kind, rule, type, size, article, angle?, radius?, auto: true|false}`, `rule` als Satz, z. B. «Richtungswechsel 90° → Bogen R = 1,0·d»), `connectors[]` (automatisch gesetzte Verbinder `{id, kind: "nipple" | "coupling" | "flange_pair" | "adapter" | "flex", article}`, `flex` = Flexschlauch nach `terminal_link` mit `length` und `bend_radius_min` bzw. Verbindungen ohne Element `{kind: "weld" | "press" | "push", count}`), `ports_open[]`, `heights[]` (`{element, edge, envelope, z, binding}` in mm ab Projektnull und als Satz), `lengths[]` (`{element, axis, cut, joints_estimated}`: Achslänge zwischen Bezugsebenen, Zuschnittlänge mit Einstecktiefen, geschätzte Stösse nach Lieferlänge, A13), `warnings[]` (C §4.1, darunter `W_CLASH`, `W_CLEARANCE` mit `envelope` und Gegenstück) und `notes[]`. Ist `dry_run: true`, ist die Ausgabe gleich, nur ohne gespeicherten Vorschlag.

#### 6.0.4 `duct.create_polyline` und `pipe.create_polyline`

**Eingabeschema** (Rohr: gleiches Schema mit `slope`; `duct.create` und `pipe.create` verwenden dasselbe Schema mit genau zwei Punkten):

```json
{
  "$id": "struktura://command/duct.create_polyline/v1/input",
  "type": "object",
  "required": ["type", "size", "system", "route"],
  "properties": {
    "type":       {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
    "size":       {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
    "system":     {"$ref": "struktura://schema/ref/entity", "description": "Teilsystem, z. B. 'system:ZUL-1' oder 'SY-0002'"},
    "route":      {"$ref": "struktura://schema/place/v1#/$defs/Route"},
    "roll":       {"$ref": "struktura://schema/place/v1#/$defs/Angle", "description": "nur eckig/flachoval: Drehung um die Achse; 0 = Breite waagrecht (B-4.1 Run.roll)"},
    "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec", "default": null},
    "fittings":   {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"},
    "slope":      {"$ref": "struktura://schema/place/v1#/$defs/SlopeSpec", "description": "nur pipe.*"}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

**Beispiel (Leitbeispiel, Z46):** «ZUL Ø 250 von Schacht S2 entlang Achse C, OK Kanal 50 mm unter UK Rohdecke, Achse 300 mm vor der Korridorwand». Höhen im Fixture (ab FBOK 3.OG): UK Rohdecke DE-0031 +2'900, UK Unterzug TR-0007 +2'700 (Unterzug 200 mm tiefer als die Decke). `clearance_rules`: Leitung–Decke/Unterzug 30 mm (Platzhalter, prüfen).

```json
→ duct_create_polyline {
    "type": "lib:norm.sn_en_1506.wickelfalz_verzinkt", "size": "250", "system": "system:ZUL-1",
    "route": {
      "points": [{"connector": "EL-0201.port[b]"},
                 {"intersect": ["grid:C", "grid:2"]},
                 {"intersect": ["grid:C", "grid:6"]}],
      "height":  {"edge": "top", "datum": "DE-0031.uk", "offset": "-50 mm"},
      "lateral": {"edge": "axis", "datum": "WD-0118.seite.innen", "distance": "300 mm"}},
    "insulation": null,
    "fittings": {"mode": "auto", "connectors": "auto"},
    "proposal_id": "VS-0102", "dry_run": true}
← {"ok": true, "dry_run": true, "proposal": {"id": "VS-0102", "status": "pending"},
   "result": {
     "elements": ["EL-0450", "EL-0451", "EL-0452"],
     "fittings": [{"id": "EL-0453", "kind": "bend", "angle": "90°", "radius": {"value": 250, "unit": "mm"},
                   "rule": "Richtungswechsel 90° → Bogen R = 1,0·d (Typregel)", "type": "lib:norm.sn_en_1506.bogen_90",
                   "size": "250", "article": null, "auto": true}],
     "connectors": [{"id": "EL-0454", "kind": "nipple", "between": ["EL-0451", "EL-0452"], "article": null}],
     "ports_open": ["EL-0452.port[b]"],
     "heights": [{"element": "EL-0450", "edge": "top", "envelope": "body", "z": {"value": 2850, "unit": "mm"},
                  "binding": "OK = UK DE-0031 −50 mm"}],
     "lengths": [{"element": "EL-0451", "axis": {"value": 5960, "unit": "mm"}, "cut": {"value": 6020, "unit": "mm"},
                  "joints_estimated": 1}]},
   "diff": {"created": 5, "modified": 0, "deleted": 0,
            "summary": "+3 Kanäle Ø 250, +1 Bogen 90°, +1 Nippel (ZUL-1, 3.OG)"},
   "warnings": [{"code": "W_CLASH", "entities": ["EL-0451", "TR-0007"], "envelope": "body",
                 "message": "Kanal (OK +2'850, UK +2'600) überdeckt Unterzug TR-0007 (Referenz, UK +2'700) um 150 mm"}],
   "notes": ["OK = UK DE-0031 −50 mm → +2'850 (gebunden)", "Achse 300 mm vor WD-0118.seite.innen (gebunden)"],
   "next": ["duct_offset", "connector_connect", "part_place"]}
```

Der Abstand zur Rohdecke (50 mm) erfüllt den Sollabstand 30 mm; deshalb keine `W_CLEARANCE` zur Decke. Die Kollision mit dem Unterzug löst `duct.offset` (Etagenbogen nach `fittings.offset`) oder ein tieferer Höhenbezug. Mit `"insulation": "rule"` (z. B. 30 mm bei Kühlung) und `"envelope": "insulation"` läge die OK Dämmung auf +2'850, die OK Blech auf +2'820; Kollision und Abstand rechnen in jedem Fall auf der Montagehülle (F16).

**Rohr mit Gefälle:**

```json
→ pipe_create_polyline {
    "type": "lib:norm.pp_abwasser_en1451", "size": "DN50", "system": "system:KON-1",
    "route": {"points": [{"connector": "AR-0031.port[kondensat]"},
                         {"along": "grid:2", "from": {"intersect": ["grid:2", "grid:C"]}, "distance": "300 mm"},
                         {"connector": "EL-0601.port[a]"}],
              "height": {"edge": "bottom", "datum": "AD-0007.ok", "offset": "100 mm"}},
    "slope": {"value": "1 %", "anchor": "start", "direction": "flow"},
    "insulation": "rule", "dry_run": true}
```

#### 6.0.5 `part.place`

```json
{
  "$id": "struktura://command/part.place/v1/input",
  "type": "object",
  "required": ["category", "type", "size", "placement"],
  "properties": {
    "category":  {"enum": ["terminal", "damper", "fire_damper", "vav", "silencer", "valve", "measuring_point", "other"]},
    "type":      {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
    "size":      {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
    "system":    {"$ref": "struktura://schema/ref/entity"},
    "placement": {"$ref": "struktura://schema/place/v1#/$defs/Placement"},
    "design":    {"type": "object", "description": "Auslegungswerte, z. B. {\"flow\": \"125 m3/h\"} (Normvolumenstrom, F10)",
                  "additionalProperties": {"type": ["string", "number"]}},
    "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec"},
    "fittings":  {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

`placement.insert_into` teilt den Zug an der Stelle (kürzt beide Teile um die Baulänge, verbindet die Ports, setzt Verbinder nach A13); `placement.point` mit `host` setzt frei bzw. in einen Host (Abhangdecke, Wand). Brandschutzklappen mit Host-Wand liegen mit `install_reference` (A25) bündig auf der Wandebene des Einbaufalls. Ein Volumenstromregler meldet zu kurze Geradstrecken als `W_STRAIGHT_RUN`.

```json
→ part_place {"category": "terminal", "type": "lib:hersteller_a.dq_r.400_160", "size": "400/160", "system": "system:ZUL-1",
    "placement": {"point": {"intersect": ["AD-0007.raster.x[4]", "AD-0007.raster.y[2]"]}, "host": "AD-0007",
                  "height": {"edge": "bottom", "datum": "AD-0007.uk", "offset": "0 mm"}},
    "design": {"flow": "125 m3/h"}, "proposal_id": "VS-0102", "dry_run": true}
→ part_place {"category": "damper", "type": "lib:hersteller_a.rk_r", "size": "160", "system": "system:ZUL-1",
    "placement": {"insert_into": {"element": "EL-0461", "at": {"along": "EL-0461.achse", "from": "start", "distance": "500 mm"}}},
    "proposal_id": "VS-0102"}
```

#### 6.0.6 `connector.connect`

```json
{
  "$id": "struktura://command/connector.connect/v1/input",
  "type": "object",
  "required": ["a", "b"],
  "properties": {
    "a":        {"$ref": "struktura://schema/place/v1#/$defs/ConnectorRef", "description": "Treiberseite (bleibt liegen)"},
    "b":        {"$ref": "struktura://schema/place/v1#/$defs/ConnectorRef", "description": "Folgerseite"},
    "fittings": {"$ref": "struktura://schema/place/v1#/$defs/FittingPolicy"},
    "fitting":  {"type": "object", "description": "ausdrücklich gewähltes Formstück aus fitting.select",
                 "properties": {"type": {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
                                "size": {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"}},
                 "additionalProperties": false}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

Regeln: `connector.connect` verbindet nur Ports, die schon existieren, oder eine Abzweigstelle `achse.at[…]` (dann Sattel oder T nach `fittings.branch`; ein **Sattel teilt den Kanal nicht**, ein T-Stück oder Hosenstück teilt ihn, A23). Zwischen `a` und `b` erzeugt er höchstens eine **L- oder Z-Verbindung**: höchstens zwei Bögen in einer Ebene plus Reduktion/Übergang und Verbinder, oder einen Flexschlauch (`terminal_link: "flex"`, Länge ≤ `max_length` des Typs, Radius ≥ Mindestbiegeradius). Für alle anderen Fälle liefert er `E_DOES_NOT_FIT` mit `suggested_calls: duct_create_polyline` (bzw. `pipe_create_polyline`) und den Fangpunkten des Pfads. Neue Leitungen «zu einem Raum» legt `connector.connect` nie an; Ziel ist immer ein Port oder eine Abzweigstelle.

```json
→ connector_connect {"a": "EL-0450.achse.at[mm=2400]", "b": "DL-0388.port[a]",
    "fittings": {"branch": "saddle", "terminal_link": "flex"}, "proposal_id": "VS-0102", "dry_run": true}
← {"ok": true, "dry_run": true,
   "result": {"fittings": [{"id": "EL-0460", "kind": "saddle", "rule": "Abzweig Ø 160 auf Ø 250, Flächenverhältnis 0,41 → Sattel (Typregel); Hauptkanal nicht geteilt",
                            "type": "lib:norm.sn_en_1506.sattel_90", "size": "250/160", "auto": true},
                           {"id": "EL-0462", "kind": "bend", "angle": "90°", "rule": "Richtungswechsel 90° → Bogen R = 1,0·d (Typregel)",
                            "type": "lib:norm.sn_en_1506.bogen_90", "size": "160", "auto": true}],
              "elements": ["EL-0461"],
              "connectors": [{"id": "EL-0463", "kind": "flex", "length": {"value": 800, "unit": "mm"},
                              "bend_radius_min": {"value": 160, "unit": "mm"}}],
              "ports_open": []},
   "diff": {"created": 4, "modified": 1, "summary": "+1 Sattel auf EL-0450 (neuer Port EL-0450.port[abzweig_1]), +1 Kanal Ø 160, +1 Bogen 90°, +1 Flexschlauch 0,8 m"},
   "warnings": []}
```

#### 6.0.7 `fitting.insert`

```json
{
  "$id": "struktura://command/fitting.insert/v1/input",
  "type": "object",
  "required": ["kind", "type", "size", "placement"],
  "properties": {
    "kind":      {"enum": ["bend", "offset", "offset_piece", "tee", "saddle", "wye", "cross", "reduction", "transition",
                           "nipple", "coupling", "end_cap", "access_door", "joint_adapter", "flex"]},
    "type":      {"$ref": "struktura://schema/place/v1#/$defs/TypeRef"},
    "size":      {"$ref": "struktura://schema/place/v1#/$defs/SizeSpec"},
    "params":    {"type": "object", "description": "innerhalb der Katalogvarianten: angle, radius, segments, length, eccentric_side; bei angle_mode continuous jeder Winkel im Herstellerbereich",
                  "additionalProperties": {"type": ["string", "number", "boolean"]}},
    "placement": {"$ref": "struktura://schema/place/v1#/$defs/Placement",
                  "description": "connector = Treiberport (DrivenBy, A23); point = freie Platzierung mit Ausrichtung"},
    "orientation": {"type": "object", "additionalProperties": false,
                    "properties": {"outlet_towards": {"$ref": "struktura://schema/place/v1#/$defs/PointRef"},
                                   "rotation": {"$ref": "struktura://schema/place/v1#/$defs/Angle"}}},
    "insulation": {"$ref": "struktura://schema/place/v1#/$defs/InsulationSpec"}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

```json
→ fitting_insert {"kind": "bend", "type": "lib:norm.sn_en_1505.bogen_eckig", "size": "600x300",
    "params": {"angle": "37°", "radius": "300 mm"},
    "placement": {"connector": "EL-0712.port[b]"}, "orientation": {"outlet_towards": "grid:5"},
    "proposal_id": "VS-0140", "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"fittings": [{"id": "EL-0713", "kind": "bend", "angle": "37°",
     "rule": "Rechteckbogen parametrisch (angle_mode continuous 5°–90°, Herstellergrenze)", "auto": false}]}}
```

Ein gepresster Rundbogen (`angle_mode: series`, 15/30/45/60/90°) liefert für 37° `E_NO_FITTING` mit den Alternativen «segmentierter Bogen 37°» (falls der Typ `continuous` erlaubt), «Bogen 30°/45°» und «Winkel auf 45° fangen».

#### 6.0.8 `model.snap_points` (Ausgabe für alle Platzierbefehle)

Eingabe: `{"near": PointRef, "radius"?: Länge, "along"?: Ref-Linie, "kinds"?: [...], "level"?: Ref}`. Ausgabe: `candidates[{snap_id, kind, ref, xyz, z?, source, bindable, score}]`. `snap_id` (`snp_…`) gilt bis zum nächsten Stand; als Eingabe wird stets die kanonische `ref` gespeichert. `kind` aus: `port`, `grid_intersection`, `grid`, `wall_face`, `wall_axis`, `wall_end`, `slab_bottom`, `slab_bottom_min`, `slab_top`, `beam_bottom`, `ceiling_top`, `ceiling_bottom`, `ceiling_grid`, `opening`, `element_axis`, `element_side`, `construction`, `mesh_vertex`, `underlay`.


### 6.1 `space.set_usage`

```rust
/// Setzt Nutzung (SIA 2024 bzw. SIA 382/5) und Belegung eines oder mehrerer Räume.
#[command(
    name      = "space.set_usage",
    version   = 1,
    title     = "Raumnutzung setzen",
    strand    = Strand::Arc,
    level     = Level::Vorschlagen,
    effect    = Effect::Proposal,
    job       = false,
    milestone = "I2",
    profiles  = ["lueftung_rechnen", "hlk"],
    errors    = ["E_NOT_FOUND", "E_ENUM", "E_VALIDATION", "E_STALE_REVISION"],
    related   = ["space.suggest_usage", "airflow.compute"],
    untrusted_fields = ["/result/spaces/*/name"],
    docs      = "docs/space.set_usage.md",
)]
pub fn space_set_usage(ctx: &mut CommandCtx, input: SpaceSetUsageInput)
    -> CmdResult<SpaceSetUsageOutput>
{
    let spaces = ctx.resolve_many::<Space>(&input.spaces)?;
    let usage  = ctx.norms().usage(&input.usage)?;          // E_ENUM mit gültigen Werten
    let ops    = spaces.iter().map(|s| s.set_usage(&usage, input.occupancy.as_ref())).collect();
    ctx.propose(ops, &input.common)                          // dry_run, apply, Idempotenz
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpaceSetUsageInput {
    /// Räume als Kurz-ID (RM-0042), UUID oder Auswahl. 1–500.
    pub spaces: Vec<SpaceRef>,
    /// Nutzungscode aus dem aktiven Normpaket, z. B. "SIA2024:Büro-Einzel" oder "SIA382/5:Wohnen".
    pub usage: String,
    /// Optional: Personen oder Personenfläche; überschreibt den Normwert.
    pub occupancy: Option<Occupancy>,
    #[serde(flatten)]
    pub common: WriteCommon,
}
```

**Eingabeschema**

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "struktura://command/space.set_usage/v1/input",
  "type": "object",
  "required": ["spaces", "usage"],
  "properties": {
    "spaces": {"type": "array", "minItems": 1, "maxItems": 500,
               "items": {"$ref": "struktura://schema/ref/space"}},
    "usage": {"type": "string", "description": "Nutzungscode des aktiven Normpakets"},
    "occupancy": {"type": "object", "additionalProperties": false,
      "properties": {"persons": {"type": "integer", "minimum": 0},
                     "area_per_person": {"$ref": "struktura://schema/quantity/area"}}}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

**Ausgabeschema** (`result`-Teil der Hülle)

```json
{
  "$id": "struktura://command/space.set_usage/v1/output",
  "type": "object",
  "properties": {
    "spaces": {"type": "array", "items": {"type": "object", "properties": {
      "id": {"type": "string", "pattern": "^RM-[0-9]{4,}$"},
      "name": {"type": "string"},
      "usage_before": {"type": ["string", "null"]},
      "usage_after": {"type": "string"},
      "persons": {"type": "integer"}}}}
  }
}
```

**Beispielaufruf (MCP)**

```json
→ space_set_usage {"spaces": ["RM-0042", "RM-0043"], "usage": "SIA2024:Sitzung",
                   "occupancy": {"persons": 12}, "reason": "Raumbuch Rev. C"}
← {"ok": true, "proposal": {"id": "VS-0031", "status": "pending"},
   "result": {"spaces": [
     {"id": "RM-0042", "name": "⟦3.05 Sitzung⟧", "usage_before": "SIA2024:Büro-Gruppe",
      "usage_after": "SIA2024:Sitzung", "persons": 12}, {"id": "RM-0043", "...": "..."}]},
   "diff": {"modified": 2, "summary": "2 Räume: Nutzung → Sitzung"},
   "calc_stale": ["CR-0017"], "next": ["airflow_compute"],
   "untrusted": [{"path": "/result/spaces/0/name", "source": "ifc:arch_v7.ifc"}]}
```

### 6.2 `airflow.compute`

```rust
/// Berechnet die Aussenluft-/Zu-/Abluftmengen je Raum nach dem aktiven Normpaket und speichert einen CalcRun.
#[command(
    name      = "airflow.compute",
    version   = 1,
    title     = "Luftmengen berechnen",
    strand    = Strand::Lue,
    level     = Level::Vorschlagen,
    effect    = Effect::Proposal,          // CalcRun-Vorschlag, wird ohne Bestätigung übernommen (1.8)
    job       = false,
    milestone = "I2",
    profiles  = ["lueftung_rechnen"],
    errors    = ["E_NOT_FOUND", "E_CALC_INPUT_MISSING", "E_NORM_VALUE_MISSING", "E_MODULE_NOT_LICENSED"],
    related   = ["space.set_usage", "airflow.set_override", "airflow.balance", "calc.explain"],
    docs      = "docs/airflow.compute.md",
)]
pub fn airflow_compute(ctx: &mut CommandCtx, input: AirflowComputeInput)
    -> CmdResult<AirflowComputeOutput>
{
    let scope = ctx.resolve_scope(&input.scope)?;            // Geschoss, Zone, Teilsystem, Räume
    let run   = ventcalc::airflow(ctx.snapshot(), &scope, ctx.norms().package(&input.method)?)?;
    ctx.store_calc_run(run, &input.common)                   // CR-… mit Eingabe-Hash
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AirflowComputeInput {
    /// Umfang: "level:3.OG", "system:ZUL-1", "ZO-0004" oder Liste von Räumen.
    pub scope: ScopeRef,
    /// Verfahren: "sia382-1" (Bürobau) oder "sia382-5" (Wohnungslüftung). Standard aus Projekt.
    #[serde(default)]
    pub method: Option<AirflowMethod>,
    /// Manuelle Festlegungen (airflow.set_override) berücksichtigen. Standard true.
    #[serde(default = "yes")]
    pub respect_overrides: bool,
    #[serde(flatten)]
    pub common: WriteCommon,
}
```

**Eingabeschema**

```json
{
  "$id": "struktura://command/airflow.compute/v1/input",
  "type": "object",
  "required": ["scope"],
  "properties": {
    "scope": {"$ref": "struktura://schema/ref/scope"},
    "method": {"enum": ["sia382-1", "sia382-5"]},
    "respect_overrides": {"type": "boolean", "default": true}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

**Ausgabeschema**

```json
{
  "$id": "struktura://command/airflow.compute/v1/output",
  "type": "object",
  "properties": {
    "calc_run": {"$ref": "struktura://schema/calc_run_ref"},
    "totals": {"type": "object", "properties": {
      "supply": {"$ref": "struktura://schema/quantity/flow"},
      "extract": {"$ref": "struktura://schema/quantity/flow"},
      "outdoor": {"$ref": "struktura://schema/quantity/flow"}}},
    "spaces": {"type": "array", "items": {"type": "object", "properties": {
      "id": {"type": "string"}, "usage": {"type": "string"},
      "supply": {"$ref": "struktura://schema/quantity/flow"},
      "extract": {"$ref": "struktura://schema/quantity/flow"},
      "outdoor_min": {"$ref": "struktura://schema/quantity/flow"},
      "transfer_in": {"$ref": "struktura://schema/quantity/flow"},
      "source": {"enum": ["norm", "override"]},
      "basis": {"type": "string", "description": "massgebende Grösse, z. B. Personen, Fläche, Mindestluftwechsel"}}}},
    "missing_inputs": {"type": "array", "items": {"type": "object"}},
    "page": {"$ref": "struktura://schema/page"}
  }
}
```

**Beispielaufruf**

```json
→ airflow_compute {"scope": "level:3.OG", "method": "sia382-1"}
← {"ok": true, "calc_run": {"id": "CR-0018", "status": "valid", "norm_package": "CH-SIA 2026.1",
                            "calculator_version": "ventcalc 0.9.2"},
   "proposal": {"id": "VS-0032", "status": "accepted"},
   "result": {"totals": {"supply": {"value": 4800, "unit": "m3/h"},
                         "extract": {"value": 4650, "unit": "m3/h"}},
              "spaces": [{"id": "RM-0042", "usage": "SIA2024:Sitzung",
                          "supply": {"value": 547, "unit": "m3/h"}, "source": "norm",
                          "basis": "thermisch: 1'100 W / (0.3353 Wh/(m3·K) × 6 K) = 547 m3/h (Normvolumenstrom, F10); hygienisch 12 Personen × 36 m3/h = 432 m3/h",
                          "outdoor_min": {"value": 432, "unit": "m3/h"}, "transfer_in": {"value": 0, "unit": "m3/h"}}],
              "missing_inputs": [],
              "page": {"total": 22, "returned": 22, "next_cursor": null}},
   "next": ["airflow_balance", "calc_explain"]}
```

### 6.3 `segment.create`

```rust
/// Legt eine Teilstrecke (TS) zwischen zwei Knoten an: Abschnitt gleicher Luftmenge und gleichen Querschnitts.
#[command(
    name      = "segment.create",
    version   = 1,
    title     = "Teilstrecke anlegen",
    strand    = Strand::Lue,
    level     = Level::Vorschlagen,
    effect    = Effect::Proposal,
    job       = false,
    milestone = "I2",
    profiles  = ["lueftung_planen"],
    errors    = ["E_NOT_FOUND", "E_UNIT", "E_TOPOLOGY", "E_PORT_INCOMPATIBLE", "E_VALIDATION"],
    related   = ["node.create", "segment.split", "calc.run", "network.describe"],
    docs      = "docs/segment.create.md",
)]
pub fn segment_create(ctx: &mut CommandCtx, input: SegmentCreateInput)
    -> CmdResult<SegmentCreateOutput>
{
    let sys  = ctx.resolve::<Subsystem>(&input.subsystem)?;
    let from = ctx.resolve_or_create_node(&input.from, &sys)?;
    let to   = ctx.resolve_or_create_node(&input.to, &sys)?;
    let seg  = network::Segment::new(from, to, input.length, input.section, &input.fittings)?;
    ctx.propose(network::ops::add_segment(&sys, seg)?, &input.common)
}
```

**Eingabeschema**

```json
{
  "$id": "struktura://command/segment.create/v1/input",
  "type": "object",
  "required": ["subsystem", "from", "to", "length", "section"],
  "properties": {
    "subsystem": {"type": "string", "description": "Teilsystem, z. B. 'SY-0002' oder 'system:ZUL-1'"},
    "from": {"description": "Knoten (KN-…), benannter Port oder {\"new\": \"branch\"|\"terminal\"|\"device\"}",
             "$ref": "struktura://schema/ref/node_or_new"},
    "to":   {"$ref": "struktura://schema/ref/node_or_new"},
    "length": {"$ref": "struktura://schema/quantity/length", "description": "z. B. \"6.4 m\""},
    "section": {"oneOf": [
      {"type": "object", "required": ["diameter"], "additionalProperties": false,
       "properties": {"diameter": {"$ref": "struktura://schema/quantity/length"}}},
      {"type": "object", "required": ["width", "height"], "additionalProperties": false,
       "properties": {"width": {"$ref": "struktura://schema/quantity/length"},
                      "height": {"$ref": "struktura://schema/quantity/length"}}}]},
    "roughness": {"$ref": "struktura://schema/quantity/length", "default": "0.15 mm"},
    "fittings": {"type": "array", "description": "ζ-Einbauten mit Quelle und Bezugsgeschwindigkeit (F02)",
      "items": {"type": "object", "required": ["kind", "zeta_source"],
                "properties": {"kind": {"type": "string"}, "zeta": {"type": "number"},
                               "zeta_source": {"type": "string"},
                               "reference": {"enum": ["upstream", "downstream", "branch"]}}}},
    "element": {"type": "string", "description": "optional zugehöriges Kanal-Element (EL-…) oder IFC-GlobalId"}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

**Ausgabeschema**

```json
{
  "$id": "struktura://command/segment.create/v1/output",
  "type": "object",
  "properties": {
    "segment": {"type": "object", "properties": {
      "id": {"type": "string", "pattern": "^TS-[0-9]{4,}$"},
      "from": {"type": "string"}, "to": {"type": "string"},
      "length": {"$ref": "struktura://schema/quantity/length"},
      "section": {"type": "object"},
      "hydraulic_diameter": {"$ref": "struktura://schema/quantity/length"}}},
    "created_nodes": {"type": "array", "items": {"type": "string", "pattern": "^KN-"}}
  }
}
```

**Beispielaufruf**

```json
→ segment_create {"subsystem": "system:ZUL-1", "from": "KN-0040", "to": {"new": "terminal"},
                  "length": "6.4 m", "section": {"diameter": "160 mm"},
                  "fittings": [{"kind": "bend_90_r1d", "zeta": 0.33, "zeta_source": "Hersteller XY DB 2025",
                                "reference": "downstream"}],
                  "proposal_id": "VS-0033", "idempotency_key": "zul3-ts-17"}
← {"ok": true, "proposal": {"id": "VS-0033", "status": "pending"},
   "result": {"segment": {"id": "TS-0108", "from": "KN-0040", "to": "KN-0141",
              "length": {"value": 6400, "unit": "mm"}, "section": {"diameter": {"value": 160, "unit": "mm"}}},
              "created_nodes": ["KN-0141"]},
   "diff": {"created": 2, "summary": "+1 Teilstrecke TS-0108, +1 Endknoten KN-0141 (ZUL-1)"},
   "calc_stale": ["CR-0019"], "next": ["calc_run"]}
```

### 6.4 `calc.run` (kind `pressure_drop`)

```rust
/// Startet eine Berechnung auf dem Netzgraph bzw. Raummodell und speichert sie als CalcRun (A10).
#[command(
    name      = "calc.run",
    version   = 1,
    title     = "Berechnung ausführen",
    strand    = Strand::Lue,
    level     = Level::Vorschlagen,
    effect    = Effect::Proposal,          // CalcRun, keine Bauteiländerung
    job       = true,                      // Netz 2'500 TS < 2 s (Z06), Schall/Heizlast länger
    milestone = "I1",                      // kind pressure_drop ab I1; weitere kinds nach Untertabelle 3.47a
    profiles  = ["lueftung_rechnen", "lueftung_planen", "hlk"],
    errors    = ["E_CALC_INPUT_MISSING", "E_CALC_NO_CONVERGENCE", "E_OUT_OF_RANGE",
                 "E_TOPOLOGY", "E_NORM_VALUE_MISSING", "E_MODULE_NOT_LICENSED"],
    related   = ["calc.get", "calc.explain", "calc.apply", "calc.status"],
    docs      = "docs/calc.run.md",
)]
pub fn calc_run(ctx: &mut CommandCtx, input: CalcRunInput) -> CmdResult<CalcRunOutput> {
    let scope = ctx.resolve_scope(&input.scope)?;
    let job   = ctx.spawn_job(move |j| calc::dispatch(j.snapshot(), input.kind, &scope, &input.options))?;
    job.await_or_handle(Duration::from_secs(5))                 // Job-Muster 1.7
}
```

`kind` und Meilenstein (massgebend ist 3.47a): `pressure_drop` (I1), `sizing`, `balancing`, `sfp`, `tender_calc` (I2), `air_treatment`, `acoustics`, `heat_load` (SIA 384/2), `pipe_network`, `leakage` (I3), `cooling_load`, `drainage`, `water_supply` (I4). Unbekannte oder noch nicht freigeschaltete Arten → `E_ENUM` mit gültigen Werten.

**Eingabeschema**

```json
{
  "$id": "struktura://command/calc.run/v1/input",
  "type": "object",
  "required": ["kind", "scope"],
  "properties": {
    "kind": {"enum": ["pressure_drop", "sizing", "balancing", "sfp", "acoustics", "heat_load",
                      "pipe_network", "leakage", "cooling_load", "drainage", "water_supply",
                      "tender_calc", "air_treatment"]},
    "scope": {"$ref": "struktura://schema/ref/scope", "description": "z. B. 'system:ZUL-1', 'SY-0002'"},
    "options": {"type": "object", "description": "kind-spezifisch; für pressure_drop:",
      "properties": {
        "pressure": {"enum": ["total"], "default": "total"},
        "friction": {"enum": ["colebrook_white"], "default": "colebrook_white"},
        "air": {"type": "object", "properties": {
          "temperature": {"$ref": "struktura://schema/quantity/temperature", "default": "20 °C"},
          "altitude": {"$ref": "struktura://schema/quantity/length"}}},
        "critical_path_only": {"type": "boolean", "default": false}}}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

**Ausgabeschema** (bei Abschluss; sonst Job-Antwort 1.7)

```json
{
  "$id": "struktura://command/calc.run/v1/output",
  "type": "object",
  "properties": {
    "calc_run": {"$ref": "struktura://schema/calc_run_ref"},
    "summary": {"type": "object", "properties": {
      "critical_path": {"type": "array", "items": {"type": "string"}},
      "dp_critical": {"$ref": "struktura://schema/quantity/pressure"},
      "v_max": {"$ref": "struktura://schema/quantity/velocity"},
      "segments": {"type": "integer"}}},
    "issues": {"type": "array", "items": {"type": "object", "properties": {
      "code": {"type": "string"}, "entity": {"type": "string"}, "message": {"type": "string"}}}},
    "results_uri": {"type": "string", "description": "Details per calc.get (paginiert)"}
  }
}
```

**Beispielaufruf**

```json
→ calc_run {"kind": "pressure_drop", "scope": "system:ZUL-1"}
← {"ok": true, "calc_run": {"id": "CR-0019", "status": "valid", "input_hash": "b3:91f2…",
                            "calculator_version": "ventcalc 0.9.2", "norm_package": "CH-SIA 2026.1"},
   "proposal": {"id": "VS-0034", "status": "accepted"},
   "result": {"summary": {"critical_path": ["TS-0001", "TS-0014", "TS-0062", "TS-0108"],
                          "dp_critical": {"value": 186, "unit": "Pa"},
                          "v_max": {"value": 5.8, "unit": "m/s"}, "segments": 46},
              "issues": [{"code": "W_VELOCITY_HIGH", "entity": "TS-0014",
                          "message": "6.4 m/s > Richtwert 6.0 m/s (Büroregel)"}],
              "results_uri": "struktura://project/current/calc/CR-0019"},
   "next": ["calc_explain", "calc_get"]}
```

### 6.5 `proposal.accept`

```rust
/// Übernimmt einen Vorschlag ganz in den Stand (ein Changeset = ein Undo-Schritt).
#[command(
    name      = "proposal.accept",
    version   = 1,
    title     = "Vorschlag übernehmen",
    strand    = Strand::Kern,
    level     = Level::Uebernehmen,
    effect    = Effect::Model,
    job       = false,
    milestone = "I1",
    profiles  = ["core"],
    confirm   = Confirm::Policy("Z14"),
    errors    = ["E_NOT_FOUND", "E_PROPOSAL_CLOSED", "E_PROPOSAL_CONFLICT", "E_STALE_REVISION",
                 "E_CONFIRMATION_REQUIRED", "E_CONFIRMATION_REJECTED", "E_PERMISSION", "E_LOCKED"],
    related   = ["proposal.show", "proposal.status", "history.undo"],
    docs      = "docs/proposal.accept.md",
)]
pub fn proposal_accept(ctx: &mut CommandCtx, input: ProposalAcceptInput)
    -> CmdResult<ProposalAcceptOutput>
{
    let p = ctx.proposal(&input.proposal)?.ensure_open()?;
    if let Some(reasons) = ctx.policy().needs_confirmation(&p, ctx.principal()) {
        return ctx.request_ui_confirmation(&p, reasons);      // → E_CONFIRMATION_REQUIRED
    }
    ctx.apply_changeset(p, input.base_revision, &input.reason)
}
```

**Eingabeschema**

```json
{
  "$id": "struktura://command/proposal.accept/v1/input",
  "type": "object",
  "required": ["proposal"],
  "properties": {
    "proposal": {"type": "string", "pattern": "^VS-[0-9]{4,}$"},
    "run_checks": {"type": "array", "items": {"enum": ["topology", "clash", "clearance", "ids"]},
                   "default": ["topology"], "description": "Prüfer nach 3.48a; `rules` erst ab I2"}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1", "description": "session_id, base_revision, idempotency_key, reason, variant (1.4); dry_run und apply sind hier ohne Wirkung"}],
  "unevaluatedProperties": false
}
```

**Ausgabeschema**

```json
{
  "$id": "struktura://command/proposal.accept/v1/output",
  "type": "object",
  "properties": {
    "proposal": {"type": "string"},
    "status": {"enum": ["accepted", "awaiting_confirmation"]},
    "revision_after": {"type": ["integer", "null"]},
    "confirmation": {"type": ["object", "null"], "properties": {
      "reasons": {"type": "array", "items": {"type": "string"}},
      "ui_hint": {"type": "string"}, "expires_at": {"type": "string", "format": "date-time"}}},
    "checks": {"type": "object"},
    "undo": {"type": "object", "description": "Aufruf für history.undo"}
  }
}
```

**Beispielaufruf** (Agent im Modus Vorschlagen, Bestätigung nötig)

```json
→ proposal_accept {"proposal": "VS-0033", "base_revision": 4812, "reason": "Zuluft 3. OG gemäss Raumbuch"}
← {"ok": false, "error": {"code": "E_CONFIRMATION_REQUIRED",
     "message": "Vorschlag VS-0033 (+78/−0) wartet auf Bestätigung in Struktura.",
     "field": null, "retryable": true,
     "hint": "Der Mensch bestätigt im Review-Panel. Status mit proposal_status abfragen.",
     "suggested_calls": [{"command": "proposal.status", "input": {"proposal": "VS-0033", "wait_s": 30}}]}}
→ proposal_status {"proposal": "VS-0033", "wait_s": 30}
← {"ok": true, "result": {"proposal": "VS-0033", "status": "accepted", "revision_after": 4813,
                          "decided_by": "M. Keller (UI)"}}
```

### 6.6 `ifc.import`

```rust
/// Importiert eine IFC-Datei als Referenzmodell (Standard) oder als eigene Entitäten. Läuft im IFC-Worker (A14).
#[command(
    name      = "ifc.import",
    version   = 1,
    title     = "IFC importieren",
    strand    = Strand::Io,
    level     = Level::Vorschlagen,
    effect    = Effect::Proposal,          // Import = Vorschlag (A06)
    job       = true,                      // 150 MB < 90 s (Z03)
    milestone = "I1",
    profiles  = ["lueftung_rechnen", "interop"],
    errors    = ["E_IMPORT_FAILED", "E_WORKER_UNAVAILABLE", "E_VALIDATION", "E_JOB_FAILED"],
    related   = ["ifc.inspect", "ref_model.map_levels", "ref_model.align",
                 "space.import_from_reference", "network.reconstruct"],
    untrusted_fields = ["/result/report/entries/*/sample/*", "/result/header/*"],
    docs      = "docs/ifc.import.md",
)]
pub fn ifc_import(ctx: &mut CommandCtx, input: IfcImportInput) -> CmdResult<IfcImportOutput> {
    let path = ctx.files().allowed_read(&input.path)?;        // nur freigegebene Ordner
    let job  = ctx.spawn_job(move |j| ifc_worker::import(j, path, input.mode, &input.options))?;
    job.await_or_handle(Duration::from_secs(5))
}
```

**Eingabeschema**

```json
{
  "$id": "struktura://command/ifc.import/v1/input",
  "type": "object",
  "required": ["path"],
  "properties": {
    "path": {"type": "string", "description": "Pfad in einem freigegebenen Projektordner"},
    "mode": {"enum": ["reference", "native"], "default": "reference",
             "description": "reference: nur lesend, IFC-GlobalIds bleiben; native: eigene Entitäten mit neuer GlobalId"},
    "discipline": {"enum": ["architecture", "structure", "hvac", "plumbing", "electrical", "other"]},
    "options": {"type": "object", "additionalProperties": false, "properties": {
      "level_mapping": {"enum": ["auto", "by_name", "by_elevation", "none"], "default": "auto"},
      "include_classes": {"type": "array", "items": {"type": "string"}},
      "exclude_classes": {"type": "array", "items": {"type": "string"}},
      "georef": {"enum": ["from_file", "project", "none"], "default": "from_file"}}}
  },
  "allOf": [{"$ref": "struktura://schema/common/write/v1"}],
  "unevaluatedProperties": false
}
```

**Ausgabeschema**

```json
{
  "$id": "struktura://command/ifc.import/v1/output",
  "type": "object",
  "properties": {
    "ref_model": {"type": ["string", "null"], "description": "Name des Referenzmodells bei mode=reference"},
    "header": {"type": "object", "properties": {
      "schema": {"type": "string"}, "application": {"type": "string"}, "file_size": {"type": "integer"}}},
    "counts": {"type": "object", "additionalProperties": {"type": "integer"}},
    "levels": {"type": "array", "items": {"type": "object", "properties": {
      "ifc_name": {"type": "string"}, "elevation": {"$ref": "struktura://schema/quantity/length"},
      "mapped_to": {"type": ["string", "null"]}}}},
    "report": {"type": "object", "properties": {
      "warnings": {"type": "integer"}, "entries": {"type": "array", "items": {"type": "object", "properties": {
        "code": {"type": "string"}, "ifc_class": {"type": "string"}, "count": {"type": "integer"}, "sample": {"type": "array"}}}}}},
    "unit_scale": {"type": "number", "description": "angewandter Einheitenfaktor (V46)"}
  }
}
```

**Beispielaufruf**

```json
→ ifc_import {"path": "Projekt/IFC/arch_v7.ifc", "mode": "reference", "discipline": "architecture"}
← {"ok": true, "status": "running", "job_id": "job_01JF3K9Q", "poll": "job_status",
   "progress": {"phase": "parse", "done": 0, "total": null}}
→ job_status {"job_id": "job_01JF3K9Q", "wait_s": 30}
← {"ok": true, "status": "done"}
→ job_result {"job_id": "job_01JF3K9Q"}
← {"ok": true, "proposal": {"id": "VS-0035", "status": "pending"},
   "result": {"ref_model": "arch_v7", "header": {"schema": "IFC4X3_ADD2", "application": "⟦Revit 2026⟧"},
              "counts": {"IfcWall": 1840, "IfcSpace": 402, "IfcDoor": 611, "IfcSlab": 96},
              "levels": [{"ifc_name": "⟦03 OG⟧", "elevation": {"value": 10700, "unit": "mm"},
                          "mapped_to": "level:3.OG"}],
              "unit_scale": 0.001,
              "report": {"warnings": 14, "entries": [{"code": "W_IFC_OBJECT_SKIPPED", "ifc_class": "IfcSpace", "count": 12, "sample": ["⟦R 3.07⟧"]}]}},
   "diff": {"created": 3214, "summary": "+1 Referenzmodell arch_v7 mit 3'213 Referenzentitäten (je IFC-Objekt eine, A20; 8 Geschosse, 402 Räume)"},
   "next": ["ref_model_map_levels", "space_import_from_reference"],
   "untrusted": [{"path": "/result/header/application", "source": "ifc:arch_v7.ifc"}]}
```

---

## 7 Mapping v1-Name → v2-Name

Die Tabelle löst die widersprüchlichen Namen aus Konzept v1 auf (Fundstellen nach Kapitel; Grundlage R7/B4 und R4/B5 sowie grep über Kap. 01–11). «entfällt» heisst: Funktion ist anders gelöst (Spalte Bemerkung). Mehrere v1-Namen in einer Zeile werden alle auf denselben v2-Namen abgebildet.

| # | v1-Name(n) (Kapitel) | v2-Name | Bemerkung |
|---|---|---|---|
| 1 | `calc.airflow.run` (01, 02), `airflow.calc` (06), `airflow.calc_rooms` (07), `airflow.compute` (08) | `airflow.compute` | erzeugt CalcRun |
| 2 | `airflow.balance` (06), `airflow.balance.check` (08), `ventilation.balance_zones` (07) | `airflow.balance` / `airflow.check` | Bilanz schreibt Überström-Vorschlag, Prüfung nur lesend |
| 3 | `calc.pressure_drop.run` (02, 06, 07, 08) | `calc.run {kind: "pressure_drop"}` | Art als Parameter (1.1) |
| 4 | `duct.size` (01), `calc.duct_sizing.run` (02, 06, 10), `calc.sizing.run` (07, 08), `ventilation.size_network` (07) | `calc.run {kind: "sizing"}` | |
| 5 | `calc.sizing.apply` (07) | `calc.apply` | schreibt Dimensionen als Vorschlag |
| 6 | `calc.balancing.run` (01, 07), `calc.balance.run` (02, 06, 08) | `calc.run {kind: "balancing"}` | |
| 7 | `calc.acoustics.run` (02, 06, 07, 08) | `calc.run {kind: "acoustics"}` | ab I3 |
| 8 | `calc.heat_load.run` (06, 07) | `calc.run {kind: "heat_load"}` | SIA 384/2, ab I3 |
| 9 | `calc.pipe_network.run` (06) | `calc.run {kind: "pipe_network"}` | |
| 10 | `calc.trace.get` (10), `report.calc_protocol` (01), `calc.report.export` (11) | `calc.explain` / `calc.report` | Rechenweg lesen bzw. Protokoll als Datei |
| 11 | `energy.sfp.check` (06), `ahu.check` (06) | `ahu.check`, `calc.run {kind: "sfp"}` | |
| 12 | `sia451.export` (01), `lv.export` (06, 09), `tender.export_sia451` (07), `tender.export` (08) | `tender.export_sia451` | |
| 13 | `lv.import` (06, 09) | `tender.import_sia451` | |
| 14 | `lv.update_quantities` (06), `tender.diff_quantities` (07) | `tender.update_quantities` / `takeoff.diff` | |
| 15 | `takeoff.run` (01, 09), `qto.compute` (03), `qto.run` (07), `takeoff.compute` (08), `quantity.takeoff` (05, 06) | `takeoff.run` | Domäne `qto` entfällt |
| 16 | `qto.map_npk` (07), `npk.map` (06), `npk.assign` (09), `takeoff.npk.suggest` (08) | `tender.map_npk` | |
| 17 | `offer.import` (01), `supplier.offer.import` (06) | `tender.offer.import` | |
| 18 | `offer.compare` (01), `npk.compare_lv` (01) | `tender.offer.compare` | |
| 19 | `supplier.request.create` (01), `supplier.request.draft` (06) | `tender.draft_supplier_request` | |
| 20 | `bid.calc` (06), `takeoff.contractor_labor` (06) | `tender.calculate` | |
| 21 | `opening.provision.*` (01, 08), `penetration.generate` (06, 07), `opening.propose_from_clashes` (04), `transfer_opening.propose` (01) | `penetration.generate` | Entität «Durchbruch» (`DB`) |
| 22 | `opening.provision.reconcile` (01), `opening.provision.merge` (08), `penetration.sync` (06) | `penetration.sync` | nie still nachführen, Ergebnis ist Vorschlag |
| 23 | `penetration.export_list` (07), `opening.provision.list` (01) | `penetration.export_list` / `penetration.list` | |
| 24 | `fire_damper.place_auto` (01), `fire.dampers.place` (06), `damper.place_fire` (07), `fire.damper.place_auto` (08) | `fire_damper.place_auto` | Domäne im Singular |
| 25 | `fire.matrix.generate` (06), `report.fire_damper_list` (01) | `fire_damper.list` (+ `schedule.export`) | |
| 26 | `duct.route.solve` (06), `duct.route.plan` (08), `duct.route.apply` (06, 08), `duct.route.compare` (08) | `duct.route` | Plan = `dry_run`, Apply = `proposal.accept`, Vergleich = `variant.compare` |
| 27 | `duct.set_size` (07, 10), `duct.resize` (06, 08) | `duct.resize` bzw. `segment.set_size` | Element vs. Teilstrecke |
| 28 | `duct.draw` (06, 10), `duct.create_segment` (07), `duct.create` (06) | `duct.create` | |
| 29 | `equipment.place` (07, 08) | `ahu.place` | |
| 30 | `ahu.select` (06) | `ahu.import_design` (I2) / `ahu.compute_treatment` (I3) | eigene Geräteauswahl erst über Herstellerdaten |
| 31 | `terminal.place` (06), `terminal.place_in_room` (07) | `terminal.place` / `terminal.place_in_space` | `room` → `space` |
| 32 | `silencer.propose` (01), `silencer.select` (06, 08) | `silencer.select` | |
| 33 | `system.create` (06, 07, 08), `mep.system.assign` (10), `ventilation.assign_system` (07) | `system.create` / `system.assign_spaces` | |
| 34 | `system.graph.query` (01), `network.tree` (06), `hvac.system_summary` (02) | `network.describe` | |
| 35 | `network.reconstruct` (09), `network.rebuild_topology` (06) | `network.reconstruct` (aus IFC) / `network.rebuild_topology` (aus eigenen Elementen) | |
| 36 | `room.*` (05, 07, 08), `space.*` (01, 03, 09) | `space.*` | |
| 37 | `room.set_usage` (07), `space.assign_usage` (01), `roombook.assign_usage` (06) | `space.set_usage` | |
| 38 | `roombook.suggest_usage` (06), `room.classify` (08) | `space.suggest_usage` | |
| 39 | `roombook.import` (06, 07), `room.import_program` (05) | `space.import_program` | |
| 40 | `space.import_from_ifc` (01), `room.import_from_reference` (08) | `space.import_from_reference` | |
| 41 | `room.create_from_boundaries` (07), `room.derive_from_boundaries` (08), `space.generate_from_boundaries` (09), `room.create_all` (05) | `space.create_all` | |
| 42 | `graph.rooms_text` (07), `room.get_graph` (05) | `space.graph` | |
| 43 | `space.cavity.list` (08) | `space.vertical_profile` | Höhenprofil je Raum (R4/W9) |
| 44 | `area.report` (05) | `space.compute_areas` | SIA 416 |
| 45 | `model.summarize` (01, 02, 08), `project.status_summary` (01) | `model.summary` | |
| 46 | `entity.inspect` (03), `model.inspect` (02, 08), `quantity.get` (05) | `model.get` | |
| 47 | `model.sql` (07) | entfällt | A09: kein SQL nach aussen; `model.query` + `model.aggregate` |
| 48 | `element.set` (07), `element.set_param` (02, 11), `entity.set` (10) | `entity.set` | |
| 49 | `element.delete`, `element.move`, `element.copy` (07) | `entity.delete`, `entity.move`, `entity.copy` | |
| 50 | `changeset.begin` (07) | `proposal.create` | |
| 51 | `changeset.preview` (07, 08) | `proposal.check` / `proposal.show` | |
| 52 | `changeset.apply` (01, 07, 08, 10) | `proposal.accept` | |
| 53 | `changeset.discard` (07, 10) | `proposal.reject` | |
| 54 | `changeset.diff` (10), `branch.diff` (07), `model.diff` (01, 03), `revision.diff` (07), `model.compare_revisions` (01) | `proposal.diff` / `history.diff` / `variant.compare` | Vorschlag, Stände, Varianten |
| 55 | `changeset.rebase` (07), `branch.rebase` (03) | `proposal.rebase` | |
| 56 | `branch.create` (05, 07), `vcs.branch.create` (10), `variant.create` (05) | `variant.create` | |
| 57 | `branch.merge` (03, 08), `branch.merge_request` (07), `branch.merge.request` (08), `vcs.merge` (10), `variant.adopt` (05) | `variant.merge` | Review über `variant.merge_preview` |
| 58 | `branch.merge_preview` (03), `merge.conflicts.list` (08), `vcs.conflict_report` (10) | `variant.merge_preview` | |
| 59 | `merge.resolve` (03) | `variant.resolve_conflict` | |
| 60 | `branch.request_review` (03), `branch.review` (01) | entfällt | Vorschläge sind die Review-Einheit (`proposal.show`) |
| 61 | `undo.step` (07), `changeset.revert` (03), `history.undo` (10) | `history.undo` | |
| 62 | `commit.log` (07), `vcs.commit` (10) | `history.log` / – | Commit = Übernahme eines Vorschlags |
| 63 | `lock.acquire` (03), `workspace.lease.acquire` (08) | `lock.acquire` | |
| 64 | `session.info` (07), `agent.session.start` (03), `session.start` (08) | `session.info` | kein Sitzungsstart nötig (zustandslos) |
| 65 | `catalog.invoke` (07), `command.execute` (07) | `command.execute` | |
| 66 | `catalog.list` (02) | `catalog.list_profile` | |
| 67 | `catalog.datasheet.extract` (09), `product.digitize_datasheet` (06), `product.datasheet.digitize` (01), `doc.table.extract` (08) | `datasheet.digitize` | |
| 68 | `catalog.bmecat.import` (09), `product.import_catalog` (06) | `library.import_bmecat` | `catalog` nur Befehlskatalog |
| 69 | `product.import_vdi3805` (01), `vdi3805.import_product` (07), `catalog.vdi3805.import` (09) | `vdi3805.import` | |
| 70 | `catalog.type.get` (09), `library.get` (05), `catalog.article.link` (09) | `library.get` / `library.load` | |
| 71 | `product.type.create` (01), `walltype.create` (05), `type.edit` (10) | `type.create` / `type.update` | |
| 72 | `check.clash.run` (01), `clash.run` (07) | `check.run {checker: "clash"}` | |
| 73 | `ids.validate` (01, 07, 09) | `check.run {checker: "ids"}` | IDS laden mit `ids.load` |
| 74 | `clash.to_bcf` (09), `issue.to_bcf` (07), `ids.to_bcf` (09), `issue.create` (07) | `bcf.topic.create` / `check.export_report` | |
| 75 | `storey.*` (05) | `level.*` | Präfix `GE` |
| 76 | `grid.create_rectangular` (05), `grid.create_rect` (07), `grid.create_axis`, `grid.create_radial` (05) | `grid.create {kind}` | |
| 77 | `door.place`, `window.place` (05, 07), `opening.insert` (07), `opening.create` (05), `slab.add_opening`, `roof.add_opening` (05) | `opening.place` | ein Befehl für alle Hosts |
| 78 | `reference.*` (05), `underlay.import` (05) | `ref_model.*` (IFC) / `dxf.import`, `pdf.import_underlay` (Unterlagen) | |
| 79 | `view.plan_svg` (07) | `view.render_svg` | K06 |
| 80 | `view.plan_text` (07) | `view.render_text` | |
| 81 | `view.render` (05, 07) | `view.screenshot` | K06: nur ergänzend |
| 82 | `sheet.set.generate` (08), `sheet.create_set` (05, 07) | `sheet.create_set` | |
| 83 | `tag.place_all` (05), `annotation.tag_all` (07) | `annotation.tag_all` | |
| 84 | `dim.create_auto` (05) | `dimension.create_auto` | |
| 85 | `doc.page.render`, `doc.import` (08), Domäne `doc` (07) | entfällt | `doc` war doppelt belegt; PDF → `pdf.*`, Dokumentation → `view`/`sheet` |
| 86 | `script.run`, `script.save` (07), `macro.<name>` (07) | entfällt | A18: kein CPython-Code-Mode; Massenoperationen über Python-SDK oder `command.batch`; `script.*` nur für Starlark-Typen |
| 87 | `policy.describe` (07) | `permission.describe` | |
| 88 | `settings.ai.status` (07) | `settings.ai_status` | |
| 89 | `revit.bridge.push/pull/status` (09) | `revit_bridge.push/pull/status` | |
| 90 | `job.wait` (09), `tasks/get` (07) | `job.status {wait_s}` | Tasks nur zusätzlich (K05) |

90 Zeilen, rund 170 v1-Namen.

---

## 8 Offene Punkte zum Register

1. **Profilgrössen:** `lueftung_rechnen`, `lueftung_planen` und `architektur` stehen im Zielbild auf 60 Tools. Feinschnitt und Tausch nach Eval E1 und Messung Z21 (K02). Der frühere Punkt «`lueftung` 56 statt ≈ 45» ist mit der Teilung erledigt.
2. **`command.batch`** ersetzt den v1-Code-Mode für Agenten (A18). Ob Starlark-Skripte für Massenoperationen nötig sind, wird bei I2 anhand der Fallback-Quote (Z22) entschieden.
3. **Zurückgestellte Befehle:** `session.set_profile` (nach Konformitätsmessung E1/E2), `license.borrow` (nur falls Ausleihe angeboten wird, P2-9), Skizzen-Löser (`script.preview`-Variante oder `sketch.solve`, Entscheid bei der I2-Planung), `underlay.replace` (mit Unterlagen-Kennung `UL`, I2-Planung). Debug-Befehle (`debug.*`) gibt es nur in Debug-Builds; sie stehen nicht im Register.
4. **Normpaket-Codes** (`SIA2024:Sitzung`) in den Beispielen sind Platzhalter, bis G1 die Lizenzlage klärt (F03, R9).
5. **Lint:** `lint_konzept.py` erkennt Profilnamen bisher nur als `[a-z]+`. Für v2.1 muss das Muster `[a-z_]+` zulassen, sonst prüft es `lueftung_rechnen` und `lueftung_planen` nicht (Redaktionshinweis in A).
6. **Katalog-Update:** Ob ein eigener Befehl für das Aktualisieren eines geladenen Katalogtyps nötig ist (statt erneutem `library.load` mit Vorschlag), wird bei der I2-Planung entschieden (A25, §9.5).

---


## 9 Mapping v2 → v2.1

Diese Tabelle ist die Arbeitsliste für die Redaktion der B-Dateien. Teil A: Namen, die in v2 im Register standen oder in B-Dateien beantragt waren und in v2.1 anders heissen oder entfallen. Teil B: jeder Befehl, dessen Meilenstein sich geändert hat. Teil C: Änderungen an Stufe, Seiteneffekt, Job und Profil. Neue Befehle ohne Vorgänger stehen in Teil D.

### 9.1 Umbenannt, zusammengelegt, entfallen

| v2-Name bzw. beantragter Name (Datei) | v2.1 | Bemerkung |
|---|---|---|
| `ahu.compute_treatment` (C v2, B-08) | `calc.run {kind: "air_treatment"}` | Namensregel «keine Arten im Namen» (1.1); nie veröffentlicht, daher ohne `deprecated`-Phase |
| «calc.sign_off» (B-00-02), `calc.approve` (B-03-04), `calc.set_status`, `takeoff.set_status`, `tender.set_status` (B-05-06), `signoff.create`/`signoff.list` (B-10-11) | `signoff.create`, `signoff.list`, `signoff.revoke` | eine Domäne für das Visum (A21); CalcRun bleibt unveränderlich |
| `proposal.confirm` (B-10-11), «jede Bestätigung» (C v2 §1.8) | `confirmation.grant`, `confirmation.deny`, `confirmation.list`, `confirmation.status` | Exporte sind keine Vorschläge; daher eigene Domäne |
| `history.tag` (B-03-04), `history.name_revision` (B-10-11) | `history.set_label` | Verbliste (`set_*`); Seiteneffekt Projektdaten |
| `diag.bundle` (B-03-04), `support.export_diagnostics` (B-12-14) | `support.export_diagnostics` | ein Name, Domäne `support` |
| «sheet.import_titleblock» (B-00-02), `sheet.import_title_block` (B-07-09) | `sheet.import_title_block` | Unterstrich je Wort (1.1) |
| `geometry.measure` (B-07-09) | `model.measure` | keine neue Domäne `geometry` |
| `tender.import_lv` (B-08) | `tender.import_sia451 {format}` | Parameter statt neuer Befehl |
| Einlegerohr-Routing (B-08, r3) | `duct.route {mode: "cast_in"}` | Parameter statt neuer Befehl (F13) |
| Verteilkasten (B-08, r3) | `node.place_manifold` | Knotenart `manifold` (F13) |
| `calc.preview` (r2 W4) | entfällt | Regel: Modus Fragen rechnet nicht (1.8) |
| `debug.*` (B-05-06) | nicht im Register | nur in Debug-Builds, nie im Release-Katalog; Anhang im Repo |
| `session.set_profile` (B-05-06) | zurückgestellt | nach Konformitätsmessung E1/E2 (§8) |
| `license.borrow` (B-12-14) | zurückgestellt | nur falls Ausleihe angeboten wird (P2-9, §8) |
| `geometry.solve_sketch` (B-07-09) | zurückgestellt | Entscheid bei der I2-Planung: `script.preview` oder `sketch.solve` (§8) |
| `underlay.replace` (r4) | zurückgestellt | mit Unterlagen-Kennung `UL` bei der I2-Planung (§8) |
| Profil `lueftung` (C v2 §5) | Profile `lueftung_rechnen` und `lueftung_planen` | Teilung nach Workflows (K02) |
| Profil `admin` (Teil Server) | Profil `server` | `server_*`, `lock_*`, `sync_*` aus `admin` ausgelagert |
| `history_undo` in `core` | `history_revert` in `core` | Undo für Agenten nur eigener Changesets (A05) |

### 9.2 Meilenstein geändert

| Befehl | MS v2 | MS v2.1 | Grund |
|---|---|---|---|
| `session.events` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `catalog.list_profile` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `job.cancel` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `project.get` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `project.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `model.aggregate` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `entity.delete` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `entity.move` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `entity.copy` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `component.list_types` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `component.add` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `component.remove` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `relation.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `relation.create` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `relation.delete` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `proposal.diff` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `proposal.check` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `history.redo` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `history.log` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `level.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `wall.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `space.import_from_reference` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `space.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `space.graph` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `ref_model.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `ref_model.get` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `ref_model.remove` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `view.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `view.describe` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `view.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `view.render_text` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `view.screenshot` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `sheet.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `type.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `type.get` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `type.assign` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `system.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `system.get` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `system.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `network.describe` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `network.trace` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `network.open_ends` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `network.reconstruct` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `node.create` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `node.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `segment.create` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `segment.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `segment.split` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `segment.set_size` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `duct.update` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `airflow.set_override` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `airflow.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `calc.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `check.list_findings` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `check.explain` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `tender.import_sia451` | I3 | I2 | Submission-Pilotteil I2 (F12) |
| `tender.export_sia451` | I3 | I2 | Submission-Pilotteil I2 (F12) |
| `tender.offer.import` | I3 | I2 | Submission-Pilotteil I2 (F12) |
| `tender.offer.compare` | I3 | I2 | Submission-Pilotteil I2 (F12) |
| `tender.set_prices` | I3 | I2 | Submission-Pilotteil I2 (F12) |
| `tender.calculate` | I3 | I2 | Submission-Pilotteil I2 (F12) |
| `norm.list` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `norm.describe` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `assistant.list_skills` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `assistant.get_skill` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `permission.list_tokens` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `permission.revoke_token` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `permission.set_policy` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `audit.query` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `settings.get` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |
| `settings.set` | I1 | I2 | I1 nur Integrationsfaden (R2.2) |

### 9.3 Stufe, Seiteneffekt, Job, Profil geändert

| Befehl | Änderung | Grund |
|---|---|---|
| `command.execute` | Stufe `vorschlagen` → `lesen`; Seiteneffekt «wie Zielbefehl» | Einwand B-05-06 Nr. 3 |
| `check.run` | Stufe `lesen` → `vorschlagen`; Seiteneffekt keiner → Vorschlag (Prüflauf `PF`, übernommen wie CalcRun) | Prüfläufe vergeben Kurz-IDs (r2 W3) |
| `tender.calculate` | Stufe `lesen` → `vorschlagen`; Seiteneffekt keiner → Vorschlag (CalcRun `tender_calc`) | A10, r3 B-N4 |
| `norm.export_template` | Stufe `lesen` → `vorschlagen` | Datei-Seiteneffekt (r2 W13) |
| `session.export_script` | Stufe `lesen` → `vorschlagen` | Datei-Seiteneffekt (r2 W13) |
| `fire_damper.place_auto` | Job nein → ja | ganzes Gebäude (r3 W12) |
| `view.update`, `view.set_override`, `view.apply_template`, `view.set_filter`, `ref_model.set_visibility` | Seiteneffekt Vorschlag → Darstellung | Einwand B-10-11 Nr. 1 |
| `bcf.import`, `bcf.topic.create`, `bcf.topic.update`, `bcf.comment.add` | Seiteneffekt Vorschlag → Projektdaten | r4 N6 |
| `job.cancel` | Profil – → `core` | Einwand B-05-06 Nr. 4 |
| `proposal.create`, `proposal.check` | Profil – → `core` | r2 N1 |
| `variant.create` | Profil `admin` → `admin`, `lueftung_planen`, `submission` | Einwand B-05-06 Nr. 5 |
| `history.undo` | Profil `core` → –; nur eigene Changesets für Agenten | r2 W2 |
| `history.revert` | Profil – → `core` | r2 W2 |
| `session.get_selection` | Profil zusätzlich `lueftung_rechnen`, `lueftung_planen` | r2 W12 |
| `view.section_text` | Profil – → `lueftung_planen`, `architektur`, `plan` | r2 N1 |
| `ifc.export` | Profil zusätzlich `lueftung_rechnen` | r4 X11 |
| `zone.assign` | Profil `lueftung` → – (Fallback) | Profilgrenze 60 |
| `server.*`, `lock.*`, `sync.*` | Profil `admin` → `server` | Profilgrenze 60 |
| `tender.*`, `takeoff.*`, `commissioning.*`, `fabrication.*` | Profil – → `submission` (ausser `tender.set_prices`, nur Mensch) | r3 B-N4 |
| alle übrigen Befehle mit Profil `lueftung` | Profil `lueftung` → `lueftung_rechnen` bzw. `lueftung_planen` (Listen §5.1) | K02 |
| `view.*`, `sheet.*`, `annotation.*`, `dimension.*`, `schedule.*` | Strang S-UX → S-ARC | R2.1, r6 W8 |

### 9.4 Neue Befehle ohne Vorgänger in v2

| Befehl | MS | Anlass |
|---|---|---|
| `session.open` | I1 | Sitzung (r2 N3) |
| `session.close` | I2 | Sitzung (r2 N3) |
| `session.highlight` | I2 | r2 W12 |
| `project.duplicate` | I2 | r4 N4 |
| `model.measure` | I2 | B-07-09 (`geometry.measure`) |
| `proposal.withdraw` | I2 | r1 W8, r2 W1 |
| `proposal.undo_last` | I2 | r4 N2 |
| `proposal.acknowledge` | I2 | r4 N3 |
| `proposal.comment` | I2 | r4 (Kommentare am Vorschlag) |
| `proposal.request_review` | I3 | B-10-11, r4 N2 |
| `variant.update` | I2 | B-03-04 |
| `space.renumber` | I2 | B-07-09 |
| `ref_model.export_results` | I2 | B-00-02, r4 N5 |
| `view.save_template` | I2 | B-07-09 |
| `sheet.compare` | I3 | B-00-02 |
| `schedule.import` | I2 | B-10-11 |
| `node.place_manifold` | I2 | r3 B-N1 |
| `duct.place_access_openings` | I3 | B-08 |
| `tender.propose_prices` | I2 | r3 B-N4 |
| `bcf.project.get` | I2 | B-10-11 |
| `assistant.usage` | I3 | B-12-14 |
| `assistant.set_budget` | I3 | B-12-14 |
| `permission.reset_taint` | I2 | r2 N3 |
| `license.status` | I2 | B-12-14 |
| `fabrication.segment` | I4 | B-08 Einwand 3 |
| `fabrication.number` | I4 | B-08 Einwand 3 |
| `fabrication.export` | I4 | B-08 Einwand 3 |

Saldo: 348 Befehle in v2, 37 neu (davon 27 ohne Vorgänger, 10 als zusammengeführte Namen aus 9.1: `confirmation.*`, `signoff.*`, `history.set_label`, `support.export_diagnostics`, `sheet.import_title_block`), 1 entfallen (`ahu.compute_treatment`) = 384 Befehle in v2.1.

### 9.5 Nachtrag 14.12.2026: Solo mit Claude, Platzieren zuerst (A V58–V72)

Arbeitsliste für die B-Redaktion zum Nachtrag. Saldo: 384 Befehle (v2.1) − 7 entfallen + 15 neu = **392 Befehle** in 84 Domänen; I1 von 59 auf **85** Befehle.

**9.5.1 Zusammengelegt bzw. entfallen**

| bisher | neu | Bemerkung |
|---|---|---|
| `duct.connect`, `duct.disconnect` | `connector.connect`, `connector.disconnect` | medienneutral für Kanal, Rohr, Formstück, Bauteil (A13); nie veröffentlicht, ohne `deprecated`-Phase |
| `damper.place`, `vav.place`, `silencer.place`, `terminal.place`, `fire_damper.place` | `part.place {category}` | ein Befehl für Bauteile mit Ports aus dem Katalog (Namensregel «Keine Arten im Namen», 1.1); Domäne `damper` entfällt, Abschnitt 3.41 heisst `part` |
| `catalog.*` für Produkte (Anträge) | `library.*` | `catalog` bleibt der Befehlskatalog (1.1) |

**9.5.2 Meilenstein geändert**

| Befehl | MS bisher | MS neu | Grund |
|---|---|---|---|
| `entity.delete` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `entity.move` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `model.measure` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `proposal.check` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `view.section_text` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `library.search` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `library.get` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `library.load` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `network.describe` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `network.open_ends` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `duct.update` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `duct.resize` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `duct.offset` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `fitting.insert` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `fitting.auto_insert` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `check.list_findings` | I2 | I1 | Platzier-Kern im I1-Faden (A26) |
| `pipe.create` | I3 | I1 | Rohre platzieren im I1-Faden (A26, F15) |
| `pipe.update` | I3 | I1 | Rohre platzieren im I1-Faden (A26, F15) |
| `pipe.route` | I3 | I2 | gleicher Routing-Solver wie `duct.route` (FS2) |
| `space.set_usage` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `system.assign_spaces` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `airflow.compute` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `sheet.create` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `sheet.place_view` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `norm.export_template` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `norm.import_values` | I1 | I2 | Rechnen/Raumbuch bzw. Plan folgen im Faden dem Platzieren (R1, R2.2) |
| `check.run {checker: "clash"}` | I2 | I1 | Live-Kollision (A26, 3.48a) |

**9.5.3 Profil geändert**

| Befehl | Änderung | Grund |
|---|---|---|
| `model.measure`, `view.section_text`, `level.list`, `library.search`, `library.get`, `library.load`, `system.create`, `system.create_subsystem`, `duct.create`, `duct.update`, `duct.resize`, `duct.offset`, `pipe.create`, `pipe.update`, `fitting.insert`, `fitting.auto_insert`, `entity.move`, `network.describe`, `network.open_ends` | zusätzlich Profil `platzieren` | neues Profil (K02) |
| – (neu `pipe.create_polyline`, `pipe.set_slope`) | Profil `platzieren`, `hlk` | Rohrzüge mit Gefälle |
| – (neu `library.import`) | Profil `admin` | Katalog-Import (A25) |

**9.5.4 Neue Befehle**

| Befehl | MS | Anlass |
|---|---|---|
| `model.snap_points` | I1 | Fang gleich für UI und Agent (A26) |
| `entity.align` | I1 | Ausrichten an Achsen/Wänden/Decken (A26) |
| `library.import` | I1 | Bauteilkatalog-Import (A25) |
| `library.list_sizes` | I1 | Grössenreihen (A25) |
| `duct.create_polyline` | I1 | Kanalzug mit Formstück-Automatik (A23) |
| `pipe.create_polyline` | I1 | Rohrzug mit Formstück-Automatik (A23) |
| `pipe.set_slope` | I1 | Gefälle (A26, F15) |
| `fitting.update` | I1 | Formstück-Parameter (A23) |
| `fitting.select` | I1 | passende Formstücke aus Katalog (A23, A25) |
| `part.place` | I1 | Armaturen/Bauteile aus Katalog (A25); ersetzt fünf `*.place` |
| `part.update` | I1 | Armaturen/Bauteile ändern |
| `connector.list` | I1 | Ports mit Medium, Dimension, Verbindungsart (A13) |
| `connector.check` | I1 | Verträglichkeit zweier Ports (A13) |
| `connector.connect` | I1 | Verbinden mit Formstück-Automatik; ersetzt `duct.connect` |
| `connector.disconnect` | I1 | ersetzt `duct.disconnect` |

**9.5.5 Neue Parameterwerte, Codes, Profile:** `checker: "clearance"` (I1) neu, `checker: "clash"` I2 → I1 (3.48a); Fehlercodes `E_SIZE_NOT_IN_SERIES`, `E_NO_FITTING` (46 Codes); Warnungen `W_CLASH`, `W_CLEARANCE`, `W_SLOPE_BELOW_MIN`, `W_SIZE_OFF_SERIES` (17 Codes); Profil `platzieren` (§5); Verb `align` in der Verbliste (1.1); Kurz-ID-Präfix `AR` (R11).

**Vollständigkeitsprüfung Rohre und Katalog (Redaktion 14.12.2026):** Für Rohre sind Anlegen (Stück, Zug), Ändern, Gefälle, Verbinden/Lösen (`connector.*`), Formstücke (`fitting.*`), Armaturen (`part.*`), automatisches Führen (`pipe.route`, I2) und Dämmung (`pipe.update`) abgedeckt; die Rohrdämmung ist bewusst ein Parameter von `pipe.update` (seit v2.2 einheitlich Parameter `insulation` für Kanal und Rohr, F16, §9.6). Für den Katalog sind Suchen, Lesen, Grössenreihe, Laden ins Projekt, Import (Struktura-Format I1, BMEcat und VDI 3805 I3), Veröffentlichen von Bürotypen und Digitalisieren von Datenblättern abgedeckt. Offen und bewusst nicht aufgenommen: Katalog-Update eines geladenen Typs als eigener Befehl (zunächst über erneutes `library.load`, Ergebnis ist ein Vorschlag; Entscheid bei der I2-Planung, §8).

### 9.6 Fassung v2.2: Schlussprüfung Platzieren und Baureife (A V73–V95)

Saldo: 392 Befehle (v2.1) − 1 entfallen (`duct.set_insulation`) + 4 neu (`insulation.apply`, `hanger.place_auto`, `hanger.place`, `ref_model.assign_property`) = **395 Befehle** in 86 Domänen; I1 von 85 auf **86** Befehle (`proposal.withdraw`), I2 219.

**9.6.1 Umbenannt bzw. ersetzt**

| bisher | neu | Bemerkung |
|---|---|---|
| `duct.set_insulation` (I2) | Parameter `insulation` an `duct.*`, `pipe.*`, `part.*`, `fitting.insert` (I1) und `insulation.apply` (I2) | eine Dämmregel für Kanal und Rohr (F16); nie veröffentlicht, ohne `deprecated`-Phase |

**9.6.2 Meilenstein geändert**

| Befehl | MS bisher | MS neu | Grund |
|---|---|---|---|
| `proposal.withdraw` | I2 | I1 | Rückzug eigener Vorschläge für Agenten im I1-Faden und in Eval EP (r1 B3) |

**9.6.3 Profil geändert**

| Befehl | Änderung | Grund |
|---|---|---|
| `level.list`, `system.create`, `system.create_subsystem` | aus `platzieren` entfernt (bleiben in `architektur` bzw. `lueftung_*`, `hlk`) | Platz für den Abschluss des Fadens; Anlage/Teilsystem legt die Vorbereitung an (r2 Nr. 10) |
| `network.rebuild_topology`, `calc.run`, `calc.explain` | zusätzlich `platzieren` | Faden-Abschnitt 1 endet mit Δp ohne `command_execute` (B-08 Einw. 2, r1 B2) |
| `history.undo`, `model.validate` | Profil `admin` | Faden-Abschnitt 2 ohne `command_execute` (r1 B2) |
| `insulation.apply`, `hanger.place_auto` | Profil `hlk` | neu |

**9.6.4 Neue Befehle**

| Befehl | MS | Anlass |
|---|---|---|
| `insulation.apply` | I2 | Dämmung regelbasiert, medienneutral (F16, r2 B5) |
| `hanger.place_auto` | I2 | Aufhängungen als Elemente nach `support_rules` (F17, r2 W6) |
| `hanger.place` | I2 | einzelne Aufhängung/Befestigung (F17) |
| `ref_model.assign_property` | I2 | Feuerwiderstand u. a. auf Fremd-IFC zuordnen (B-08 Fehlende Befehle, r2 §6) |

**9.6.5 Parameter, Codes, Schemas:** kanonisches Eingabeschema der Platzierbefehle §6.0 (A27). Feldnamen alt → neu: `elevation`/`height {ref|edge|face|at, to, offset}` → `height {edge, envelope, datum, offset}`; `start`/`points`/`path`/`from`/`along`/`end` → `route {points[], height, lateral}`; `align {offset_from, distance}` → `route.lateral {edge, datum, distance}`; `{"on": …, "offset": …}` → `{"along", "from", "distance"}`; `allow_custom_size: true` → `size: {"key", "custom": true, "reason"}`; `branch_kind` → `fittings.branch`; `auto_fittings` → `fittings.mode`; `connector.connect {from, to}` → `{a, b}`; `part.place {at, in, host}` → `placement {point | connector | insert_into, host, height}`. Warnungen `W_STRAIGHT_RUN`, `W_FLEX_LENGTH`, `W_FITTING_ADJUSTED`, `W_DEPRECATED` (21 Codes); keine neuen Fehlercodes. C §6.1/§6.2 Makro-Meilenstein I2 (V63), §6.4 `kind`-Enum um `tender_calc`, `air_treatment`, §6.5 mit `WriteCommon`, §6.6 mit `unit_scale`, `report.entries[]` und Entitätszahl nach A20 (r1 W5).
