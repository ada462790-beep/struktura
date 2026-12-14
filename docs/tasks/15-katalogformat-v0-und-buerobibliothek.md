# Paket 15: Katalogformat v0 und Bürobibliothek

Status: in Arbeit (PR, Normdaten offen)
Woche (Vollzeit): 7

## Inhalt

**Katalogformat v0 und Bürobibliothek:** JSON Schema nach A25 (Typ, Reihe bzw. Raster `size_mode`, Winkel `angle_mode`, Port-Schablonen mit `joint`, `gender`, `insertion`, `overhang`, Lieferlänge, `bendable`, `support_allowance`, `service_zones`, `install_reference`; ohne CEL), `library.stklib`, Normreihen SN EN 1506 (rund, mit Nippel und Muffe) und SN EN 1505 (eckig, Raster) als Daten; `library.search`, `library.get`, `library.list_sizes`

## Abnahme

Schema-Lint grün; alle Normgrössen abfragbar; Raster eckig liefert jedes Mass im Herstellerraster; Freigabe der Daten durch den Auftraggeber (CODEOWNERS, `confirmed_by_review`); Format v0 eingefroren

## Offene Frage

**1. Eingabefelder der drei Lesebefehle** (C nennt nur den Zweck; Entwurf nach den Beispielen in
B-5, B-7 und B-8):

| Befehl | Feld | Bedeutung |
|---|---|---|
| `library.search` | `query` | Freitext über Name, Produktlinie, Schlüssel |
| | `category` | Kategorie der Exemplare (`duct`, `fitting`, …) |
| | `shape` | `round` \| `rect` |
| | `manufacturer` | Hersteller oder `"Norm"` |
| | `medium` | z. B. `Luft` |
| | `dimension` | Anschlussdimension, z. B. `"Ø250"`, `"400x200"` |
| | `article_number` | Artikelnummer |
| `library.get` | `type` | `TypeRef` `"lib:<schlüssel>"` |
| `library.list_sizes` | `type` | `TypeRef` |
| | `range` | `{from, to}` Nennmass |
| | `connects_to` | nur Grössen, die an diese Dimension passen |

**2. Normdaten.** Die Werte der Normreihen (Durchmesser, Seitenmasse, Formstückmasse, Einstecktiefen,
Raster) stehen in SN EN 1506 und SN EN 1505, die nicht im Repo liegen. Die Dateien unter `catalogs/`
braucht der Auftraggeber (CODEOWNERS, `confirmed_by_review`). Bis dahin laufen die Tests mit
Testdaten unter `fixtures/catalogs/` (ausdrücklich keine Normwerte).

## Übergabenotiz

**Fertig**

- `schemas/catalog/v0.json`: Katalogformat v0 nach A25 (Typ, Reihe bzw. Raster `size_mode`,
  Winkel `angle_mode`, Port-Schablonen mit `joint`, `gender`, `insertion`, `overhang`, Lage;
  Lieferlänge, `bendable`, `support_allowance`, `service_zones`, `install_reference`, Formstücke je
  Rolle; ohne CEL, Werte aus der Grössenzeile über `{"column": …, "factor", "add"}`).
- `crates/stk-library`: Schema-Lint (`format::lint`: Spalten, Doppel, Raster nur eckig, Bogen mit
  Winkel, Vorzugsmasse, Port-Masse je Form, Richtung normiert, Formstück-Verweise, `confirmed_by_review`
  nur unter `catalogs/`), Bürobibliothek `library.stklib` (SQLite, eigenes Schema 1, Import ersetzt
  einen Katalog als Ganzes, Inhalts-Hash BLAKE3), Reihe/Raster mit `E_SIZE_NOT_IN_SERIES` und den
  nächstgelegenen Grössen, Befehle `library.search`, `library.get`, `library.list_sizes`.
- CLI: `struktura library import [--library <datei>] <katalog.json>…`, `struktura library lint …`;
  Sitzungen finden die Bibliothek über `STK_LIBRARY` bzw. den Standardort je Betriebssystem.
- Testdaten `fixtures/catalogs/test-rund.json`, `test-eckig.json` (frei erfunden, `untrusted`).

**Nicht fertig**

- Normdaten SN EN 1506 und SN EN 1505 unter `catalogs/` (Werte vom Auftraggeber, siehe Offene Frage).
- Freigabe der Daten (`confirmed_by_review`) und damit «Format v0 eingefroren».
- Befehl `library.import` (Stufe verwalten, Job) folgt mit den Jobs; bis dahin die CLI.

**Annahmen**

- Grössenschlüssel: rund `"250"`, eckig `"400x200"`, Reduktion `"250/160"` (wie in den Beispielen
  von B-5).
- `range` gilt für das erste Nennmass, beim Raster für Breite und Höhe.
- Exemplarwerte `length` und `angle` dürfen in Port-Lagen stehen (Generator rechnet sie).

**Prüfen**

```
cargo test -p stk-library
struktura library lint fixtures/catalogs/*.json
```
