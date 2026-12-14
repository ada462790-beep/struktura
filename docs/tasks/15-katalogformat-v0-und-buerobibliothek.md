# Paket 15: Katalogformat v0 und Bürobibliothek

Status: offen
Woche (Vollzeit): 7

## Inhalt

**Katalogformat v0 und Bürobibliothek:** JSON Schema nach A25 (Typ, Reihe bzw. Raster `size_mode`, Winkel `angle_mode`, Port-Schablonen mit `joint`, `gender`, `insertion`, `overhang`, Lieferlänge, `bendable`, `support_allowance`, `service_zones`, `install_reference`; ohne CEL), `library.stklib`, Normreihen SN EN 1506 (rund, mit Nippel und Muffe) und SN EN 1505 (eckig, Raster) als Daten; `library.search`, `library.get`, `library.list_sizes`

## Abnahme

Schema-Lint grün; alle Normgrössen abfragbar; Raster eckig liefert jedes Mass im Herstellerraster; Freigabe der Daten durch den Auftraggeber (CODEOWNERS, `confirmed_by_review`); Format v0 eingefroren
