
-- ===== Metadaten =====
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
-- format_version '1.0', min_reader_version, created_with, project_id, instance_id (A07), catalog_version, cel_lib 'stk-cel v1'

CREATE TABLE schema_registry (            -- Kategorien, Komponenten- und Beziehungstypen, die in der Datei vorkommen
  key TEXT NOT NULL, version INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('category','component','relation')),   -- Kategorie: mit Präfix (R11) im Schema
  json_schema TEXT NOT NULL,              -- aus schemars, für fremde Leser und Plugins
  owner TEXT NOT NULL,                    -- 'core', 'stk-hvac', 'x_<plugin>'
  PRIMARY KEY (key, version)
) STRICT;

-- ===== Arbeitsstand (Kopf von main) =====
CREATE TABLE entity (
  id BLOB PRIMARY KEY,                    -- 16 Byte UUIDv7
  short_id TEXT UNIQUE,                   -- 'RM-0042'; NULL für Kategorien ohne Präfix
  category TEXT NOT NULL,                 -- registrierter Schlüssel (A03)
  name TEXT,
  ref_model BLOB REFERENCES entity(id),   -- NULL = eigene Entität; sonst Referenzschicht, schreibgeschützt (A20)
  hash BLOB NOT NULL,                     -- BLAKE3 über kanonischen Entitätszustand (B-4.15)
  in_hash BLOB NOT NULL,                  -- BLAKE3 über den eingehenden Beziehungsindex (Vorbedingung von delete, A05)
  created_rev INTEGER NOT NULL, modified_rev INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX entity_category ON entity(category);
CREATE INDEX entity_ref_model ON entity(ref_model) WHERE ref_model IS NOT NULL;
CREATE UNIQUE INDEX entity_name ON entity(category, name) WHERE short_id IS NULL;

CREATE TABLE component (
  entity BLOB NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  key TEXT NOT NULL, version INTEGER NOT NULL,
  data TEXT NOT NULL,                     -- kanonisches JSON (RFC 8785), json_extract-fähig
  hash BLOB NOT NULL,                     -- BLAKE3(key ‖ version ‖ data)
  PRIMARY KEY (entity, key)
) STRICT, WITHOUT ROWID;
CREATE INDEX component_key ON component(key);

CREATE TABLE relation (                  -- Typen nach A22 (B-4.1); Ziel darf eine Referenzentität sein
  id BLOB PRIMARY KEY, rtype TEXT NOT NULL,
  src BLOB NOT NULL, src_part TEXT,
  dst BLOB NOT NULL, dst_part TEXT,
  attrs TEXT, ord TEXT, hash BLOB NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX relation_src ON relation(src, rtype);
CREATE INDEX relation_dst ON relation(dst, rtype);

-- ===== Wahrheit: Op-Log, Varianten, Snapshots =====
CREATE TABLE variant (
  id BLOB PRIMARY KEY,                    -- UUIDv7; main hat eine feste ID
  name TEXT NOT NULL UNIQUE,              -- 'main', 'Lüftung-dezentral'
  kind TEXT NOT NULL CHECK (kind IN ('main','user','agent','offline')),
  parent BLOB REFERENCES variant(id),
  fork_rev INTEGER,                       -- Stand der Elternlinie beim Abzweigen
  merge_base_rev INTEGER,                 -- Elternstand des letzten Merges (B-4.12)
  head_rev INTEGER NOT NULL,
  owner TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('open','merged','deleted'))
) STRICT;

CREATE TABLE changeset (
  id BLOB PRIMARY KEY,                    -- UUIDv7
  short_id TEXT UNIQUE,                   -- 'VS-0033' (Vorschläge); NULL für Undo/Redo/System
  variant BLOB NOT NULL REFERENCES variant(id),
  kind TEXT NOT NULL CHECK (kind IN ('gesture','proposal','import','calc','merge','undo','redo','migration','system')),
  state TEXT NOT NULL CHECK (state IN ('pending','awaiting_confirmation','accepted','rejected','withdrawn')),
  base_rev INTEGER NOT NULL,              -- Stand, auf dem die Ops berechnet wurden
  rev INTEGER,                            -- vergebener Stand nach Übernahme, sonst NULL
  author_kind TEXT NOT NULL CHECK (author_kind IN ('human','agent','system')),
  author TEXT NOT NULL,                   -- Benutzer-ID bzw. Token-ID
  session TEXT,                           -- Arbeitssitzung ses_… (K09; nur Metadaten)
  on_behalf_of TEXT,                      -- Mensch hinter einem Agenten
  client TEXT, model TEXT,                -- z. B. 'claude-desktop', Modellname (nur Metadaten)
  reason TEXT,
  commands TEXT NOT NULL,                 -- aufgerufene Befehle mit Argumenten (JSON), für Audit und Rebase
  ops BLOB NOT NULL,                      -- kanonisches JSON, zstd ab 4 KiB (B-4.9)
  reads BLOB,                             -- Lesemengen-Vorbedingung [(entity, key, hash)] (A05, B-4.9)
  inverse BLOB,                           -- nach Übernahme gefüllt
  checks TEXT,                            -- Prüfresultate bei Erzeugung/Übernahme
  undo_of BLOB, split_from BLOB,          -- Undo/Redo; Teilübernahme (übernommener Teil: short_id NULL, A06)
  created_at TEXT NOT NULL, decided_at TEXT, decided_by TEXT   -- Metadaten, nie im Zustands-Hash
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX changeset_rev ON changeset(variant, rev) WHERE rev IS NOT NULL;
CREATE INDEX changeset_state ON changeset(state);

CREATE TABLE changeset_touch (            -- berührte Entitäten und Komponenten: Diff, Konflikte, CalcRun-Veraltung
  changeset BLOB NOT NULL, entity BLOB NOT NULL, key TEXT NOT NULL,   -- key '' = Entität selbst, 'rel:<typ>' = Beziehungsindex
  PRIMARY KEY (changeset, entity, key)
) STRICT, WITHOUT ROWID;
CREATE INDEX changeset_touch_entity ON changeset_touch(entity, key);

CREATE TABLE snapshot (                   -- vollständiger Zustand einer Variante bei einem Stand
  variant BLOB NOT NULL, rev INTEGER NOT NULL,
  state_hash BLOB NOT NULL,               -- B-4.15
  data BLOB NOT NULL,                     -- kanonisches JSON-Lines, zstd
  PRIMARY KEY (variant, rev)
) STRICT, WITHOUT ROWID;

CREATE TABLE calc_run (                   -- Index zu CalcRun- und Prüflauf-Entitäten (A10, B-4.14)
  entity BLOB PRIMARY KEY,                -- kein Fremdschlüssel: CalcRuns gibt es auch in Varianten (A10)
  variant BLOB NOT NULL, created_rev INTEGER NOT NULL,
  kind TEXT NOT NULL, scope TEXT NOT NULL,           -- kind: calc.run-Art bzw. 'check:<checker>'
  input_hash BLOB NOT NULL, calculator TEXT NOT NULL, norm_package TEXT NOT NULL,
  results BLOB NOT NULL, protocol BLOB NOT NULL      -- Verweise auf blob.hash
) STRICT, WITHOUT ROWID;
CREATE INDEX calc_run_scope ON calc_run(kind, scope, created_rev);

CREATE TABLE calc_read (                  -- invertierter Index der Lesemengen (A10): Quell-Abhängigkeitsabschluss
  entity BLOB NOT NULL, key TEXT NOT NULL,           -- key '' = Entität, 'rel:<typ>' = Beziehungsindex
  calc_run BLOB NOT NULL,
  PRIMARY KEY (entity, key, calc_run)
) STRICT, WITHOUT ROWID;

CREATE TABLE blob (hash BLOB PRIMARY KEY, mime TEXT NOT NULL, size INTEGER NOT NULL,
                   data BLOB NOT NULL) STRICT, WITHOUT ROWID;     -- IFC-Dateien, Meshes und Psets der Referenzschicht,
                                                                  -- Protokolle, Datenblätter, grosse Grössenreihen

-- ===== Projektdaten: kein Stand, kein Undo über history.*, Audit (C §1.8, Seiteneffekt «Projektdaten») =====
CREATE TABLE project_data (
  id BLOB PRIMARY KEY, short_id TEXT UNIQUE,         -- 'BS-0012', 'VI-0003'; NULL für Kommentare/Labels
  kind TEXT NOT NULL CHECK (kind IN ('confirmation','signoff','label','comment','bcf_topic','acknowledgement')),
  target TEXT NOT NULL,                   -- Vorschlag, Stand, CalcRun, Plan, Ausmass, LV …
  data TEXT NOT NULL, author TEXT NOT NULL, session TEXT,
  created_at TEXT NOT NULL, status TEXT
) STRICT, WITHOUT ROWID;
CREATE INDEX project_data_target ON project_data(kind, target);

-- ===== Hilfstabellen (nicht Teil des Modellzustands) =====
CREATE TABLE short_id_seq (prefix TEXT PRIMARY KEY, next INTEGER NOT NULL,
                           block_end INTEGER) STRICT;            -- block_end nur mit Projektserver
CREATE TABLE short_id_map (proposal BLOB NOT NULL, entity BLOB NOT NULL, short_id TEXT NOT NULL,
                           PRIMARY KEY (proposal, entity)) STRICT, WITHOUT ROWID;
CREATE TABLE idempotency (principal TEXT NOT NULL, key TEXT NOT NULL, input_hash BLOB NOT NULL,
                          response TEXT NOT NULL, expires_at TEXT NOT NULL,
                          PRIMARY KEY (principal, key)) STRICT, WITHOUT ROWID;
CREATE TABLE undo_stack (principal TEXT NOT NULL, variant BLOB NOT NULL, pos INTEGER NOT NULL,
                         changeset BLOB NOT NULL, undone INTEGER NOT NULL DEFAULT 0,
                         PRIMARY KEY (principal, variant, pos)) STRICT;
CREATE TABLE audit (seq INTEGER PRIMARY KEY, at TEXT NOT NULL, principal TEXT NOT NULL,
                    session TEXT, command TEXT NOT NULL, changeset BLOB, trace_id TEXT, detail TEXT,
                    prev_hash BLOB NOT NULL, hash BLOB NOT NULL) STRICT;   -- K09
