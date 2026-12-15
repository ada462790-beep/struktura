# session.info

Sitzungskontext der Verbindung: `session_id`, Projekt, Stand, Prinzipal, Stufe, Modus, Profil,
Katalogversion und Taint mit Quellen (B-5.3.2, Detailstufe 0).

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, Profil `core`
- Der Taint (gelesene Fremdquellen, K09) ist bis zum IFC-Import (Paket 13) immer leer.

## Wann verwenden

Zu Beginn eines Gesprächs, um Stufe, Modus und Stand zu kennen, bevor geschrieben wird.

## Fehler

- `E_SESSION_EXPIRED`: `session_id` gehört nicht zu dieser Verbindung.

## Beispiele

```json
→ session_info {}
← {"ok": true, "result": {"session_id": "ses_…", "revision": 1, "level": "verwalten", "profile": ["core"], "tainted": false}}
```
