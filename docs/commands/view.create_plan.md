# view.create_plan

Legt eine Ansicht `PL-…` an: Grundriss oder Deckenspiegel eines Geschosses mit Massstab und
optionalem Ausschnitt. Die Ansicht speichert nur Einstellungen; `view.render_svg` und
`pdf.export` zeichnen jedes Mal aus dem aktuellen Modell, Pläne veralten also nie.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `plan`
- Felder (Claude, Auftrag «alles selber», 16.12.2026):
  - `level`: Geschoss.
  - `kind`: `floor_plan` (Grundriss) oder `ceiling_plan` (Deckenspiegel, von oben gesehen).
  - `name?`: eindeutig; Vorgabe «<Geschoss> Grundriss» bzw. «<Geschoss> Deckenspiegel».
  - `scale?`: `1:20`, `1:50` (Vorgabe), `1:100`, `1:200`.
  - `area?`: Ausschnitt `{from, to}` (zwei PointRef).
  - `reference?`: Referenzschicht zeigen (Vorgabe `true`).
  - `plan_type?`: Planart im Plankopf: `EIN` Einlagen, `MON` Montage, `AUS` Ausführung, `VOR`
    Vorabzug (Vorgabe).
  - `revision?`: Index im Plankopf, z. B. `A`.
- Inhalt (wie `view.render_svg`): Räume mit Nummer, Name und Fläche, Wände (eigene als Umriss,
  Referenzwände), Unterzüge, Kanäle, Rohre, Formstücke, Bauteile.
- Antwort: `id`, `name`, `kind`, `level`, `scale`, `extent` (Breite/Höhe in mm), `paper`
  (kleinstes passendes Format quer oder `null`), `counts`.

## Fehler

- `E_VALIDATION`: kein Geschoss, Name doppelt, Ausschnitt ohne Fläche.
- `E_NOT_FOUND`: Geschoss oder Punktbezug unbekannt.

## Beispiele

```json
→ view_create_plan {"level": "level:3.OG", "kind": "floor_plan", "name": "3.OG Lüftung", "scale": "1:50"}
← {"ok": true, "result": {"id": "PL-0001", "name": "3.OG Lüftung", "kind": "floor_plan", "level": "3.OG", "scale": "1:50", "paper": "A1"}}
```
