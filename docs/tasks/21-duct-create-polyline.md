# Paket 21 (Welle B): `duct.create_polyline` mit Anlage und Teilsystem

Status: fertig zur Prüfung, Offene Fragen beim Auftraggeber

## Inhalt

Erster Platzierbefehl der Welle B (D-7 «Danach»): `duct.create_polyline` exakt nach C §6.0.4,
dazu `system.create` und `system.create_subsystem` als Voraussetzung (B-8.2.2). Dazu im Kern:
`Planned` trägt `warnings`, `notes` und `next` in die Hülle; Planer mit `wants_blobs` bekommen die
Meshes der Referenzschicht über `PlanCtx::blobs`.

## Abnahme

- Leitbeispiel (Testkatalog rund, keine Normwerte): Zug Ø 250 entlang Achse C, OK 50 mm unter UK
  Rohdecke → OK +13'350 (FBOK 3.OG +10'500), Achse 300 mm vor der Wandachse, Bogen 90° nach
  Typregel, `W_CLASH` am Unterzug mit 150 mm Überdeckung, keine `W_CLEARANCE` zur Decke.
- Bogenport liegt auf Rohrport (Z42, 0,01 mm); `part_of` und `connects` gesetzt; Replay bitgleich.
- Nippel zwischen zwei Rohren in einer Flucht und am Anschluss an ein offenes Rohrende (A13).
- Jeder genannte Fehlercode hat einen auslösenden Test; die Doku-Beispiele validieren gegen das
  Eingabeschema, das erste läuft wie gezeigt.

Tests: `crates/stk-place/tests/polyline.rs` (7 Tests, brauchen den IFC-Worker).

## Offene Fragen

1. **Sollabstand 30 mm.** C §6.0.4 nennt `clearance_rules` 30 mm als «Platzhalter, prüfen». Er
   steht als Konstante `CLEARANCE` im Code, bis es die Regel im Projekt gibt. Stimmt der Wert?
2. **Kote in `heights[].z`: ab Projektnull oder ab FBOK?** C §6.0.3 sagt «in mm ab Projektnull»,
   das Beispiel in C §6.0.4 zeigt 2'850 (ab FBOK 3.OG). Umgesetzt ist «ab Projektnull» (Text vor
   Beispiel); im Leitbeispiel ergibt das +13'350. Widerspruch in C, nicht selbst entschieden.
3. **Nippel im Beispiel C §6.0.4.** Das Beispiel hat bei drei Punkten drei Rohre und einen
   Nippel zwischen EL-0451 und EL-0452. Nach A13 sind Stösse über die Lieferlänge eine Menge
   (`joints_estimated`), keine Elemente; dann gibt es bei drei Punkten zwei Rohre und keinen Nippel.
   Umgesetzt ist A13. Soll das Beispiel in C angepasst werden?
4. **Wandseiten heissen `seite.a`/`seite.b`** (Paket 18), das Beispiel in C nennt
   `WD-0118.seite.innen`. «innen/aussen» braucht eine Zuordnung zum Raum; bis dahin gelten a/b/achse.
5. **Golden-Fall mit Normwerten.** Der Golden-Fall des Leitbeispiels kommt erst mit den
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
