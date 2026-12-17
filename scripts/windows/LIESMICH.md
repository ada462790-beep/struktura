# Struktura – Testversion für Windows

Mit dieser Testversion zeichnet Claude Desktop in einem kleinen Testprojekt Lüftungskanäle,
Klappen und Durchlässe. Danach schreibst du die Grundrisse mit einem Doppelklick als PDF.
Ein eigenes Programmfenster gibt es noch nicht.

## Einrichten (ca. 5 Min.)

1. Den ZIP-Ordner entpacken, z. B. in «Downloads».
2. Rechtsklick auf `einrichten.ps1` und dann «Mit PowerShell ausführen». Fragt Windows nach,
   mit «Ja» bzw. «Trotzdem ausführen» bestätigen.
3. Auf die Frage «Struktura in Claude Desktop eintragen?» mit `j` antworten.
4. Claude Desktop ganz beenden (auch das Symbol unten rechts im Infobereich) und neu starten.
   Unter «Einstellungen > Entwickler» sollte jetzt «struktura» stehen.

Alles liegt danach im Ordner `Struktura-Test` in deinem Benutzerordner:
- `Testprojekt.stk` ist das Testprojekt: EG mit Wohnen, Küche, Zimmer und Bad, das 1.OG ist leer.
- `zugang.json` legt fest, was Claude darf.
- `plan-pdf.ps1` schreibt die Pläne.

## Ausprobieren

Schreib in Claude Desktop zum Beispiel:

- «Zeig mir mit struktura die Geschosse und Räume im Testprojekt.»
- «Zeichne im EG einen Zuluftkanal rund Ø 160 von x 1000 / y 6000 nach x 5000 / y 6000, OK 2400 mm über Fertigboden.»
- «Setz in diesen Kanal bei 1500 mm eine Brandschutzklappe.»

Danach `plan-pdf.ps1` mit Rechtsklick und «Mit PowerShell ausführen» starten. Die Datei
`Plan-EG.pdf` öffnet sich.

## Gut zu wissen

- Claude ändert das Testprojekt direkt. Jede Änderung lässt sich rückgängig machen: Sag
  Claude «mach das rückgängig» (Befehl history.undo).
- Willst du jede Änderung zuerst bestätigen, ersetze in `zugang.json` den Wert
  `"ausfuehren"` durch `"vorschlagen"` und starte Claude Desktop neu.
- Im Katalog stehen nur Testbauteile (Testrohr rund, Testklappe, Testregler, Testschalldämpfer,
  Testdurchlass). Herstellerkataloge kommen später dazu.
- PDF schreibt nur `plan-pdf.ps1`. Claude darf keine Dateien auf deinem PC anlegen.
- Neu anfangen: `Testprojekt.stk` löschen und `einrichten.ps1` nochmals ausführen.
