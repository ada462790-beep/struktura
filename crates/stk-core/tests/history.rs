//! Abnahme Paket 8: Folge aus create/set/delete (plus add/remove/relate/unrelate) und Undo ergibt
//! den Ausgangs-Hash; Replay aus dem Op-Log ist bitgleich zum Arbeitsstand (Ebene 1).

use std::collections::BTreeMap;

use proptest::prelude::*;
use serde_json::{Value, json};
use stk_core::ops::{apply, target_hash};
use stk_core::{Actor, Author, AuthorKind, Changeset, Kind, Op, replay};
use stk_model::{Component, EntityId, ShortId, State};

fn id(n: u128) -> EntityId {
    EntityId(uuid::Uuid::from_u128(n))
}

/// Abstrakte Aktion; wird gegen den aktuellen Zustand in gültige Ops übersetzt.
#[derive(Debug, Clone)]
enum Action {
    Create {
        size: u16,
    },
    Set {
        pick: usize,
        size: u16,
        drop_height: bool,
    },
    Rename {
        pick: usize,
        name: Option<u8>,
    },
    Add {
        pick: usize,
    },
    Remove {
        pick: usize,
    },
    Relate {
        a: usize,
        b: usize,
    },
    Unrelate {
        pick: usize,
    },
    Delete {
        pick: usize,
    },
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        3 => (100u16..1000).prop_map(|size| Action::Create { size }),
        3 => (any::<usize>(), 100u16..1000, any::<bool>()).prop_map(|(pick, size, drop_height)| Action::Set { pick, size, drop_height }),
        1 => (any::<usize>(), proptest::option::of(any::<u8>())).prop_map(|(pick, name)| Action::Rename { pick, name }),
        1 => any::<usize>().prop_map(|pick| Action::Add { pick }),
        1 => any::<usize>().prop_map(|pick| Action::Remove { pick }),
        2 => (any::<usize>(), any::<usize>()).prop_map(|(a, b)| Action::Relate { a, b }),
        1 => any::<usize>().prop_map(|pick| Action::Unrelate { pick }),
        2 => any::<usize>().prop_map(|pick| Action::Delete { pick }),
    ]
}

/// Übersetzt eine Aktion in Ops (mit korrekten Vorbedingungen). `next` liefert frische IDs.
fn to_ops(s: &State, a: &Action, next: &mut u128) -> Vec<Op> {
    let ids: Vec<EntityId> = s.entities.keys().copied().collect();
    let rels: Vec<EntityId> = s.relations.keys().copied().collect();
    let pick = |p: usize| ids.get(p % ids.len().max(1)).copied();
    let mut fresh = || {
        *next += 1;
        id(*next)
    };
    match a {
        Action::Create { size } => {
            let n = fresh();
            let mut components = BTreeMap::new();
            components.insert(
                "run".to_string(),
                Component::new(1, json!({"size": size.to_string(), "height": {"edge": "top", "datum": "DE-0031.uk", "offset": -0.05}})),
            );
            let short = ShortId::new("EL", (n.0.as_u128() & 0xFFFF) as u32 + 1).ok();
            vec![Op::Create {
                id: n,
                short_id: short,
                category: "duct".into(),
                name: None,
                components,
                ref_model: None,
            }]
        }
        Action::Set {
            pick: p,
            size,
            drop_height,
        } => {
            let Some(e) = pick(*p) else { return vec![] };
            let ent = s.entity(&e).expect("e");
            let Some(c) = ent.components.get("run") else {
                return vec![];
            };
            let mut patch = json!({"size": size.to_string()});
            if *drop_height {
                patch["height"] = Value::Null;
            }
            let pre = c.hash("run");
            let post = Component::new(c.v, stk_core::ops::merge_patch(&c.data, &patch)).hash("run");
            vec![Op::Set {
                id: e,
                key: "run".into(),
                patch,
                pre,
                post,
            }]
        }
        Action::Rename { pick: p, name } => {
            let Some(e) = pick(*p) else { return vec![] };
            let pre = target_hash(s, &e, "").expect("h");
            let new = json!({"name": name.map(|n| format!("Zug {n}"))});
            let post = stk_model::Hash::of(&stk_core::ops::merge_patch(&json!({}), &new));
            vec![Op::Set {
                id: e,
                key: String::new(),
                patch: new,
                pre,
                post,
            }]
        }
        Action::Add { pick: p } => {
            let Some(e) = pick(*p) else { return vec![] };
            if s.entity(&e)
                .expect("e")
                .components
                .contains_key("insulation")
            {
                return vec![];
            }
            vec![Op::Add {
                id: e,
                key: "insulation".into(),
                v: 1,
                data: json!({"thickness": "30 mm", "material": "Mineralwolle"}),
            }]
        }
        Action::Remove { pick: p } => {
            let Some(e) = pick(*p) else { return vec![] };
            let Some(pre) = target_hash(s, &e, "insulation") else {
                return vec![];
            };
            vec![Op::Remove {
                id: e,
                key: "insulation".into(),
                pre,
            }]
        }
        Action::Relate { a, b } => {
            let (Some(x), Some(y)) = (pick(*a), pick(*b)) else {
                return vec![];
            };
            vec![Op::Relate {
                rel_id: fresh(),
                rtype: "connects".into(),
                from: x,
                from_part: Some("port[b]".into()),
                to: y,
                to_part: Some("port[a]".into()),
                attrs: Some(json!({"driver": "from"})),
            }]
        }
        Action::Unrelate { pick: p } => {
            let Some(r) = rels.get(p % rels.len().max(1)) else {
                return vec![];
            };
            vec![Op::Unrelate {
                rel_id: *r,
                pre: s.relations[r].hash(),
            }]
        }
        Action::Delete { pick: p } => {
            // Erst alle Beziehungen lösen, dann löschen (B-4.9), in einem Changeset.
            let Some(e) = pick(*p) else { return vec![] };
            let mut ops: Vec<Op> = s
                .relations
                .values()
                .filter(|r| r.from == e || r.to == e)
                .map(|r| Op::Unrelate {
                    rel_id: r.id,
                    pre: r.hash(),
                })
                .collect();
            let after = apply(s, &ops).expect("unrelate").state;
            ops.push(Op::Delete {
                id: e,
                pre: after.entity(&e).expect("e").hash(),
                pre_in: after.incoming_hash(&e),
            });
            ops
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// Reine Funktion: jede Folge plus Undo aller Schritte in umgekehrter Reihenfolge ergibt den
    /// Ausgangs-Hash; jeder Zwischenstand wird beim Undo exakt wieder erreicht.
    #[test]
    fn undo_restores_every_intermediate_hash(seed in proptest::collection::vec(action(), 0..6),
                                             actions in proptest::collection::vec(action(), 1..40)) {
        let mut next = 0u128;
        let mut s = State::default();
        for a in &seed {
            let ops = to_ops(&s, a, &mut next);
            s = apply(&s, &ops).expect("seed").state;
        }
        let start = s.state_hash();
        let mut stack = Vec::new();
        for a in &actions {
            let ops = to_ops(&s, a, &mut next);
            let before = s.state_hash();
            let out = apply(&s, &ops).expect("apply");
            stack.push((before, out.inverse));
            s = out.state;
        }
        while let Some((before, inv)) = stack.pop() {
            s = apply(&s, &inv).expect("undo").state;
            prop_assert_eq!(s.state_hash(), before);
        }
        prop_assert_eq!(s.state_hash(), start);
    }
}

fn author(name: &str) -> Author {
    Author {
        kind: AuthorKind::Human,
        id: name.into(),
        session: Some("ses_test".into()),
    }
}

fn cs(n: u128, base: i64, who: &str, ops: Vec<Op>) -> Changeset {
    Changeset {
        changeset_id: id((1 << 100) + n),
        kind: Kind::Gesture,
        base_revision: base,
        author: author(who),
        reason: None,
        commands: json!([{"name": "test.ops", "input": {}}]),
        ops,
        reads: vec![],
        undo_of: None,
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// Über den Actor und die Datei: Übernahmen, dann Undo aller eigenen Schritte → Ausgangs-Hash.
    /// Nach Wiederöffnen ist der Stand gleich, und das Replay ist bitgleich zum Arbeitsstand.
    #[test]
    fn actor_undo_and_replay(actions in proptest::collection::vec(action(), 1..25)) {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("p.stk");
        let mut actor = Actor::create(&path, "PR-0001", "test").expect("create");
        let start = actor.snapshot().state.state_hash();
        let mut next = 0u128;
        let mut n = 0;
        let mut own = 0;
        for a in &actions {
            let snap = actor.snapshot();
            let ops = to_ops(&snap.state, a, &mut next);
            if ops.is_empty() { continue; }
            n += 1;
            actor.accept(&cs(n, snap.rev, "u:mk", ops), "2026-12-14T00:00:00Z").expect("accept");
            own += 1;
        }
        let rep = replay(&path).expect("replay");
        prop_assert!(rep.identical());
        prop_assert_eq!(rep.revisions, actor.head());
        for k in 0..own {
            actor.undo(&author("u:mk"), None, id((2 << 100) + k as u128), "2026-12-14T00:00:01Z").expect("undo");
        }
        prop_assert_eq!(actor.snapshot().state.state_hash(), start);
        prop_assert!(actor.undo(&author("u:mk"), None, id(3 << 100), "t").is_err());
        let head = actor.head();
        drop(actor);
        let reopened = Actor::open(&path).expect("open");
        prop_assert_eq!(reopened.head(), head);
        prop_assert_eq!(reopened.snapshot().state.state_hash(), start);
        let rep = replay(&path).expect("replay");
        prop_assert!(rep.identical());
    }
}

#[test]
fn undo_of_foreign_changeset_is_refused_and_stale_set_conflicts() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("p.stk");
    let mut actor = Actor::create(&path, "PR-0001", "test").expect("create");
    let mut next = 0;
    let ops = to_ops(
        &actor.snapshot().state,
        &Action::Create { size: 250 },
        &mut next,
    );
    actor.accept(&cs(1, 0, "claude", ops), "t").expect("claude");
    let s = actor.snapshot().state;
    let set = to_ops(
        &s,
        &Action::Set {
            pick: 0,
            size: 315,
            drop_height: false,
        },
        &mut next,
    );
    actor
        .accept(&cs(2, 1, "u:mk", set.clone()), "t")
        .expect("human");

    // Der Agent darf das Changeset des Menschen nicht zurücknehmen.
    let err = actor
        .undo(&author("claude"), Some(id((1 << 100) + 2)), id(900), "t")
        .expect_err("foreign");
    assert_eq!(err.code(), "E_PERMISSION");

    // Derselbe Set auf veraltetem Stand: Vorbedingung verletzt.
    let err = actor
        .accept(&cs(3, 1, "claude", set), "t")
        .expect_err("stale");
    assert_eq!(err.code(), "E_PROPOSAL_CONFLICT");

    // Undo des eigenen Anlegens scheitert, weil der Mensch das Element inzwischen geändert hat
    // (keine stille Kaskade, A05).
    let err = actor
        .undo(&author("claude"), None, id(901), "t")
        .expect_err("cascade");
    assert_eq!(err.code(), "E_PROPOSAL_CONFLICT");
    assert_eq!(actor.head(), 2);
}

#[test]
fn replay_detects_tampered_working_state() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("p.stk");
    let mut actor = Actor::create(&path, "PR-0001", "test").expect("create");
    let mut next = 0;
    let ops = to_ops(
        &actor.snapshot().state,
        &Action::Create { size: 250 },
        &mut next,
    );
    actor.accept(&cs(1, 0, "u:mk", ops), "t").expect("accept");
    drop(actor);
    assert!(replay(&path).expect("replay").identical());
    let c = rusqlite::Connection::open(&path).expect("db");
    c.execute("UPDATE component SET data = '{\"size\":\"315\"}'", [])
        .expect("tamper");
    drop(c);
    let rep = replay(&path).expect("replay");
    assert!(!rep.identical());
    assert_eq!(rep.revisions, 1);
}
