# Paket 73: Hersteller-IFC als Katalogteile (`library from-ifc`) und `ahu.place`

Ziel (Auftraggeber 16.12.2026): Hersteller-IFCs (MEPcontent, zuerst Zehnder) einbauen, damit echte
Geräte mit ihren Anschlüssen platziert und im Plan gezeigt werden können.

## Umfang

- Worker-Methode `products` (workers/stk-ifcd): je Element mit Ports Klasse, Eigenschaftssätze,
  Hüllquader (Geometrie im Elementsystem) und Ports (Lage, z-Achse, FlowDirection, PredefinedType)
  in mm. Der Worker parst nur.
- Abbildung im Kern `stk_ifc::catalog::to_catalog` → Katalogformat v0, `trust: untrusted`.
  Regeln und Annahmen stehen im Moduldoc; jede Annahme erscheint im Bericht.
- Befehlszeile `struktura library from-ifc --out <katalog.json> --key <präfix> … <ifc…>`;
  übernommen wird der Katalog wie jeder andere mit `library import` / `library.import`. Kein neuer
  Registerbefehl für die Umwandlung (Werkzeug wie `library lint`).
- `ahu.place` (Register: I2, `lueftung_planen`; Felder von Claude festgelegt, Auftrag «alles
  selber»): Gerät frei an einen Punkt, Zuordnung Anschluss → Teilsystem in Komponente
  `ahu.systems`. Kurz-ID `GR`.
- Plan: Geräte mit Spalten `b` und `t` als Grundriss in Lage und Drehung, Luftanschlüsse als Kreise
  (vertikal) oder Stutzenlinie (seitlich); Anschlüsse < 50 mm (Kondensat) bleiben weg.

## Testdaten

`fixtures/ifc/hersteller/geraet-synthetisch.ifc` ist frei erfunden und mit `make_geraet.py`
erzeugt; `fixtures/catalogs/test-geraete.json` ist dessen Umwandlung. MEPcontent-Dateien tragen
«© Trimble Europe BV» ohne offene Lizenz und kommen **nicht** ins Repo.

## Übergabenotiz

Fertig:
- 95 Zehnder-IFCs umgewandelt (ausserhalb des Repos): 49 Typen, 46 Dateien ohne Ports (Durchlässe
  CLD/VIA, Ventile Luna, ComfoAir SL220, CLRF-Bögen) nicht übernommen. Laufzeit 77 s.
- Import in eine Bürobibliothek: 49/49 Typen ohne Abweisung.
- Beispielplan mit ComfoAir Q350 E R (Grundriss 725 × 581 mm, vier Stutzen Ø160, Position «Gerät
  Zehnder ComfoAir Q350 E R»).

Annahmen (im Bericht je Datei sichtbar):
- Anschlussnormale = z-Achse des Ports, bei `SINK` umgekehrt (MEPcontent/Revit legen z in
  Strömungsrichtung). An allen geprüften Geräten stimmt das mit der Geometrie überein.
- Ports ohne Portart: `SOURCEANDSINK` neben gerichteten Ports = Strom; unterstes Zehntel bei
  vorhandenem «Drain Diameter» = Kondensat; zwei «Luft»-Ports enger als 0,9 × Ø = Rohranschlüsse
  (Flatpower: Wasser am Register).
- Je Datei nur das Element mit den meisten Ports (ComfoVar «+Silencer»: Schalldämpfer fehlt).

Nicht fertig / Befunde:
- ComfoAir Flex: 5 «Luft»-Ports, einer davon vermutlich Kondensat oben – prüfen.
- ComfoVar CAV DN125: IFC nennt «Duct Diameter» 160 (Bericht warnt «Name nennt DN 125»).
- Rollen der Stutzen (AUL/FOL/ZUL/ABL) stehen nicht im IFC; die Zuordnung macht `ahu.place
  systems` von Hand.
- Durchlässe von MEPcontent haben keine Ports → nicht als Katalogteile nutzbar.

Prüfen: `cargo test -p stk-ifc --lib catalog`, `cargo test -p stk-adapters --test from_ifc`,
`cargo test -p stk-place --test plan_pdf` (mit `STK_IFCD_PYTHON`).

## Nachtrag Paket 74: Gerät detaillierter (Feedback Auftraggeber 16.12.: «auf unseren Plänen ist es detaillierter»)

Vorbild: Montagepläne 288_EG_LUE (ComfoAir 180). Umgesetzt:
- Gerätekörper grau gefüllt mit schwarzer Kontur.
- Stutzen von oben als Doppelkreis in der Farbe des zugeordneten Teilsystems (`ahu.systems`) mit
  Mittelkreuz: ZUL rot, ABL gelb, AUL grün, FOL blau (FOL vorher braun, jetzt wie im Vorbild blau).
- Beschriftungskasten rechts neben dem Gerät mit Hinweisstrich: «Lüftungsgerät», «Fabrikat …»,
  «Typ …», «Volumenstrom …» (aus `design.flow`). Er ersetzt beim Gerät den Positionskreis; die
  Positionstabelle führt das Gerät weiter.

## Nachtrag Paket 75: Kanäle am Gerät, Kasten am freien Platz

Geprüft: Kanal unter der Decke + `connector.connect` von einem Gerätestutzen (oben, +z) ergibt eine
L-Verbindung mit senkrechtem Stück, Bogen und Nippel – kein neuer Befehl nötig. Beispiel mit vier
Strängen ZUL/ABL/AUL/FOL an einer ComfoAir Q350 (ausserhalb Repo). Der Gerätekasten überdeckte dabei
Kanäle; er sucht jetzt den ersten freien Platz (rechts, unten bündig links/mittig/rechts, links,
oben) gegen Wände, Kanäle, Formstücke, Masse und Beschriftungen.

## Nachtrag Paket 76: Freistellen im Plan

- Raumstempel: `planstil::room_stamp_at` sucht im Raum eine Stelle, die kein Kanal, Formstück,
  Bauteil, Mass, Hinweis oder Gerätekasten belegt (oben mittig, dann zeilenweise nach unten,
  je mittig/links/rechts). Ist alles belegt, bleibt er oben mittig.
- Masse Wand→Achse: Messpunkt auf einem Drittel, sonst zwei Drittel, Mitte, Sechstel, fünf
  Sechstel – der erste, an dem Masslinie und Zahl keine Beschriftung, keinen Gerätekasten und
  kein anderes Mass überdecken. Masse werden deshalb nach den Positionen/Kästen gesetzt.
- Gerätekasten: zweite Runde mit engem Abstand (2,5 mm Papier); ist alles belegt, die Lage
  mit der kleinsten überdeckten Fläche statt «rechts».
- Prüfen: Unit-Tests `room_stamp_avoids_ducts`, `wall_dimension_moves_off_labels`.

## Nachtrag Paket 77: Massketten

- `planstil::wall_chains`: Parallele Stränge, deren nächste Wandfläche dieselbe ist und die die
  Messlinie kreuzen, bekommen eine gemeinsame Kette Wand → Achse 1 → Achse 2 … statt mehrerer
  Einzelmasse. Messpunkt wie bisher (Drittel, sonst freie Stelle); jeder Strang wird einmal
  vermasst. Vorbild: Montagepläne (MON), Masse in mm ohne Einheit, blau.
- Prüfen: Unit-Test `parallel_runs_share_one_chain` (300 + 400).

## Nachtrag Paket 78: Höhenangabe am Durchlass

- Durchlässe unter einer Decke der Referenz bekommen einen Kasten «OK= -250mm UKD» mit
  Hinweisstrich (Oberkante Durchlass = höchster Port, ab Unterkante der nächsten Decke darüber;
  liegt die Oberkante in der Decke, zählt diese). Ohne Decke über dem Durchlass kein Kasten.
- Kästen (Gerät, Höhe) weichen auch den Flächen anderer Kästen aus; Kastenbreite 0,6 × Schrifthöhe
  je Zeichen.
- Prüfen: `terminal_height_below_ceiling`, Unit-Test `ukd_text_signs`.

## Nachtrag Paket 79: Bogen nach oben/unten, Steigleitungen

- Bögen, deren einer Port im Grundriss auf dem Scheitel und höher/tiefer liegt, bekommen einen
  Kasten «Bogen nach oben» bzw. «Bogen nach unten» mit Hinweisstrich (wie in Montageplänen).
  Steht der senkrechte Schenkel über einem Gerät oder Durchlass, entfällt der Hinweis.
- Senkrechte Kanäle/Rohre (Steigleitungen) erscheinen in jedem Geschoss, das sie durchqueren,
  als Kreis in Teilsystemfarbe mit Diagonale, ohne Beschriftung und ohne Mass.
- Offen: Etagenbögen (15°/30°/45°) bekommen noch keinen Hinweis.
- Prüfen: `vertical_bend_gets_note`.

## Nachtrag Paket 80: Wandschraffur

- Geschnittene Wände (eigene und Referenz) im Grundriss: Schraffur 45°, Abstand 1,5 mm auf dem
  Papier, Strich 0,1 mm grau, auf den Wandumriss beschnitten (`planstil::hatch`).
- Prüfen: Unit-Test `hatch_clips_to_wall`, Zusicherung in `vertical_bend_gets_note`.

## Nachtrag Paket 81: Schreibweisen aus den Plänen des Auftraggebers

Ausgelesen aus den Lüftungsplänen im Projektordner (288_*_LUE, A-003324_MON/AUS_TLU_*; nur die
Schreibweisen, keine Inhalte ins Repo):
- Steigleitungen: Doppelkreis, Kasten «FOL / AUL (n.u./n.o.)» – Teilsystem-Arten in der Reihenfolge
  ZUL, ABL, FOL, AUL, dann (n.u.), (n.o.) oder (n.u./n.o.). Nahe Steigleitungen (≤ 1 m) mit gleicher
  Richtung teilen sich einen Kasten. «Verlässt das Geschoss» = unter FBOK oder über der Decke
  (nächstes Geschoss, beim obersten die Oberkante der eigenen Wände).
- Durchlasshöhe: «OK= -30mm UKD», bündig «OK=UKD» (beides in den Plänen); darüber «OK= 15mm UKD»
  (Pläne schreiben «OK= 15UKD», mm ergänzt wie bei den negativen Werten).
- «Bogen nach oben/unten» nur noch, wenn der senkrechte Schenkel im Geschoss bleibt.
- Prüfen: `riser_gets_note`, `vertical_bend_inside_level_gets_note`, Unit-Test `ukd_text_signs`.

## Nachtrag Paket 82: «Ø 160», Dämmkasten

Aus den Plänen des Auftraggebers (A-003224_EIN, A-003324_MON Steigzone):
- Durchmesser mit Leerzeichen: «Ø 90», «Ø 160» (Kanalbeschriftung und Durchlass).
- Gedämmte Stränge: Kasten «Thermisch 50mm» mit Hinweisstrich (bei 85 % des längsten
  Abschnitts). Art aus dem Dämmtyp: «therm»/«wärme» → Thermisch, «brand» → Brandschutz,
  «schall»/«akust» → Schall, sonst «Dämmung».
- Kanalbeschriftung steht über der Dämmung; Raumstempel hält etwas Abstand zu Linien.
- Nicht übernommen: «Reduktion 150/110 mm», «ABL 136m3/h», «Iso: 10mm» stehen in den
  Architektenplänen (grau, Bodenabläufe/Bauteile), nicht in den Lüftungsplänen.
- Prüfen: `insulated_run_gets_note`, Unit-Test `axis_point_on_longest_segment`.

## Nachtrag Paket 83: Positionskästen

- Statt einer Positionstabelle (Pos/Art/Fabrikat/Typ/Grösse/Menge) steht über dem Plankopf je
  Position ein Kreis mit Nummer und ein Kasten «Art: / Fabrikat: / Typ: / Menge: 2 Stk.», wie im
  Montageplan A-003324 MON DG.1. Spalten zu zwei Kästen, unten beginnend, von rechts nach links.
  Die Grösse steht hinter dem Typ, wenn sie nicht schon im Typnamen steckt.
- Prüfen: `parts_get_position_numbers_and_table`.

### Nachtrag Paket 84: Flexrohr-Beschriftung wie im Einlageplan

Vorbild: Einlageplan OG01 (A-003224 EIN): Flexrohre tragen nur «Ø 90», kurz vor dem Rohrende ein
schräger Strich über das Rohr, von dort eine Hinweislinie quer zum Rohr, der Text steht auf der
Linie. `planstil::flex_label` zeichnet das für Flexrohre (`is_flex`) statt der Kanalbeschriftung
«Ø … UK …»; der Strich liegt 1,5·d vor dem Achsende (höchstens Mitte des letzten Abschnitts), die
Schrift läuft nach rechts oder nach oben. Prüfung: Unit-Test `flex_label_on_leader_across_pipe`.
Annahme: Das Achsende ist das Durchlass-Ende (so legt der Planer das Flexrohr an).

### Nachtrag Paket 85: Zeichnung frei von Plankopf und Positionskästen

Bisher lag die Zeichnung mittig auf dem Blatt und konnte unter Plankopf und Positionskästen
laufen. Jetzt reserviert `pdf::reserved` die Ecke unten rechts (Plankopf 180 mm, Positionskästen
darüber), `pdf::place_drawing` setzt die Zeichnung mittig in die freie Fläche darüber oder links
davon (wo mehr Luft bleibt). Ohne `paper` wählt `pdf.export` das kleinste Format, auf dem das
frei geht; ein zu kleines `paper` gibt wie bisher `E_VALIDATION` auf `/paper`, der Hinweis nennt
das passende Format. Prüfung: Unit-Tests `drawing_stays_clear_of_title_block`,
`tall_drawing_goes_left_of_position_boxes`.

### Nachtrag Paket 86: Positionskästen links neben dem Plankopf

Vorbild: Montageplan DG.1 (A-003324 MON): Die Positionskästen stehen links neben dem Plankopf,
je Spalte zwei (ungerade Nummer oben), Spalten von links nach rechts, die untere Reihe auf Höhe
des Plankopfs. `pdf::pos_layout` legt sie so; reicht die Breite nicht, beginnt darüber eine neue
Doppelreihe; ist neben dem Plankopf kein Platz (A4), stehen sie über ihm. `pdf::reserved` nimmt
die Fläche aus der Zeichenfläche (Paket 85). Prüfung: Unit-Tests
`position_boxes_left_of_title_block_column_wise`, `position_boxes_wrap_into_a_band_above`.
### Nachtrag Paket 87: Klappen und Regler wie in der Legende der Montagepläne

Vorbild: Legende «Bauteile Eckig / Rund» im Montageplan Steigzone (A-003324 MON): BSK rot mit
Antriebskasten, VAV/CAV mit Keil, Trennstrich und Reglerzeichen (VAV mit Schrägstrich), SD als
Kasten (rund mit Stutzen und Achse), DK mit Doppelstrich und Handhebel; rund jeweils mit Kreis.
`planstil::inline_kind` bestimmt die Art aus der `part.place`-Kategorie (`fire_damper`, `vav`,
`silencer`, `damper`) und dem Typnamen, `planstil::inline_symbol` zeichnet sie längs der Achse
zwischen den Anschlüssen (Baulänge × Ø). Die Spalte «Art» der Positionskästen nennt die
Legendenbezeichnung (z. B. «Brandschutzklappe»); BSK und DK desselben Typs sind damit zwei
Positionen. Prüfung: `inline_symbols_follow_duct_axis`, `dampers_drawn_like_legend`.
Offen: Der Antriebskasten liegt immer links der Flussrichtung; eine Angabe der Antriebsseite
fehlt im Modell.

### Nachtrag Paket 88: Windows-Testversion für Claude Desktop

Der Auftraggeber will Struktura selbst ausprobieren. Es gibt noch keine UI; die Testversion
verbindet Claude Desktop über MCP (stdio) mit einem Testprojekt. CI-Job `windows-test`
(`.github/workflows/windows-test.yml`) baut `struktura.exe` unter Windows und legt das Artefakt
`struktura-windows-test` an: Programm, Testkataloge, `start.cmds.jsonl` (EG mit 4 Räumen, 1.OG,
Anlage mit ZUL/ABL/AUL/FOL), `einrichten.ps1`, `plan-pdf.ps1`, `LIESMICH.md`. Die Probe im Job
richtet unter Windows PowerShell 5.1 ein, spricht mit `scripts/windows/mcp-probe.py` wie Claude
Desktop über stdio (Kanal + BSK) und schreibt die PDFs.
Annahmen: Zugang `agent`/`uebernehmen`/`ausfuehren`, Profil `platzieren` (≤ 60 Tools, K02;
übrige Befehle über `command_execute`). PDF schreibt nur der Mensch (`plan-pdf.ps1` über
`struktura call`), weil `pdf.export` von Agenten eine Bestätigung verlangt (Z14 d) und es
noch keinen Posteingang gibt. IFC-Import braucht Python/IfcOpenShell und fehlt in der Testversion.
Nachtrag: `struktura call` nimmt die Eingabe auch als `@datei.json` (UTF-8, BOM erlaubt), weil
Windows PowerShell 5.1 beim Aufruf die Anführungszeichen im JSON verliert; die PowerShell-Skripte
sind UTF-8 mit BOM, sonst liest 5.1 die Umlaute falsch.
### Nachtrag Paket 89: Fortluft braun wie in der Farblegende

Entscheid des Auftraggebers (17.12.2026, «braun legende»): FOL wird wie in der Farblegende der
Montagepläne braun gezeichnet (Strich #993300, Füllung #cc9980), nicht blau wie in einzelnen
Grundrissen. Prüfung: `exhaust_air_brown_like_legend`.
### Nachtrag Paket 90: Strichstärken, Strichmuster und Füllfarben wie in den Büroplänen

Werte aus der Bauteil-Recherche (`/mnt/project-files/bim-cad/recherche-bauteile/KATALOG.md` §2.1,
§2.2, gemessen in den MON-Plänen): Kontur 0,34 mm, Achse und Klappensymbole 0,21 mm, Dämmung
0,17 mm; Strichpunkt 1,6/0,4/Punkt/0,4 mm, gestrichelt 0,35/0,39 mm; Füllung MON pastell ZUL
#F5A3A3, ABL #F4E3A2, AUL #99FF99 (FOL braun nach Paket 89). Testerwartung der ZUL-Füllfarbe im
PDF auf den neuen Wert gesetzt (neues Verhalten, keine Lockerung).

### Nachtrag Paket 91: Luftpfeile am Durchlass

Vorbild: Montagepläne GG/EG (Recherche Teil A §4.1): neben jedem Durchlass ein Luftpfeil mit
Zickzack im Schaft und gefüllter Spitze, 5 mm Papier, 0,34 mm; Zuluft rosa #FFABAB vom
Durchlass weg in den Raum, Abluft hellgelb #FEEDA9 zum Durchlass hin. `planstil::into_room`
nimmt die Richtung weg von der nächsten Wandfläche; liegt dort Text oder ein Kasten, dreht der
Pfeil um 90° bzw. 180°. Andere Luftarten bekommen keinen Pfeil. Prüfung:
`air_arrow_points_into_room_for_supply_and_back_for_extract`, `terminal_drawn_black_with_diameter`.

## Nachtrag Paket 92 – Durchlässe wie in den Montageplänen

- Tellerventil (Durchlass ohne Frontplatte `b` im Katalog): schwarze Scheibe Ø 1,5 × d, Kern Ø d hellblau
  (#C2D4E8) mit schwarzem Achsenkreuz (Recherche KATALOG §3 Nr. 15).
- Durchlass mit Frontplatte: schwarzes Gehäuse wie bisher, dazu der Anschlusskreis Ø d hell (Nr. 14).
- SVG: Schrifthöhe des Planstils als Inline-Stil `style="font-size:…px"`; das Stylesheet `text{font:…}`
  überschrieb das Attribut, im Browser waren Beschriftungen zu gross. PDF unverändert.
- Prüfen: `cargo test -p stk-place` (plate_valve_black_ring_light_blue_core_with_axis_cross,
  terminal_drawn_black_with_diameter).

## Nachtrag Paket 94 – Klappen Variante B (Entscheid Auftraggeber 17.12.)

- Der Auftraggeber hat am 17.12. aus dem Vergleichsbild Variante B gewählt. Klappen, Regler und Schalldämpfer
  sind deshalb grau gefüllt (`fill-device`) und haben statt des Positionskreises einen Kasten mit Hersteller
  und «Typ Ø Grösse», wie im Büro-Ausführungsplan. Die Positionskästen beim Plankopf führen sie weiter.
- Prüfen: `cargo test -p stk-place` (dampers_drawn_like_legend, inline_symbols_follow_duct_axis).

## Nachtrag Paket 96 – Rückschlag- und Jalousieklappe

- Für beide gibt es keine Bürovorlage. Der Auftraggeber hat am 17.12. den Vorschlag im Stil der Legende freigegeben
  (Bild: Projektordner beispiele/vorschlag-rueckschlag-jalousieklappe.png).
- Rückschlagklappe: Das Blatt hängt oben am Drehpunkt und steht schräg in Richtung a → b, unten ist ein Anschlag,
  unter dem Kasten zeigt ein Pfeil die Durchlassrichtung.
- Jalousieklappe: drei Lamellen mit Drehpunkt, Gestänge, Antriebskästchen unten.
- Rund: zusätzlich der Kreis. Erkennung über den Typschlüssel bzw. -namen (rückschlag/check/non-return,
  jalousie/glieder/lamellen/multi-blade) bei damper, valve oder other.
## Nachtrag Paket 95 – Claude Desktop (Store) liest Claude-Data

- Test auf dem PC des Auftraggebers (17.12.): Die Store-App 19.x liest `%LOCALAPPDATA%\Claude-Data\claude_<id>\claude_desktop_config.json`
  und nicht mehr `%APPDATA%\Claude`. einrichten.ps1 trägt jetzt auch dort ein. Die erste Sicherung `.vor-struktura` bleibt erhalten.
- Antworten mit Dateipfad (pdf.export u. a.) zeigen keinen Windows-Präfix `\\?\` mehr (`plain_path`).
## Nachtrag Paket 97 – Hersteller-IFCs als Grössenreihen, eckige Anschlüsse

- `library from-ifc` fasst Dateien desselben Artikels zu einem Typ mit einer Zeile je Grösse zusammen. Port-Lagen,
  die je Grösse wechseln, stehen in Spalten `p<port>_<achse>`. Eine Grösse am Namensende («VCR-DW-160») zählt
  zur Reihe «VCR-DW».
- Eckige Anschlüsse: Gibt es keinen Ø, aber Breite/Höhe (Plenum/Duct/Connection Width/Height), wird der Port `rect`
  mit den Spalten `kb` × `kh`, die Grösse heisst z. B. `1000x200`.
- Ø-Suche: Die Nennweite («Nominal Diameter 1», «Connection Diameter») kommt vor «Diameter», denn das ist bei
  Air-Concepts VSR-DW der Dämm-Ø und bei Brink Flair der Ablauf.
- Port-Heuristik: Nur gleich gerichtete, nahe Paare werden Rohranschlüsse. Ungetypte Ports tief im Inneren
  (Messstutzen) fallen weg, und der Bericht nennt sie.
- Plan: Klappen und Regler aus Herstellerkatalogen zeichnen das Legendensymbol, nicht den Gerätegrundriss.
- Lauf am 17.12. auf den 533 MEPcontent-IFCs: 114 Typen mit 415 Grössen (Air-Concepts 12/313, Zehnder 49,
  Brink 31, Orcon 22), alle mit `library import` angenommen. Ohne Ports und darum nicht übernommen: Siegenia,
  Renson, Frico und ein Teil von Zehnder/Brink. Die Kataloge liegen nur im Projektordner (Lizenz Trimble),
  nicht im Repo.

## Nachtrag Paket 98 – TROX über VDI 3805

- `struktura library from-vdi3805 --out <katalog.json> --key <präfix> <datei.vdi>` liest VDI-3805-Dateien in Latin-1 oder UTF-8.
  Je Produkt (Satz 110) entsteht ein Kanalbauteil mit Endanschlüssen bei x = 0 und x = L, eckig B × H oder rund DN.
  Welche Felder der Grössenzeile (700) bzw. des Untersatzes (730) B, H, L, DN sind, steht in der Geometrie-Funktion (610)
  als `X=VDIRWert('700',I70,n)`. Die Funktion selbst wird nicht ausgeführt.
- Hat eine Grösse mehrere Baulängen (FK-K90 L=375/500), gibt es je Länge einen Typ.
- Lauf am 17.12.: Blatt 16 ergibt 7 Typen mit 579 Grössen, Blatt 35 ergibt 14 Typen mit 221 Grössen. Nicht übernommen, weil L nicht
  als Tabellenfeld vorliegt: FKRS-EU, RNS, VFC, VMR, VFR, LVC, VAV-Silent. Blatt 10 (Filter) und 14 (Schalldämpfer, Kulissen) fehlen noch.
  Die Kataloge liegen im Projektordner, nicht im Repo.

## Nachtrag Paket 99 – Auswahllisten 710.xx (Rohr-Schalldämpfer)

- `library from-vdi3805` liest Auswahllisten `710.xx` (z. B. `Laenge=VDIRWert('700',I70,'710.03',0,3)`):
  jede wählbare Baulänge wird übernommen; hat eine Grösse mehrere Längen, entsteht je Länge ein Typ.
- Mehrere Ausführungen mit gleicher Grösse (Zeilenbezeichnung «CA100/125» und «CA050/125»,
  Dämmdicke 100/50 mm) werden eigene Typen («CA100 L=500»). Schalldämpfer erhalten die Kategorie
  `equipment` statt `damper`; der Plan zeigt das SD-Symbol über den Gruppennamen.
- Querschnitt aus Auswahllisten (Kulissen-Schalldämpfer MSA/XSA/MKA/XKA: Breiten × Höhen × Längen
  frei in Stufen) wird gemeldet und nicht übernommen, weil die Grössenliste zu gross würde.
- Blatt 10 (Filter) liegt in einer älteren Fassung ohne Geometriefunktion 610 vor; die Feldbedeutung
  steht nicht in der Datei, darum keine Umwandlung (nicht raten).
- Beschriftungskästen: sind alle nahen Lagen belegt, weicht der Kasten weiter aus (16/24/32 × Massstab);
  der Hinweisstrich zählt beim Ausweichen mit.
- Prüfen: `cargo test -p stk-library --lib vdi3805` und `cargo test -p stk-place --lib device_label`.
- TROX Blatt 14 → 29 Typen / 217 Grössen (nur im Projektordner, nicht im Repo).

## Nachtrag Paket 100 – view.render_svg zeichnet standardmässig den Plan

- Befund 17.12.: Claude Desktop rief `view_render_svg` ohne `style` auf und zeigte dem Auftraggeber
  die einlinige Prüfansicht (grüne Räume, Wand-IDs, Kanal als blaue Linie) als «Plan».
- Neu: ohne `style` gilt `plan` (Planstil 1:50 wie `pdf.export`); `schema` nur noch ausdrücklich.
  Die Feldbeschreibung im Schema sagt Agenten, welches Bild sie Menschen zeigen.
- Befund BSK: Die Windows-Testversion enthält nur die Testkataloge `fixtures/catalogs/test-*.json`,
  darin gibt es keine Brandschutzklappe. Hersteller-Kataloge (TROX, MEPcontent) dürfen nicht ins
  Repo; sie liegen im Projektordner und werden über den Ordner `kataloge` der Testversion eingelesen.
- Prüfen: `cargo test -p stk-place --test plan_pdf plan_counts_and_svg_show_space_and_walls`.
