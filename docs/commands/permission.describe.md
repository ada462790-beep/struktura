# permission.describe

Beschreibt die Rechte der eigenen Sitzung: Stufe, Modus, aktive Approver-Policy und die
Bestätigungsregeln, so wie die Sitzung sie anwendet (Z14, K07). Ein Agent sieht damit vor dem
Schreiben, ob eine Übernahme eine Bestätigung braucht.

- Stufe lesen, Seiteneffekt keiner, Meilenstein I1, kein MCP-Profil (Register)
- Felder (Claude, Auftrag «alles selber», 16.12.2026): keine.
- Antwort: `principal`, `kind` (`human`/`agent`), `level`, `allowed_levels`, `mode`
  (`vorschlagen`/`ausfuehren`), `writes` (immer `proposal`; `apply` übernimmt),
  `apply_needs_confirmation`, `profile`, `approver_policy` (`policy_id`, `valid_until`,
  `confirms`, `only_entity_kinds`, `max_deletions` oder `null`), `confirmation_rules` (je
  `reason`, `rule`, `applies`, `policy_confirms`), `decides_confirmations` (nur Mensch),
  `tainted`.
- Regeln: `accept_in_mode_vorschlagen` (Agent im Modus vorschlagen übernimmt nur mit
  Bestätigung), `deletions_over_20`, `file_export` (Seiteneffekt Datei → `BS-…`).

## Fehler

- `E_VALIDATION`: unbekanntes Feld (Schema).

## Beispiele

```json
→ permission_describe {}
← {"ok": true, "result": {"kind": "agent", "level": "vorschlagen", "allowed_levels": ["lesen", "vorschlagen"], "mode": "vorschlagen", "writes": "proposal", "apply_needs_confirmation": true, "approver_policy": null}}
```
