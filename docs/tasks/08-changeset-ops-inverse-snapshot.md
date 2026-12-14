# Paket 8: Changeset, Ops, Inverse, Snapshot

Status: zur Prüfung (PR)
Woche (Vollzeit): 3–4

## Inhalt

**Changeset, Ops, Inverse, Snapshot:** in `stk-core` und `stk-model` persistenter Snapshot, Model Actor (nur Übernahme), Schreib- und Lesemenge

## Abnahme

`struktura replay` bitgleich (Ebene 1); Property-Test: Folge aus `create`/`set`/`delete` plus Undo ergibt den Ausgangs-Hash

## Übergabenotiz (2026-12-14)

**Fertig**
- `stk-model`: `Entity`, `Component`, `Relation`, unveränderlicher `State` mit `Arc`-geteilten Werten, `Snapshot { rev, state }`. Hashes nach B-4.15 (Komponente `(key, v, data)`, Entität, eingehender Beziehungsindex, `state_hash`), JSON-Form `"b3:<hex>"`.
- `stk-core::ops`: die sieben Ops aus B-4.9 (`create`, `delete`, `set`, `add`, `remove`, `relate`, `unrelate`) mit Vorbedingungen (`pre`, `pre_in`, `post`), Lesemenge (`reads`), Inversen, JSON Merge Patch (RFC 7396) und Rückpatch. Fehler mit Registercodes (`E_PROPOSAL_CONFLICT`, `E_NOT_FOUND`, `E_READ_ONLY_REFERENCE`, `E_VALIDATION`).
- `stk-core::actor`: Model Actor (B-4.10 Schritte 13–15): prüft, wendet an, bildet Inverse, schreibt Changeset, Arbeitsstand-Zeilen, `changeset_touch`, `undo_stack`, Audit und Kopf in einer Transaktion; publiziert den neuen Stand per Arc-Tausch. `undo` nur für eigene Changesets (`E_PERMISSION` sonst), Redo-Zweig wird bei neuem eigenem Changeset verworfen. `replay` spielt das Op-Log ab Stand 0 und vergleicht mit dem Arbeitsstand.
- CLI: `struktura replay <datei.stk>` (Exit 0 = bitgleich, 1 = Abweichung/Fehler).
- Tests: Property-Test (256 Fälle, rein) – jede Folge aus create/set/rename/add/remove/relate/unrelate/delete plus Undo erreicht jeden Zwischenstand und den Ausgangs-Hash; Property-Test über Datei und Actor (24 Fälle) inkl. Wiederöffnen und Replay; fremdes Undo → `E_PERMISSION`; veralteter Set → `E_PROPOSAL_CONFLICT`; Undo nach fremder Änderung → `E_PROPOSAL_CONFLICT` (keine stille Kaskade); manipulierter Arbeitsstand → Replay meldet Abweichung.

**Annahmen (bitte bestätigen oder korrigieren)**
- `null` in Komponentendaten wird beim Speichern entfernt («Feld fehlt» = «null»), weil JSON Merge Patch `null` nicht als Wert setzen kann. Beispiel B-4.9 `"insulation": null` wird damit zu «kein Feld».
- `delete` verlangt, dass keine Beziehung mehr an der Entität hängt; der Befehl löst sie im selben Changeset vorher mit `unrelate`. `pre_in` wird an der Stelle der Op geprüft (sequenzielle Semantik).
- Schlüssel `""` bei `set` ändert nur den Namen (`{"name": …}`).
- Undo eines Changesets, dessen Inverse an fremden Änderungen scheitert, liefert vorerst `E_PROPOSAL_CONFLICT`. Der Vorschlag «Kanalzug zurücknehmen mit Abhängigen» (B-4.13) kommt mit dem Vorschlagszyklus (Paket 9 ff.).

**Nicht fertig**
- Neuvalidierung im Compute-Pool, wenn Nachbarn seit `base_rev` geändert wurden (B-4.10 Schritt 13): braucht Ableitungen, folgt später.
- Tabelle `snapshot` (gespeicherte Vollzustände) wird noch nicht geschrieben; Replay startet immer bei Stand 0.
- Der Zustand teilt Entitäten über `Arc`, kopiert aber die `BTreeMap` je Übernahme (O(n) Zeiger). Für Z07 bei grossen Projekten ggf. auf eine persistente Map wechseln; messen mit G4b.
- Kurz-ID-Vergabe (`short_id_seq`) und Idempotenz-Tabelle: Paket 9.

**Prüfen**: `cargo test -p stk-model -p stk-core`, `cargo xtask check-fast`, `struktura replay <datei.stk>`.
