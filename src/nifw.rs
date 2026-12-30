//! Writes exported-face meshes. Every shape is copied block by block from the mesh it came from, so nothing is re-encoded.
use crate::{nif::Xf, Rd};
use glam::{Mat3, Vec3};
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Doc { pub strings: Vec<String>, pub blocks: Vec<(String, Vec<u8>)>, pub bsver: u32 }
pub struct Part<'a> { pub src: &'a Doc, pub shape: usize, pub name: String, pub pos: &'a [[f32; 3]], pub tex: Option<Vec<(usize, String)>>, pub tint: Option<[f32; 3]>, /// comes from a part's own mesh rather than an exported face
    pub fresh: bool }

fn put(b: &mut [u8], o: usize, v: i32) -> Option<()> { b.get_mut(o..o + 4)?.copy_from_slice(&v.to_le_bytes()); Some(()) }
fn geti(b: &[u8], o: usize) -> Option<i32> { Some(i32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?)) }
/// A number of things that are listed in the same block, so it can't be larger than that.
fn count(b: &[u8], o: usize) -> Option<usize> { usize::try_from(geti(b, o)?).ok().filter(|n| *n <= b.len() / 4) }

impl Doc {
    pub fn parse(d: &[u8]) -> Option<Doc> {
        let nl = d.iter().take(80).position(|c| *c == b'\n')?; let mut r = Rd { d, p: nl + 1 };
        if r.u32()? != 0x1402_0007 { return None; } r.skip(5)?;
        let nb = r.u32()? as usize; let bsver = r.u32()?; if (bsver != 100 && bsver != 83) || nb > 1 << 20 { return None; }
        for _ in 0..3 { let l = r.u8()? as usize; r.skip(l)?; }
        let nt = r.u16()? as usize; let mut tn = vec![]; for _ in 0..nt { let l = r.u32()? as usize; tn.push(String::from_utf8_lossy(r.take(l)?).into_owned()); }
        let mut ty = vec![]; for _ in 0..nb { ty.push(tn.get((r.u16()? & 0x7fff) as usize)?.clone()); }
        let mut sz = vec![]; for _ in 0..nb { sz.push(r.u32()? as usize); }
        let ns = r.u32()? as usize; r.skip(4)?; let mut strings = vec![]; for _ in 0..ns { let l = r.u32()? as usize; strings.push(crate::text(r.take(l)?)); }
        let ng = r.u32()? as usize; r.skip(ng * 4)?;
        let mut blocks = vec![]; for (t, s) in ty.into_iter().zip(sz) { blocks.push((t, r.take(s)?.to_vec())); }
        let d = Doc { strings, blocks, bsver }; if bsver == 83 { crate::old::renew(d) } else { Some(d) }
    }
    fn s(&mut self, t: &str) -> i32 { if let Some(i) = self.strings.iter().position(|x| x == t) { return i as i32; } self.strings.push(t.into()); self.strings.len() as i32 - 1 }
    fn name(&self, b: usize) -> &str { self.blocks.get(b).and_then(|b| geti(&b.1, 0)).and_then(|i| self.strings.get(usize::try_from(i).ok()?)).map(|s| s.as_str()).unwrap_or("") }
    /// Shape blocks reachable from the root, in drawing order: the same order the reader uses.
    pub fn shapes(&self) -> Vec<usize> {
        let mut out = vec![]; let mut st = vec![0usize]; let mut seen = std::collections::HashSet::new();
        while let Some(i) = st.pop() { if !seen.insert(i) { continue; } let Some((t, b)) = self.blocks.get(i) else { continue };
            if t.contains("Node") { let ch = (|| { let n = count(b, 4)?; let o = 8 + n * 4 + 4 + 4 + 52 + 4; let k = count(b, o)?; (0..k).map(|j| geti(b, o + 4 + j * 4)).collect::<Option<Vec<i32>>>() })().unwrap_or_default(); st.extend(ch.into_iter().rev().filter_map(|c| usize::try_from(c).ok())); }
            else if t == "BSTriShape" || t == "BSDynamicTriShape" { out.push(i); } }
        out
    }
    pub fn write(&self) -> Vec<u8> {
        let mut o = b"Gamebryo File Format, Version 20.2.0.7\n".to_vec(); let w = |o: &mut Vec<u8>, v: u32| o.extend(v.to_le_bytes());
        w(&mut o, 0x1402_0007); o.push(1); w(&mut o, 12); w(&mut o, self.blocks.len() as u32); w(&mut o, 100); for _ in 0..3 { o.extend([1, 0]); }
        let mut tn: Vec<&str> = vec![]; let ti: Vec<u16> = self.blocks.iter().map(|b| tn.iter().position(|t| *t == b.0).unwrap_or_else(|| { tn.push(&b.0); tn.len() - 1 }) as u16).collect();
        o.extend((tn.len() as u16).to_le_bytes()); for t in &tn { w(&mut o, t.len() as u32); o.extend(t.bytes()); }
        for t in ti { o.extend(t.to_le_bytes()); } for b in &self.blocks { w(&mut o, b.1.len() as u32); }
        // back to Windows-1252 so names read from another mesh keep their bytes
        let enc = |s: &str| -> Vec<u8> { if s.is_ascii() { s.bytes().collect() } else { s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect() } };
        let st: Vec<Vec<u8>> = self.strings.iter().map(|s| enc(s)).collect();
        w(&mut o, st.len() as u32); w(&mut o, st.iter().map(|s| s.len()).max().unwrap_or(0) as u32); for s in &st { w(&mut o, s.len() as u32); o.extend(s); }
        w(&mut o, 0); for b in &self.blocks { o.extend(&b.1); } w(&mut o, 1); w(&mut o, 0); o
    }
}
/// Remove extra data and controllers from an object header that starts at `at`; returns the shortened block.
fn clean(b: &[u8], at: usize, name: i32) -> Option<Vec<u8>> {
    let n = count(b, at + 4)?; let mut v = b[..at].to_vec(); v.extend(name.to_le_bytes()); v.extend(0u32.to_le_bytes()); v.extend((-1i32).to_le_bytes()); v.extend(b.get(at + 8 + n.checked_mul(4)? + 4..)?); Some(v)
}
fn node(name: i32, xf: &[u8], kids: &[i32]) -> Vec<u8> {
    let mut v = vec![]; v.extend(name.to_le_bytes()); v.extend(0u32.to_le_bytes()); v.extend((-1i32).to_le_bytes()); v.extend(14u32.to_le_bytes()); v.extend(xf); v.extend((-1i32).to_le_bytes());
    v.extend((kids.len() as u32).to_le_bytes()); for k in kids { v.extend(k.to_le_bytes()); } v.extend(0u32.to_le_bytes()); v
}
fn identity() -> Vec<u8> { [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0].iter().flat_map(|f| f.to_le_bytes()).collect() }

pub const PHYSICS: &str = "HDT Skinned Mesh Physics Object";
fn rd(b: &[u8]) -> Xf { let x = raw_xf(b); if x.sound() { x } else { Xf::ID } }
fn raw_xf(b: &[u8]) -> Xf { let f = |i: usize| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()); Xf { t: Vec3::new(f(0), f(1), f(2)), r: Mat3::from_cols(Vec3::new(f(3), f(4), f(5)), Vec3::new(f(6), f(7), f(8)), Vec3::new(f(9), f(10), f(11))).transpose(), s: f(12) } }
fn wr(x: &Xf) -> Vec<u8> { let r = x.r.transpose(); [x.t.x, x.t.y, x.t.z, r.x_axis.x, r.x_axis.y, r.x_axis.z, r.y_axis.x, r.y_axis.y, r.y_axis.z, r.z_axis.x, r.z_axis.y, r.z_axis.z, x.s].iter().flat_map(|f| f.to_le_bytes()).collect() }
fn inverse(x: &Xf) -> Xf { let r = x.r.transpose(); let s = 1.0 / x.s; Xf { r, t: r * -x.t * s, s } }
const HEAD: &str = "NPC Head [Head]";
/// Where every exported face has its head bone.
const HEAD_AT: Vec3 = Vec3::new(-0.00025573611, -1.5475261, 120.34358);
impl Doc {
    fn kids(&self, i: usize) -> Vec<usize> { let Some((t, b)) = self.blocks.get(i) else { return vec![] }; if !t.contains("Node") { return vec![]; } (|| { let e = count(b, 4)?; let o = 8 + e * 4 + 4 + 4 + 52 + 4; let n = count(b, o)?; (0..n).map(|j| geti(b, o + 4 + j * 4)).collect::<Option<Vec<i32>>>() })().unwrap_or_default().into_iter().filter_map(|c| usize::try_from(c).ok()).collect() }
    fn local(&self, i: usize) -> Option<&[u8]> { let b = &self.blocks.get(i)?.1; let e = count(b, 4)?; b.get(8 + e * 4 + 8..8 + e * 4 + 60) }
    /// Every named node with its position relative to the root, as raw bytes. Exported faces list bones flat, so nested ones are worked out here.
    fn nodes(&self) -> Vec<(usize, Vec<u8>)> {
        let mut out = vec![]; let mut st: Vec<(usize, Option<Xf>, usize)> = self.kids(0).into_iter().rev().map(|k| (k, None, 0)).collect(); let mut seen = std::collections::HashSet::from([0]);
        while let Some((i, up, d)) = st.pop() { if d > 100 || !seen.insert(i) || !self.blocks.get(i).is_some_and(|b| b.0.contains("Node")) { continue; } let Some(l) = self.local(i) else { continue }; let w = match &up { Some(u) => u.mul(&rd(l)), None => rd(l) };
            out.push((i, if up.is_some() { wr(&w) } else { l.to_vec() })); for k in self.kids(i).into_iter().rev() { st.push((k, Some(w), d + 1)); } }
        out
    }
    /// The physics file named on the mesh root, if any.
    pub fn physics(&self) -> Option<String> { let b = &self.blocks.first()?.1; let n = count(b, 4)?; (0..n).find_map(|i| { let (t, e) = self.blocks.get(usize::try_from(geti(b, 8 + i * 4)?).ok()?)?; if t != "NiStringExtraData" { return None; } let s = |o| self.strings.get(usize::try_from(geti(e, o)?).ok()?); (s(0)? == PHYSICS).then(|| s(4).cloned())?.filter(|s| !s.is_empty()) }) }
    fn bone_names(&self, shape: usize) -> Vec<&str> { skin_bones(self, shape).unwrap_or_default().into_iter().map(|b| self.name(b)).collect() }
}
/// Bones that are not part of the character skeleton belong to the hair itself.
pub fn custom(n: &str) -> bool { !n.is_empty() && !n.starts_with("NPC") && n != "BSFaceGenNiNodeSkinned" && n != "Scene Root" }

/// Assemble a complete exported face from parts of other meshes.
pub fn assemble(file: &str, parts: &[Part]) -> Result<Vec<u8>, String> {
    let mut d = Doc { bsver: 100, ..Default::default() }; let root_name = d.s(file); d.blocks.push(("BSFadeNode".into(), vec![]));
    // Physics: the link sits on the root, and the simulation needs all of the hair's own bones, also those no vertex uses.
    // A new part's physics counts first; the original's is kept only while something that uses it is still worn.
    let mut physics: Option<String> = None; for fresh in [true, false] { for p in parts.iter().filter(|p| p.fresh == fresh) { if physics.is_none() && (fresh || p.src.bone_names(p.shape).iter().any(|b| custom(b))) { physics = p.src.physics(); } } }
    // bones first, once each, taken from the mesh that mentions them
    let mut bones: Vec<(String, i32)> = vec![]; let mut trees: HashMap<*const Doc, Vec<(usize, Vec<u8>)>> = HashMap::new();
    for p in parts { trees.entry(p.src as *const Doc).or_insert_with(|| p.src.nodes()); }
    let head_of = |p: &Part| trees[&(p.src as *const Doc)].iter().find(|n| p.src.name(n.0) == HEAD).map(|n| rd(&n.1));
    let at = parts.iter().filter(|p| !p.fresh).find_map(head_of).unwrap_or(Xf { t: HEAD_AT, ..Xf::ID });
    // the exported face's own bones win over those of new parts
    for fresh in [false, true] { for p in parts.iter().filter(|p| p.fresh == fresh) {
        let mut want = skin_bones(p.src, p.shape).ok_or_else(|| format!("{}: unusual skinning", p.name))?; let tree = &trees[&(p.src as *const Doc)];
        // Hair can be made for another head height. Its own bones hang from the head in game, so they keep their place relative to it.
        let shift = if fresh { head_of(p).map(|h| at.mul(&inverse(&h))) } else { None };
        if want.iter().any(|b| custom(p.src.name(*b))) { want.extend(tree.iter().map(|n| n.0).filter(|b| custom(p.src.name(*b)))); }
        for b in want { let n = p.src.name(b).to_string(); if bones.iter().any(|x| x.0 == n) { continue; } let mut xf = tree.iter().find(|x| x.0 == b).ok_or("damaged bone")?.1.clone();
            if n == HEAD && fresh { xf = wr(&at); } else if let (Some(m), true) = (&shift, custom(&n)) { xf = wr(&m.mul(&rd(&xf))); }
            let s = d.s(&n); d.blocks.push(("NiNode".into(), node(s, &xf, &[]))); bones.push((n, d.blocks.len() as i32 - 1)); }
    } }
    let face = d.blocks.len(); d.blocks.push(("NiNode".into(), vec![])); let mut kids = vec![];
    for p in parts { kids.push(copy(&mut d, p, &bones, face as i32).ok_or_else(|| format!("{}: this mesh cannot be copied", p.name))?); }
    let fs = d.s("BSFaceGenNiNodeSkinned"); d.blocks[face].1 = node(fs, &identity(), &kids);
    let mut rk: Vec<i32> = bones.iter().map(|b| b.1).collect(); rk.push(face as i32); d.blocks[0].1 = node(root_name, &identity(), &rk);
    if let Some(f) = &physics { let (a, b) = (d.s(PHYSICS), d.s(f)); let at = d.blocks.len() as i32; d.blocks.push(("NiStringExtraData".into(), [a.to_le_bytes(), b.to_le_bytes()].concat())); let r = &mut d.blocks[0].1; r.splice(4..8, [1i32.to_le_bytes(), at.to_le_bytes()].concat()); }
    Ok(d.write())
}
fn head(b: &[u8]) -> Option<usize> { Some(8 + count(b, 4)? * 4 + 4 + 4 + 52 + 4) } // end of NiAVObject
fn skin_bones(s: &Doc, shape: usize) -> Option<Vec<usize>> {
    let b = &s.blocks.get(shape)?.1; let sk = geti(b, head(b)? + 16)?; if sk < 0 { return Some(vec![]); }
    let k = &s.blocks.get(sk as usize)?.1; let n = count(k, 12)?; (0..n).map(|i| usize::try_from(geti(k, 16 + i * 4)?).ok().filter(|i| *i < s.blocks.len())).collect()
}
fn copy(d: &mut Doc, p: &Part, bones: &[(String, i32)], face: i32) -> Option<i32> {
    let s = p.src; let (ty, b) = s.blocks.get(p.shape)?; let nm = d.s(&p.name);
    let mut v = clean(b, 0, nm)?; let h = 8 + 4 + 4 + 52 + 4; put(&mut v, h - 4, -1)?; // no collision object
    let (sk, sh, al) = (geti(&v, h + 16)?, geti(&v, h + 20)?, geti(&v, h + 24)?);
    let me = d.blocks.len(); d.blocks.push((ty.clone(), vec![]));
    let mut patch_part = None;
    if sk >= 0 {
        let (kt, kb) = s.blocks.get(sk as usize)?; if kt != "NiSkinInstance" && kt != "BSDismemberSkinInstance" { return None; }
        let mut k = kb.clone(); let (dt, pt) = (geti(&k, 0)?, geti(&k, 4)?); put(&mut k, 8, face)?;
        let n = count(&k, 12)?; for i in 0..n { let bn = s.name(usize::try_from(geti(&k, 16 + i * 4)?).ok()?); let to = bones.iter().find(|x| x.0 == bn)?.1; put(&mut k, 16 + i * 4, to)?; }
        // exported faces mark every body section as visible
        if p.fresh && kt == "BSDismemberSkinInstance" { let a = 16 + n * 4; let c = count(&k, a)?; for i in 0..c { *k.get_mut(a + 4 + i * 4)? |= 1; } }
        let at = d.blocks.len(); put(&mut v, h + 16, at as i32)?; put(&mut k, 0, at as i32 + 1)?; put(&mut k, 4, if pt >= 0 { at as i32 + 2 } else { -1 })?;
        d.blocks.push((kt.clone(), k)); d.blocks.push(s.blocks.get(usize::try_from(dt).ok()?)?.clone());
        if pt >= 0 { d.blocks.push(s.blocks.get(pt as usize)?.clone()); patch_part = Some(at + 2); }
    }
    if sh >= 0 {
        let (t, b) = s.blocks.get(sh as usize)?; if t != "BSLightingShaderProperty" { return None; }
        let mut q = clean(b, 4, -1)?; // type, name, extra count, controller
        let ts = 4 + 12 + 8 + 16; let set = geti(&q, ts)?; let at = d.blocks.len(); put(&mut v, h + 20, at as i32)?;
        if let (Some(c), 5 | 6) = (p.tint, geti(&q, 0)?) { let o = ts + 4 + 16 + 4 + 4 + 4 + 4 + 12 + 4 + 8; for i in 0..3 { q.get_mut(o + i * 4..o + i * 4 + 4)?.copy_from_slice(&c[i].to_le_bytes()); } }
        let set = usize::try_from(set).ok().and_then(|i| s.blocks.get(i)).filter(|b| b.0 == "BSShaderTextureSet");
        put(&mut q, ts, if set.is_some() { at as i32 + 1 } else { -1 })?; d.blocks.push((t.clone(), q));
        if let Some((t, b)) = set { d.blocks.push((t.clone(), match &p.tex { Some(c) => retexture(b, c)?, None => b.clone() })); }
    }
    if al >= 0 { let (t, b) = s.blocks.get(al as usize)?; put(&mut v, h + 24, d.blocks.len() as i32)?; d.blocks.push((t.clone(), clean(b, 0, -1)?)); }
    // new vertex positions
    let desc = u64::from_le_bytes(v.get(h + 28..h + 36)?.try_into().ok()?); let mut nv = u16::from_le_bytes(v.get(h + 38..h + 40)?.try_into().ok()?) as usize;
    if nv == 0 { if let Some(i) = patch_part { let b = &d.blocks[i].1; nv = usize::try_from(geti(b, 4)? / geti(b, 8)?.max(1)).ok()?; } }
    if nv != p.pos.len() { return None; }
    let mut moved = false;
    if ty == "BSDynamicTriShape" { let o = v.len().checked_sub(nv * 16)?; if geti(&v, o.checked_sub(4)?)? as usize != nv * 16 { return None; } for (i, q) in p.pos.iter().enumerate() { for k in 0..3 { let a = o + i * 16 + k * 4; let n = q[k].to_le_bytes(); moved |= v[a..a + 4] != n; v[a..a + 4].copy_from_slice(&n); } } }
    else {
        let ds = geti(&v, h + 40)? as usize; let stride = (desc & 0xf) as usize * 4; if desc >> 44 & 1 == 0 { return None; }
        let mut w = |b: &mut [u8], st: usize| -> Option<()> { for (i, q) in p.pos.iter().enumerate() { for k in 0..3 { let a = i * st + k * 4; let n = q[k].to_le_bytes(); moved |= b.get(a..a + 4)? != n; b[a..a + 4].copy_from_slice(&n); } } Some(()) };
        if ds > 0 { w(v.get_mut(h + 44..)?, stride)?; }
        if let Some(i) = patch_part { let b = &mut d.blocks[i].1; let n = geti(b, 4)? as usize; let st = geti(b, 8)? as usize; if n >= nv * st && st >= 12 { w(b.get_mut(20..)?, st)?; } }
    }
    // some hair mods leave the size empty, which can make the game cull the hair
    if nv > 0 && (moved || p.fresh && { let f = |i: usize| Some(f32::from_le_bytes(v.get(h + i * 4..h + i * 4 + 4)?.try_into().ok()?)); let (c, r) = ([f(0)?, f(1)?, f(2)?], f(3)?); /* too small, too */ r <= 0.0 || p.pos.iter().any(|q| (0..3).map(|k| (q[k] - c[k]).powi(2)).sum::<f32>().sqrt() > r + 0.5) }) { let (mut a, mut z) = ([f32::MAX; 3], [f32::MIN; 3]); for q in p.pos { for k in 0..3 { a[k] = a[k].min(q[k]); z[k] = z[k].max(q[k]); } } let c = [0, 1, 2].map(|k| (a[k] + z[k]) / 2.0); let r = p.pos.iter().map(|q| (0..3).map(|k| (q[k] - c[k]).powi(2)).sum::<f32>()).fold(0.0, f32::max).sqrt(); for (k, x) in [c[0], c[1], c[2], r].iter().enumerate() { v.get_mut(h + k * 4..h + k * 4 + 4)?.copy_from_slice(&x.to_le_bytes()); } }
    d.blocks[me].1 = v; Some(me as i32)
}
fn retexture(b: &[u8], c: &[(usize, String)]) -> Option<Vec<u8>> {
    let mut r = Rd::new(b); let n = r.u32()? as usize; let mut t: Vec<Vec<u8>> = vec![]; for _ in 0..n.min(32) { let l = r.u32()? as usize; t.push(r.take(l)?.to_vec()); }
    for (i, s) in c { while t.len() <= *i { t.push(vec![]); } t[*i] = s.bytes().collect(); }
    let mut v = (t.len() as u32).to_le_bytes().to_vec(); for s in t { v.extend((s.len() as u32).to_le_bytes()); v.extend(s); } Some(v)
}
/// Do two exported faces contain the same shapes? Compares every block that a shape uses, ignoring only block numbers.
pub fn same(a: &Doc, b: &Doc) -> Result<(), String> {
    let (x, y) = (a.shapes(), b.shapes()); if x.len() != y.len() { return Err(format!("{} shapes became {}", x.len(), y.len())); }
    for (i, j) in x.iter().zip(&y) { let n = a.name(*i).to_string(); if n != b.name(*j) { return Err(format!("{n} became {}", b.name(*j))); }
        let f = |d: &Doc, i: usize| -> Option<Vec<Vec<u8>>> { let q = &d.blocks[i].1; let mut o = vec![]; let mut c = clean(q, 0, 0)?; let h = 72; let (sk, sh, al) = (geti(&c, h + 16)?, geti(&c, h + 20)?, geti(&c, h + 24)?); for k in [h - 4, h + 16, h + 20, h + 24] { put(&mut c, k, 0)?; } o.push(c);
            if sk >= 0 { let k = &d.blocks.get(sk as usize)?.1; o.push(d.blocks.get(geti(k, 0)? as usize)?.1.clone()); if geti(k, 4)? >= 0 { o.push(d.blocks.get(geti(k, 4)? as usize)?.1.clone()); } let n = geti(k, 12)? as usize; for j in 0..n { o.push(d.name(geti(k, 16 + j * 4)? as usize).bytes().collect()); } o.push(k.get(16 + n * 4..)?.to_vec()); }
            if sh >= 0 { let mut q = clean(&d.blocks.get(sh as usize)?.1, 4, 0)?; let t = geti(&q, 40)?; put(&mut q, 40, 0)?; o.push(q); if t >= 0 { o.push(d.blocks.get(t as usize)?.1.clone()); } }
            if al >= 0 { o.push(clean(&d.blocks.get(al as usize)?.1, 0, 0)?); } Some(o) };
        let (p, q) = (f(a, *i).ok_or("unreadable original")?, f(b, *j).ok_or("unreadable copy")?); if p.len() != q.len() { return Err(format!("{n}: {} pieces became {}", p.len(), q.len())); }
        for (k, (u, v)) in p.iter().zip(&q).enumerate() { if u != v { return Err(format!("{n}: piece {k} differs ({} / {} bytes)", u.len(), v.len())); } } }
    Ok(())
}
pub fn bones_of(d: &Doc) -> HashMap<String, Vec<u8>> { d.shapes().iter().flat_map(|s| skin_bones(d, *s).unwrap_or_default()).map(|b| { let q = &d.blocks[b].1; let e = geti(q, 4).unwrap_or(0) as usize; (d.name(b).to_string(), q.get(8 + e * 4 + 8..8 + e * 4 + 60).unwrap_or(&[]).to_vec()) }).collect() }
