//! Die primitiven Operationen eines Changesets (B-4.9), ihre Vorbedingungen und Inversen.
//!
//! `apply` ist eine reine Funktion: Zustand + Ops → neuer Zustand + inverse Ops. Jede Op prüft ihre
//! Vorbedingung gegen den Zustand an ihrer Stelle in der Folge (sequenzielle Semantik).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use stk_model::{Component, Entity, EntityId, Hash, Relation, ShortId, State, strip_nulls};

/// Eine primitive Operation (B-4.9). Schlüssel `""` bei `set` = die Entität selbst (`{"name": …}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Create {
        id: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        short_id: Option<ShortId>,
        category: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default)]
        components: BTreeMap<String, Component>,
        /// Referenzmodell der Entität (A20); nur `ifc.import`/`ref_model.*` setzen es.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ref_model: Option<EntityId>,
    },
    Delete {
        id: EntityId,
        pre: Hash,
        pre_in: Hash,
    },
    Set {
        id: EntityId,
        key: String,
        patch: Value,
        pre: Hash,
        post: Hash,
    },
    Add {
        id: EntityId,
        key: String,
        v: u32,
        data: Value,
    },
    Remove {
        id: EntityId,
        key: String,
        pre: Hash,
    },
    Relate {
        rel_id: EntityId,
        rtype: String,
        from: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_part: Option<String>,
        to: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to_part: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attrs: Option<Value>,
    },
    Unrelate {
        rel_id: EntityId,
        pre: Hash,
    },
}

/// Ein Eintrag der Lesemenge (A05): `key` `""` = Entität, `"rel:in"` = eingehender
/// Beziehungsindex, sonst Komponentenschlüssel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Read {
    pub entity: EntityId,
    pub key: String,
    pub hash: Hash,
}

/// Warum eine Op nicht anwendbar ist. `code()` liefert den Registercode (register/errors.toml).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ApplyError {
    #[error("Op {op}: Entität {id} nicht gefunden")]
    EntityNotFound { op: usize, id: EntityId },
    #[error("Op {op}: Komponente «{key}» an {id} nicht gefunden")]
    ComponentNotFound {
        op: usize,
        id: EntityId,
        key: String,
    },
    #[error("Op {op}: Beziehung {id} nicht gefunden")]
    RelationNotFound { op: usize, id: EntityId },
    #[error("Op {op}: ID {id} ist bereits vergeben")]
    IdInUse { op: usize, id: EntityId },
    #[error("Op {op}: Kurz-ID {short_id} ist bereits vergeben")]
    ShortIdInUse { op: usize, short_id: String },
    #[error("Op {op}: Komponente «{key}» an {id} existiert bereits")]
    ComponentExists {
        op: usize,
        id: EntityId,
        key: String,
    },
    #[error(
        "Op {op}: {id}/«{key}» wurde inzwischen geändert (erwartet {expected}, gefunden {found})"
    )]
    Changed {
        op: usize,
        id: EntityId,
        key: String,
        expected: Hash,
        found: Hash,
    },
    #[error("Op {op}: an {id} hängen noch Beziehungen; erst lösen, dann löschen")]
    RelationsRemain { op: usize, id: EntityId },
    #[error("Op {op}: {id} gehört zur Referenzschicht und ist schreibgeschützt")]
    ReadOnlyReference { op: usize, id: EntityId },
    #[error("Op {op}: ungültig: {reason}")]
    Invalid { op: usize, reason: String },
    #[error("Lesemenge: {id}/«{key}» hat sich geändert")]
    ReadChanged { id: EntityId, key: String },
}

impl ApplyError {
    pub fn code(&self) -> &'static str {
        match self {
            ApplyError::EntityNotFound { .. }
            | ApplyError::ComponentNotFound { .. }
            | ApplyError::RelationNotFound { .. } => "E_NOT_FOUND",
            ApplyError::ReadOnlyReference { .. } => "E_READ_ONLY_REFERENCE",
            ApplyError::Invalid { .. } => "E_VALIDATION",
            _ => "E_PROPOSAL_CONFLICT",
        }
    }
}

/// Ergebnis von [`apply`].
#[derive(Debug, Clone)]
pub struct Applied {
    pub state: State,
    /// Inverse Ops in Anwendungsreihenfolge (B-4.13).
    pub inverse: Vec<Op>,
    /// Berührte Entitäten (`""`), Komponenten und Beziehungsindizes (`"rel:<typ>"`).
    pub touched: BTreeSet<(EntityId, String)>,
    /// Berührte Beziehungen.
    pub touched_relations: BTreeSet<EntityId>,
}

/// Wert des Entitäts-«Schlüssels» `""`: `{"name": …}`, ohne `null` (fehlender Name = `{}`).
pub fn name_value(name: &Option<String>) -> Value {
    strip_nulls(json!({"name": name}))
}

/// Hash des Ziels einer `set`-Op bzw. eines Lesemengen-Eintrags.
pub fn target_hash(state: &State, id: &EntityId, key: &str) -> Option<Hash> {
    let e = state.entity(id)?;
    match key {
        "" => Some(Hash::of(&name_value(&e.name))),
        "rel:in" => Some(state.incoming_hash(id)),
        k => e.components.get(k).map(|c| c.hash(k)),
    }
}

/// Prüft die Lesemenge gegen einen Zustand.
pub fn check_reads(state: &State, reads: &[Read]) -> Result<(), ApplyError> {
    for r in reads {
        let found = if r.key.is_empty() {
            state.entity(&r.entity).map(Entity::hash)
        } else {
            target_hash(state, &r.entity, &r.key)
        };
        if found != Some(r.hash) {
            return Err(ApplyError::ReadChanged {
                id: r.entity,
                key: r.key.clone(),
            });
        }
    }
    Ok(())
}

/// JSON Merge Patch (RFC 7396) anwenden. Ergebnis ohne `null`-Felder.
pub fn merge_patch(target: &Value, patch: &Value) -> Value {
    match patch {
        Value::Object(p) => {
            let mut out = match target {
                Value::Object(t) => t.clone(),
                _ => Map::new(),
            };
            for (k, v) in p {
                if v.is_null() {
                    out.remove(k);
                } else {
                    let merged = merge_patch(out.get(k).unwrap_or(&Value::Null), v);
                    out.insert(k.clone(), merged);
                }
            }
            Value::Object(out)
        }
        other => strip_nulls(other.clone()),
    }
}

/// Merge Patch, der `from` in `to` überführt (beide ohne `null`-Felder).
pub fn diff_patch(from: &Value, to: &Value) -> Value {
    match (from, to) {
        (Value::Object(f), Value::Object(t)) => {
            let mut p = Map::new();
            for (k, fv) in f {
                match t.get(k) {
                    None => {
                        p.insert(k.clone(), Value::Null);
                    }
                    Some(tv) if tv != fv => {
                        p.insert(k.clone(), diff_patch(fv, tv));
                    }
                    Some(_) => {}
                }
            }
            for (k, tv) in t {
                if !f.contains_key(k) {
                    p.insert(k.clone(), tv.clone());
                }
            }
            Value::Object(p)
        }
        _ => to.clone(),
    }
}

fn get<'s>(s: &'s State, op: usize, id: &EntityId) -> Result<&'s Entity, ApplyError> {
    let e = s
        .entity(id)
        .ok_or(ApplyError::EntityNotFound { op, id: *id })?;
    if e.ref_model.is_some() {
        return Err(ApplyError::ReadOnlyReference { op, id: *id });
    }
    Ok(e)
}

fn check(
    op: usize,
    id: &EntityId,
    key: &str,
    expected: Hash,
    found: Hash,
) -> Result<(), ApplyError> {
    if expected == found {
        Ok(())
    } else {
        Err(ApplyError::Changed {
            op,
            id: *id,
            key: key.into(),
            expected,
            found,
        })
    }
}

/// Wendet eine Folge von Ops an. Scheitert eine Op, bleibt der Ausgangszustand unberührt.
pub fn apply(state: &State, ops: &[Op]) -> Result<Applied, ApplyError> {
    let mut s = state.clone();
    let mut inverse = Vec::with_capacity(ops.len());
    let mut touched = BTreeSet::new();
    let mut touched_relations = BTreeSet::new();
    // Vergebene Kurz-IDs, erst beim ersten Create mit Kurz-ID aufgebaut (grosse Importe, A20).
    let mut short_ids: Option<BTreeSet<ShortId>> = None;

    for (i, op) in ops.iter().enumerate() {
        match op {
            Op::Create {
                id,
                short_id,
                category,
                name,
                components,
                ref_model,
            } => {
                if s.entities.contains_key(id) || s.relations.contains_key(id) {
                    return Err(ApplyError::IdInUse { op: i, id: *id });
                }
                if let Some(sid) = short_id
                    && !short_ids
                        .get_or_insert_with(|| {
                            s.entities.values().filter_map(|e| e.short_id).collect()
                        })
                        .insert(*sid)
                {
                    return Err(ApplyError::ShortIdInUse {
                        op: i,
                        short_id: sid.to_string(),
                    });
                }
                if category.is_empty() {
                    return Err(ApplyError::Invalid {
                        op: i,
                        reason: "Kategorie fehlt".into(),
                    });
                }
                let components: BTreeMap<String, Component> = components
                    .iter()
                    .map(|(k, c)| (k.clone(), Component::new(c.v, c.data.clone())))
                    .collect();
                let e = Entity {
                    id: *id,
                    short_id: *short_id,
                    category: category.clone(),
                    name: name.clone(),
                    ref_model: *ref_model,
                    components,
                };
                let pre = e.hash();
                s.entities.insert(*id, Arc::new(e));
                inverse.push(Op::Delete {
                    id: *id,
                    pre,
                    pre_in: s.incoming_hash(id),
                });
                touched.insert((*id, String::new()));
            }
            Op::Delete { id, pre, pre_in } => {
                // Löschen einer Referenzentität ist nur als Inverse eines Imports (Undo) bzw. durch
                // Reimport zulässig; Befehle hält die Sitzung davon ab (A20).
                let e = s
                    .entity(id)
                    .ok_or(ApplyError::EntityNotFound { op: i, id: *id })?
                    .clone();
                check(i, id, "", *pre, e.hash())?;
                check(i, id, "rel:in", *pre_in, s.incoming_hash(id))?;
                if s.has_relations(id) {
                    return Err(ApplyError::RelationsRemain { op: i, id: *id });
                }
                if let (Some(set), Some(sid)) = (short_ids.as_mut(), e.short_id) {
                    set.remove(&sid);
                }
                s.entities.remove(id);
                inverse.push(Op::Create {
                    id: e.id,
                    short_id: e.short_id,
                    category: e.category,
                    name: e.name,
                    components: e.components,
                    ref_model: e.ref_model,
                });
                touched.insert((*id, String::new()));
            }
            Op::Set {
                id,
                key,
                patch,
                pre,
                post,
            } => {
                let e = get(&s, i, id)?;
                let found =
                    target_hash(&s, id, key).ok_or_else(|| ApplyError::ComponentNotFound {
                        op: i,
                        id: *id,
                        key: key.clone(),
                    })?;
                check(i, id, key, *pre, found)?;
                let mut e = e.clone();
                if key.is_empty() {
                    let old = name_value(&e.name);
                    let new = merge_patch(&old, patch);
                    let keys: Vec<&String> = new
                        .as_object()
                        .map(|m| m.keys().collect())
                        .unwrap_or_default();
                    if keys.iter().any(|k| *k != "name") {
                        return Err(ApplyError::Invalid {
                            op: i,
                            reason: "an der Entität ist nur «name» änderbar".into(),
                        });
                    }
                    e.name = new.get("name").and_then(Value::as_str).map(str::to_string);
                    inverse.push(Op::Set {
                        id: *id,
                        key: key.clone(),
                        patch: diff_patch(&new, &old),
                        pre: Hash::of(&new),
                        post: *pre,
                    });
                } else {
                    let c = &e.components[key];
                    let new = merge_patch(&c.data, patch);
                    let back = diff_patch(&new, &c.data);
                    let nc = Component { v: c.v, data: new };
                    let after = nc.hash(key);
                    inverse.push(Op::Set {
                        id: *id,
                        key: key.clone(),
                        patch: back,
                        pre: after,
                        post: *pre,
                    });
                    e.components.insert(key.clone(), nc);
                }
                let after = match key.as_str() {
                    "" => Hash::of(&name_value(&e.name)),
                    k => e.components[k].hash(k),
                };
                check(i, id, key, *post, after)?;
                s.entities.insert(*id, Arc::new(e));
                touched.insert((*id, key.clone()));
            }
            Op::Add { id, key, v, data } => {
                let mut e = get(&s, i, id)?.clone();
                if key.is_empty() || key.starts_with("rel:") {
                    return Err(ApplyError::Invalid {
                        op: i,
                        reason: format!("ungültiger Komponentenschlüssel «{key}»"),
                    });
                }
                if e.components.contains_key(key) {
                    return Err(ApplyError::ComponentExists {
                        op: i,
                        id: *id,
                        key: key.clone(),
                    });
                }
                let c = Component::new(*v, data.clone());
                inverse.push(Op::Remove {
                    id: *id,
                    key: key.clone(),
                    pre: c.hash(key),
                });
                e.components.insert(key.clone(), c);
                s.entities.insert(*id, Arc::new(e));
                touched.insert((*id, key.clone()));
            }
            Op::Remove { id, key, pre } => {
                let mut e = get(&s, i, id)?.clone();
                let c = e
                    .components
                    .remove(key)
                    .ok_or_else(|| ApplyError::ComponentNotFound {
                        op: i,
                        id: *id,
                        key: key.clone(),
                    })?;
                check(i, id, key, *pre, c.hash(key))?;
                inverse.push(Op::Add {
                    id: *id,
                    key: key.clone(),
                    v: c.v,
                    data: c.data,
                });
                s.entities.insert(*id, Arc::new(e));
                touched.insert((*id, key.clone()));
            }
            Op::Relate {
                rel_id,
                rtype,
                from,
                from_part,
                to,
                to_part,
                attrs,
            } => {
                if s.relations.contains_key(rel_id) || s.entities.contains_key(rel_id) {
                    return Err(ApplyError::IdInUse { op: i, id: *rel_id });
                }
                // Quelle muss eigene Entität sein; Ziel darf in der Referenzschicht liegen (A20).
                get(&s, i, from)?;
                s.entity(to)
                    .ok_or(ApplyError::EntityNotFound { op: i, id: *to })?;
                if rtype.is_empty() {
                    return Err(ApplyError::Invalid {
                        op: i,
                        reason: "Beziehungstyp fehlt".into(),
                    });
                }
                let r = Relation {
                    id: *rel_id,
                    rtype: rtype.clone(),
                    from: *from,
                    from_part: from_part.clone(),
                    to: *to,
                    to_part: to_part.clone(),
                    attrs: attrs.clone().map(strip_nulls),
                };
                inverse.push(Op::Unrelate {
                    rel_id: *rel_id,
                    pre: r.hash(),
                });
                touched.insert((*from, format!("rel:{rtype}")));
                touched.insert((*to, format!("rel:{rtype}")));
                s.relations.insert(*rel_id, Arc::new(r));
                touched_relations.insert(*rel_id);
            }
            Op::Unrelate { rel_id, pre } => {
                let r = s
                    .relations
                    .get(rel_id)
                    .cloned()
                    .ok_or(ApplyError::RelationNotFound { op: i, id: *rel_id })?;
                get(&s, i, &r.from)?;
                check(i, rel_id, "rel", *pre, r.hash())?;
                s.relations.remove(rel_id);
                touched.insert((r.from, format!("rel:{}", r.rtype)));
                touched.insert((r.to, format!("rel:{}", r.rtype)));
                touched_relations.insert(*rel_id);
                let r = Arc::unwrap_or_clone(r);
                inverse.push(Op::Relate {
                    rel_id: r.id,
                    rtype: r.rtype,
                    from: r.from,
                    from_part: r.from_part,
                    to: r.to,
                    to_part: r.to_part,
                    attrs: r.attrs,
                });
            }
        }
    }
    inverse.reverse();
    Ok(Applied {
        state: s,
        inverse,
        touched,
        touched_relations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> EntityId {
        EntityId(uuid::Uuid::from_u128(n))
    }

    fn create(n: u128) -> Op {
        let mut components = BTreeMap::new();
        components.insert(
            "run".to_string(),
            Component::new(
                1,
                json!({"size": "250", "height": {"edge": "top", "offset": -0.05}}),
            ),
        );
        Op::Create {
            id: id(n),
            short_id: ShortId::new("EL", n as u32).ok(),
            category: "duct".into(),
            name: None,
            components,
            ref_model: None,
        }
    }

    #[test]
    fn merge_and_diff_patch_are_inverse() {
        let a = json!({"a": 1, "b": {"c": 2, "d": [1, 2]}, "e": "x"});
        let b = json!({"a": 1, "b": {"c": 3}, "f": true});
        assert_eq!(merge_patch(&a, &diff_patch(&a, &b)), b);
        assert_eq!(merge_patch(&b, &diff_patch(&b, &a)), a);
    }

    #[test]
    fn set_checks_pre_and_post() {
        let s = apply(&State::default(), &[create(1)])
            .expect("create")
            .state;
        let pre = target_hash(&s, &id(1), "run").expect("h");
        let patch = json!({"size": "315"});
        let expected = Component::new(
            1,
            json!({"size": "315", "height": {"edge": "top", "offset": -0.05}}),
        )
        .hash("run");
        let ok = apply(
            &s,
            &[Op::Set {
                id: id(1),
                key: "run".into(),
                patch: patch.clone(),
                pre,
                post: expected,
            }],
        )
        .expect("set");
        assert_eq!(
            ok.state.entity(&id(1)).expect("e").components["run"].data["size"],
            "315"
        );
        let err = apply(
            &ok.state,
            &[Op::Set {
                id: id(1),
                key: "run".into(),
                patch,
                pre,
                post: expected,
            }],
        )
        .expect_err("stale");
        assert_eq!(err.code(), "E_PROPOSAL_CONFLICT");
    }

    #[test]
    fn delete_refuses_while_relations_remain() {
        let s = apply(&State::default(), &[create(1), create(2)])
            .expect("c")
            .state;
        let rel = Op::Relate {
            rel_id: id(9),
            rtype: "connects".into(),
            from: id(1),
            from_part: Some("port[b]".into()),
            to: id(2),
            to_part: Some("port[a]".into()),
            attrs: None,
        };
        let s = apply(&s, &[rel]).expect("rel").state;
        let e2 = s.entity(&id(2)).expect("e").hash();
        let del = Op::Delete {
            id: id(2),
            pre: e2,
            pre_in: s.incoming_hash(&id(2)),
        };
        assert!(matches!(
            apply(&s, std::slice::from_ref(&del)),
            Err(ApplyError::RelationsRemain { .. })
        ));
        // Mit veraltetem pre_in (jemand hat inzwischen etwas angehängt) scheitert delete am Hash.
        let stale = Op::Delete {
            id: id(2),
            pre: e2,
            pre_in: State::default().incoming_hash(&id(2)),
        };
        assert!(matches!(
            apply(&s, &[stale]),
            Err(ApplyError::Changed { .. })
        ));
    }

    #[test]
    fn reference_entities_are_read_only() {
        let mut s = State::default();
        let mut e = Entity {
            id: id(5),
            short_id: None,
            category: "slab".into(),
            name: Some("DE".into()),
            ref_model: Some(id(4)),
            components: BTreeMap::new(),
        };
        e.components
            .insert("x".into(), Component::new(1, json!({})));
        s.entities.insert(id(5), Arc::new(e));
        let err = apply(
            &s,
            &[Op::Add {
                id: id(5),
                key: "y".into(),
                v: 1,
                data: json!({}),
            }],
        )
        .expect_err("ro");
        assert_eq!(err.code(), "E_READ_ONLY_REFERENCE");
    }
}
