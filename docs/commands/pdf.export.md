# pdf.export

Gibt eine Ansicht `PL-…` als PDF aus: massstäblich, mittig auf dem Blatt, mit Rahmen und
Schriftfeld (Projekt, Plan, Art und Geschoss, Massstab, Modellstand). Struktura schreibt das PDF
selbst (Vektoren, Standardschrift Helvetica), ohne fremde Bibliothek. Gleicher Modellstand ergibt
dieselben Bytes.

- Stufe vorschlagen, Seiteneffekt Datei, Job, Meilenstein I1, Profile `plan`, `interop`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `view`: Ansicht aus `view.create_plan`.
  - `path`: Zieldatei `.pdf` im Projektordner.
  - `paper?`: `A4`–`A0` quer; ohne Angabe das kleinste Format, auf das der Plan passt.
- Ohne `apply` nur Bericht, mit `apply` wird die Datei geschrieben. Agenten brauchen dafür eine
  Bestätigung (`E_CONFIRMATION_REQUIRED` mit `confirmation_id`, Z14 d).
- Antwort: `path`, `view`, `paper`, `scale`, `bytes`, `pdf_hash`, `counts`.

## Fehler

- `E_VALIDATION`: `view` ist keine Ansicht, Plan passt nicht auf das Papier (Hinweis mit
  Mindestformat), falsche Dateiendung.
- `E_PERMISSION`: Pfad ausserhalb des Projektordners.
- `E_CONFIRMATION_REQUIRED`: Agent ohne Bestätigung.
- `E_EXPORT_FAILED`: Datei nicht schreibbar.

## Beispiele

```json
→ pdf_export {"view": "PL-0001", "path": "3og-lueftung.pdf"}
← {"ok": true, "result": {"path": "3og-lueftung.pdf", "view": "PL-0001", "paper": "A1", "scale": "1:50"}}
```
