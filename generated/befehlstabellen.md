<!-- Erzeugt von `cargo xtask regen` aus register/*.toml. Nicht von Hand ändern. -->

# Befehlstabellen

395 Befehle in 86 Domänen.

## `ahu`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ahu.place` | Lüftungsgerät platzieren und mit Teilsystemen verbinden | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `ahu.import_design` | Herstellerauslegung (PDF/Excel/Datenblatt) als strukturierte Werte übernehmen | vorschlagen | Vorschlag | ja | I2 | lueftung_rechnen |
| `ahu.check` | Gerät gegen Netz prüfen (Pressung, Volumenstrom, SFP-Grenzwert) | lesen | keiner | nein | I2 | lueftung_rechnen |

## `airflow`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `airflow.compute` | Luftmengen je Raum nach Normpaket berechnen (erzeugt CalcRun) | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `airflow.set_override` | Luftmenge eines Raums manuell festlegen (mit Begründung) | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `airflow.balance` | Zu-/Abluft je Zone/Wohnung bilanzieren und Überström vorschlagen | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen |
| `airflow.check` | Luftmengen auf Plausibilität und Normgrenzen prüfen | lesen | keiner | nein | I2 | lueftung_rechnen |
| `airflow.list` | Raumluftmengen mit Quelle (Norm/manuell) und CalcRun | lesen | keiner | nein | I2 | – |

## `annotation`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `annotation.tag` | Element beschriften (Etikett mit Vorlage) | vorschlagen | Vorschlag | nein | I2 | plan |
| `annotation.tag_all` | Alle Elemente einer Kategorie in Ansicht beschriften | vorschlagen | Vorschlag | nein | I2 | plan |
| `annotation.place` | Freitext oder Symbol (Nordpfeil, Schnittmarke, Höhenkote) platzieren | vorschlagen | Vorschlag | nein | I2 | – |
| `annotation.arrange` | Überlappende Beschriftungen automatisch anordnen | vorschlagen | Vorschlag | nein | I3 | plan |
| `annotation.check_overlaps` | Überlappungen von Beschriftungen melden | lesen | keiner | nein | I3 | plan |

## `assistant`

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

## `audit`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `audit.query` | Audit-Einträge filtern (Autor, Befehl, Zeitraum) | lesen | keiner | nein | I2 | admin |
| `audit.verify` | Integrität der Audit-Kette prüfen | lesen | keiner | nein | I1 | admin |
| `audit.export` | Audit-Log exportieren | verwalten | Datei | nein | I2 | admin |

## `bcf`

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

## `beam`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `beam.create` | Träger zwischen Referenzen anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |

## `calc`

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

## `catalog`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `catalog.search` | Befehle per Volltext/Synonym suchen, liefert Top-k mit Eingabeschema | lesen | keiner | nein | I1 | core |
| `catalog.describe` | Vollständige Beschreibung eines Befehls (Schema, Beispiele, Fehler, verwandte Befehle) | lesen | keiner | nein | I1 | core |
| `catalog.list_profile` | Befehle eines Tool-Profils auflisten | lesen | keiner | nein | I2 | – |

## `ceiling`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ceiling.create` | Abgehängte Decke mit Höhe in Räumen anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |

## `check`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `check.run` | Prüfung starten; Art über `checker` (Untertabelle 3.48a); Prüflauf `PF-…` mit Hinweisen `HW-…`, übernommen wie ein CalcRun (Z14) | vorschlagen | Vorschlag | ja | I1 | core |
| `check.list_findings` | Hinweise/Fehler (HW) eines Prüflaufs, paginiert | lesen | keiner | nein | I1 | core |
| `check.explain` | Hinweis erklären (Regel, Werte, Fundstelle, Korrekturvorschläge) | lesen | keiner | nein | I2 | lueftung_rechnen |
| `check.set_finding_status` | Hinweis als akzeptiert/irrelevant markieren (mit Begründung) | vorschlagen | Vorschlag | nein | I2 | – |
| `check.list_rules` | Aktive Regelsätze und Regeln | lesen | keiner | nein | I2 | – |
| `check.create_rule` | Büroregel (CEL) als Entwurf anlegen | vorschlagen | Vorschlag | nein | I3 | admin |
| `check.export_report` | Prüfbericht als PDF/BCF ausgeben | vorschlagen | Datei | nein | I2 | lueftung_rechnen |

## `classification`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `classification.assign` | Klassifikationscode (eBKP-H, BKP) zuweisen | vorschlagen | Vorschlag | nein | I2 | interop, submission |
| `classification.suggest` | Code regelbasiert vorschlagen (Liste, kein Schreiben) | lesen | keiner | nein | I2 | submission |
| `classification.check` | Fehlende/inkonsistente Codes melden | lesen | keiner | nein | I2 | – |

## `column`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `column.create` | Stütze an Referenz oder an allen Schnittpunkten einer Achsauswahl | vorschlagen | Vorschlag | nein | I2 | architektur |

## `command`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `command.execute` | Beliebigen Katalogbefehl per Name ausführen (Fallback ausserhalb des Profils); wirksam sind Stufe, Seiteneffekt und Bestätigungsregel des Zielbefehls | lesen | wie Zielbefehl | nein | I1 | core |
| `command.batch` | Mehrere Befehle in einem Aufruf ausführen, Ergebnis ist ein gemeinsamer Vorschlag | vorschlagen | Vorschlag | ja | I2 | – |

## `commissioning`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `commissioning.plan` | Messstellen und Messprogramm aus Netz ableiten | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.measurement.record` | Messwert erfassen, append-only als eigene Entität; Grössen nach `MeasQuantity` (Volumenstrom, Druck, Schall, P_el, Luftzustand, Funktionsprüfung BSK, Hygiene) | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.compare` | Soll/Ist-Vergleich mit Toleranzen | lesen | keiner | nein | I3 | submission |
| `commissioning.leakage.record` | Dichtheitsprüfung erfassen und Klasse bewerten | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.apply_actuals` | Istwerte (Einstellungen) als Vorschlag ins Modell | vorschlagen | Vorschlag | nein | I3 | submission |
| `commissioning.export_protocol` | Protokoll nach EN 12599 als PDF | vorschlagen | Datei | nein | I3 | submission |

## `component`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `component.list_types` | Verfügbare Komponenten-Typen mit JSON-Schema | lesen | keiner | nein | I2 | – |
| `component.add` | Komponente an Entität anfügen | vorschlagen | Vorschlag | nein | I2 | – |
| `component.remove` | Komponente von Entität entfernen | vorschlagen | Vorschlag | nein | I2 | – |

## `confirmation`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `confirmation.list` | Offene Bestätigungsanfragen `BS-…` (Vorschlag, Export, Netz) mit Gründen; Posteingang der UI | lesen | keiner | nein | I1 | – |
| `confirmation.status` | Status einer Bestätigungsanfrage inkl. Export-Handle (`pending`, `granted`, `denied`, `expired`; Export `running`/`done`/`failed` mit Pfad und `job_id`); Long-Poll ≤ 30 s | lesen | keiner | nein | I1 | core |
| `confirmation.grant` | Anfrage bestätigen, gebunden an `ops_hash` bzw. Hash der Export-Parameter; nur Mensch in der UI oder signierte Policy als Policy-Approver (K07) | uebernehmen | wie Ziel | nein | I1 | – |
| `confirmation.deny` | Anfrage ablehnen mit Kommentar; nur Mensch in der UI oder signierte Policy | uebernehmen | Projektdaten | nein | I1 | – |

## `connector`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `connector.list` | Ports einer oder mehrerer Entitäten mit Medium, Form, Dimension, Verbindungsart, Richtung, Lage und Status (offen/verbunden mit) | lesen | keiner | nein | I1 | platzieren |
| `connector.check` | Zwei Ports auf Verträglichkeit prüfen (Medium, Form, Dimension, Verbindungsart, Geschlecht, Richtung, Lage); liefert nötige Formstücke und Verbinder aus dem Katalog oder den Grund der Unverträglichkeit (A13) | lesen | keiner | nein | I1 | platzieren |
| `connector.connect` | Zwei Ports bzw. Port und Abzweigstelle verbinden (`connects`, Schema §6.0.6); höchstens L-/Z-Verbindung (≤ 2 Bögen in einer Ebene) oder Flexschlauch, sonst `E_DOES_NOT_FIT` mit `duct_create_polyline`; Verbinder (Nippel, Muffe, Flanschpaar) nach Verbindungsart (A13); Sattel teilt nie; unverträglich → `E_PORT_INCOMPATIBLE`, ohne Katalogteil → `E_NO_FITTING` | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `connector.disconnect` | Verbindung zweier Ports lösen; automatisch gesetzte Formstücke werden auf Wunsch (`remove_fittings`) mit entfernt | vorschlagen | Vorschlag | nein | I1 | platzieren |

## `cooling`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `cooling.place_unit` | Kälteerzeuger/Rückkühler platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `cooling.place_emitter` | Kühldecke/Umluftkühler platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `cooling.select_emitter` | Kühlelement nach Kühllast auswählen (Liste) | lesen | keiner | nein | I4 | – |

## `datasheet`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `datasheet.digitize` | Datenblatt (PDF/Bild) in strukturierte Kennwerte zerlegen | vorschlagen | Vorschlag | ja | I2 | interop |
| `datasheet.get` | Extrahierte Werte mit Seitenbezug und Konfidenz | lesen | keiner | nein | I2 | – |
| `datasheet.confirm` | Geprüfte Werte als Bibliothekstyp übernehmen | uebernehmen | Modell | nein | I2 | – |

## `dimension`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `dimension.create` | Masslinie zwischen Referenzen anlegen | vorschlagen | Vorschlag | nein | I2 | plan |
| `dimension.create_auto` | Automatische Bemassung (Achsen, Öffnungen, Wände) | vorschlagen | Vorschlag | nein | I3 | plan |

## `duct`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `duct.route` | Kanalstrang automatisch von Quelle zu Zielen führen (Baum); `mode: "cast_in"` führt Einlegerohre in der Rohdecke (`embedded_in`, F13) | vorschlagen | Vorschlag | ja | I2 | lueftung_planen |
| `duct.create` | Kanalstück rund/eckig mit Katalogtyp und Grösse aus der Grössenreihe zwischen zwei Punkten/Anschlüssen anlegen; Höhenbezug `height`, Dämmung `insulation`, Verbinder nach A13; Abstand/Kollision live auf der Montagehülle im `dry_run` (A26, F16; Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `duct.create_polyline` | Kanalzug aus `route` (Punkte, Anschlüsse, Höhen- und Seitenbezug) anlegen; Bögen, Reduktionen, Übergänge, Etagen und Verbinder nach Formstück-Automatik (A23), Grösse aus der Grössenreihe, Dämmung als Parameter (Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `duct.update` | Kanalachse, Höhenbezug, Seitenbezug, Verdrehung (`roll`), Dämmung, Lage oder Typ ändern; verbundene Formstücke und Verbinder werden nachgeführt (§6.0) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `duct.resize` | Querschnitt aus der Grössenreihe ändern; Formstücke (Reduktion/Übergang) werden nach Formstück-Automatik angepasst (A23) | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `duct.offset` | Kanalabschnitt in Höhe/Seite versetzen (mit Etagenbogen) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `duct.place_access_openings` | Revisionsöffnungen nach Hygiene-Regelpaket setzen | vorschlagen | Vorschlag | ja | I3 | – |

## `dwg`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `dwg.import` | DWG als Unterlage importieren | vorschlagen | Vorschlag | ja | I3 | – |
| `dwg.export` | Ansicht/Plan als DWG exportieren | vorschlagen | Datei | ja | I3 | – |

## `dxf`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `dxf.import` | DXF als Unterlage importieren (Layer-Zuordnung) | vorschlagen | Vorschlag | nein | I2 | interop |
| `dxf.export` | Ansicht/Plan als DXF exportieren | vorschlagen | Datei | nein | I2 | plan, interop |

## `electrical`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `electrical.reserve_space` | Platzreserve/Trasse für Elektro anlegen | vorschlagen | Vorschlag | nein | I4 | hlk |
| `electrical.place_tray` | Kabeltrasse platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `electrical.place_equipment` | Elektro-Element (Verteilung, Anschlusspunkt) platzieren | vorschlagen | Vorschlag | nein | I4 | – |
| `electrical.list_connections` | Elektroanschlüsse der TGA-Geräte (Leistung, Lage) | lesen | keiner | nein | I4 | – |

## `entity`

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

## `fabrication`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `fabrication.segment` | Kanalstränge nach Werkstattregeln in Fertigungslängen teilen | vorschlagen | Vorschlag | ja | I4 | submission |
| `fabrication.number` | Teilenummern für die Fertigung vergeben | vorschlagen | Vorschlag | nein | I4 | submission |
| `fabrication.export` | Fertigungsdaten (Teileliste, Abwicklungen) exportieren | vorschlagen | Datei | ja | I4 | submission |

## `fire_damper`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `fire_damper.place_auto` | Klappen an allen Durchdringungen von Brandabschnitten vorschlagen | vorschlagen | Vorschlag | ja | I2 | lueftung_rechnen |
| `fire_damper.list` | Klappenliste: Pflicht/Vorhanden/Fehlt je Durchdringung | lesen | keiner | nein | I2 | lueftung_rechnen |

## `fitting`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `fitting.insert` | Formstück oder Verbinder aus Katalog gezielt einfügen (Bogen, Etagenstück, T-Stück, Sattel, Hosenstück, Kreuzstück, Reduktion, Übergang, Nippel, Muffe, Endkappe, Revisionsöffnung, Verbindungsart-Adapter, Flexschlauch), Platzierung oder Treiberport (A23, Schema §6.0.7) | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `fitting.auto_insert` | Fehlende Formstücke an Knickpunkten, Abzweigen und Querschnittswechseln nach Formstück-Automatik ergänzen (A23); ohne passendes Katalogteil `E_NO_FITTING` | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `fitting.update` | Formstück-Parameter ändern (Radius/Segmente, Winkel, Länge Übergang, Abzweigart T/Sattel/Hosenstück) innerhalb der Katalogvarianten bzw. der Herstellergrenzen bei `angle_mode`/`size_mode` stetig (A25) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `fitting.select` | Passende Formstück-Typen und -Grössen aus dem Katalog für eine Anschlusssituation (zwei Ports oder Port + Richtung) liefern (Liste, kein Schreiben) | lesen | keiner | nein | I1 | platzieren |

## `gbxml`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `gbxml.export` | Räume/Hülle als gbXML für Energiesimulation exportieren | vorschlagen | Datei | ja | I3 | – |
| `gbxml.import` | gbXML-Ergebnisse (Lasten je Raum) einlesen | vorschlagen | Vorschlag | nein | I4 | – |

## `grid`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `grid.create` | Achse oder Achsraster (kind: axis, rect, radial) anlegen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `grid.list` | Achsen mit Lage und Beschriftung | lesen | keiner | nein | I2 | – |
| `grid.update` | Achsabstände oder Beschriftung ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `grid.detect_from_reference` | Achsen aus IFC-Referenz oder DXF-Unterlage erkennen | vorschlagen | Vorschlag | nein | I3 | – |

## `hanger`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `hanger.place_auto` | Aufhängungen (Gewindestange mit Traverse, Rohrschelle, Konsole, Wandhalter) nach Regelsatz `support_rules` (Abstand je Typ, Grösse und Werkstoff, Abstand zu Formstücken und Bauteilen, Befestigungsgrund) entlang ausgewählter Züge als Elemente vorschlagen | vorschlagen | Vorschlag | ja | I2 | hlk |
| `hanger.place` | Einzelne Aufhängung oder Befestigung aus dem Katalog an einer Stelle eines Zugs setzen (Befestigungspunkt an Decke, Unterzug oder Wand der Referenzschicht) | vorschlagen | Vorschlag | nein | I2 | – |

## `heating`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `heating.place_radiator` | Heizkörper im Raum platzieren | vorschlagen | Vorschlag | nein | I3 | hlk |
| `heating.place_floor_loop` | Fussbodenheizkreis im Raum erzeugen | vorschlagen | Vorschlag | nein | I3 | hlk |
| `heating.place_generator` | Wärmeerzeuger platzieren | vorschlagen | Vorschlag | nein | I3 | hlk |
| `heating.select_emitter` | Heizkörper/Kreis nach Heizlast auswählen (Liste) | lesen | keiner | nein | I3 | hlk |

## `history`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `history.undo` | Letztes eigenes übernommenes Changeset rückgängig machen (inverses Changeset); Agenten nur eigene mit `changeset`; keine stille Kaskade (A05) | uebernehmen | Modell | nein | I1 | admin |
| `history.redo` | Rückgängig gemachtes Changeset wiederherstellen | uebernehmen | Modell | nein | I2 | – |
| `history.log` | Stände mit Autor, Begründung, Umfang (paginiert) | lesen | keiner | nein | I2 | admin |
| `history.diff` | Diff zwischen zwei Ständen | lesen | keiner | nein | I2 | – |
| `history.revert` | Stand rückgängig machen als neuer Vorschlag | vorschlagen | Vorschlag | nein | I2 | core |
| `history.set_label` | Stand benennen; benannte Stände sind vor Kompaktierung geschützt | vorschlagen | Projektdaten | nein | I2 | admin |

## `ids`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ids.load` | IDS-Datei ins Projekt laden | vorschlagen | Vorschlag | nein | I2 | interop |
| `ids.list` | Geladene IDS mit Spezifikationen | lesen | keiner | nein | I2 | – |
| `ids.create` | IDS aus Projektanforderungen erzeugen | vorschlagen | Vorschlag | nein | I3 | – |
| `ids.audit` | IDS-Datei selbst auf Fehler prüfen | lesen | keiner | nein | I2 | – |

## `ifc`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `ifc.import` | IFC-Datei als schreibgeschützte Referenzschicht (`mode: "reference"`, A20) oder als eigene Entitäten importieren; Option `unit_scale`, Bericht `report.entries[]` | vorschlagen | Vorschlag | ja | I1 | lueftung_rechnen, interop |
| `ifc.export` | Modell als IFC4 ADD2 TC1 (RV) oder IFC4.3 ADD2 mit Exportprofil exportieren; nie fremde GlobalIds als eigene (A07) | vorschlagen | Datei | ja | I1 | lueftung_rechnen, interop |
| `ifc.inspect` | IFC-Datei lesen ohne Import (Schema, Statistik, Geschosse, Psets) | lesen | keiner | nein | I1 | interop |
| `ifc.validate` | IFC-Datei schema- und regelkonform prüfen | lesen | keiner | ja | I2 | interop |
| `ifc.diff` | Zwei IFC-Dateien vergleichen (GlobalId-basiert) | lesen | keiner | ja | I2 | – |
| `ifc.list_profiles` | Exportprofile (Revit, Archicad, Nova, Koordination) | lesen | keiner | nein | I2 | – |

## `insulation`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `insulation.apply` | Dämmung nach Regelsatz `insulation_rules` oder ausdrücklich (Typ, Dicke) auf eine Auswahl, ein Teilsystem oder ein Geschoss setzen, medienneutral für Kanal, Rohr, Formstück und Bauteil; Diff mit Kollisionsfolgen auf der Montagehülle | vorschlagen | Vorschlag | ja | I2 | hlk |

## `job`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `job.status` | Fortschritt eines Jobs (Phase, erledigt/gesamt, ETA) | lesen | keiner | nein | I1 | core |
| `job.result` | Ergebnis eines abgeschlossenen Jobs (gleiche Hülle wie synchroner Aufruf) | lesen | keiner | nein | I1 | core |
| `job.cancel` | Job abbrechen; Teilergebnisse werden verworfen, ein bereits bestehender Vorschlag bleibt unverändert | vorschlagen | keiner | nein | I2 | core |

## `level`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `level.create` | Geschoss(e) mit Höhe und Bezug (FBOK/RBOK) anlegen, optional Stapel mit Regelhöhe | vorschlagen | Vorschlag | nein | I1 | architektur |
| `level.list` | Geschosse mit Höhen und Bezügen | lesen | keiner | nein | I1 | architektur |
| `level.update` | Geschosshöhe, Name oder Bezug ändern | vorschlagen | Vorschlag | nein | I2 | – |

## `library`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `library.search` | Katalogtypen suchen (Kategorie, Hersteller, Produktlinie, Artikelnummer, Kennwerte, Medium, Dimension; A25) | lesen | keiner | nein | I1 | submission, platzieren |
| `library.get` | Katalogtyp lesen: Grössenreihe bzw. Raster (`size_mode`), Winkelreihe (`angle_mode`), Port-Schablone (Medium, Form, Dimension, Verbindungsart, Geschlecht, Einstecktiefe, Flanschüberstand), Biegeradien, Montage-/Wartungsfreiräume, Masse, Artikelnummern, Rechenwerte mit Quelle (A25) | lesen | keiner | nein | I1 | platzieren |
| `library.load` | Katalogtyp (versioniert) aus der Bürobibliothek ins Projekt laden; ein Katalog-Update ändert Bauteile nie still, sondern als Vorschlag (A25) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `library.import_bmecat` | Herstellerkatalog BMEcat importieren | vorschlagen | Vorschlag | ja | I3 | interop |
| `library.publish_type` | Projekttyp in Bürobibliothek veröffentlichen | verwalten | Modell | nein | I3 | admin |
| `library.import` | Bauteilkatalog im Struktura-Katalogformat (JSON/CSV: Typen, Grössenreihen, Port-Schablonen, Hersteller, Artikelnummern, Quelle) in die Bürobibliothek importieren; Herstellerdaten `untrusted` bis zur Bestätigung (A25) | verwalten | Modell | ja | I1 | admin |
| `library.list_sizes` | Grössenreihe eines Katalogtyps lesen (Nennmasse, Aussen-/Innenmasse, Längen, Radien, Artikelnummern), gefiltert nach Bereich oder Anschlussdimension | lesen | keiner | nein | I1 | platzieren |

## `license`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `license.status` | Aktive Module, Nutzer- und Floating-Plätze, Ablauf, letzte Online-Prüfung | lesen | keiner | nein | I2 | admin |

## `lock`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `lock.acquire` | Elementsperre anfordern (Agenten nur weich) | vorschlagen | Netz | nein | I3 | server |
| `lock.release` | Eigene Sperre freigeben | vorschlagen | Netz | nein | I3 | server |
| `lock.list` | Sperren im Projekt | lesen | keiner | nein | I3 | server |
| `lock.force_release` | Fremde Sperre aufheben | verwalten | Netz | nein | I3 | – |

## `model`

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

## `network`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `network.describe` | Netz als Text: Baum Gerät → Teilstrecken → Endpunkte mit Volumenströmen | lesen | keiner | nein | I1 | lueftung_rechnen, lueftung_planen, hlk, platzieren |
| `network.trace` | Pfad zwischen zwei Knoten bzw. stromauf/stromab | lesen | keiner | nein | I2 | lueftung_rechnen, lueftung_planen |
| `network.open_ends` | Offene Enden und nicht angeschlossene Endpunkte | lesen | keiner | nein | I1 | lueftung_rechnen, platzieren |
| `network.rebuild_topology` | Netzgraph aus Elementen neu aufbauen | vorschlagen | Vorschlag | nein | I1 | lueftung_planen, platzieren |
| `network.reconstruct` | Netz aus IFC-Geometrie (Revit/Nova-Export) rekonstruieren | vorschlagen | Vorschlag | ja | I2 | lueftung_planen, interop |
| `network.critical_path` | Ungünstigsten Strang (höchster Druckverlust) bestimmen | lesen | keiner | nein | I2 | lueftung_rechnen |

## `node`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `node.create` | Knoten anlegen (Verzweigung, Endpunkt, Geräteanschluss, Verteilkasten `manifold`) | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `node.update` | Knotenart, Lage oder zugeordnetes Element ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `node.place_manifold` | Verteilkasten (Schalldämpfer-Verteiler mit n Stutzen, Produkt mit Kennlinie je Stutzen) als Knoten platzieren (F13) | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |

## `norm`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `norm.list` | Verfügbare Normpakete mit Version und Lizenzstatus | lesen | keiner | nein | I2 | admin |
| `norm.describe` | Inhalt eines Normpakets (Tabellen, Kennwerte, Quellen) | lesen | keiner | nein | I2 | – |
| `norm.activate` | Normpaket für Projekt aktivieren (CalcRuns werden veraltet) | verwalten | Modell | nein | I1 | admin |
| `norm.export_template` | Erfassungsvorlage mit Tabellennummern ausgeben (R9) | vorschlagen | Datei | nein | I2 | admin |
| `norm.import_values` | Büro-Werte aus Erfassungsvorlage einlesen | verwalten | Modell | nein | I2 | admin |
| `norm.diff` | Zwei Normpaket-Versionen vergleichen | lesen | keiner | nein | I2 | – |

## `opening`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `opening.place` | Tür/Fenster/Aussparung in Host (Wand, Decke, Dach) platzieren | vorschlagen | Vorschlag | nein | I2 | architektur |
| `opening.update` | Grösse, Typ, Brüstung oder Anschlag ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `opening.list_in_host` | Öffnungen eines Hosts mit Position | lesen | keiner | nein | I2 | – |

## `part`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `part.place` | Bauteil aus dem Katalog (`category`, Typ, Grösse) über `placement` in einen Zug einsetzen (`insert_into`: teilt das Element, verbindet Ports, setzt Verbinder) oder an Anschluss, Fangpunkt bzw. Host setzen; Brandschutzklappe mit `install_reference` in der Wandebene; Auslegungswerte in `design`; Abstand/Kollision und Geradstrecken live (A26, Schema §6.0.5) | vorschlagen | Vorschlag | nein | I1 | platzieren |
| `part.update` | Typ, Grösse, Lage, Drehung oder Auslegungswerte eines Bauteils ändern; Ports und angrenzende Elemente werden nachgeführt | vorschlagen | Vorschlag | nein | I1 | platzieren |

## `pdf`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `pdf.export` | Plan, Plansatz oder Ansicht als PDF ausgeben | vorschlagen | Datei | ja | I1 | plan, interop |
| `pdf.import_underlay` | PDF- oder Rasterbild (PNG/JPG/TIFF) als Unterlage importieren; Raster mit Entzerrung `rectify` (4 Punktpaare) | vorschlagen | Vorschlag | nein | I2 | interop |
| `pdf.vectorize` | PDF-Unterlage in Linien vektorisieren | vorschlagen | Vorschlag | ja | I3 | – |

## `penetration`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `penetration.generate` | Durchbrüche aus Kollisionen TGA × Tragwerk/Wand vorschlagen | vorschlagen | Vorschlag | ja | I3 | lueftung_planen |
| `penetration.list` | Durchbrüche mit Status, Grösse, Bauteil | lesen | keiner | nein | I3 | lueftung_planen |
| `penetration.update` | Grösse, Lage, Status eines Durchbruchs ändern | vorschlagen | Vorschlag | nein | I3 | – |
| `penetration.sync` | Durchbrüche nach Modelländerung prüfen; Anpassungen als Vorschlag, nie still | vorschlagen | Vorschlag | ja | I3 | lueftung_planen |
| `penetration.export_list` | Durchbruchliste als XLSX/PDF | vorschlagen | Datei | nein | I3 | – |

## `permission`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `permission.describe` | Eigene Stufe, Modus, Policy und Bestätigungsregeln | lesen | keiner | nein | I1 | – |
| `permission.list_tokens` | KI-Zugänge (Name, Stufe, Projekte, Ablauf) | verwalten | keiner | nein | I2 | admin |
| `permission.create_token` | KI-Zugang erzeugen (nur Mensch in UI) | verwalten | Modell | nein | I1 | – |
| `permission.revoke_token` | KI-Zugang widerrufen | verwalten | Modell | nein | I2 | – |
| `permission.set_policy` | Policy (Ausführen-Grenzen, Schwellen) setzen; signiert | verwalten | Modell | nein | I2 | – |
| `permission.reset_taint` | Taint einer Sitzung bzw. eines Zugangs zurücksetzen; nur Mensch, mit Audit (K09) | verwalten | Modell | nein | I2 | – |

## `pipe`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `pipe.route` | Rohrstrang automatisch führen (Routing-Solver FS2, mit Gefälle und Mindestabständen) | vorschlagen | Vorschlag | ja | I2 | hlk |
| `pipe.create` | Rohrstück mit Katalogtyp, Werkstoff und DN aus der Grössenreihe zwischen zwei Punkten/Anschlüssen anlegen; Höhenbezug, optional Gefälle und Dämmung (A26, F15, F16; Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | hlk, platzieren |
| `pipe.update` | Nennweite, Werkstoff, Lage, Höhenbezug oder Dämmung ändern; Formstücke und Verbinder werden nachgeführt (§6.0) | vorschlagen | Vorschlag | nein | I1 | hlk, platzieren |
| `pipe.create_polyline` | Rohrzug aus `route` anlegen; Bögen (bei `bendable` gebogen statt Formstück), Reduktionen und Verbinder nach Formstück-Automatik, optional Gefälle `slope` und Dämmung (Schema §6.0.4) | vorschlagen | Vorschlag | nein | I1 | platzieren, hlk |
| `pipe.set_slope` | Gefälle eines Rohrzugs in ‰ oder % mit festem Bezugspunkt und Richtung setzen; Höhen der Folgeelemente werden abgeleitet, Mindestgefälle nach Regelsatz (`W_SLOPE_BELOW_MIN`, F15) | vorschlagen | Vorschlag | nein | I1 | platzieren, hlk |

## `plugin`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `plugin.list` | Installierte Plugins mit Befehlen und Rechten | lesen | keiner | nein | I4 | admin |
| `plugin.request_install` | Installation bei Mensch beantragen | vorschlagen | keiner | nein | I4 | – |
| `plugin.install` | Signiertes Plugin installieren (nur Mensch) | verwalten | Modell | nein | I4 | – |
| `plugin.set_enabled` | Plugin aktivieren/deaktivieren | verwalten | Modell | nein | I4 | – |

## `plumbing`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `plumbing.place_fixture` | Sanitärapparat platzieren | vorschlagen | Vorschlag | nein | I4 | hlk |
| `plumbing.route_drainage` | Abwasserleitung mit Gefälle führen | vorschlagen | Vorschlag | ja | I4 | hlk |

## `project`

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

## `proposal`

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

## `ref_model`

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

## `relation`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `relation.list` | Beziehungen einer Entität (Host, enthält, verbunden, versorgt) | lesen | keiner | nein | I2 | – |
| `relation.create` | Beziehung anlegen | vorschlagen | Vorschlag | nein | I2 | – |
| `relation.delete` | Beziehung entfernen | vorschlagen | Vorschlag | nein | I2 | – |

## `revit_bridge`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `revit_bridge.status` | Verbindung zum Revit-Plugin und letzter Abgleich | lesen | keiner | nein | I3 | – |
| `revit_bridge.pull` | Änderungen aus Revit als Vorschlag holen | vorschlagen | Netz | ja | I3 | – |
| `revit_bridge.push` | Übernommene Stände an Revit senden | uebernehmen | Netz | ja | I3 | – |

## `roof`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `roof.create` | Dach aus Grundriss (Flach-, Pult-, Satteldach) | vorschlagen | Vorschlag | nein | I3 | architektur |
| `roof.update` | Dachneigung, Typ oder Traufe ändern | vorschlagen | Vorschlag | nein | I3 | – |

## `schedule`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `schedule.create` | Liste (Raumliste, Klappenliste, Durchlassliste) definieren | vorschlagen | Vorschlag | nein | I2 | plan, submission |
| `schedule.update` | Spalten, Filter, Sortierung ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `schedule.get_rows` | Listeninhalt lesen (paginiert) | lesen | keiner | nein | I2 | plan |
| `schedule.edit_cells` | Werte in Liste ändern (schreibt in Entitäten) | vorschlagen | Vorschlag | nein | I2 | – |
| `schedule.export` | Liste als XLSX/CSV exportieren | vorschlagen | Datei | nein | I2 | plan, submission |
| `schedule.import` | Tabelle aus XLSX/CSV zurücklesen; Änderungen als Vorschlag | vorschlagen | Vorschlag | nein | I2 | – |

## `schematic`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `schematic.generate` | Strangschema aus Netzgraph erzeugen | vorschlagen | Vorschlag | ja | I2 | – |
| `schematic.check` | Schema gegen Modell abgleichen | lesen | keiner | nein | I3 | – |

## `script`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `script.check` | Starlark-Typskript prüfen (Syntax, Determinismus, Grenzen) | lesen | keiner | nein | I2 | architektur |
| `script.preview` | Typskript mit Parametern ausführen und Geometrie als SVG zeigen | lesen | keiner | nein | I2 | – |
| `script.describe_api` | Verfügbare Starlark-Funktionen und Generatoren | lesen | keiner | nein | I2 | – |

## `segment`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `segment.create` | Teilstrecke zwischen zwei Knoten mit Länge, Querschnitt und ζ-Einbauten | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `segment.update` | Länge, Querschnitt, Rauigkeit, Einbauten ändern | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `segment.split` | Teilstrecke an Position teilen (neuer Knoten) | vorschlagen | Vorschlag | nein | I2 | – |
| `segment.set_size` | Querschnitt festlegen (sperrt automatische Dimensionierung) | vorschlagen | Vorschlag | nein | I2 | – |
| `segment.list` | Teilstrecken mit Volumenstrom, Geschwindigkeit, Δp (aus gültigem CalcRun) | lesen | keiner | nein | I1 | – |

## `server`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `server.status` | Verbindung, Version, angemeldete Nutzer | lesen | keiner | nein | I3 | server |
| `server.connect` | Mit Projektserver verbinden | vorschlagen | Netz | nein | I3 | server |
| `server.publish_project` | Lokales Projekt auf Server veröffentlichen | verwalten | Netz | ja | I3 | server |

## `session`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `session.info` | Sitzungskontext: `session_id`, Projekt, Stand, Stufe, Modus, Profil, Katalogversion, Taint mit Quellen | lesen | keiner | nein | I1 | core |
| `session.events` | Ereignisse seit Cursor abholen (Polling; Stand weitergerückt, Vorschlag entschieden, Auswahl) | lesen | keiner | nein | I2 | core |
| `session.get_selection` | Aktuelle Auswahl des Menschen in der UI als Liste von Kurz-IDs | lesen | keiner | nein | I2 | lueftung_rechnen, lueftung_planen, architektur, plan |
| `session.export_script` | Befehlsfolge einer Sitzung (`session_id`), eines Zeitraums oder eines Vorschlags als wiederabspielbares Skript (JSON) exportieren | vorschlagen | Datei | nein | I3 | admin |
| `session.open` | Sitzung öffnen; liefert `session_id` (Lebensdauer Z40). Taint und Ausführen-Policy hängen an der Sitzung (K09) | lesen | keiner | nein | I1 | – |
| `session.close` | Sitzung beenden; ein bestehender Taint gilt für neue Sitzungen desselben Zugangs bis zum Ablauf nach Z40 weiter | lesen | keiner | nein | I2 | – |
| `session.highlight` | Elemente in der UI hervorheben und Ausschnitt setzen (nur Anzeige, nichts gespeichert) | lesen | keiner | nein | I2 | core |

## `settings`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `settings.get` | Einstellungen lesen (Benutzer, Projekt, Büro) | lesen | keiner | nein | I2 | admin |
| `settings.set` | Einstellung ändern (Projekt/Büro: verwalten) | verwalten | Modell | nein | I2 | admin |
| `settings.ai_status` | KI-Anbindung konfiguriert ja/nein (nie Schlüssel) | lesen | keiner | nein | I2 | – |

## `sheet`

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

## `signoff`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `signoff.create` | Visum setzen auf CalcRun, Ausmass, LV, Plan oder Stand; nur Mensch; veraltet, sobald das Ziel veraltet (A21) | uebernehmen | Projektdaten | nein | I3 | – |
| `signoff.list` | Visa mit Ziel, Person, Datum und Gültigkeit (gültig, veraltet, widerrufen) | lesen | keiner | nein | I3 | plan, admin |
| `signoff.revoke` | Visum mit Begründung widerrufen; nur Mensch | uebernehmen | Projektdaten | nein | I3 | – |

## `silencer`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `silencer.select` | Schalldämpfer nach Einfügungsdämpfung und Δp auswählen (Liste) | lesen | keiner | nein | I3 | lueftung_planen |

## `slab`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `slab.create` | Decke/Boden aus Umriss oder Raumgrenzen | vorschlagen | Vorschlag | nein | I2 | architektur |
| `slab.update` | Deckenumriss, Typ oder Höhe ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `slab.set_slope` | Gefälle setzen (Promille oder Prozent) | vorschlagen | Vorschlag | nein | I3 | – |

## `space`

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

## `stair`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `stair.create` | Treppe (gerade, gewendelt, Podest) zwischen Geschossen | vorschlagen | Vorschlag | nein | I3 | architektur |
| `stair.update` | Steigungsverhältnis, Breite, Lauf ändern | vorschlagen | Vorschlag | nein | I3 | – |

## `support`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `support.export_diagnostics` | Diagnosepaket (Version, Logs, Leistungsdaten, Audit-Auszug ohne Modellinhalte) als Datei ausgeben | vorschlagen | Datei | ja | I2 | admin |

## `sync`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `sync.status` | Abstand lokal/Server, ausstehende Stände | lesen | keiner | nein | I3 | server |
| `sync.pull` | Stände vom Server holen | vorschlagen | Netz | ja | I3 | server |
| `sync.push` | Übernommene Stände an Server senden | uebernehmen | Netz | ja | I3 | server |
| `sync.join_realtime` | Echtzeit-Sitzung (Loro) für Komponenten beitreten | vorschlagen | Netz | nein | I4 | – |

## `system`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `system.create` | Anlage anlegen (Lüftung, Heizung, Kälte, Sanitär) | vorschlagen | Vorschlag | nein | I1 | lueftung_rechnen, lueftung_planen, hlk |
| `system.create_subsystem` | Teilsystem (ZUL/ABL/AUL/FOL/UML bzw. Vorlauf/Rücklauf) anlegen | vorschlagen | Vorschlag | nein | I1 | lueftung_rechnen, lueftung_planen, hlk |
| `system.list` | Anlagen und Teilsysteme mit Kennwerten | lesen | keiner | nein | I2 | – |
| `system.get` | Anlage mit Teilsystemen, Gerät, Summen, CalcRun-Status | lesen | keiner | nein | I2 | – |
| `system.update` | Name, Medium, Auslegungswerte ändern | vorschlagen | Vorschlag | nein | I2 | – |
| `system.assign_spaces` | Räume einem Teilsystem zuordnen | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen, hlk |
| `system.assign_elements` | Elemente einem Teilsystem zuordnen | vorschlagen | Vorschlag | nein | I2 | – |

## `takeoff`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `takeoff.run` | Ausmass nach Messregeln erzeugen (Positionen mit Element-Bezug) | vorschlagen | Vorschlag | nein | I2 | lueftung_rechnen, submission |
| `takeoff.list` | Ausmasspositionen (paginiert, gruppiert) | lesen | keiner | nein | I2 | submission |
| `takeoff.get_rules` | Aktive Messregeln | lesen | keiner | nein | I2 | submission |
| `takeoff.set_rules` | Messregeln ändern (z. B. Formstück = 1 m) | verwalten | Modell | nein | I2 | admin |
| `takeoff.diff` | Ausmass zwischen zwei Ständen vergleichen | lesen | keiner | nein | I2 | submission |
| `takeoff.export` | Ausmass als XLSX exportieren | vorschlagen | Datei | nein | I2 | submission |

## `tender`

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

## `terminal`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `terminal.place_in_space` | Durchlässe im Raum nach Luftmenge und Raster verteilen | vorschlagen | Vorschlag | nein | I2 | lueftung_planen |
| `terminal.select_product` | Produkt nach Volumenstrom, Wurfweite, Schall auswählen (Liste) | lesen | keiner | nein | I2 | lueftung_planen |

## `type`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `type.list` | Typen einer Kategorie | lesen | keiner | nein | I2 | architektur |
| `type.get` | Typdefinition mit Parametern und Formeln (CEL) | lesen | keiner | nein | I2 | – |
| `type.create` | Neuen Typ anlegen (Parameter, Schichtaufbau, Starlark-Generator) | vorschlagen | Vorschlag | nein | I2 | architektur |
| `type.update` | Typparameter ändern (wirkt auf alle Exemplare) | vorschlagen | Vorschlag | nein | I2 | – |
| `type.assign` | Typ von Elementen wechseln | vorschlagen | Vorschlag | nein | I2 | architektur |
| `type.purge_unused` | Nicht verwendete Typen entfernen | vorschlagen | Vorschlag | nein | I3 | – |

## `variant`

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

## `vav`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `vav.configure` | Vmin/Vmax/Vnenn und Regelart setzen | vorschlagen | Vorschlag | nein | I2 | – |

## `vdi3805`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `vdi3805.import` | VDI-3805-Produktdaten in die Bibliothek importieren | vorschlagen | Vorschlag | ja | I3 | – |

## `view`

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

## `wall`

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

## `zone`

| Name | Zweck | Stufe | Seiteneffekt | Job | MS | Tool-Profile |
|---|---|---|---|---|---|---|
| `zone.create` | Zone anlegen (Brandabschnitt, Wohnung, Lüftungszone) | vorschlagen | Vorschlag | nein | I2 | architektur |
| `zone.assign` | Räume einer Zone zuordnen | vorschlagen | Vorschlag | nein | I2 | – |
| `zone.list` | Zonen mit Räumen und Kennwerten | lesen | keiner | nein | I2 | – |

# Tool-Profile (inkl. `core`)

| Profil | bis I1 | bis I2 | bis I3 | bis I4 |
|---|---|---|---|---|
| `admin` | 30 | 55 | 59 | 60 |
| `architektur` | 31 | 58 | 60 | 60 |
| `core` | 23 | 27 | 27 | 27 |
| `hlk` | 33 | 44 | 48 | 54 |
| `interop` | 29 | 52 | 53 | 53 |
| `lueftung_planen` | 34 | 56 | 60 | 60 |
| `lueftung_rechnen` | 33 | 60 | 60 | 60 |
| `plan` | 26 | 50 | 58 | 58 |
| `platzieren` | 56 | 60 | 60 | 60 |
| `server` | 23 | 27 | 36 | 36 |
| `submission` | 24 | 45 | 56 | 59 |

# Fehlercodes

| Code | Bedeutung | retryable | hint |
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

# Warnungscodes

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
