# Paket 62: pdf.export

Status: fertig (PR)

## Ziel

`pdf.export` aus C (I1, vorschlagen, Seiteneffekt Datei, Job): Ansicht `PL-…` massstäblich als PDF
mit Rahmen und Schriftfeld.

## Abnahme

- Ohne `apply` nur Bericht, mit `apply` Datei im Projektordner; Agent braucht Bestätigung.
- Gleicher Modellstand ergibt dieselben Bytes.
- Massstab stimmt (Seitengrösse in Punkt, Faktor 72/25,4 je mm Papier).
- Fehler: keine Ansicht, Papier zu klein, falsche Endung, Pfad ausserhalb.

## Übergabenotiz

- **Fertig:** `crates/stk-place/src/pdf.rs` mit eigenem PDF-1.4-Schreiber (keine neue
  Abhängigkeit, keine Lizenzfrage), Schrift Helvetica WinAnsi, Umlaute und ² als Oktal-Escape;
  Schriftfeld mit Projekt, Plan, Art/Geschoss, Massstab, Modellstand (`state_hash`). Tests in
  `crates/stk-place/tests/plan_pdf.rs`, Doku.
- **Annahmen:** Felder nach Auftrag «alles selber». Linien in Farbe nach Klasse wie im SVG,
  Strichbreite massstäblich. Kein Plankopf mit Firmenlogo (kommt mit Projektdaten).
- **Prüfen:** `STK_IFCD_PYTHON=… cargo test -p stk-place --test plan_pdf`; erzeugtes PDF in
  einem Viewer öffnen.
