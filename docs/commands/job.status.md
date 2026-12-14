# job.status

Fortschritt eines langen Laufs (C §1.7, K05): Phase, erledigt/gesamt, ETA, Meldung. Long-Poll mit
`wait_s` ≤ 30.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Bis zum ersten Befehl mit «Job ja» (IFC-Import, Paket 13) gibt es keine Jobs; jede Abfrage endet
  mit `E_NOT_FOUND`.

## Wann verwenden

Wenn eine Antwort `status: "running"` mit `job_id` geliefert hat.

## Fehler

- `E_NOT_FOUND`: Job unbekannt oder abgelaufen (24 h nach Abschluss).

## Beispiele

```json
→ job_status {"job_id": "job_unbekannt", "wait_s": 0}
← {"ok": false, "error": {"code": "E_NOT_FOUND"}}
```
