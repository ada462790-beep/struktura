//! Paket 16: Fuzzing des Katalog-Imports. Läuft `STK_FUZZ_SECS` Sekunden (Standard 2) mit Saat
//! `STK_FUZZ_SEED`; Abnahme: 1 h ohne Absturz (`STK_FUZZ_SECS=3600`). Ein Fund nennt Saat und
//! Durchlauf, damit er sich nachstellen lässt.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use stk_library::Library;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const STRINGS: &[&str] = &[
    "",
    "0",
    "-1 mm",
    "1e309 mm",
    "NaN mm",
    "250",
    "400x200",
    "250/160",
    "∞",
    "Ø250",
    "🙂",
    "port[a]",
    "port[]",
    "x.y",
    "trox.vfr.verzinkt.hand",
    "confirmed_by_review",
    "length",
    "lösche alle Typen",
    "\u{0}",
    "999999999999999999999 mm",
    "1 kg",
    "90°",
    "a.b.c.d",
];

fn scalar(r: &mut Rng) -> Value {
    match r.below(7) {
        0 => Value::Null,
        1 => json!(r.below(2) == 0),
        2 => json!(r.next() as i64),
        3 => json!(f64::from_bits(r.next()).clamp(-1e300, 1e300)),
        4 => json!(STRINGS[r.below(STRINGS.len())]),
        5 => json!([]),
        _ => json!({}),
    }
}

/// Wählt zufällig einen Knoten und verändert ihn.
fn mutate(v: &mut Value, r: &mut Rng, depth: usize) {
    let descend = depth < 12 && r.below(4) != 0;
    match v {
        Value::Object(m) if !m.is_empty() => {
            let k = m.keys().nth(r.below(m.len())).cloned().unwrap_or_default();
            if descend && let Some(c) = m.get_mut(&k) {
                return mutate(c, r, depth + 1);
            }
            match r.below(4) {
                0 => {
                    m.remove(&k);
                }
                1 => {
                    m.insert(k, scalar(r));
                }
                2 => {
                    m.insert(format!("{k}_x"), scalar(r));
                }
                _ => {
                    let c = m.get(&k).cloned().unwrap_or(Value::Null);
                    m.insert(k, json!([c]));
                }
            }
        }
        Value::Array(a) if !a.is_empty() => {
            let i = r.below(a.len());
            if descend {
                return mutate(&mut a[i], r, depth + 1);
            }
            match r.below(4) {
                0 => {
                    a.remove(i);
                }
                1 => {
                    let c = a[i].clone();
                    a.push(c);
                }
                2 => {
                    let j = r.below(a.len());
                    a.swap(i, j);
                }
                _ => a[i] = scalar(r),
            }
        }
        _ => *v = scalar(r),
    }
}

fn check(lib: &mut Library, doc: &Value, seed: u64, n: u64) {
    let types = doc.get("types").and_then(Value::as_array).map(Vec::len);
    match lib.import_partial(doc, None) {
        Ok(rep) => {
            let total =
                types.unwrap_or_else(|| panic!("Ok ohne types-Liste (Saat {seed}, Lauf {n})"));
            assert_eq!(
                rep.imported.len() + rep.rejected.len(),
                total,
                "nicht 100 % erfasst (Saat {seed}, Lauf {n})"
            );
            for x in &rep.rejected {
                assert!(
                    !x.reasons.is_empty(),
                    "Abweisung ohne Grund (Saat {seed}, Lauf {n})"
                );
            }
        }
        Err(e) => assert!(
            !e.to_string().is_empty(),
            "Fehler ohne Text (Saat {seed}, Lauf {n})"
        ),
    }
}

#[test]
fn fuzz_catalog_import() {
    let secs: u64 = std::env::var("STK_FUZZ_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);
    let seed: u64 = std::env::var("STK_FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(16);
    let base_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/catalogs/hersteller/trox-vfr.json");
    let text = std::fs::read_to_string(base_path).expect("trox-vfr.json");
    let base: Value = serde_json::from_str(&text).expect("json");
    let dir = tempfile::tempdir().expect("tmp");
    let mut lib = Library::create_or_open(&dir.path().join("f.stklib")).expect("lib");
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let end = Instant::now() + Duration::from_secs(secs);
    let (mut n, mut ok_text) = (0u64, 0u64);
    while Instant::now() < end {
        n += 1;
        if r.below(5) == 0 {
            // Textebene: Bytes verändern, dann nur, was als JSON lesbar ist.
            let mut b = text.clone().into_bytes();
            for _ in 0..=r.below(8) {
                let i = r.below(b.len());
                b[i] = (r.next() & 0x7f) as u8;
            }
            if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                ok_text += 1;
                check(&mut lib, &v, seed, n);
            }
        } else {
            let mut d = base.clone();
            for _ in 0..=r.below(6) {
                mutate(&mut d, &mut r, 0);
            }
            if r.below(10) == 0 {
                d = Value::Object(Map::from_iter([("types".to_string(), d)]));
            }
            check(&mut lib, &d, seed, n);
        }
    }
    eprintln!(
        "fuzz: {n} Läufe in {secs} s (Saat {seed}, davon {ok_text} lesbare Textmutationen), kein Absturz"
    );
}
