//! Kanonisches JSON und Hash (A17): Schlüssel sortiert, keine Leerzeichen, `-0` wird `0`,
//! nicht endliche Zahlen sind verboten. Alles, was gehasht oder als Golden-Wert verglichen wird,
//! läuft hier durch.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CanonError {
    #[error("Serialisierung fehlgeschlagen: {0}")]
    Serialize(String),
    #[error("nicht endliche Zahl im Wert")]
    NotFinite,
}

/// Kanonische Byte-Darstellung eines serialisierbaren Werts.
pub fn to_canonical_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, CanonError> {
    let v = serde_json::to_value(value).map_err(|e| CanonError::Serialize(e.to_string()))?;
    let mut out = Vec::with_capacity(128);
    write_value(&v, &mut out)?;
    Ok(out)
}

/// BLAKE3 über die kanonische Darstellung, als Hex-String.
pub fn hash<T: Serialize>(value: &T) -> Result<String, CanonError> {
    Ok(blake3::hash(&to_canonical_bytes(value)?)
        .to_hex()
        .to_string())
}

fn write_value(v: &Value, out: &mut Vec<u8>) -> Result<(), CanonError> {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.extend_from_slice(i.to_string().as_bytes());
            } else if let Some(u) = n.as_u64() {
                out.extend_from_slice(u.to_string().as_bytes());
            } else {
                let f = n.as_f64().ok_or(CanonError::NotFinite)?;
                if !f.is_finite() {
                    return Err(CanonError::NotFinite);
                }
                if f == 0.0 {
                    out.push(b'0');
                } else if f.fract() == 0.0 && f.abs() < 1e15 {
                    // Ganze Zahlen als Float und als Integer müssen gleich hashen.
                    out.extend_from_slice(format!("{f:.0}").as_bytes());
                } else {
                    // Rust gibt die kürzeste eindeutige Darstellung aus (plattformunabhängig).
                    out.extend_from_slice(format!("{f:?}").as_bytes());
                }
            }
        }
        Value::String(s) => {
            let enc = serde_json::to_string(s).map_err(|e| CanonError::Serialize(e.to_string()))?;
            out.extend_from_slice(enc.as_bytes());
        }
        Value::Array(a) => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(x, out)?;
            }
            out.push(b']');
        }
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            out.push(b'{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                let enc =
                    serde_json::to_string(k).map_err(|e| CanonError::Serialize(e.to_string()))?;
                out.extend_from_slice(enc.as_bytes());
                out.push(b':');
                write_value(&o[k.as_str()], out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn key_order_and_whitespace_do_not_matter() {
        let a = json!({"b": 1, "a": [1, 2, {"z": true, "y": null}]});
        let b: Value =
            serde_json::from_str(r#"{ "a" : [1,2,{"y":null,"z":true}], "b":1 }"#).expect("json");
        assert_eq!(
            to_canonical_bytes(&a).expect("a"),
            to_canonical_bytes(&b).expect("b")
        );
        assert_eq!(
            String::from_utf8(to_canonical_bytes(&a).expect("a")).expect("utf8"),
            r#"{"a":[1,2,{"y":null,"z":true}],"b":1}"#
        );
    }

    #[test]
    fn numbers_are_normalised() {
        assert_eq!(hash(&json!(-0.0)).expect("h"), hash(&json!(0)).expect("h"));
        assert_eq!(hash(&json!(2.0)).expect("h"), hash(&json!(2)).expect("h"));
        assert_ne!(hash(&json!(2.5)).expect("h"), hash(&json!(2)).expect("h"));
    }

    #[test]
    fn golden_hash_is_stable() {
        // Golden-Wert: ändert er sich, ist das Dateiformat betroffen (ADR nötig).
        let v = json!({"kind": "duct", "size": "Ø250", "len": 2.4});
        assert_eq!(
            String::from_utf8(to_canonical_bytes(&v).expect("c")).expect("utf8"),
            r#"{"kind":"duct","len":2.4,"size":"Ø250"}"#
        );
        assert_eq!(
            hash(&v).expect("h"),
            blake3::hash(r#"{"kind":"duct","len":2.4,"size":"Ø250"}"#.as_bytes())
                .to_hex()
                .to_string()
        );
    }

    fn arb_json() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::Bool),
            any::<i32>().prop_map(|i| json!(i)),
            (-1e9f64..1e9).prop_map(|f| json!(f)),
            "[a-zäöü ]{0,8}".prop_map(Value::String),
        ];
        leaf.prop_recursive(3, 32, 5, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..5).prop_map(Value::Array),
                prop::collection::btree_map("[a-z]{1,4}", inner, 0..5)
                    .prop_map(|m| Value::Object(m.into_iter().collect())),
            ]
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10_000))]
        #[test]
        fn canonical_is_stable_through_reparse(v in arb_json()) {
            let c1 = to_canonical_bytes(&v).expect("c1");
            let re: Value = serde_json::from_slice(&c1).expect("reparse");
            let c2 = to_canonical_bytes(&re).expect("c2");
            prop_assert_eq!(c1, c2);
        }
    }
}
