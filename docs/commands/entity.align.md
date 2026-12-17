# entity.align

Elemente an einer Referenz ausrichten: Höhe (`HeightSpec`) und Seite (`LateralSpec`) nach C §6.0,
gemessen am ersten Element. Alle Elemente der Auswahl wandern um denselben Versatz; die Bindung
wird bei jedem geraden, waagrechten Kanal gespeichert, den die Angabe danach trifft (A26 (4)).
«OK Kanal 50 mm unter UK Rohdecke» heisst `{"edge": "top", "datum": "DE-0001.uk", "offset":
"-50 mm"}`; «Achse 300 mm vor Wand» `{"edge": "axis", "datum": "WD-0001.achse", "distance":
"300 mm"}`.

- Stufe vorschlagen, Seiteneffekt Vorschlag, Meilenstein I1, Profil `platzieren`
- Felder (von Claude am 15.12.2026 im Auftrag festgelegt): `refs` (erstes = Messelement, ein
  gerader, waagrechter Kanal), `height`, `lateral`.
- Verbindungen nach aussen müssen frei sein (wie `entity.move`).
- Umfang Paket 42: bündig und mit Abstand (verschieben). Drehen auf «parallel» folgt; liegt das
  Messelement nicht parallel zum Seitenbezug, lehnt der Befehl ab.
- Antwort: `moved`, `offset` (mm), `bound[]` (`element`, `height`, `lateral`), `axis_z` (mm ab
  Projektnull).

## Fehler

- `E_VALIDATION`: weder `height` noch `lateral`, Messelement kein gerader waagrechter Kanal, nicht
  parallel zum Seitenbezug, Element nicht verschiebbar.
- `E_PORT_INCOMPATIBLE`: Verbindung nach aussen.
- `E_AMBIGUOUS_REF`: Messelement liegt auf der Bezugslinie (Seite unklar).
- `E_NOT_FOUND`: Referenz oder Bezug unbekannt.

## Beispiele

```json
→ entity_align {"refs": ["EL-0001"], "height": {"edge": "top", "datum": "DE-0001.uk", "offset": "-50 mm"}, "dry_run": true}
← {"ok": true, "dry_run": true, "result": {"moved": ["EL-0001"], "offset": [0.0, 0.0, 225.0], "bound": [{"element": "EL-0001", "height": true, "lateral": false}], "axis_z": 13225.0}}
```
