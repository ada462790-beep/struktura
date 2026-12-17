# ADR-0004 CEL als Ausdruckssprache (Spike G4b, Paket 14)

Status: vorgeschlagen (Paket 14, Freigabe Auftraggeber offen)

## Frage

A09 (Hypothese H): Trägt eine Rust-Implementierung von CEL die eine Ausdruckssprache für Abfragen,
Prüfregeln und Formeln/Port-Schablonen, mit eigenem Grössentyp und unter Z04 (lesend p95 < 50 ms) für
einen Nachfilter über 10'000 Entitäten? Rückfall laut B-4.5: Starlark-Teilmenge mit gleicher
Schnittstelle.

## Ergebnis

**A09 bestätigt, mit zwei eigenen Bausteinen.** Implementierung: `cel` 0.16.1 (cel-rust, MIT; Parser
`antlr4rust`, BSD-3-Clause), gepinnt mit `=0.16.1`. Code: `crates/stk-core/src/cel.rs`
(`stk-cel v1`), Tests: `crates/stk-core/tests/cel_spike.rs`.

| Prüfpunkt | Ergebnis |
|---|---|
| 30 Fälle (10 Abfrage, 10 Prüfregel inkl. Meldungsschablone, 10 Port-Schablone) | alle grün |
| Grössentyp | eigener CEL-Typ `stk.Quantity` (SI + Dimension, A08) über die `Val`-Schnittstelle von cel-rust: Vergleich, `+`, `-` nur bei gleicher Dimension, `×`/`÷` mit Zahl, Grösse ÷ Grösse = Zahl; Mischungen sind Fehler, nie still falsch |
| Komponentendaten | ohne Kopie als Sicht (`e.segment.flow`); Strings mit Einheit und `{value, unit}` werden Grössen |
| Leistung 10'000 Entitäten, Release, 1 Kern Xeon 2.3 GHz | einfacher Filter p95 31 ms; mit `ref`, `level_of`, `system_of` p95 44 ms (unter Z04 50 ms) |
| Kostenmodell | eigenes statisches Modell (Knoten × Funktionsgewicht, Comprehension-Rumpf × 100), Grenze 10'000 je Entität beim Kompilieren; zur Laufzeit Iterationsbudget 1'000 je Auswertung (cel-rust) |
| Determinismus | keine Uhr, kein Zufall; Bibliothekslisten nach ID sortiert |

## Was cel-rust nicht kann und wir selbst bauen

1. **Kein Typprüfer.** cel-rust parst und wertet aus, prüft aber keine Typen. Eigene Prüfung beim
   Kompilieren (`Checker`): Syntax mit Spalte, nur bekannte Funktionen und Variablen (`e`; bei
   Formeln `type`, `host`, `level`, `size`), `q()`/`ref()` nur mit gültigem Literal (Referenz wird
   aufgelöst), Literal gegen Literal verschiedener Dimension, Grösse gegen reine Zahl, `Zahl × …`.
   Dimensionen von Komponentenfeldern sind beim Kompilieren unbekannt; solche Fehler kommen bei der
   Auswertung mit klarer Meldung. Volle statische Dimensionsprüfung braucht Feldtypen in den
   Komponenten-Schemas (später, rückwärtskompatibel).
2. **Kein Kostenmodell wie cel-go.** Eigenes statisches Modell + Iterationsbudget der Bibliothek.

## Einschränkungen von `stk-cel v1` (dokumentiert, getestet)

- Grösse × Grösse (z. B. Fläche aus zwei Längen) gibt es nicht; die Dimensionen in A08 haben keine
  Algebra. Verhältnisse über `a / q('1 m3/h')`.
- Zahl vorn (`2 * size.d`) ist ein Kompilierfehler mit Hinweis; `size.d * 2` geht.
- `within`, `intersects` folgen mit den Hüllkörpern (Paket 17); bis dahin Kompilierfehler.
- `calc(e, …)` liefert `null`, bis es gültige CalcRuns gibt (A10).
- Laufzeitfehler einer Entität im `where` brechen die Abfrage mit `E_VALIDATION` (Kurz-ID in der
  Meldung) ab, statt die Entität still auszulassen.
- cel-rust nutzt intern `HashMap` für Map-Werte. Unsere Ausdrücke erzeugen keine Map-Ergebnisse;
  Iteration über Maps ist in v1 nicht vorgesehen. Prüfen bei jedem Versions-Update.
- Formelergebnisse: Grössen als String nach A08 (Längen in mm, quantisiert nach A17), Entitäten als
  Kurz-ID, Komponentendaten als JSON-Text.

## Folgen

- `model.query` nimmt `where` an (Entscheid 14.12.2026: Feldname `where`).
- A09 kann von H auf E gehen; das ändert das Register A und braucht den Auftrag des Auftraggebers.
- Abhängigkeit beobachten: cel-rust ist aktiv (0.16.1 vom 24.11.2026), die API ändert sich zwischen
  Minor-Versionen deutlich. Pin auf `=0.16.1`, Update nur mit eigenem Paket und diesen Tests.
- Rückfall Starlark wird nicht gebraucht.
