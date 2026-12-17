//! Entitäten, Komponenten, Beziehungen (A03, A22, B-4.1) und der unveränderliche Modellzustand
//! (Snapshot) mit den Hashes nach B-4.15.
//!
//! Der Zustand ist ein reiner Wert: Er wird nie an Ort geändert. `stk-core` erzeugt aus einem
//! Zustand und einem Changeset einen neuen Zustand. Werte sind `Arc`, damit ein neuer Stand die
//! unveränderten Entitäten teilt.

pub mod mesh;

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stk_foundation::canon;
pub use stk_foundation::id::{EntityId, ShortId};

/// BLAKE3-Hash, in JSON als `"b3:<hex>"` (B-4.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hash(pub [u8; 32]);

impl Hash {
    /// Hash über die kanonische Form eines JSON-Werts. Der Wert darf kein NaN enthalten.
    pub fn of(v: &Value) -> Self {
        // Kanonisierung scheitert nur an NaN/∞, die serde_json::Value nicht darstellen kann.
        let bytes = canon::to_canonical_bytes(v).unwrap_or_default();
        Hash(*blake3::hash(&bytes).as_bytes())
    }

    /// Hash über rohe Bytes (inhaltsadressierte Blobs, A20).
    pub fn of_bytes(data: &[u8]) -> Self {
        Hash(*blake3::hash(data).as_bytes())
    }

    pub fn to_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl std::fmt::Display for Hash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "b3:{}", self.to_hex())
    }
}

impl Serialize for Hash {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Hash {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let hex = s
            .strip_prefix("b3:")
            .ok_or_else(|| serde::de::Error::custom("Hash ohne Präfix b3:"))?;
        if hex.len() != 64 {
            return Err(serde::de::Error::custom("Hash muss 64 Hex-Zeichen haben"));
        }
        let mut out = [0u8; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b =
                u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(serde::de::Error::custom)?;
        }
        Ok(Hash(out))
    }
}

/// Eine Komponente: Version und Daten (kanonisches JSON, ohne `null`-Felder in Objekten).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub v: u32,
    pub data: Value,
}

impl Component {
    pub fn new(v: u32, data: Value) -> Self {
        Component {
            v,
            data: strip_nulls(data),
        }
    }

    /// BLAKE3 über `(key, version, data)` (B-4.8).
    pub fn hash(&self, key: &str) -> Hash {
        Hash::of(&json!([key, self.v, self.data]))
    }
}

/// Entfernt `null`-Werte aus Objekten (rekursiv). JSON Merge Patch (RFC 7396) kann `null` nicht
/// als Wert setzen; deshalb gilt im Modell «Feld fehlt» = «Feld ist null».
pub fn strip_nulls(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, strip_nulls(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(strip_nulls).collect()),
        other => other,
    }
}

/// Eine Entität mit ihren Komponenten (höchstens eine je Schlüssel, A03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    pub short_id: Option<ShortId>,
    pub category: String,
    pub name: Option<String>,
    /// `Some` = Entität der Referenzschicht (A20), schreibgeschützt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ref_model: Option<EntityId>,
    pub components: BTreeMap<String, Component>,
}

impl Entity {
    /// Entitäts-Hash nach B-4.15: `(id, short_id, category, name, [(key, Komponenten-Hash)])`.
    pub fn hash(&self) -> Hash {
        let comps: Vec<Value> = self
            .components
            .iter()
            .map(|(k, c)| json!([k, c.hash(k).to_string()]))
            .collect();
        Hash::of(&json!([
            self.id,
            self.short_id.map(|s| s.to_string()),
            self.category,
            self.name,
            self.ref_model,
            comps
        ]))
    }
}

/// Gerichtete, typisierte Beziehung (A22) mit optionalem Teilbezug (A13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    pub id: EntityId,
    pub rtype: String,
    pub from: EntityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_part: Option<String>,
    pub to: EntityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_part: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attrs: Option<Value>,
}

impl Relation {
    pub fn hash(&self) -> Hash {
        Hash::of(&serde_json::to_value(self).unwrap_or(Value::Null))
    }
}

/// Unveränderlicher Modellzustand einer Variante bei einem Stand.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub entities: BTreeMap<EntityId, Arc<Entity>>,
    pub relations: BTreeMap<EntityId, Arc<Relation>>,
}

impl State {
    pub fn entity(&self, id: &EntityId) -> Option<&Entity> {
        self.entities.get(id).map(Arc::as_ref)
    }

    /// Eingehende Beziehungen einer Entität, nach Beziehungs-ID sortiert.
    pub fn incoming(&self, id: &EntityId) -> impl Iterator<Item = &Relation> {
        self.relations
            .values()
            .map(Arc::as_ref)
            .filter(move |r| r.to == *id)
    }

    /// Hängt irgendeine Beziehung (ein- oder ausgehend) an der Entität?
    pub fn has_relations(&self, id: &EntityId) -> bool {
        self.relations
            .values()
            .any(|r| r.to == *id || r.from == *id)
    }

    /// Hash des eingehenden Beziehungsindex (Vorbedingung `pre_in` von `delete`, A05).
    pub fn incoming_hash(&self, id: &EntityId) -> Hash {
        let list: Vec<Value> = self
            .incoming(id)
            .map(|r| json!([r.id, r.hash().to_string()]))
            .collect();
        Hash::of(&Value::Array(list))
    }

    /// Zustands-Hash nach B-4.15: sortierte `(id, Entitäts-Hash)` plus Beziehungs-Hashes.
    pub fn state_hash(&self) -> Hash {
        let ents: Vec<Value> = self
            .entities
            .values()
            .map(|e| json!([e.id, e.hash().to_string()]))
            .collect();
        let rels: Vec<Value> = self
            .relations
            .values()
            .map(|r| json!([r.id, r.hash().to_string()]))
            .collect();
        Hash::of(&json!({"entities": ents, "relations": rels}))
    }
}

/// Ein Stand: Zustand plus Standnummer. Billig zu klonen (Arc-Tausch, B-4.10 Schritt 15).
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub rev: i64,
    pub state: Arc<State>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> EntityId {
        EntityId(uuid::Uuid::from_u128(n))
    }

    fn ent(n: u128) -> Entity {
        let mut components = BTreeMap::new();
        components.insert(
            "run".into(),
            Component::new(1, json!({"size": "250", "insulation": null})),
        );
        Entity {
            id: id(n),
            short_id: ShortId::new("EL", n as u32).ok(),
            category: "duct".into(),
            name: None,
            ref_model: None,
            components,
        }
    }

    #[test]
    fn nulls_are_stripped_and_hash_is_stable() {
        let e = ent(1);
        assert_eq!(e.components["run"].data, json!({"size": "250"}));
        assert_eq!(e.hash(), ent(1).hash());
        assert_ne!(e.hash(), ent(2).hash());
    }

    #[test]
    fn hash_serde_roundtrip() {
        let h = Hash::of(&json!({"a": 1}));
        let s = serde_json::to_string(&h).expect("ser");
        assert!(s.starts_with("\"b3:"));
        assert_eq!(serde_json::from_str::<Hash>(&s).expect("de"), h);
    }

    #[test]
    fn state_hash_is_order_independent() {
        let mut a = State::default();
        let mut b = State::default();
        for n in [3, 1, 2] {
            a.entities.insert(id(n), Arc::new(ent(n)));
        }
        for n in [1, 2, 3] {
            b.entities.insert(id(n), Arc::new(ent(n)));
        }
        assert_eq!(a.state_hash(), b.state_hash());
        assert_ne!(a.state_hash(), State::default().state_hash());
    }
}
