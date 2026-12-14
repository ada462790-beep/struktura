# Paket 9: Vorschlag-Zyklus über CLI

Status: offen
Woche (Vollzeit): 4

## Inhalt

**Vorschlag-Zyklus über CLI:** `dry_run` → Vorschlag → `proposal.accept`/`proposal.reject`/`proposal.withdraw` → `history.undo`; Idempotenz (Z13); Testpolicy-Approver `--approver-policy` (B-12.11, A29)

## Abnahme

Kontrakttests (3), (4), (5) grün für `level.create`, `entity.set`, `entity.delete`, `proposal.accept`, `proposal.withdraw`, `history.undo`
