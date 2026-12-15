//! Dreiecksnetze der Referenzschicht als Blob (A20): `STKMESH1`, Anzahl Ecken und Dreiecke
//! (u32 LE), Ecken (i64 LE, 0,01 mm, A17), Indizes (u32 LE).

/// MIME-Typ in der Tabelle `blob`.
pub const MIME: &str = "application/x-stk-mesh";

/// Ecken in 0,01 mm und Dreiecke.
pub type MeshData = (Vec<[i64; 3]>, Vec<[u32; 3]>);

/// Kodiert Ecken (flach, x y z …) und Indizes (flach, je drei).
pub fn encode(v: &[i64], f: &[u32]) -> Vec<u8> {
    let mut d = Vec::with_capacity(16 + v.len() * 8 + f.len() * 4);
    d.extend_from_slice(b"STKMESH1");
    d.extend_from_slice(&((v.len() / 3) as u32).to_le_bytes());
    d.extend_from_slice(&((f.len() / 3) as u32).to_le_bytes());
    for x in v {
        d.extend_from_slice(&x.to_le_bytes());
    }
    for i in f {
        d.extend_from_slice(&i.to_le_bytes());
    }
    d
}

/// Liest einen Mesh-Blob; `None` bei falschem Format oder Indizes ausserhalb.
pub fn decode(d: &[u8]) -> Option<MeshData> {
    if d.len() < 16 || &d[..8] != b"STKMESH1" {
        return None;
    }
    let nv = u32::from_le_bytes(d[8..12].try_into().ok()?) as usize;
    let nt = u32::from_le_bytes(d[12..16].try_into().ok()?) as usize;
    if d.len() != 16 + nv * 24 + nt * 12 {
        return None;
    }
    let mut v = Vec::with_capacity(nv);
    let mut o = 16;
    for _ in 0..nv {
        let mut p = [0i64; 3];
        for c in &mut p {
            *c = i64::from_le_bytes(d[o..o + 8].try_into().ok()?);
            o += 8;
        }
        v.push(p);
    }
    let mut t = Vec::with_capacity(nt);
    for _ in 0..nt {
        let mut p = [0u32; 3];
        for c in &mut p {
            *c = u32::from_le_bytes(d[o..o + 4].try_into().ok()?);
            if *c as usize >= nv {
                return None;
            }
            o += 4;
        }
        t.push(p);
    }
    Some((v, t))
}

#[cfg(test)]
mod tests {
    #[test]
    fn roundtrip() {
        let v = [0, 0, 0, 100, 0, 0, 0, 100, -5];
        let d = super::encode(&v, &[0, 1, 2]);
        let (pv, pt) = super::decode(&d).expect("lesbar");
        assert_eq!(pv, vec![[0, 0, 0], [100, 0, 0], [0, 100, -5]]);
        assert_eq!(pt, vec![[0, 1, 2]]);
        assert!(super::decode(&super::encode(&v, &[0, 1, 3])).is_none());
        assert!(super::decode(&d[..20]).is_none());
    }
}
