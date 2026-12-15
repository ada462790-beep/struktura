# Paket 44 (Welle E): `proposal.reject` – Vorschlag verwerfen

Status: fertig zur Prüfung

## Inhalt

`proposal.reject {proposal, reason}` (Felder aus C: `reason` Pflicht, ≤ 500, C §1.4). Nur der
Mensch verwirft (X18); ein Agent bekommt `E_PERMISSION` mit Folgeaufruf `proposal.withdraw`. Die
Begründung steht im Audit (`Actor::close_proposal_with`, `close_proposal` delegiert).

## Abnahme

- Mensch verwirft Agenten-Vorschlag: Status `rejected`, Modell-Stand unverändert, Begründung im
  Audit, Audit-Kette gültig; danach accept/reject → `E_PROPOSAL_CLOSED`.
- Fehler: unbekannt → `E_NOT_FOUND`; Begründung leer/fehlt → `E_VALIDATION`; Agent → `E_PERMISSION`.

Tests: `crates/stk-core/tests/proposal_reject.rs` (3).

## Übergabenotiz

Welle E (von Claude gewählt, «Prüfen und Sehen»): 44 proposal.reject, 45 model.validate,
46 check.run + check.list_findings, 47 proposal.check, 48 segment.list, 49 view.render_svg,
50 ifc.export. Reihenfolge kann sich nach Befund ändern.
