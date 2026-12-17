# Struktura – Testversion für Windows

Mit dieser Testversion zeichnet Claude Desktop in einem kleinen Testprojekt Lüftungskanäle,
Klappen und Durchlässe. Danach schreibst du die Grundrisse mit einem Doppelklick als PDF.
Ein eigenes Programmfenster gibt es noch nicht.

## Einrichten (ca. 5 Min.)

1. Die heruntergeladene ZIP-Datei entpacken: Rechtsklick > «Alle extrahieren». Nicht direkt
   in der ZIP-Ansicht starten, dort funktioniert nichts.
2. Im entpackten Ordner `1-EINRICHTEN.cmd` doppelklicken. Warnt Windows («Der Computer wurde
   durch Windows geschützt»), auf «Weitere Informationen» und dann «Trotzdem ausführen» klicken.
3. Auf die Frage «Struktura in Claude Desktop eintragen?» mit `j` antworten und Enter drücken.
4. Claude Desktop ganz beenden (auch das Symbol unten rechts im Infobereich) und neu starten.
   Unter «Einstellungen > Entwickler» sollte jetzt «struktura» stehen.

`struktura.exe` selbst hat noch kein Fenster. Ein Doppelklick darauf zeigt nur einen Hinweis.

Alles liegt danach im Ordner `Struktura-Test` in deinem Benutzerordner:
- `Testprojekt.stk` ist das Testprojekt: EG mit Wohnen, Küche, Zimmer und Bad, das 1.OG ist leer.
- `zugang.json` legt fest, was Claude darf.
- `2-PLAN-PDF.cmd` schreibt die Pläne (Doppelklick).

## Ausprobieren

Schreib in Claude Desktop zum Beispiel:

- «Zeig mir mit struktura die Geschosse und Räume im Testprojekt.»
- «Zeichne im EG einen Zuluftkanal rund Ø 160 von x 1000 / y 6000 nach x 5000 / y 6000, OK 2400 mm über Fertigboden.»
- «Setz in diesen Kanal bei 1500 mm eine Brandschutzklappe.»

Danach im Ordner `Struktura-Test` die Datei `2-PLAN-PDF.cmd` doppelklicken. Die Datei
`Plan-EG.pdf` öffnet sich.

## Gut zu wissen

- Claude ändert das Testprojekt direkt. Jede Änderung lässt sich rückgängig machen: Sag
  Claude «mach das rückgängig» (Befehl history.undo).
- Willst du jede Änderung zuerst bestätigen, ersetze in `zugang.json` den Wert
  `"ausfuehren"` durch `"vorschlagen"` und starte Claude Desktop neu.
- Im Katalog stehen nur Testbauteile (Testrohr rund, Testklappe, Testregler, Testschalldämpfer,
  Testdurchlass). Herstellerkataloge kommen später dazu.
- PDF schreibt nur `2-PLAN-PDF.cmd`. Claude darf keine Dateien auf deinem PC anlegen.
- Neu anfangen: `Testprojekt.stk` löschen und `1-EINRICHTEN.cmd` nochmals doppelklicken.
