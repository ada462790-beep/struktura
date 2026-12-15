# model.snap_points

Fangkandidaten um einen Punkt oder entlang einer Achse (C §6.0.8), gleich für UI und Agent. Jeder
Kandidat nennt Art (`kind`), kanonische Referenz (`ref`), Lage (`xyz`, bei Flächen auch `z`), Abstand
und `snap_id` (`snp_…`, gilt bis zum nächsten Stand). Gespeichert wird bei Platzierbefehlen immer
`ref`, nie die `snap_id`.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `platzieren`
- Prototyp (Paket 18): Referenzschicht mit Achsen (`grid`, `grid_intersection`), Decken
  (`slab_bottom` = `.uk`, flächengrösste Unterseite; `slab_bottom_min` = `.uk_min`, tiefste;
  `slab_top` = `.ok`), Unterzügen (`beam_bottom` = `.uk`) und Wänden (`wall_face` = `.seite.a` links
  bzw. `.seite.b` rechts der Achsrichtung, `wall_axis` = `.achse`). Ports und eigene Bauteile folgen
  mit den Platzierbefehlen.
- Merkmale nach B-7.4.4 aus dem Mesh, Ebenen-Clustering 2 mm (`ref_plane_fit`); die Ausrichtung des
  Referenzmodells (`ref_model.align`) ist eingerechnet.
- `near`: `{"xyz": [x, y, z]}` (Längen nach A08) oder `{"intersect": ["grid:C", "grid:2"]}`.
- `radius`: Standard 1000 mm. `along`: Achse (`grid:C`), Abstand zur Achse statt zum Punkt.
- `kinds`: nur diese Arten. `level`: nur Objekte, die dem Geschoss zugeordnet sind.
- Höchstens 50 Kandidaten, nach Abstand sortiert (`truncated` = true, wenn es mehr gab).
- Abstand zu Achsen in der Ebene (ohne z).

## Fehler

- `E_VALIDATION`: `near` nicht lesbar (`/near`, `/near/xyz`), Achsen parallel (`/near/intersect`),
  Radius nicht positiv (`/radius`), `along` keine Achse (`/along`).
- `E_UNIT`: Länge nicht lesbar.
- `E_NOT_FOUND`, `E_AMBIGUOUS_REF`: Achse fehlt oder ist mehrdeutig.

## Beispiele

```json
→ model_snap_points {"near": {"xyz": ["9000 mm", "2000 mm", "13350 mm"]}, "radius": "500 mm", "kinds": ["slab_bottom", "beam_bottom"]}
← {"ok": true, "result": {"candidates": [{"snap_id": "snp_3f0c…", "kind": "slab_bottom", "ref": "DE-0001.uk", "xyz": ["9000 mm", "2000 mm", "13400 mm"], "z": "13400 mm", "source": "reference", "bindable": true, "score": 0.9, "distance": "50 mm"}], "truncated": false, "radius": "500 mm"}}
```
