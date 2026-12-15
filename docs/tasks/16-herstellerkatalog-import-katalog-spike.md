# Paket 16: Herstellerkatalog-Import (Katalog-Spike)

Status: Spike fertig, Offene Fragen beim Auftraggeber
Woche (Vollzeit): 8

## Inhalt

**Herstellerkatalog-Import (Katalog-Spike):** `library.import` für den ersten Herstellerkatalog mit Artikelnummern und Port-Schablonen

## Abnahme

100 % der Artikel importiert oder mit Grund abgewiesen; Importzeit gemessen gegen Z51; Fuzzing des Imports 1 h ohne Absturz

## Entscheid 15.12.2026: erster Hersteller TROX

Der Auftraggeber hat den Entscheid an Claude übergeben («mach 1-4 was du denkst»). Erster Katalog:
**TROX Drosselklappe VFR** (rund, 10 Nenngrössen, Stutzen nach EN 1506/EN 13180). Grund: Die Werte
stehen vollständig in einem öffentlichen Datenblatt, das Produkt hat zwei runde Anschlüsse und
passt damit zu den Generatoren aus Paket 17. Sobald der Auftraggeber eine Lieferantenliste schickt,
kommt der nächste Katalog daraus.

## Ergebnis

| Prüfpunkt | Ergebnis |
|---|---|
| Katalog `fixtures/catalogs/hersteller/trox-vfr.json` | 12 Typen (2 Materialien × 6 Antriebe), 120 Artikel mit Bestellschlüssel als Artikelnummer (`VFR-A2/160/E01`), Port-Schablonen `port[a]`/`port[b]` (Stutzen, `push`, `male`), Spalten ØD, Baulänge, Gewicht |
| 100 % importiert oder abgewiesen | `Library::import_partial`: Typen mit Befunden werden einzeln mit Grund (JSON-Pointer im Original, Meldung) abgewiesen, die übrigen importiert; Typen, die auf einen abgewiesenen Typ verweisen, fallen mit Grund mit. Nur Befunde am Kopf weisen den ganzen Katalog ab. Test: importiert + abgewiesen = alle Typen bzw. alle 120 Artikel |
| Z51 (2'000 Artikel < 30 s) | 200 Typen × 10 Artikel: **0,04 s** Release, 0,15 s Debug (4 Kerne). Z51 kann von H auf E |
| Fuzzing 1 h | siehe unten |

### Fuzzing

`crates/stk-library/tests/fuzz_import.rs`: zufällige Änderungen am TROX-Katalog (Schlüssel löschen,
Werte ersetzen, Listen verdoppeln oder umstellen, Textbytes verändern, Saat fest). Prüft bei jedem
Lauf: kein Absturz; bei Erfolg sind 100 % der Typen importiert oder mit mindestens einem Grund
abgewiesen; ein Fehler hat immer einen Text. In CI läuft der Test 2 s, der Abnahmelauf 1 h:

```
STK_FUZZ_SECS=3600 STK_FUZZ_SEED=20261215 cargo test --release -p stk-library --test fuzz_import -- --nocapture
```

Ergebnis Abnahmelauf 15.12.2026: **2'541'279 Läufe in 3'600 s, kein Absturz, keine verletzte Prüfung** (Saat 20261215, davon 26'245 lesbare Textmutationen; Release, 4 Kerne).

### Quelle der Daten

TROX Produktdatenblatt VFR, PD-03/2026 DE/de, Seiten 7 (Bestellschlüssel) und 9–10 (Masse,
Gewichte), www.trox.de. Das Skript `fixtures/catalogs/hersteller/make_trox_vfr.py` erzeugt die Datei und nennt die
Quelle. Die Daten sind `untrusted` (K09) und liegen unter `fixtures/`, nicht unter `catalogs/`.

## Offene Fragen

1. **`library.import` als Befehl.** Laut Register: Stufe `verwalten`, Seiteneffekt `Modell`, Job.
   Die Bürobibliothek ist aber eine eigene Datei ausserhalb der `.stk` (A25). Der Schreibpfad
   (Changeset → Vorschlag → Übernahme) kennt keinen Schritt, der beim Übernehmen in die Bibliothek
   schreibt. Wann soll der Befehl schreiben: sofort (wie die CLI), erst beim Übernehmen eines
   Vorschlags, oder nie ohne `apply`? Und welche Eingabefelder (Vorschlag: `path`, `dry_run`)?
   Bis dahin importiert die CLI `struktura library import`, jetzt mit Bericht je Typ.
2. **CSV.** Das Register nennt JSON/CSV; umgesetzt ist nur JSON (Format v0). Ein CSV-Format ist
   nicht beschrieben.
3. **Fehlende Herstellerangaben.** Das Datenblatt nennt die Einstecktiefe der Stutzen, den
   Wartungsraum des Stellantriebs und die Lage der Klappenebene nicht eindeutig. Diese Felder
   fehlen im Katalog; erfunden wird nichts. Für Kollision auf der Montagehülle braucht es sie.
4. **Nutzung der Herstellerdaten.** Die Werte stammen aus einem öffentlichen Datenblatt und dienen
   als Testdaten im privaten Repo. Ob sie so bleiben dürfen oder TROX gefragt wird, entscheidet der
   Auftraggeber.

## Übergabenotiz

- **Fertig:** `stk-library/src/import.rs` (Abweisung je Typ), CLI mit Bericht, TROX-Katalog,
  Tests `import_partial.rs` (4) und `fuzz_import.rs`, Z51-Messung, 1-h-Fuzzing.
- **Nicht fertig:** Befehl `library.import` in der Sitzung (Offene Frage 1), CSV (Frage 2).
- **Annahmen:** Ein Artikel = eine Zeile der Grössenliste; der Bestellschlüssel ist die
  Artikelnummer; jede Variante (Material × Antrieb) ist ein eigener Typ.
- **Prüfen:** `cargo test -p stk-library`; `struktura library import --library /tmp/l.stklib
  fixtures/catalogs/hersteller/trox-vfr.json`.
