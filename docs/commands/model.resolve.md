# model.resolve

Referenz nach C §1.3 prüfen und kanonisch zurückgeben: Kurz-ID oder `kategorie:name`, optional mit
benanntem Teil (`EL-0201.port[b]`, `DE-0031.uk`). Bei unbekannten Referenzen nennt der Hinweis
ähnliche Kurz-IDs und Namen.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Ob der benannte Teil existiert, prüfen ab Paket 17/18 die Generatoren und Fangpunkte; bis dahin
  wird er unverändert zurückgegeben.

## Wann verwenden

Bevor eine Referenz in einen schreibenden Befehl übernommen wird, oder nach `E_NOT_FOUND`.

## Fehler

- `E_NOT_FOUND`: nicht auflösbar (`hint` mit ähnlichen Namen).
- `E_AMBIGUOUS_REF`: mehrdeutig.

## Beispiele

```json
→ model_resolve {"ref": "level:EG"}
← {"ok": true, "result": {"canonical": "GE-0001", "short_id": "GE-0001", "category": "level", "name": "EG", "part": null}}
```

```json
→ model_resolve {"ref": "GE-0001.fbok"}
```
