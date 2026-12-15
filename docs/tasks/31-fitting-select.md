# Paket 31 (Welle C): `fitting.select` – passende Formstücke finden

Status: fertig zur Prüfung

## Inhalt

`fitting.select {a, b?, kind?, fittings?}` (Felder vom Auftraggeber am 15.12.2026 freigegeben):
Katalogtypen mit einem Port gleichen Ø, der nach A13 direkt an `a` steckt; mit `b` muss ein
anderer Port an `b` passen; Bögen mit Winkelreihe, nötigem Winkel und `exact`.

## Abnahme

- Offenes Rohrende Ø 250: Bogen, Nippel, Endkappe, Reduktionen 250/160 und 250/200; nicht die
  Reduktion mit Muffe (female an female). Filter `kind` und `prefer_types`.
- Zwei Rohrenden mit 90°: Bogen (`exact`) und Nippel; Ø 250 → 160: nur Reduktion 250/160.
- Fehlerfälle getestet; das Doku-Beispiel läuft wie gezeigt.

Tests: `crates/stk-place/tests/select.rs` (4, brauchen den IFC-Worker).

## Übergabenotiz

Nicht drin: Lageprüfung (ob das Teil geometrisch zwischen a und b passt; das rechnet
`connector.connect`), eckige Typen, Übergänge, Muffen. Ein Kandidat je Typ und Grösse.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test select`.
