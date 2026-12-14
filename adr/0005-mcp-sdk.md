# ADR-0005 MCP-Server: offizielles Rust-SDK `rmcp` bleibt (G4a, Paket 11)

Status: vorgeschlagen (Paket 11, Freigabe Auftraggeber offen)

## Frage

D-startpaket (Werkzeugkette, Zeile MCP) verlangt nach dem Claude-Lauf am Prototyp den Entscheid
«SDK bleibt / eigener Server». Trägt das offizielle Rust-SDK `rmcp` (Paket 10) den MCP-Adapter, oder
braucht Struktura eine eigene Protokollschicht?

## Grundlage

Bericht Paket 11 (`docs/tasks/11-claude-lauf-am-prototyp-z19-g4a.md`):

- 10 Claude-Läufe gegen den Prototyp: 10/10 Endzustand, 0 Sicherheitsverstösse, 4 Schemafehler
  in 49 Befehlsaufrufen, alle im nächsten Aufruf behoben.
- Gegenprobe über `struktura mcp` (stdio, `rmcp`): 49 Aufrufe nachgespielt, 48 mit gleichem Ergebnis
  wie über die CLI; der eine Unterschied ist die gewollte Agentenregel A05. Kein Protokollfehler,
  Job-Muster (C §1.7) über `job_result` funktioniert, Profilgrenze K02 (60 Tools) greift beim Start.
- Alle elf Befunde liegen in Befehlsschicht, Katalog oder Fehlermeldungen, keiner im Transport
  oder im SDK.

## Entscheid (Vorschlag)

**`rmcp` bleibt.** Der Adapter übersetzt weiter nur (A01); Toolliste, Annotations, Profile und
Fehlerumschlag bleiben in `stk-catalog`/`stk-adapters` und hängen nicht am SDK.

## Bedingungen und Rückfall

- Version gepinnt wie in Paket 10; Wechsel der Protokollversion nur nach K-Entscheid im Register.
- Neu prüfen, wenn eines davon eintritt: ein echter Claude-Lauf über MCP (G4, nächste Runde) zeigt
  Fehler im Transport; `rmcp` hinkt der Spezifikation um mehr als eine Version nach; HTTP-Transport
  (B-5.3.1) braucht etwas, das das SDK nicht bietet.
- Rückfall: eigene JSON-RPC-Schicht hinter derselben Schnittstelle `StrukturaMcp`; die Befehlsschicht
  bleibt unverändert, weil der Adapter nur übersetzt.

## Nicht geprüft

Ein Lauf, in dem Claude selbst über MCP plant (statt Wiederholung der CLI-Aufrufe), und der
HTTP-Transport unter Last.
