# Paket 40 (Welle D): `network.describe` – Netz als Text

Status: fertig zur Prüfung

## Inhalt

`network.describe {system, from?}` (Felder von Claude am 15.12.2026 im Auftrag «alles selber»
festgelegt). Baum von Teilstrecken (Folgen ohne Verzweigung) ab Gerät, `from` oder dem ersten
offenen Ende; je Teilstrecke Elemente, Länge, Grössen, Bauteile, Volumenstrom (Bilanz aus
`design.flow`, stromaufwärts summiert) und Ende (Abzweig, Endpunkt, offen, Endkappe). Dazu
eingerückte Textzeilen, getrennte Teile und Zyklus-Hinweis.

## Abnahme

- Hauptkanal mit Sattelabgang zum Durchlass (125 m³/h) und Weiterführung: ab Hauptkanal Abzweig mit
  zwei Kindern, Endpunkt DL-0001 mit 125 m³/h, Weiterführung offen; ohne `from` beginnt der Baum am
  offenen Ende des Hauptzugs; Summe 125 m³/h.
- Kein Teilsystem, `from` ausserhalb → `E_VALIDATION`; unbekannt → `E_NOT_FOUND`.

Tests: `crates/stk-place/tests/describe.rs` (3, brauchen den IFC-Worker).

## Übergabenotiz

Teilstrecken sind hier topologisch (ohne Grössen- oder Volumenstromwechsel als Grenze); die
rechnerischen Teilstrecken nach Norm kommen mit `calc.run`/`segment.list`. Ein Kanal mit
Sattelabgang erscheint als ein Element am Ende der Teilstrecke (der Sattel teilt ihn nicht).
