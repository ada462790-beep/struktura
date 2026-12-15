# Paket 18: `model.snap_points`-Prototyp

Status: zur Prüfung (PR)
Woche (Vollzeit): 9

## Inhalt

**`model.snap_points`-Prototyp:** Fangziele Achse, UK Rohdecke, UK Unterzug, Port, Wandseite aus der Referenzschicht; BVH; Ausgabe nach C §6.0.8

## Abnahme

p95 gegen Z04 auf einem Z01-Geschoss; 20 Lage-Property-Tests nach Z42; `DE-0031.uk` und `TR-0007.uk` im Leitbeispiel-Fixture gefunden

## Offene Frage (14.12.2026)

C §6.0.8 legt für `radius` keinen Standardwert fest (Z43 ist der UI-Fangradius in Pixeln). Umgesetzt
ist 1000 mm als Annahme. Frage an den Auftraggeber: Standardradius für Agenten?

**Entscheid 15.12.2026:** Standardradius bleibt 1000 mm (Auftraggeber hat den Entscheid an Claude
übergeben). Befund aus Paket 11 (B3): Ein Punkt auf FBOK-Höhe findet die Decke 2,9 m darüber mit
1 m nicht, und die leere Liste sagt das nicht. Ein Hinweisfeld bei leerer Liste wäre ein neues
Ausgabefeld und braucht eine eigene Freigabe.

## Übergabenotiz (14.12.2026)

**Fertig**
- `stk-place/src/features.rs`: Fangmerkmale nach B-7.4.4 aus dem Mesh (Decke `uk` flächengrösste
  Unterseite, `uk_min` tiefste, `ok` höchste, Hinweis bei Stufen > 5 %; Wand `seite.a`/`seite.b`/
  `achse` aus den zwei dominanten parallelen Flächen; Ebenen-Clustering 2 mm).
- `stk-place/src/snap.rs`: `model.snap_points` nach C §6.0.8 als Leser der Sitzung
  (`Session::readers`, braucht die Mesh-Blobs), BVH über die Hüllquader, Merkmal-Cache je Mesh,
  Achsen und Achsschnitte aus `grid_axes`, Ausrichtung des Referenzmodells eingerechnet.
- Mesh-Format nach `stk_model::mesh` verschoben (eine Quelle für Import und Fang).
- Tests `crates/stk-place/tests/snap.rs`: Leitbeispiel (UK Decke +2'900 und UK Unterzug +2'700 ab
  FBOK 3.OG gefunden), Achsschnitt C/2, Wandseiten, Filter und Fehler, 2 Lage-Eigenschaften nach Z42
  mit je 20 Fällen (UK unter dem Suchpunkt; nach `ref_model.align` mit Versatz und Drehung folgen
  Achsschnitt, UK und Wandachse auf ≤ 0,1 mm).

**Messung Z04** (Release, 4 Kerne, synthetisches Z01 aus Paket 13, 3.OG, 500 zufällige Punkte,
Radius 500 mm): p50 0,38 ms, p95 0,51 ms, max 0,71 ms; erster Aufruf mit Indexaufbau 14 ms.

**Abweichungen / Annahmen**
- Im Leitbeispiel heissen Decke und Unterzug `DE-0001` und `TR-0001` (laufende Kurz-IDs beim
  Import), nicht `DE-0031`/`TR-0007` wie im Beispiel C §6.0. Gefunden werden beide.
- `seite.a` = links der Achsrichtung; ohne IFC-Achsdarstellung ist die Richtung aus den Flächen
  abgeleitet (deterministisch, aber nicht «innen/aussen»).
- Ports, eigene Bauteile, Abhangdecken, Öffnungen, `wall_end` und Stützen folgen mit den
  Platzierbefehlen; `snap_id` als Eingabe (`{"snap": …}`) ebenfalls.

**Prüfen**: `STK_IFCD_PYTHON=.venv-ifcd/bin/python cargo test -p stk-place`.
