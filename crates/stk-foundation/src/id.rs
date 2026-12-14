//! Identität nach A07: intern UUIDv7, für Menschen und Agenten Kurz-IDs, für IFC eine GlobalId.
//!
//! Determinismus (CLAUDE.md): keine Systemuhr und kein Zufall ohne Injektion. Der [`IdGenerator`]
//! bekommt Takt und Seed von aussen, damit Replay dieselben IDs erzeugt.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Zeitquelle in Millisekunden seit Unix-Epoche. Wird von der Sitzung injiziert.
pub trait Clock {
    fn now_ms(&mut self) -> u64;
}

/// Fester Takt, der bei jedem Aufruf um `step_ms` weiterläuft. Für Tests und Replay.
#[derive(Debug, Clone)]
pub struct SteppingClock {
    next: u64,
    step_ms: u64,
}

impl SteppingClock {
    pub fn new(start_ms: u64, step_ms: u64) -> Self {
        Self {
            next: start_ms,
            step_ms,
        }
    }
}

impl Clock for SteppingClock {
    fn now_ms(&mut self) -> u64 {
        let t = self.next;
        self.next = self.next.saturating_add(self.step_ms);
        t
    }
}

/// Stabile Entitäts-ID (UUIDv7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(pub Uuid);

impl EntityId {
    pub fn as_uuid(&self) -> &Uuid {
        &self.0
    }

    /// Eigene IFC-GlobalId dieser Entität (A07): aus der UUID abgeleitet, stabil.
    pub fn global_id(&self) -> GlobalId {
        GlobalId::from_uuid(&self.0)
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Deterministischer Erzeuger von UUIDv7. Gleicher Takt und gleicher Seed ergeben dieselbe Folge.
#[derive(Debug)]
pub struct IdGenerator<C: Clock> {
    clock: C,
    seed: u64,
    counter: u64,
    last_ms: u64,
}

impl<C: Clock> IdGenerator<C> {
    pub fn new(clock: C, seed: u64) -> Self {
        Self {
            clock,
            seed,
            counter: 0,
            last_ms: 0,
        }
    }

    /// Nächste ID. Zeitstempel sind monoton: läuft der Takt rückwärts, wird der letzte Wert genommen.
    pub fn next_id(&mut self) -> EntityId {
        let ms = self.clock.now_ms().max(self.last_ms) & 0xFFFF_FFFF_FFFF;
        self.last_ms = ms;
        self.counter = self.counter.wrapping_add(1);
        let r = splitmix64(self.seed ^ self.counter.rotate_left(17));
        let r2 = splitmix64(r ^ self.counter);

        let mut b = [0u8; 16];
        b[0..6].copy_from_slice(&ms.to_be_bytes()[2..8]);
        // Version 7 + 12 Bit rand_a
        let rand_a = (r & 0x0FFF) as u16;
        b[6] = 0x70 | ((rand_a >> 8) as u8 & 0x0F);
        b[7] = rand_a as u8;
        // Variante 10 + 62 Bit rand_b
        let rand_b = r2 & 0x3FFF_FFFF_FFFF_FFFF;
        b[8..16].copy_from_slice(&rand_b.to_be_bytes());
        b[8] = (b[8] & 0x3F) | 0x80;
        EntityId(Uuid::from_bytes(b))
    }
}

fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Fehler beim Lesen von IDs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
    #[error(
        "Kurz-ID «{0}» ungültig: erwartet zwei Grossbuchstaben, Bindestrich, Nummer (z. B. RM-0042)"
    )]
    InvalidShortId(String),
    #[error("GlobalId «{0}» ungültig: erwartet 22 Zeichen aus dem IFC-Alphabet")]
    InvalidGlobalId(String),
}

/// Kurz-ID `<präfix>-<laufnummer>` (A07, R11): einmal vergeben, nie umbenannt, nie wiederverwendet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShortId {
    prefix: [u8; 2],
    number: u32,
}

impl ShortId {
    pub fn new(prefix: &str, number: u32) -> Result<Self, IdError> {
        let p = prefix.as_bytes();
        if p.len() != 2 || !p.iter().all(u8::is_ascii_uppercase) || number == 0 {
            return Err(IdError::InvalidShortId(format!("{prefix}-{number}")));
        }
        Ok(Self {
            prefix: [p[0], p[1]],
            number,
        })
    }

    pub fn prefix(&self) -> &str {
        // Nur ASCII-Grossbuchstaben, siehe new/from_str.
        std::str::from_utf8(&self.prefix).unwrap_or("??")
    }

    pub fn number(&self) -> u32 {
        self.number
    }
}

impl fmt::Display for ShortId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{:04}", self.prefix(), self.number)
    }
}

impl FromStr for ShortId {
    type Err = IdError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || IdError::InvalidShortId(s.to_string());
        let (p, n) = s.split_once('-').ok_or_else(err)?;
        if n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit()) {
            return Err(err());
        }
        let number: u32 = n.parse().map_err(|_| err())?;
        ShortId::new(p, number).map_err(|_| err())
    }
}

impl Serialize for ShortId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ShortId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

const IFC_ALPHABET: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// IFC-GlobalId (komprimierte GUID, 22 Zeichen).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GlobalId(String);

impl GlobalId {
    pub fn from_uuid(u: &Uuid) -> Self {
        let n = u128::from_be_bytes(*u.as_bytes());
        let mut out = String::with_capacity(22);
        // Erstes Zeichen trägt 2 Bit, die übrigen 21 je 6 Bit.
        out.push(IFC_ALPHABET[((n >> 126) & 0x3) as usize] as char);
        for i in (0..21).rev() {
            out.push(IFC_ALPHABET[((n >> (i * 6)) & 0x3F) as usize] as char);
        }
        GlobalId(out)
    }

    pub fn to_uuid(&self) -> Result<Uuid, IdError> {
        let err = || IdError::InvalidGlobalId(self.0.clone());
        let bytes = self.0.as_bytes();
        if bytes.len() != 22 {
            return Err(err());
        }
        let mut n: u128 = 0;
        for (i, c) in bytes.iter().enumerate() {
            let v = IFC_ALPHABET.iter().position(|a| a == c).ok_or_else(err)? as u128;
            if i == 0 && v > 3 {
                return Err(err());
            }
            n = (n << 6) | v;
        }
        Ok(Uuid::from_bytes(n.to_be_bytes()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for GlobalId {
    type Err = IdError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let g = GlobalId(s.to_string());
        g.to_uuid()?;
        Ok(g)
    }
}

impl fmt::Display for GlobalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn ids_are_v7_and_deterministic() {
        let mut a = IdGenerator::new(SteppingClock::new(1_765_000_000_000, 1), 42);
        let mut b = IdGenerator::new(SteppingClock::new(1_765_000_000_000, 1), 42);
        for _ in 0..1000 {
            let x = a.next_id();
            assert_eq!(x, b.next_id());
            assert_eq!(x.0.get_version_num(), 7);
            assert_eq!(x.0.get_variant(), uuid::Variant::RFC4122);
        }
    }

    #[test]
    fn ids_sort_by_time() {
        let mut g = IdGenerator::new(SteppingClock::new(1_000, 5), 7);
        let ids: Vec<_> = (0..100).map(|_| g.next_id()).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted);
    }

    #[test]
    fn short_id_roundtrip_and_rules() {
        let s: ShortId = "RM-0042".parse().expect("gültig");
        assert_eq!(s.to_string(), "RM-0042");
        assert_eq!("TS-12345".parse::<ShortId>().map(|x| x.number()), Ok(12345));
        for bad in ["rm-0042", "RMX-1", "RM-", "RM0042", "RM-00a1", "RM-0"] {
            assert!(
                bad.parse::<ShortId>().is_err(),
                "{bad} sollte ungültig sein"
            );
        }
    }

    #[test]
    fn global_id_known_value() {
        // Null-UUID ergibt 22 Nullen, Max-UUID «3$$$…».
        assert_eq!(
            GlobalId::from_uuid(&Uuid::nil()).as_str(),
            "0000000000000000000000"
        );
        assert_eq!(
            GlobalId::from_uuid(&Uuid::max()).as_str(),
            "3$$$$$$$$$$$$$$$$$$$$$"
        );
        assert!("4000000000000000000000".parse::<GlobalId>().is_err());
    }

    proptest! {
        #[test]
        fn global_id_roundtrip(bytes in any::<[u8; 16]>()) {
            let u = Uuid::from_bytes(bytes);
            let g = GlobalId::from_uuid(&u);
            prop_assert_eq!(g.as_str().len(), 22);
            prop_assert_eq!(g.to_uuid().expect("roundtrip"), u);
        }

        #[test]
        fn short_id_parse_display(p in "[A-Z]{2}", n in 1u32..1_000_000) {
            let s = ShortId::new(&p, n).expect("gültig");
            prop_assert_eq!(s.to_string().parse::<ShortId>().expect("parse"), s);
        }
    }
}
