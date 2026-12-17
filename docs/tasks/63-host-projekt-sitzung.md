# Paket 63–64: Host – project.create, project.open, session.open

Status: fertig (PR)

## Ziel

Die drei I1-Befehle, die vor oder neben einer Sitzung stehen: Projekt anlegen, Projekt öffnen,
Arbeitssitzung `ses_…` öffnen (K09, Z40). MCP und Kommandozeile laufen über den neuen Host.

## Abnahme

- `project.create` ohne `apply` Bericht, mit `apply` Datei im Projektordner, gleich offen.
- `project.open` sperrt die Datei (zweiter Zugang `E_LOCKED`), schliesst das vorherige Projekt;
  über HTTP `E_PERMISSION`.
- `session.open` (nur über `command_execute`) liefert `ses_…`; Aufrufe mit `session_id` laufen in
  dieser Sitzung (Audit); Ablauf nach 8 h ohne Aufruf, spätestens 24 h (Z40).
- `struktura mcp` headless ohne `--project` startet; `project_create`/`project_open` öffnen dann.

## Übergabenotiz

- **Fertig:** `crates/stk-core/src/host.rs` (Host je Zugang: offenes Projekt, Sitzungen mit Zeiten),
  Befehle in `cmds.rs`, `CoreError` meldet gehaltene Sperre als `E_LOCKED`. MCP-Server hält den
  Host statt einer Sitzung (`StrukturaMcp::with_host`; `new` bleibt für Tests). CLI `mcp`: Host
  mit Projektordner (Ordner von `--project`, sonst Arbeitsverzeichnis), `may_open` nur stdio.
  Tests `crates/stk-core/tests/host.rs` (5), Konformität `headless_without_project_creates_and_opens`.
- **Annahmen** (Auftrag «alles selber»):
  - Projektname, -nummer, Vorlage und Längeneinheit stehen vorerst in der Tabelle `meta` der
    `.stk`, nicht im Op-Log; `project.update` (I2) braucht dafür später ein Projekt-Element.
  - Vorlage nur `leer`; Normpakete kommen mit `norm.activate`.
  - Die Standardsitzung des Zugangs läuft nicht ab (sie gehört zum Token); Z40 gilt für Sitzungen
    aus `session.open`.
  - Taint ist im Kern noch nicht umgesetzt (`session.info` meldet `tainted: false`); die
    Vererbung nach K09 folgt mit dem Taint.
  - Agenten dürfen `project.create` mit `apply` ohne Bestätigung (Z14-Ausnahme: neue Datei im
    Projektordner ist kein Export).
- **Prüfen:** `cargo test -p stk-core --test host`; `cargo test -p stk-adapters --features mcp --test conformance`.
