# Paket 35 (Welle C): `entity.move` – Kanäle, Formstücke, Bauteile verschieben

Status: fertig zur Prüfung

## Inhalt

`entity.move {refs, offset? [x, y, z] | from + to}` (Felder vom Auftraggeber am 15.12.2026
freigegeben; Verbindungen nach aussen müssen frei sein). Verschiebt `origin`, `vertex`, `axis` und
alle Ports; Verbindungen innerhalb der Auswahl bleiben. Senkrecht verschobene Kanäle verlieren die
gebundene Höhe (`run.height` → null), frei gesetzte Bauteile erhalten die neue Lage als Punkt
(Höhenbindung gelöst). Antwort `moved`, `offset`, `unbound`.

## Abnahme

- Leitzug (3 Elemente) um 500 mm in y: alle Ports verschoben, Verbindungen bleiben, Replay bitgleich.
- Durchlass von B/2 nach C/2 (from/to): Stutzen um dx verschoben, Höhenbindung gelöst; Leitzug
  −100 mm in z: beide Kanäle `unbound`, der Bogen nicht (hat keine Höhenbindung).
- Nur EL-0001 (mit Bogen verbunden) → `E_PORT_INCOMPATIBLE`; offset und from/to zusammen, Versatz
  null, Referenzobjekt DE-0001 → `E_VALIDATION`; unbekannte Referenz → `E_NOT_FOUND`.

Tests: `crates/stk-place/tests/entmove.rs` (4, brauchen den IFC-Worker).

## Nebenänderung MCP-Schema

`entity.move` steht im Profil `architektur`, dessen MCP-Schemas der Konformitätstest K6 flach
verlangt (kein `$ref`, B-5.5.1). `PointRef` ist rekursiv; `stk_catalog::mcp::flatten` schneidet
jetzt einen Typ beim zweiten Auftreten auf demselben Pfad ab (offenes Schema mit Beschreibung, der
Server prüft weiter vollständig). Befund ohne Änderung: Im Profil `platzieren` hat z. B.
`duct_offset` noch Objekte mit `unevaluatedProperties` statt `additionalProperties: false`; K6
prüft dieses Profil bisher nicht. Eigenes kleines Paket, wenn gewünscht.

## Übergabenotiz

Nicht drin: Wände, Decken und andere Architekturobjekte (Profil `architektur`; brauchen eigene
Geometrie), Kollisionsprüfung der neuen Lage (`W_CLASH`), Mitziehen angrenzender Kanäle (bewusst
nicht: freigegeben ist «Verbindungen nach aussen frei»). Annahme: Haben `from`/`to` nicht beide ein
z, wird nur in der Ebene verschoben.

Prüfen: `STK_IFCD_PYTHON=… STK_REQUIRE_IFCD=1 cargo test -p stk-place --test entmove`.
