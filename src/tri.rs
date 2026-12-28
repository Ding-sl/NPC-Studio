//! FaceGen .tri morph files (FRTRI003).
use crate::Rd;
use std::collections::HashMap;
pub struct Tri { pub verts: Vec<[f32; 3]>, pub morphs: HashMap<String, Vec<[f32; 3]>>, pub order: Vec<String> }
pub fn parse(d: &[u8]) -> Option<Tri> {
    let mut r = Rd::new(d);
    if r.take(8)? != b"FRTRI003" { return None; }
    let nv = r.u32()? as usize; let nf = r.u32()? as usize; let nq = r.u32()? as usize;
    r.skip(8)?;
    let nuv = r.u32()? as usize; let flags = r.u32()?; let nm = r.u32()? as usize; let nmod = r.u32()? as usize; let nmv = r.u32()? as usize;
    r.skip(16)?;
    if nv > 1 << 16 { return None; }
    let mut verts = Vec::with_capacity(nv);
    for _ in 0..nv { verts.push(r.v3()?); }
    r.skip(nmv.checked_mul(12)?)?;
    r.skip(nf.checked_mul(12)?)?; r.skip(nq.checked_mul(16)?)?;
    if flags & 1 != 0 { r.skip(nuv.checked_mul(8)?)?; r.skip(nf.checked_mul(12)?)?; r.skip(nq.checked_mul(16)?)?; }
    let (mut morphs, mut order) = (HashMap::new(), vec![]);
    for _ in 0..nm {
        let l = r.u32()? as usize; let name = crate::text(r.take(l)?);
        let m = Some(r.f32()?).filter(|m| m.is_finite() && m.abs() < 1.0).unwrap_or(0.0); // steps of a 16 bit number; tools write "not a number" for shapes that move nothing
        let b = r.take(nv * 6)?;
        let v = b.chunks_exact(6).map(|c| { let g = |i: usize| i16::from_le_bytes([c[i], c[i + 1]]) as f32 * m; [g(0), g(2), g(4)] }).collect();
        let mut k = name.to_ascii_lowercase();
        // vanilla ships a second "NoseType9" where NoseType10 belongs; otherwise the first copy of a name counts
        if morphs.contains_key(&k) { let stem = k.trim_end_matches(|c: char| c.is_ascii_digit()); if let Ok(n) = k[stem.len()..].parse::<u32>() { k = format!("{stem}{}", n.wrapping_add(1)); } }
        order.push(name); morphs.entry(k).or_insert(v);
    }
    let _ = nmod;
    Some(Tri { verts, morphs, order })
}
