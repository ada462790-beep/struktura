# Paket 21 (Welle B): `duct.create_polyline` mit Anlage und Teilsystem

Status: fertig zur Prüfung; offen nur der Golden-Fall (Normwerte)

## Inhalt

Erster Platzierbefehl der Welle B (D-7 «Danach»): `duct.create_polyline` exakt nach C §6.0.4,
dazu `system.create` und `system.create_subsystem` als Voraussetzung (B-8.2.2). Dazu im Kern:
`Planned` trägt `warnings`, `notes` und `next` in die Hülle; Planer mit `wants_blobs` bekommen die
Meshes der Referenzschicht über `PlanCtx::blobs`.

## Abnahme

- Leitbeispiel (Testkatalog rund, keine Normwerte): Zug Ø 250 entlang Achse C, OK 50 mm unter UK
  Rohdecke → OK +2'850 ab FBOK 3.OG, Achse 300 mm vor der Wandachse, Bogen 90° nach
  Typregel, `W_CLASH` am Unterzug mit 150 mm Überdeckung, keine `W_CLEARANCE` zur Decke.
- Bogenport liegt auf Rohrport (Z42, 0,01 mm); `part_of` und `connects` gesetzt; Replay bitgleich.
- Nippel zwischen zwei Rohren in einer Flucht und am Anschluss an ein offenes Rohrende (A13).
- Jeder genannte Fehlercode hat einen auslösenden Test; die Doku-Beispiele validieren gegen das
  Eingabeschema, das erste läuft wie gezeigt.

Tests: `crates/stk-place/tests/polyline.rs` (7 Tests, brauchen den IFC-Worker).

## Entscheide (Auftraggeber, 15.12.2026)

1. **Sollabstand 30 mm** (C §6.0.4) bestätigt; Konstante `CLEARANCE`, bis es die Projektregel
   `clearance_rules` gibt.
2. **Koten ab FBOK.** `heights[].z`, der Hinweis zum Höhenbezug und die Koten in `W_CLASH` stehen
   ab FBOK des Geschosses, in dem der Zug liegt (höchstes Geschoss mit FBOK ≤ Achse); ohne Geschoss
   ab Projektnull. C §6.0.3 entsprechend angepasst.
3. **Beispiel C §6.0.4 an A13 angepasst:** drei Punkte ergeben zwei Rohre und einen Bogen, keinen
   Nippel (Stösse über die Lieferlänge sind die Menge `joints_estimated`).
4. **Wandseiten vorerst `seite.a`/`seite.b`/`achse`**; Beispiel in C auf `seite.a` umgestellt.

## Offene Fragen

1. **Golden-Fall mit Normwerten.** Der Golden-Fall des Leitbeispiels kommt erst mit den
   freigegebenen Normmassen SN EN 1506 (Paket 15); bis dahin laufen die Tests mit dem Testkatalog.

## Übergabenotiz

- **Fertig:** `system.create`, `system.create_subsystem` (Felder freigegeben 15.12.2026),
  `duct.create_polyline` für runde, waagrechte Züge: Punkte `intersect`/`xyz`/`along`/`base`,
  Anschluss am ersten/letzten Punkt, Höhe an Decke/Unterzug/Geschoss/Port/Kote mit Kante und
  Hülle, Seitenbezug an Achse oder Wand, Bögen aus der Winkelreihe, Nippel, Antwort nach C §6.0.3,
  `W_CLASH` (Körper, Montagehülle) und `W_CLEARANCE` gegen Decken, Unterzüge, Wände, Dächer.
- **Nicht fertig:** Höhenwechsel an einem Punkt (Etagenbogen, `duct.offset`), eckig, Dämmung nach
  Regelsatz, Sondermasse (`custom`), Kollision der Formstücke (nur gerade Stücke), `snap`-IDs,
  `prefer_types`, Parität UI/Agent (es gibt noch keine UI).
- **Annahmen:** Kollision auf Hüllquadern der Referenzobjekte (genau für achsparallele Objekte,
  bei gedrehten konservativ). Die Komponente `placement` speichert Achse und Ports als abgeleitete
  Werte, damit `connector`-Bezüge ohne Bibliothek auflösbar sind. Der Bogen- und Nippeltyp kommt
  aus `system.bend`/`system.nipple` des Rohrtyps (Katalogformat v0). Ein Rohr hat `female`-Enden,
  Bogenstutzen und Nippel `male` (A13); Zuschnitt = Achslänge + Einstecktiefen (Paket 17).
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test polyline`.
- **CLAUDE.md fehlt:** nichts.
