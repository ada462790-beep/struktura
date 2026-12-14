# Paket 9: Vorschlag-Zyklus über CLI

Status: in Arbeit
Woche (Vollzeit): 4

## Inhalt

**Vorschlag-Zyklus über CLI:** `dry_run` → Vorschlag → `proposal.accept`/`proposal.reject`/`proposal.withdraw` → `history.undo`; Idempotenz (Z13); Testpolicy-Approver `--approver-policy` (B-12.11, A29)

## Abnahme

Kontrakttests (3), (4), (5) grün für `level.create`, `entity.set`, `entity.delete`, `proposal.accept`, `proposal.withdraw`, `history.undo`

## Offene Frage (2026-12-14, an den Auftraggeber)

Für fünf der sechs Abnahme-Befehle gibt es in C und B nur Zweck und Stufe, aber kein Eingabeschema.
Nur `proposal.accept` ist in C §6.5 vollständig festgelegt. Nach CLAUDE.md entscheide ich das nicht
selbst. Vorschlag zur Freigabe (Feldnamen nach C §1.3/§1.4 und B-9.3; Common-Parameter kommen über
`allOf` dazu):

| Befehl | Eingabe (Entwurf) | Grundlage |
|---|---|---|
| `level.create` | `name` (z. B. `"3.OG"`), `long_name?`, `order` (EG = 0), `fbok` (Länge ab Projektnull) **oder** `storey_height` (verkettet ab Geschoss darunter), `floor_build_up?` (Standard `"0 mm"`), `uk_abh?`, `named?: [{name, rel_fbok}]`; alternativ `stack: {from, to, storey_height: [Länge …]}` | B-9.3.1 `Level`, B-9.3.2 |
| `entity.set` | `refs: [Ref ≥ 1]`, `set: {"<komponente>": {Merge Patch}}` oder `name` für den Namen; ein Patch für alle `refs` | B-4.9 (`set` = JSON Merge Patch, Schlüssel `""` = Name) |
| `entity.delete` | `refs: [Ref ≥ 1]`, `policy?: "move_to:<GE-…>"` (nur Geschosse) | C §3, B-9.3.2 |
| `proposal.withdraw` | `proposal: "VS-…"` | C §3, Muster von `proposal.accept` |
| `history.undo` | `changeset?: "<ID>"` (Agenten Pflicht, Menschen ohne = letzter eigener Schritt) | A05, B-4.13 |

Antworten: Hülle nach C §1.5 mit `proposal {id, status}`, `diff {created, modified, deleted, summary}`.

**Zweite Frage – Test-Approver (B-12.11):** Die Policy muss signiert sein (ed25519), und die
CI-Schlüssel verwaltet nur der Auftraggeber. Für Paket 9 brauche ich entweder einen von dir erzeugten
CI-Testschlüssel (öffentlicher Teil ins Repo, privater als GitHub-Secret) oder die Freigabe, für
Paket 9 nur unsignierte Policies in Test-Builds zuzulassen und die Signatur in einem eigenen Paket
nachzuziehen. Offen ist auch noch der ADR zu `--approver-policy` als Katalog-Ausnahme (B-12.11).

**Entscheide Auftraggeber (14.12.2026):** Eingabefelder wie oben freigegeben. Test-Approver vorerst
unsigniert, nur in Test-Builds (Release-Builds lehnen jede Policy ohne gültige Signatur ab);
Signaturprüfung folgt in einem eigenen Paket. Gemeinsame Schemas stehen jetzt in C §6.0.2.
