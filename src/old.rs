//! Faces and parts in the mesh format of the 2011 game (stream 83), which many older replacers still have, turned into the one Skyrim SE exports (stream 100).
//! The points, their weights and the triangles go into the skin's block, the way the Creation Kit lays out an exported face. Everything else is the same in both.
use crate::{nifw::Doc, Rd};
use half::f16;

fn i32s(v: &mut Vec<u8>, n: &[i32]) { for x in n { v.extend(x.to_le_bytes()); } }
fn at(i: i32) -> Option<usize> { usize::try_from(i).ok() }
fn byte(v: f32) -> u8 { ((v + 1.0) * 127.5).round().clamp(0.0, 255.0) as u8 }

/// The points of one shape, as the old format lists them.
struct Points { pos: Vec<[f32; 3]>, nrm: Vec<[f32; 3]>, tan: Vec<[f32; 3]>, bit: Vec<[f32; 3]>, col: Vec<[f32; 4]>, uv: Vec<[f32; 2]>, bound: [f32; 4] }
fn points(b: &[u8]) -> Option<Points> {
    let mut r = Rd::new(b); r.skip(4)?; let n = r.u16()? as usize; r.skip(2)?; if n == 0 || r.u8()? == 0 { return None; }
    let list = |r: &mut Rd| (0..n).map(|_| r.v3()).collect::<Option<Vec<_>>>(); let pos = list(&mut r)?; let f = r.u16()?; r.skip(4)?;
    let (mut nrm, mut tan, mut bit) = (vec![], vec![], vec![]); if r.u8()? != 0 { nrm = list(&mut r)?; if f & 0xf000 != 0 { tan = list(&mut r)?; bit = list(&mut r)?; } }
    let c = r.v3()?; let bound = [c[0], c[1], c[2], r.f32()?]; let mut col = vec![]; if r.u8()? != 0 { for _ in 0..n { col.push([r.f32()?, r.f32()?, r.f32()?, r.f32()?]); } }
    let mut uv = vec![]; if f & 1 != 0 { for _ in 0..n { uv.push([r.f32()?, r.f32()?]); } } Some(Points { pos, nrm, tan, bit, col, uv, bound })
}
/// The four strongest bones of each point, by their place in the skin's own list.
fn weights(b: &[u8], n: usize) -> Option<Vec<[(f32, u8); 4]>> {
    let mut r = Rd::new(b); r.skip(52)?; let bones = r.u32()?; if r.u8()? == 0 { return None; } let mut all: Vec<Vec<(f32, u8)>> = vec![vec![]; n];
    for i in 0..bones { r.skip(68)?; for _ in 0..r.u16()? { let (v, w) = (r.u16()? as usize, r.f32()?); if w.is_finite() && w > 0.0 { all.get_mut(v)?.push((w, u8::try_from(i).ok()?)); } } }
    all.into_iter().map(|mut l| { l.sort_by(|a, b| b.0.total_cmp(&a.0)); l.truncate(4); let sum: f32 = l.iter().map(|x| x.0).sum(); if sum <= 0.0 { return None; } let mut o = [(0.0, 0); 4]; for (o, x) in o.iter_mut().zip(l) { *o = (x.0 / sum, x.1); } Some(o) }).collect()
}
/// The skin's sections. Their triangles count the points of the section; the new format counts those of the whole shape, and lists them twice.
fn sections(b: &[u8], points: &[u8], stride: usize, desc: u64, n: usize) -> Option<Vec<u8>> {
    let mut r = Rd::new(b); let k = r.u32()?; let mut v = k.to_le_bytes().to_vec(); i32s(&mut v, &[points.len() as i32, stride as i32]); v.extend(desc.to_le_bytes()); v.extend(points);
    for _ in 0..k {
        let h = [r.u16()?, r.u16()?, r.u16()?, r.u16()?, r.u16()?]; let [nv, nt, nb, ns, nw] = h.map(|x| x as usize); let bones = r.take(nb * 2)?;
        let map = if r.u8()? != 0 { Some((0..nv).map(|_| r.u16()).collect::<Option<Vec<u16>>>()?) } else { None }; let w = if r.u8()? != 0 { Some(r.take(nv * nw * 4)?) } else { None };
        let lens = (0..ns).map(|_| r.u16()).collect::<Option<Vec<u16>>>()?; if r.u8()? == 0 { return None; } let mut tris: Vec<[u16; 3]> = vec![];
        if ns == 0 { for _ in 0..nt { tris.push([r.u16()?, r.u16()?, r.u16()?]); } }
        for l in lens { let p = (0..l).map(|_| r.u16()).collect::<Option<Vec<u16>>>()?; for (i, t) in p.windows(3).enumerate() { let t = if i % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] }; if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] { tris.push(t); } } }
        let idx = if r.u8()? != 0 { Some(r.take(nv * nw)?) } else { None }; let last = r.take(2)?;
        if let Some(m) = &map { for t in &mut tris { for i in t { *i = *m.get(*i as usize)?; } } } if tris.iter().flatten().any(|i| *i as usize >= n) { return None; }
        for x in [nv as u16, u16::try_from(tris.len()).ok()?, nb as u16, 0, nw as u16] { v.extend(x.to_le_bytes()); } v.extend(bones);
        v.push(map.is_some() as u8); for x in map.iter().flatten() { v.extend(x.to_le_bytes()); } v.push(w.is_some() as u8); v.extend(w.unwrap_or_default());
        let t: Vec<u8> = tris.iter().flatten().flat_map(|i| i.to_le_bytes()).collect(); v.push(1); v.extend(&t); v.push(idx.is_some() as u8); v.extend(idx.unwrap_or_default()); v.extend(last); v.extend(desc.to_le_bytes()); v.extend(&t);
    }
    Some(v)
}
fn one(d: &mut Doc, i: usize) -> Option<()> {
    let b = &d.blocks[i].1; let mut r = Rd::new(b); r.skip(4)?; let e = r.u32()? as usize; r.skip(e.checked_mul(4)?)?; r.skip(4 + 4 + 52 + 4)?; let head = r.p; let (data, skin) = (r.i32()?, r.i32()?); let m = r.u32()? as usize; r.skip(m.checked_mul(8)?)?; r.skip(5)?; let (shader, alpha) = (r.i32()?, r.i32()?); let head = b[..head].to_vec();
    let p = points(&d.blocks.get(at(data)?)?.1)?; let n = p.pos.len(); let s = &d.blocks.get(at(skin)?)?.1; let mut r = Rd::new(s); let (sd, sp) = (at(r.i32()?)?, at(r.i32()?)?); let w = weights(&d.blocks.get(sd)?.1, n)?;
    let q = usize::try_from(shader).ok().and_then(|i| d.blocks.get(i)).filter(|b| b.0 == "BSLightingShaderProperty").map(|b| &b.1); let eye = q.and_then(|q| Rd::new(q).u32()) == Some(16);
    // what each point has, in this order; the position is kept apart
    let (mut flags, mut desc, mut size) = (0x440u64, 0x40u64, 0u64); let mut has = |on: bool, bit: u64, place: u32, len: u64| if on { flags |= bit; desc |= size << place; size += len; };
    has(!p.uv.is_empty(), 2, 8, 1); has(!p.nrm.is_empty(), 8, 16, 1); has(!p.tan.is_empty(), 16, 20, 1); has(!p.col.is_empty(), 32, 24, 1); has(true, 64, 28, 3); has(eye, 0x100, 36, 1); desc |= size | flags << 44;
    let mut v = Vec::with_capacity(n * size as usize * 4); for i in 0..n {
        if let Some(u) = p.uv.get(i) { for x in u { v.extend(f16::from_f32(*x).to_le_bytes()); } } let t = p.bit.get(i).copied().unwrap_or([0.0, 0.0, 0.0]);
        if let Some(x) = p.nrm.get(i) { v.extend([byte(x[0]), byte(x[1]), byte(x[2]), byte(t[1])]); } if let Some(x) = p.tan.get(i) { v.extend([byte(x[0]), byte(x[1]), byte(x[2]), byte(t[2])]); }
        if let Some(c) = p.col.get(i) { v.extend(c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)); } for x in w[i] { v.extend(f16::from_f32(x.0).to_le_bytes()); } v.extend(w[i].map(|x| x.1)); if eye { v.extend((if p.pos[i][0] >= 0.0 { 1.0f32 } else { 0.0 }).to_le_bytes()); }
    }
    let part = sections(&d.blocks.get(sp).filter(|b| b.0 == "NiSkinPartition")?.1, &v, size as usize * 4, desc, n)?;
    let mut o = head; for x in p.bound { o.extend(x.to_le_bytes()); } i32s(&mut o, &[d.blocks.len() as i32, shader, alpha]); o.extend(desc.to_le_bytes()); o.extend(0u16.to_le_bytes()); o.extend((n as u16).to_le_bytes()); i32s(&mut o, &[0, 0, n as i32 * 16]);
    for (i, q) in p.pos.iter().enumerate() { for x in [q[0], q[1], q[2], p.bit.get(i).map(|b| b[0]).unwrap_or(0.0)] { o.extend(x.to_le_bytes()); } }
    // blocks of their own, since shapes can share the old ones
    let (kind, mut s) = d.blocks[at(skin)?].clone(); s.get_mut(4..8)?.copy_from_slice(&(d.blocks.len() as i32 + 1).to_le_bytes()); d.blocks.push((kind, s)); d.blocks.push(("NiSkinPartition".into(), part));
    // the new game reads colors wherever the shader says there are some
    if p.col.is_empty() { if let Some(q) = usize::try_from(shader).ok().and_then(|i| d.blocks.get_mut(i)).filter(|b| b.0 == "BSLightingShaderProperty").map(|b| &mut b.1) { let e = Rd { d: q, p: 8 }.u32()? as usize; *q.get_mut(e.checked_mul(4)?.checked_add(20)?)? &= !0x20; } }
    d.blocks[i] = ("BSDynamicTriShape".into(), o); Some(())
}
/// None when something in it can't be carried over; nothing is guessed.
pub fn renew(mut d: Doc) -> Option<Doc> {
    for i in 0..d.blocks.len() { match d.blocks[i].0.as_str() { "NiTriShape" | "NiTriStrips" => one(&mut d, i)?, "BSLODTriShape" | "BSSegmentedTriShape" => return None, _ => {} } }
    d.bsver = 100; Some(d)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Two sections, the second one with its own order of points.
    #[test] fn triangles_count_the_whole_shape() {
        let mut b: Vec<u8> = vec![]; let w = |b: &mut Vec<u8>, x: &[u16]| for x in x { b.extend(x.to_le_bytes()); }; b.extend(1u32.to_le_bytes()); w(&mut b, &[3, 1, 1, 0, 4, 0]); b.push(1); w(&mut b, &[5, 2, 4]); b.push(0); b.push(1); w(&mut b, &[0, 2, 1]); b.push(0); b.extend([0, 0]);
        let v = sections(&b, &[0; 16], 16, 7, 6).unwrap(); let t: Vec<u8> = [5u16, 4, 2].iter().flat_map(|x| x.to_le_bytes()).collect(); assert!(v.ends_with(&t)); assert_eq!(v.windows(6).filter(|x| *x == &t[..]).count(), 2); assert!(sections(&b, &[0; 16], 16, 7, 5).is_none());
    }
    #[test] fn strongest_bones() { let mut b = vec![0u8; 52]; b.extend(5u32.to_le_bytes()); b.push(1); for i in 0..5 { b.extend([0; 68]); b.extend(1u16.to_le_bytes()); b.extend(0u16.to_le_bytes()); b.extend((i as f32).to_le_bytes()); } assert_eq!(weights(&b, 1).unwrap()[0], [(0.4, 4), (0.3, 3), (0.2, 2), (0.1, 1)]); assert!(weights(&b, 2).is_none()); }
}
