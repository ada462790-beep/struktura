# Paket 24 (Welle B): `part.place` – Bauteile setzen

Status: fertig zur Prüfung; offen nur Normwerte und echte Herstellerkataloge

## Inhalt

`part.place` nach C §6.0.5 (Schema wortgleich):

- `insert_into`: Bauteil in einen geraden Kanal einsetzen. Der Kanal wird gekürzt, der Rest wird ein
  neues Element, Verbinder nach A13 (male in female direkt, female an female Nippel). Verbindungen
  am alten Kanalende wandern an das Reststück.
- `connector`: ersten Port des Bauteils an einen offenen Port stecken.
- `point`: Bezugspunkt des Typs an einen Punkt, Höhe über HeightSpec (`bottom`; `top`/`axis` mit
  Bauhöhe `h`), Drehung um die Senkrechte, `host` als Feld.
- Lage der Ports aus der Port-Schablone des Katalogtyps (`frame.position` mit Spaltenwerten,
  `frame.direction`), Kurz-ID-Präfix nach R11 (DL, BK, VR, SD, sonst AR).
- Kern: `resolve` nimmt jetzt auch die UUID einer Entität an (A07, C §1.3); bisher nur Kurz-ID
  und `kategorie:name`.
- Testkatalog `fixtures/catalogs/test-bauteile.json` (Klappe, Schalldämpfer mit Muffenenden,
  Deckendurchlass; erfundene Masse, `untrusted`).

## Abnahme

- Klappe Ø 250 mittig bei 2000 mm in einen Kanal: Kanal endet bei 2850, Reststück ab 3150,
  direkt gesteckt, 2 neu und 1 geändert, Replay bitgleich.
- Schalldämpfer mit female-Enden in den Leitbeispiel-Kanal: zwei Nippel, die Verbindung zum Bogen
  hängt danach am Reststück.
- Durchlass an einem Kanalende (Port auf Port) und frei an Achse B/2 mit «UK 600 mm unter UK
  Rohdecke» → Stutzen auf +13'050; mit `top` und Drehung 90°.
- Jeder genannte Fehlercode hat einen auslösenden Test; das Doku-Beispiel läuft wie gezeigt.

Tests: `crates/stk-place/tests/place.rs` (5, brauchen den IFC-Worker), Einheitstests in
`place.rs` (2), UUID-Referenz in `crates/stk-core/tests/core_reads.rs`.

## Entscheide und Lesart

- **Host als Feld.** A22 nennt die Beziehung `hosts`, A20 sagt für Hosting auf Referenzobjekten
  «Feldtyp `EntityId`». Der Kern lässt Beziehungen mit Quelle in der Referenzschicht nicht zu
  (schreibgeschützt). Umgesetzt ist deshalb A20: `placement.host` = EntityId. Für eigene Hosts
  (Abhangdecke, eigene Wand) wäre `hosts` möglich; das kommt mit den eigenen Hosts.

## Offene Fragen

1. Golden-Fall erst mit echten Katalogdaten (Herstellerkatalog bzw. SN EN 1506).

## Übergabenotiz

Fertig: Befehl, Doku `docs/commands/part.place.md`, Tests, `generated/catalog.json`.

Nicht fertig bzw. bewusst weggelassen:
- `anchor: install_reference` (Brandschutzklappe bündig in der Wand), Dämmung an Bauteilen,
  eckige Ports, Muffe/Flanschpaar (male an male → `E_NO_FITTING`).
- Kollision des Bauteilkörpers (es gibt noch keine Körpergeometrie aus dem Katalog) und
  `W_STRAIGHT_RUN` für Volumenstromregler.
- Teilen eines Kanals hinter einem Sattelabzweig wird mit `E_DOES_NOT_FIT` abgelehnt.
- `point` mit Abhangdecke als Host (`AD-….raster…`) braucht eigene Abhangdecken.

Annahmen: Bauteile mit zwei Ports haben `port[a]` und `port[b]` als erste zwei Ports der
Schablone; bei `connector` zählt der erste Port. Ohne `system` gehört ein frei gesetztes Bauteil
zu keinem Teilsystem (Hinweis in `notes`).

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place -p stk-core`.
