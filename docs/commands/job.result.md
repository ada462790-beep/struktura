# job.result

Ergebnis eines abgeschlossenen Jobs, in derselben Hülle wie ein synchroner Aufruf (C §1.7).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`

## Wann verwenden

Nachdem `job_status` den Abschluss gemeldet hat.

## Fehler

- `E_JOB_RUNNING`: Job läuft noch (wiederholbar, `job_status` mit `wait_s`).
- `E_NOT_FOUND`: Job unbekannt.

## Beispiele

```json
→ job_result {"job_id": "job_unbekannt"}
← {"ok": false, "error": {"code": "E_NOT_FOUND"}}
```
