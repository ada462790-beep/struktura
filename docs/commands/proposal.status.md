# proposal.status

Status eines Vorschlags inkl. `confirmation_id` und Stand nach Übernahme; Abkürzung zu
`confirmation.status` (B-5.6.2).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- `wait_s` (Long-Poll bis 30 s) wird angenommen; bis zur UI antwortet der Kern sofort, weil headless
  niemand ausser der Testpolicy entscheidet.

## Wann verwenden

Nach `E_CONFIRMATION_REQUIRED`, um zu sehen, ob der Mensch bestätigt hat.

## Fehler

- `E_NOT_FOUND`: Vorschlag unbekannt.

## Beispiele

```json
→ proposal_status {"proposal": "VS-0001", "wait_s": 0}
← {"ok": true, "result": {"proposal": "VS-0001", "status": "accepted", "revision_after": 1}}
```
