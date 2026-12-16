# Paket 20: G2-Korpus-Prototyp und Geschwindigkeitsmessung

Status: Teilergebnis, Offene Fragen beim Auftraggeber
Woche (Vollzeit): 10–12

## Inhalt

**G2-Korpus-Prototyp und Geschwindigkeitsmessung:** Netzrekonstruktion auf dem Korpus des Auftraggebers (Z17-Teilmessung); Auswertung Z49 über die Pakete 5–19 (Tage je Befehl mit DoD)

## Abnahme

Z17-Teilwerte gemessen; Bottom-up-Schätzung I1 mit Unsicherheitsband ersetzt die Annahme in R2.2

## Kurzfassung (15.12.2026)

- **Z17 ist mit diesem Korpus nicht messbar.** Die Dateien enthalten kein Lüftungsnetz: Es gibt
  keine Kanäle, Formstücke oder Anschlüsse (`IfcDuctSegment`, `IfcDuctFitting`,
  `IfcDistributionPort` = 0). Für Z17 braucht es Haustechnik-Exporte aus mindestens 3 von 4
  Autorenwerkzeugen (Offene Frage 1).
- **Der Referenzimport trägt echte Dateien.** 47,5 MB in 33 s, 16'106 Objekte, keine Abstürze.
  Dabei kamen sechs Befunde zutage (B1–B6), drei davon wichtig für das Platzieren.
- **Z49:** 28 von 86 I1-Befehlen sind implementiert, jeder mit Registereintrag, Makro-Prüfung,
  Doku und Tests. Das geschah in rund 18 Stunden Kalenderzeit (14.12. 18:51 bis 15.12. 13:03),
  Infrastruktur eingerechnet. «Volle DoD» lässt sich nicht maschinell bestätigen, weil
  `cargo xtask dod` noch fehlt. Die Schätzung für I1 steht unten; R2.2 ändere ich nicht ohne
  Auftrag (Offene Frage 3).

## Nachtrag 16.12.: Z17-Teilmessung an einem Nova-Kanalnetz

Der Auftraggeber hat einen IFC-Export eines echten Lüftungsprojekts aus Trimble Nova geliefert
(K5) sowie einen DXF-Grundriss desselben Projekts (K6). Damit ist Z17 erstmals messbar, **aber nur
für ein Autorenwerkzeug** (Gate: 3 von 4).

**Ergebnis Nova (K5):** Querschnitt, Systemzuordnung, Formstücktyp und ζ-Parameter liegen weit
über den Teilzielen. Die Topologie fällt durch: Nur 58,9 % der Bauteile haben alle erwarteten
Ports verbunden. Ohne Nacharbeit sind deshalb nur **6,7 %** der Teilstrecken rechenbar; ohne das
Topologie-Kriterium wären es **96,7 %**. Die Geometrieprobe (B9) zeigt: Ein grosser Teil der
fehlenden Verbindungen ist auch in der Geometrie offen, also ein Zustand des Modells und kein
Exportfehler. Ob das Modell fertig ist, weiss nur der Auftraggeber (Offene Frage 5). Ein
belastbarer Z17-Wert für Nova braucht deshalb ein abgeschlossenes Netz.

| Teilmessgrösse (Z17) | Ziel | Nova K5 |
|---|---|---|
| Topologie, je Bauteil (alle erwarteten Ports verbunden) | ≥ 95 % | **58,9 %** |
| Topologie, je Teilstrecke | – | 6,9 % |
| Querschnitt (Ø oder Seite 1/2), je Bauteil | – | 98,5 % |
| Systemzuordnung (`IfcSystem` Luftart), je Bauteil | – | 99,4 % |
| Formstücktyp (`PredefinedType` ζ-fähig) | ≥ 90 % | 100 % |
| ζ-Parameter Formstücke (Bogen: Winkel+Radius+Grösse; Abzweig: Ø Haupt/Abzweig+Winkel; Übergang: beide Grössen+Länge) | ≥ 80 % | 97,8 % |
| Teilstrecken ohne Nacharbeit rechenbar (alle Kriterien) | ≥ 75 % | **6,7 %** |
| Teilstrecken rechenbar ohne Topologie-Kriterium | – | 96,7 % |

**Messverfahren (Prototyp, IfcOpenShell, ausserhalb des Repos):** Netzbauteile = Kanal, Formstück,
Durchlass, Schalldämpfer, Gerät, Rohr. Graph aus `IfcRelConnectsPortToElement` und
`IfcRelConnectsPorts`. Erwartete Ports: Zweitore 2, Abzweig 3, Enddeckel und Durchlass 1, Gerät 4.
Knoten sind Abzweig, Enddeckel, Durchlass, Gerät und Kanäle mit Sattelstutzen (> 2 Ports); die
übrigen Bauteile bilden zusammenhängende Teilstrecken (390). Eine Teilstrecke ist rechenbar, wenn
alle ihre Bauteile und Randknoten jedes Kriterium erfüllen. Laufzeit der Messung 0,8 s.

**Kennwerte K5:** 1'305 Netzbauteile (772 Kanäle, davon 145 flexibel; 496 Formstücke: 329 Bögen,
75 Enddeckel/Böden, 35 Übergänge, 31 Verbinder, 26 Abzweige), 26 Durchlässe, 2 Schalldämpfer,
1 Lüftungsgerät, 2'050 Ports, 1'025 Verbindungen, 11 Systeme. Verbundene Ports liegen exakt
aufeinander (Abweichung max. 0,6 mm). Das Netz zerfällt über die Ports in **282 Teile**, davon
84 einzelne Bauteile; das grösste Teil hat 52 Bauteile.

| Messung | Ergebnis |
|---|---|
| `ifc.inspect` K5 (31,8 MB) | 0,84 s (Debug-Build) |
| `ifc.import` K5 Referenz | 12,5 s (Debug-Build), 1'457 Entitäten, eine Warnung `W_IFC_NO_SPACES` |
| Geometrische Reparatur: zwei Bauteile mit fehlendem Port berühren sich (≤ 3 mm) | schliesst nur 31 von 606 fehlenden Ports |
| Abstand offener Bauteile zum nächsten fremden Bauteil | < 10 mm: 229, 10–50 mm: 117, 50–200 mm: 113, > 200 mm: 32 (von 491) |

| Nr. | Befund | Folge |
|---|---|---|
| B9 | **Verbindungen fehlen, meist auch in der Geometrie.** 606 erwartete Ports fehlen ganz (nicht offen, sondern nicht vorhanden): 281 an starren Kanälen, 116 an Bögen, 62 an Flexrohren, 22 an Abzweigen. Wo Ports exportiert sind, stimmen sie. Geometrieprobe über die offenen Ringe der Netze (746 freie Enden): 311 haben im Umkreis von 60 mm kein Bauteil (offen auch in der Geometrie), 137 enden an einem portlosen `IfcProxy`, rund 105 berühren ein nicht verbundenes Netzbauteil (rekonstruierbar), der Rest liegt an bereits verbundenen Nachbarn (Ringe an Steckverbindungen). Stirnseitiger Abgleich (≤ 15 mm, gegenläufig, gleicher Ø) findet nur 13 Paare. | Eine Rekonstruktion über Geometrie (`network.reconstruct`, I2) hebt die Topologie hier nur auf rund 65–70 %. Für einen belastbaren Wert braucht es ein abgeschlossenes Netz (Offene Frage 5) |
| B10 | **Teile ohne Ports neben offenen Enden.** 155 von 346 offenen Bauteilen mit Nachbar < 50 mm liegen an einem `IfcProxy` (System «Geometrie», 245 Stück, ohne Psets und Ports). Auch die Verteilerkästen (`IfcBuildingElementProxy`, 12), die Schalldämpfer (2) und die Mess-/Regelobjekte (98) haben keine Ports. | Proxies als mögliche Bindeglieder prüfen; Verteiler und Schalldämpfer brauchen Ports aus dem Katalog (wie B4) |
| B11 | **Fachdaten sind gut.** `Pset_MEP` trägt Ø bzw. Seite 1/2, Länge, Winkel, Radius, Ø Haupt/Abzweig, Medium; Durchlässe tragen Volumenstrom, Schalldämpfer `Calc-Zeta`. Nur 11 Übergänge «Rechteck-Rund» ohne zweite Grösse und 8 Bauteile ohne System. | Abbildung `Pset_MEP` → Struktura-Typen lohnt sich; Eigenschaftsnamen sind Nova-spezifisch (Englisch mit Einheit im Namen) |
| B12 | **Geschosse und Georeferenz unbrauchbar.** Geschosshöhen gemischt relativ und absolut (0 / 2 m / 446,6 m / 455,1 m), die Georeferenz zeigt nicht in die Schweiz. Längeneinheit Meter. | wie B1/B3: Geschosszuordnung über Regel oder von Hand, `by_georef` nicht automatisch |
| B13 | **DXF-Grundriss (K6) ist reine Netzgeometrie.** AutoCAD 2010, 109'303 `3DFACE` und 884 `POINT` auf 19 Layern (je System ein Layer, z. B. `L_Zuluft`), keine Linien oder Blöcke. | Für Z17 ohne Nutzen. Als Unterlage erst mit `dxf.import` (Register: I2) |

## Korpus

Die Dateien stammen aus einem echten Projekt des Auftraggebers und liegen **nicht im Repo**,
sondern nur in den Projektdateien. Hier stehen nur Kennwerte, keine Namen, Orte oder Koordinaten.

| Kennung | Inhalt | Grösse | Hinweis |
|---|---|---|---|
| K1-a | Werkplan Holzbau (cadwork 32), Stand 1 | 46,8 MB | dreimal identisch hochgeladen |
| K1-b | Werkplan, Stand 2 | 46,9 MB | |
| K1-c | Werkplan, Stand 3 | 47,5 MB | zweimal identisch hochgeladen |
| K2 | Zehnder ComfoAir SL 220 (MEPcontent, Revit-Exporter 2017) | 0,8 MB | einzelnes Gerät |
| K3 | Zehnder Luftdurchlässe CLD/CLD-P (MEPcontent, IFC4), 3 Typen | je 0,25 MB | 5 Uploads, 3 verschieden |
| K4 | Trimble-Nova-Dateien `.n4d`/`.nbup`, 7 Stände | 0,07–1,2 MB | Nachtrag 15.12.; `.nbup` = Sicherungskopie |
| K5 | IFC4-Export Lüftungsnetz Mehrfamilienhaus (Trimble Nova 20, CoordinationView 2.0) | 31,8 MB | Nachtrag 16.12.; enthält Firmen- und Personennamen |
| K6 | DXF-Grundriss Erdgeschoss desselben Projekts (aus Nova) | 43,8 MB | Nachtrag 16.12. |

Inhalt K1-c (IFC4, ReferenceView): 8'548 `IfcMember`, 6'029 `IfcPlate`, 1'296
`IfcBuildingElementProxy`, 131 `IfcColumn`, 86 `IfcBeam`, 3 `IfcStair`, 9 Geschosse in 3
Gebäuden. Es gibt kein `IfcWall`, `IfcSlab` und kein `IfcSpace`.

## Messungen

| Messung | Ergebnis | Ziel |
|---|---|---|
| `ifc.inspect` K1 (je Datei) | 1,15–1,17 s | Z02 öffnen < 5 s: erfüllt |
| `ifc.import` K1-c (Referenz) | 33,3 s, 16'106 Entitäten, `.stk` 81 MB | Z03 150 MB < 90 s: hochgerechnet ≈ 105 s für 150 MB echten Holzbau, knapp darüber (synthetisch 42,5 s) |
| `ifc.import` K2 | 1,7 s, 4 Entitäten | – |
| `model.snap_points` auf K1-c, CLI-Aufruf mit Prozessstart und Indexbau | 116–124 ms | Z04 p95 < 50 ms gilt in der Sitzung (Index im Speicher); hier nicht gemessen |
| `ifc.import` K3 (je Typ) | 0,37–0,39 s, je 2 `IfcAirTerminal` | – |
| Symlink auf Datei ausserhalb des Projektordners | `E_PERMISSION` mit Hinweis | richtig abgewiesen |

## Befunde

| Nr. | Befund | Folge |
|---|---|---|
| B1 | **Geschosshöhen und Geometrie in verschiedenen Bezügen.** Grundstück und Gebäude liegen bei z = 446,6 m (Meereshöhe). Die Geschosse tragen ihre Höhe nur im Attribut `Elevation` (−3,5 bis 15,9 m, relativ), ihre Platzierung bleibt auf 446,6 m. Die Geometrie importieren wir in Weltkoordinaten (Unterzug UK bei 450,65 m). Geschosszuordnung nach Höhe und «Höhe ab FBOK» sind damit um 446,6 m verschoben. | Regel nötig, wie die Weltlage eines Geschosses bestimmt wird (Offene Frage 2) |
| B2 | **cadwork-Klassen sagen wenig über das Bauteil.** Wände kommen als `IfcPlate`/`IfcMember` mit Namen «Wand», Türen als Platten, Räume als `IfcBuildingElementProxy` mit Raumnamen. Nach R11 werden 15'886 von 16'106 Objekten `ifc_object` ohne Kurz-ID; Fangmerkmale für Decke und Wand (`uk`, `seite.a`) entstehen keine. | Zuordnungsregeln nach Name/Pset je Autorenwerkzeug (z. B. über `ref_model.assign_property`), sonst kein Fang an Holzbauwänden und -decken |
| B3 | **Georeferenz fehlerhaft und nicht LV95.** K1-a: `IfcMapConversion` mit Rechts-/Hochwert, aber CRS `EPSG:4326` (geografisch), x-Achse (0, 0) und Massstab 0,001. K1-b/c: UTM 32N (`EPSG:32632`), nicht LV95 (`EPSG:2056`). `ref_model.align by_georef` übernimmt beides ohne Warnung als Projektgeoreferenz. | Prüfung der MapConversion (Nullachse, geografisches CRS mit Metern, Massstab gegen Einheit) mit Warnung; Hinweis bei Nicht-LV95 |
| B4 | **Geräteexport ohne Anschlüsse.** K2 hat kein `IfcDistributionPort`; Abmessungen nur in Revit-Psets («Dimensions»: B 534, T 540, H 1938 mm). Die Georeferenz ist der Revit-Standardort (Boston). | Ports für Geräte aus dem Katalog (A25), nicht aus der IFC; `by_georef` für Herstellerobjekte nie automatisch |
| B5 | Doppelte Geschossnamen («Gartengeschoss» zweimal, je Gebäude) und drei Geschosse auf 0 mm. `level_map auto` nach Name ist damit nicht eindeutig. | Zuordnung braucht Gebäude als Schlüssel |
| B7 | **Nova-Dateien enthalten kein Kanalnetz.** K4 sind OLE-Verbunddateien (Ströme `Header`, `Version`, `Bitmap`, `Elements`); `Elements` ist ein binäres, nicht öffentlich beschriebenes Nova-Format. Lesbar sind nur Texte: Jede Datei ist ein Produktblock aus einem IFC-Import (`*IFC1`…`*IFC5`, `BlockElement`) mit je einem Zehnder-Gerät oder -Durchlass und dessen Revit-Psets; eine Datei hat zusätzlich einen Plankopf. Keine Kanal-, Formstück- oder Netzobjekte. | Z17 mit K4 nicht messbar. Nova-Dateien direkt lesen hiesse ein proprietäres Format nachbauen: nicht vorgesehen; Nova-Daten kommen über IFC-Export |
| B8 | **Luftdurchlässe ohne Anschlüsse.** K3 hat wie K2 kein `IfcDistributionPort`; Grösse nur im Typnamen («H115 mm x 90 mm»). | Bestätigt B4: Ports aus dem Katalog. Nachtrag: Der ComfoAir Q350 (MEPcontent) hat 7 `IfcDistributionPort` über `IfcRelConnectsPortToElement`; Geräteports kommen also teils mit, aber nicht verlässlich |
| B6 | `W_IFC_GEOMETRY_FALLBACK` für 3 Treppen und 1 Proxy; Zähler `warnings: 5` passt nicht zur Summe der Einträge (4 + 1 ohne Geometrie). | Zähler prüfen |

## Z49 und Schätzung I1

**Gemessen (Pakete 1–19, Solo + Claude):** 28 Befehle implementiert, 28 mit Doku, alle mit Tests
und Registerabgleich. Kalenderzeit 14.12. 18:51 bis 15.12. 13:03 (≈ 18 h), 59 Commits, dazu
Infrastruktur (Register, `.stk`, Actor, MCP, IFC-Worker, CEL, Bibliothek, Generatoren, Fixtures,
Referenzschicht, Fang, Katalog-Import).

**Was die Zahl nicht zeigt:** Der Engpass war schon in diesen zwei Tagen die Freigabe durch den
Auftraggeber: Eingabefelder, Normwerte, ADR, Golden-Hashes. Sieben Freigaben sind noch offen.
Von den 58 fehlenden I1-Befehlen sind die meisten Platzierbefehle (`duct.*`, `fitting.insert`,
`connector.connect`, Kollision auf der Montagehülle). Sie brauchen die Normmasse SN EN 1506/1505
und die UI-Parität Z48, die der Auftraggeber selbst prüft.

**Bottom-up-Schätzung I1 (VZ, Schätzung H, nicht E):**

| Annahme | optimistisch | wahrscheinlich | pessimistisch |
|---|---|---|---|
| Aufwand je Platzierbefehl gegenüber bisher | ×2 | ×3 | ×5 |
| Freigaben des Auftraggebers je Woche | 10 | 5 | 2 |
| UI (Tauri) und Parität Z48 | 4 Wochen | 8 Wochen | 16 Wochen |
| **I1 erreicht** | **≈ M3** | **≈ M5** | **≈ M9** |

R2.2 plant I1 bei M9 (VZ). Die Schätzung liegt damit im Band oder davor; das pessimistische Ende
entspricht der heutigen Planung. Grundlage für eine echte Messung ist Z49 monatlich ab M4 mit
`cargo xtask dod`.

## Offene Fragen

1. **Korpus für Z17.** Für die Netzrekonstruktion braucht es Lüftungsmodelle, also IFC-Exporte
   mit Kanälen und Formstücken aus mindestens 3 der 4 Autorenwerkzeuge (z. B. Revit, Nova, DDS-CAD,
   Plancal/LiCAD). Kann der Auftraggeber solche Dateien beschaffen?
   Stand 15.12.: Der Auftraggeber hat keine. K3/K4 enthalten kein Netz (B7, B8). Die öffentlichen
   buildingSMART-Beispiele (Sample-Test-Files, `Building-Hvac.ifc`) haben nur 1 Kanalstück und
   2 Durchlässe ohne Ports, zu wenig für Z17. Z17 bleibt offen, bis Lüftungs-IFCs vorliegen.
   **Entscheid Auftraggeber 15.12.:** Z17 verschoben, bis eine Lüftungs-IFC vorliegt; I1 läuft
   ohne Z17 weiter.
   Stand 16.12.: Nova gemessen (K5, siehe Nachtrag). Für das Gate fehlen noch Exporte aus zwei
   weiteren Werkzeugen (z. B. Revit, DDS-CAD, Plancal).
2. **Weltlage eines Geschosses (B1).** Vorschlag: z_Welt = z der Gebäudeplatzierung + `Elevation`,
   wenn alle Geschossplatzierungen auf derselben Höhe liegen; sonst z der Geschossplatzierung.
   Das steht so weder in A noch in C.
3. **R2.2 nachführen?** Die Schätzung oben ersetzt die Annahme in R2.2 erst, wenn der
   Auftraggeber das freigibt (`docs/konzept/` nur mit Auftrag).
5. **Ist das Nova-Netz K5 fertig gezeichnet?** 311 Kanalenden sind auch geometrisch offen (B9).
   Wenn das Modell ein Zwischenstand ist, misst K5 den Planungsstand und nicht den Export.
   **Antwort Auftraggeber 16.12.: fertig gezeichnet.** Damit misst K5 den Export. Aufschlüsselung
   der 311 offenen Enden: 27 Dachhauben (richtig offen), 42 näher als 0,3 m und 57 näher als 1 m
   an einem portlosen `IfcProxy`, 185 ohne jedes Objekt im Umkreis von 1 m. Die Proxies (245,
   meist 0,2–0,5 m gross, ohne Psets) sind vermutlich in Nova eingesetzte Herstellerblöcke
   (Durchlässe, Geräte), die ohne Ports und ohne Klasse exportiert werden; das DXF desselben
   Projekts zeigt auf dem Layer `IfcAirTerminal` deutlich mehr Durchlassgeometrie als die 26
   `IfcAirTerminal` der IFC. Eine Höhenverschiebung zwischen den Geschossgruppen (B12) erklärt
   die Lücken nicht (geprüft: Abgleich nach Verschiebung um 446,6 m bzw. 447,5 m bringt 1 Paar).
   **Folge für Z17 Nova:** 6,7 % ohne Nacharbeit, Band «< 60 %». Der Verlust entsteht im Export
   (fehlende Objekte und Ports), nicht in der Geometrie der Netzteile; `network.reconstruct`
   allein hebt das nicht über rund 65–70 %. Ob Nova Exportoptionen hat, die Herstellerblöcke
   mit Ports ausgeben, ist offen.
4. **Dürfen anonymisierte Ausschnitte des Korpus als Testdaten ins Repo?** Ohne Erlaubnis bleiben
   die Dateien draussen.

## Übergabenotiz

- **Fertig:** Sichtung, Import- und Zeitmessung, Befunde B1–B8 (B7/B8 Nachtrag K3/K4), Z49-Auswertung mit Schätzung.
- **Fertig (16.12.):** Z17-Teilmessung für Nova (K5), Befunde B9–B13.
- **Nicht fertig:** Z17 für weitere Werkzeuge (kein Korpus), belastbarer Nova-Wert (Offene
  Frage 5), Netzrekonstruktion über Geometrie (`network.reconstruct`, I2), Änderung R2.2, Fixes zu B1–B6.
- **Annahmen:** Die drei identischen Uploads zählen als eine Datei; Messungen auf 4 Kernen,
  Release-Build.
- **Prüfen:** Dateien aus den Projektdateien in einen Projektordner kopieren, dann
  `struktura call p.stk ifc.inspect '{"path":"<datei>.ifc"}'` und
  `struktura call p.stk ifc.import '{"path":"<datei>.ifc","apply":true}'`.
- **CLAUDE.md fehlt:** Wo Korpusdateien des Auftraggebers liegen dürfen (nicht im Repo).
