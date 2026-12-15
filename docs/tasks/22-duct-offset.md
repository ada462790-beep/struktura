# Paket 22 (Welle B): `duct.offset` – Kanal mit Etagenbogen versetzen

Status: fertig zur Prüfung; eine offene Frage (Bedeutung von `from`/`to`)

## Inhalt

`duct.offset` versetzt einen geraden Kanal abschnittweise in Höhe und/oder Seite. Die Etage
besteht aus zwei Bögen gleichen Winkels aus der Winkelreihe des Bogentyps und einem schrägen Rohr
dazwischen (`FittingPolicy.offset`, C §6.0.1). Dazu:

- `crates/stk-place/src/offset.rs`: Geometrie der Etage (`for_angle`, `plan` mit `flattest` bzw.
  festem Winkel, Längenbedarf in `E_DOES_NOT_FIT`) und der Befehl.
- `crates/stk-place/src/polyline.rs`: die Formstück-Automatik (gerade Stücke, Bögen, Nippel, Ports,
  Beziehungen) ist als `build_chain` herausgelöst und wird von beiden Befehlen benutzt. Die Bögen
  rechnen in 3D, deshalb funktionieren auch geneigte Stücke.
- `crates/stk-core/src/session.rs`: Probeläufe (`dry_run`) geben `untrusted` jetzt auch aus
  (vorher immer leer, Befund aus Paket 21).

## Abnahme

- Leitbeispiel: EL-0001 (OK +2'850 ab FBOK) kreuzt den Unterzug TR-0001 mit 150 mm Überdeckung.
  `duct.offset` mit `from` 5750 mm, `to` 6250 mm und «OK Montagehülle = UK TR-0001 −50 mm» legt
  den Abschnitt auf OK +2'650 (Versatz 200 mm), wählt 15° als flachsten Winkel, setzt 4 Bögen und
  4 neue Kanäle und kürzt EL-0001. Kein `W_CLASH` und kein `W_CLEARANCE` mehr.
- Alle Ports der neuen Kette liegen aufeinander (0,01 mm); die Verbindung von `EL-0001.port[b]` zum
  90°-Bogen hängt danach am neuen Endstück; Replay bitgleich.
- Seitlicher Versatz (Wandachse 300 → 600 mm, 45°) und 90°-Etage.
- Jeder genannte Fehlercode hat einen auslösenden Test; das Doku-Beispiel validiert gegen das
  Schema und läuft wie gezeigt.

Tests: `crates/stk-place/tests/offset.rs` (5 Tests, brauchen den IFC-Worker), Einheitstests in
`offset.rs` (4). Gemeinsame Testhilfen liegen jetzt in `crates/stk-place/tests/common/mod.rs`.

## Entscheide (Auftraggeber, 15.12.2026)

1. Eingabefelder freigegeben: `element`, `from`/`to` als Achsstationen `<EL>.achse.at[mm=…]`
   (`to` optional), `height` (HeightSpec), `lateral` (LateralSpec), `fittings.offset`.

## Offene Fragen

1. **Bedeutung von `from`/`to`.** C sagt dazu nichts. Umgesetzt ist: `from … to` ist der Abschnitt,
   der ganz in der neuen Lage liegt; die Etagen liegen davor und danach. So kann man direkt «vor
   und nach dem Unterzug» angeben, und `flattest` kann den Abschnitt nicht verkürzen. Die andere
   Lesart wäre: `from`/`to` = Beginn und Ende der Etagen (Etagen innerhalb). Auftraggeber fragen.
2. Golden-Fall erst mit den Normwerten SN EN 1506 (wie Paket 21).

## Übergabenotiz

Fertig: Befehl, Schema, Doku `docs/commands/duct.offset.md`, Tests, `generated/catalog.json`.

Nicht fertig bzw. bewusst weggelassen:
- `offset_piece` (Etagenstück): kein Katalogtyp vorhanden → `E_NO_FITTING`.
- Nur runde, waagrechte Kanäle; ein Versatz je Aufruf; ein fester Winkel ausserhalb der Reihe
  ist nur über einen Katalog ohne diesen Winkel erreichbar (das Schema lässt nur 15°…90° zu).
- Kollision der Schrägstücke rechnet auf dem Hüllquader (konservativ, eher zu viele Warnungen).
- Die Bibliothek wird im Planen geöffnet (nicht im Vorbereiten), weil Typ und Grösse am
  Element hängen; das sind wenige Lesezugriffe.
- Schrägstücke tragen in `run` keinen Höhenbezug (`height: null`), das verschobene Stück den
  neuen, Element und Endstück den alten.

Annahmen: verfügbare Länge = Länge vor `from` bzw. nach `to` minus 1 mm Restkanal; beide Etagen
haben denselben Winkel.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place`.
