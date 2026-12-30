//! A head with the finer mesh of the High Poly Head mod that keeps its look. What the author sculpted is the difference between the face file and the plain head;
//! that difference is laid over the plain high poly head. Only for people whose head is the game's own mesh. The other mod's files are read, never changed.
use crate::{chosen::Pick, copy, esp::*, face::*, nif::Shape, preset::Worn, save::{tidy, Store}, scene::{self, Head, Kind, Piece}, setup::Game};

/// What the face is remembered under: where it was from, and this.
pub const EXT: &str = ".highpoly";
/// Where the face was from before it got the finer head, when it has one from here.
pub fn name_of(from: &str) -> Option<&str> { from.len().checked_sub(EXT.len()).filter(|i| from.is_char_boundary(*i) && from[*i..].eq_ignore_ascii_case(EXT)).map(|i| &from[..i]) }
/// Where a face is from, with or without the finer head.
pub fn plain(from: &str) -> &str { name_of(from).unwrap_or(from) }
const MARK: &str = "00klh_";
/// The parts of High Poly Head by the name of the part of the game they stand for. Other mods bring copies of some; the mod's own count first.
pub fn find(db: &Db) -> std::collections::HashMap<String, Key> {
    let mut v: Vec<(bool, String, Key)> = db.all(b"HDPT").into_iter().filter_map(|k| Some((!db.plugins[k.plugin as usize].name.to_ascii_lowercase().starts_with("high poly head."), db.edid(k).to_ascii_lowercase().strip_prefix(MARK)?.to_string(), k))).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.0)); if v.last().is_none_or(|x| x.0) { return Default::default(); } v.into_iter().map(|x| (x.1, x.2)).collect()
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { /// this head has no finer twin here
    No, Can, Fine }
fn face(h: &Head) -> Option<&Piece> { h.pieces.iter().find(|p| p.part.as_ref().is_some_and(|q| q.kind == 1)) }
/// The game's part with this mesh, and its finer twin. Heads that a mod brings under another name count when their mesh is the game's.
fn twin(g: &Game, c: &Cache, h: &Head, p: &Piece) -> Option<(HeadPart, HeadPart)> {
    let q = p.part.as_ref()?; let db = &g.db; if !matches!(q.kind, 1 | 4 | 5 | 6) || q.flags & 8 != 0 { return None; }
    let fits = |low: &HeadPart| c.nif(&g.vfs, &low.model).is_some_and(|n| n.shapes.len() == 1 && n.shapes[0].uv.len() == p.shape.uv.len() && { /* authors shift the texture a little in places; the points still have to be the same ones */ let off = |t: f32| n.shapes[0].uv.iter().zip(&p.shape.uv).filter(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) > t).count(); off(0.004) * 10 < p.shape.uv.len() && off(0.08) == 0 });
    let fine = |low: &HeadPart| g.high.get(&low.edid.to_ascii_lowercase()).and_then(|k| head_part(db, *k)).filter(|f| f.kind == low.kind && allowed(db, f, h.npc.race) && g.vfs.source(&f.model).is_some());
    let own = Some(q.clone()).into_iter(); let usual = h.race.sex[h.npc.female as usize].parts.iter().filter(|_| q.kind == 1).filter_map(|x| head_part(db, x.1)).filter(|x| x.kind == 1); own.chain(usual).find_map(|low| if fits(&low) { Some((fine(&low)?, low)) } else { None }).map(|(f, l)| (l, f))
}
pub fn state(g: &Game, c: &Cache, h: &Head) -> State { let Some(p) = face(h) else { return State::No }; if p.shape.pos.len() > 2000 || p.shape.name.to_ascii_lowercase().starts_with(MARK) { State::Fine } else if !g.high.is_empty() && twin(g, c, h, p).is_some() { State::Can } else { State::No } }

/// The same look with the finer head, and finer brows, beards and scars where the mod has them. The rest stays, lifted where the rounder skin would cover it.
pub fn convert(g: &Game, c: &Cache, o: &Head) -> Result<Head, String> {
    let db = &g.db; let (rm, ms) = morphs(db, &o.npc, &o.race); let mut h = o.clone(); let mut swap: Vec<(Key, Key)> = vec![]; let build = |q: &HeadPart| build_part(g, c, q, &rm, &ms, o.npc.weight).filter(|v| v.len() == 1).map(|mut v| v.remove(0));
    let eyes: Vec<[f32; 3]> = o.pieces.iter().filter(|p| p.part.as_ref().is_some_and(|q| q.kind == 2)).flat_map(|p| see(&p.shape, &p.shape.pos)).collect(); let mut plain: Vec<Option<Shape>> = vec![];
    for p in &mut h.pieces {
        plain.push(None); let Some((low, fine)) = twin(g, c, o, p) else { continue }; let (Some(a), Some(b)) = (build(&low), build(&fine)) else { continue }; if a.pos.len() != p.shape.pos.len() { continue; }
        let mut s = b.clone(); s.pos = lay(&p.shape, &a, &b, &eyes, 3); s.name = fine.edid.clone(); let (x, y) = (see(&b, &b.pos), see(&s, &s.pos)); let over = b.tris.iter().filter(|t| { let (u, v) = (normal(&x, **t), normal(&y, **t)); u.length() > 1e-5 && u.normalize().dot(v.normalize_or_zero()) < 0.0 }).count();
        if y.iter().flatten().any(|v| !v.is_finite()) || over * 100 > b.tris.len() { if low.kind == 1 { return Err("This face is shaped in a way that the high poly head can't follow.".into()); } continue; }
        // the files on the face stay the same, whatever the finer part's own record says
        p.over = if p.new { scene::part_textures(db, &o.npc, p.part.as_ref().unwrap()) } else { p.shape.mat.iter().flat_map(|m| m.tex.iter().take(8).cloned().enumerate()).collect() }; let was = p.part.replace(fine.clone()).unwrap().key; p.shape = s; p.new = true; *plain.last_mut().unwrap() = Some(b); swap.push((was, fine.key));
    }
    if !swap.iter().any(|x| head_part(db, x.1).is_some_and(|p| p.kind == 1)) { return Err("This head has a mesh of its own, so there is no high poly version of it.".into()); }
    lift(o, &mut h, &plain);
    let own: Vec<u32> = h.npc.parts.iter().filter_map(|k| head_part(db, *k)).map(|p| p.kind).collect(); for (a, b) in &swap { if let Some(x) = h.npc.parts.iter_mut().find(|x| *x == a) { *x = *b; } else if head_part(db, *b).is_some_and(|p| !own.contains(&p.kind)) { h.npc.parts.push(*b); } }
    let want = parts(db, &h.npc, &h.race); if swap.iter().any(|(a, b)| !want.iter().any(|p| p.key == *b) || want.iter().any(|p| p.key == *a)) { return Err("The plugin data of this person doesn't match the face, so it can't get a high poly head.".into()); } Ok(h)
}
/// Make the finer version of how someone looks now. `look`: how they look, when they were edited here.
pub fn wear(g: &Game, c: &Cache, st: &Store, k: Key, look: Option<Npc>) -> Result<Worn, String> {
    let o = scene::load(g, c, st, k, true).ok_or("The files of this face are missing or damaged.")?; let mut n = look.unwrap_or_else(|| o.npc.clone()); tidy(&mut n); let h = scene::dress(g, c, &o, &n, None); let lost = scene::missing(g, &o, &h); if !lost.is_empty() { return Err(format!("The files for {} are missing from your load order.", lost.join(", "))); }
    let h = convert(g, c, &h)?; copy::finish(g, c, st, &o, h, &n, k, k)
}
/// What came of one person when many got the finer head.
pub enum Made { /// the choice, and the look that goes with it
    Done(Box<Pick>, Box<Npc>), /// it is one already
    Fine, /// their head has no finer version
    No, Failed(String) }
/// The finer head for many people, several at a time. `who`: how they look when they were edited here, and the name of the mod their face is from. `next` is called after each one and says whether to go on. The finished files wait on the disk.
pub fn many(g: &Game, c: &Cache, st: &Store, who: Vec<(Key, Option<Npc>, String)>, next: &(dyn Fn() -> bool + Sync)) -> Vec<(Key, Made)> {
    use rayon::prelude::*; let go = std::sync::atomic::AtomicBool::new(true);
    who.into_par_iter().filter_map(|(k, look, from)| { if !go.load(std::sync::atomic::Ordering::Relaxed) { return None; }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let Some(o) = scene::load(g, c, st, k, false) else { return Made::Failed("The files of this face are missing or damaged.".into()) }; match state(g, c, &o) { State::Fine => return Made::Fine, State::No => return Made::No, State::Can => {} } drop(o);
            match wear(g, c, st, k, look) { Err(e) => Made::Failed(e), Ok(mut w) => { w.made.mesh.put_aside(); w.made.skin.put_aside(); let p = Pick::high(&from, w); match scene::load_as(g, c, st, k, Some(&p), false) { Some(o) => { let mut n = o.npc; tidy(&mut n); Made::Done(Box::new(p), Box::new(n)) } None => Made::Failed("This person could not be opened.".into()) } } } })).unwrap_or_else(|_| Made::Failed("This face could not be changed.".into()));
        if !next() { go.store(false, std::sync::atomic::Ordering::Relaxed); } Some((k, r)) }).collect()
}
impl Pick { /// A face from `from` with the finer head.
    pub fn high(from: &str, w: Worn) -> Pick { Pick::made(format!("{}{EXT}", plain(from)), w) } }

/// The sculpt of `old` (as worn, and as its record alone would make it) laid over the finer `new`.
fn lay(old: &Shape, plain: &Shape, new: &Shape, eyes: &[[f32; 3]], smooth: usize) -> Vec<[f32; 3]> {
    use rayon::prelude::*; const W: f32 = 8.0; let (a, b, n) = (see(plain, &plain.pos), see(old, &old.pos), see(new, &new.pos)); let five = |p: [f32; 3], u: [f32; 2]| [p[0], p[1], p[2], u[0] * W, u[1] * W];
    let low: Vec<P5> = a.iter().zip(&plain.uv).map(|(p, u)| five(*p, *u)).collect();
    let hit: Vec<[f32; 3]> = n.par_iter().zip(&new.uv).map(|(p, u)| { let q = five(*p, *u); let mut best = (f32::MAX, [0.0; 3], [0usize; 3]); for t in &plain.tris { let i = t.map(|i| i as usize); let w = close(q, low[i[0]], low[i[1]], low[i[2]]); let e = sub(q, [0, 1, 2, 3, 4].map(|k| (0..3).map(|j| w[j] * low[i[j]][k]).sum())); let e = dot(e, e); if e < best.0 { best = (e, w, i); } }
        let (_, w, i) = best; [0, 1, 2].map(|k| (0..3).map(|j| w[j] * (b[i[j]][k] - a[i[j]][k])).sum::<f32>()) }).collect();
    // round off the edges of the old triangles, along the new skin and not across open lips or lids
    let mut id = std::collections::HashMap::new(); let one: Vec<usize> = n.iter().enumerate().map(|(i, p)| *id.entry(p.map(|x| (x * 2000.0).round() as i32)).or_insert(i)).collect(); let mut near: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); n.len()]; for t in &new.tris { for k in 0..3 { let (x, y) = (one[t[k] as usize], one[t[(k + 1) % 3] as usize]); if x != y { near[x].insert(y); near[y].insert(x); } } }
    let fixed: std::collections::HashSet<usize> = rim(&n, &new.tris).into_iter().flatten().map(|i| one[i]).collect(); let mut d: Vec<[f32; 3]> = hit; for i in 0..n.len() { d[i] = d[one[i]]; }
    let calm: Vec<f32> = n.iter().enumerate().map(|(i, p)| { let at = [0, 1, 2].map(|k| p[k] + d[i][k]); let e = eyes.iter().map(|e| (0..3).map(|k| (at[k] - e[k]).powi(2)).sum::<f32>().sqrt()).fold(f32::MAX, f32::min); ((e - 0.25) / 0.75).clamp(0.0, 1.0) }).collect();
    for _ in 0..smooth { for f in [0.5f32, -0.52] { let was = d.clone(); for i in 0..n.len() { if one[i] != i || fixed.contains(&i) || near[i].is_empty() { continue; } for k in 0..3 { let m = near[i].iter().map(|j| was[*j][k]).sum::<f32>() / near[i].len() as f32; d[i][k] = was[i][k] + f * calm[i] * (m - was[i][k]); } } } } for i in 0..n.len() { d[i] = d[one[i]]; }
    new.pos.iter().zip(&d).map(|(p, d)| { let d = new.view.map_or(glam::Vec3::from(*d), |m| m.r.transpose() * glam::Vec3::from(*d) / m.s); [p[0] + d.x, p[1] + d.y, p[2] + d.z] }).collect()
}
/// The finer head is rounder. What lay on the old skin stays above the new one; a finer part keeps the room it has over its own plain head.
fn lift(o: &Head, h: &mut Head, plain: &[Option<Shape>]) {
    use rayon::prelude::*; let Some(i) = h.pieces.iter().position(|p| p.part.as_ref().is_some_and(|q| q.kind == 1)) else { return }; let (Some(low), Some(flat)) = (face(o), &plain[i]) else { return }; let (low, flat, new) = (Skin::new(&low.shape), Skin::new(flat), Skin::new(&h.pieces[i].shape));
    for (j, p) in h.pieces.iter_mut().enumerate() { if j == i || p.shape.mat.is_none() || p.kind == Kind::Face || p.slot == 2 || p.part.as_ref().is_some_and(|q| q.kind == 2 || q.kind == 0 && p.slot < 3) { continue; }
        let (a, start) = match &plain[j] { Some(s) => (&flat, s), None => (&low, &p.shape) }; let start: Vec<glam::Vec3> = see(start, &start.pos).into_iter().map(|v| v.into()).collect(); let first: Vec<glam::Vec3> = see(&p.shape, &p.shape.pos).into_iter().map(|v| v.into()).collect(); let mut now = first.clone();
        let spots: Vec<([usize; 3], [f32; 3])> = p.shape.tris.iter().flat_map(|t| { let i = t.map(|i| i as usize); [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.5, 0.5, 0.0], [0.0, 0.5, 0.5], [0.5, 0.0, 0.5], [0.34, 0.33, 0.33]].map(|w| (i, w)) }).collect();
        let mix = |v: &[glam::Vec3], s: &([usize; 3], [f32; 3])| v[s.0[0]] * s.1[0] + v[s.0[1]] * s.1[1] + v[s.0[2]] * s.1[2]; let was: Vec<f32> = spots.par_iter().map(|s| { let (d, u, _) = a.above(mix(&start, s)); if d < 0.6 && u > 0.0 { u } else { -1.0 } }).collect();
        let mut id = std::collections::HashMap::new(); let one: Vec<usize> = first.iter().enumerate().map(|(i, p)| *id.entry(p.to_array().map(|x| (x * 500.0).round() as i32)).or_insert(i)).collect();
        for _ in 0..3 { let need: Vec<(f32, glam::Vec3)> = spots.par_iter().zip(&was).map(|(s, w)| { if *w < 0.0 { return (0.0, glam::Vec3::ZERO); } let (_, u, n) = new.above(mix(&now, s)); ((w.min(0.15) - u).clamp(0.0, 0.4), n) }).collect();
            let mut by = vec![(0.0f32, glam::Vec3::ZERO); now.len()]; for (s, (d, n)) in spots.iter().zip(&need) { if *d > 0.0 { for k in 0..3 { if s.1[k] > 0.0 && *d > by[one[s.0[k]]].0 { by[one[s.0[k]]] = (*d, *n); } } } } for i in 0..now.len() { let (d, n) = by[one[i]]; now[i] += n * d; } }
        for (i, v) in p.shape.pos.iter_mut().enumerate() { let d = now[i] - first[i]; if d.length() > 0.0 { let d = p.shape.view.map_or(d, |m| m.r.transpose() * d / m.s); *v = (glam::Vec3::from(*v) + d).into(); } } }
}

/// How far above a skin a point is: along the skin's own direction at the nearest place.
struct Skin { p: Vec<glam::Vec3>, n: Vec<glam::Vec3>, tris: Vec<[u16; 3]>, mid: Vec<(glam::Vec3, f32)> }
impl Skin {
    fn new(s: &Shape) -> Skin { let p: Vec<glam::Vec3> = see(s, &s.pos).into_iter().map(|v| v.into()).collect(); let mut id = std::collections::HashMap::new(); let one: Vec<usize> = p.iter().enumerate().map(|(i, p)| *id.entry(p.to_array().map(|x| (x * 500.0).round() as i32)).or_insert(i)).collect(); let mut n = vec![glam::Vec3::ZERO; p.len()]; for t in &s.tris { let q = t.map(|i| p[i as usize]); let x = (q[1] - q[0]).cross(q[2] - q[0]); for i in t { n[one[*i as usize]] += x; } } let n = (0..p.len()).map(|i| n[one[i]].normalize_or_zero()).collect();
        let mid = s.tris.iter().map(|t| { let q = t.map(|i| p[i as usize]); let m = (q[0] + q[1] + q[2]) / 3.0; (m, q.iter().map(|x| x.distance(m)).fold(0.0, f32::max)) }).collect(); Skin { p, n, tris: s.tris.clone(), mid } }
    fn above(&self, v: glam::Vec3) -> (f32, f32, glam::Vec3) { let mut best = (1.5f32, glam::Vec3::ZERO, glam::Vec3::ZERO); let five = |v: glam::Vec3| [v.x, v.y, v.z, 0.0, 0.0]; for (t, (m, r)) in self.tris.iter().zip(&self.mid) { if v.distance(*m) - r > best.0 { continue; } let i = t.map(|i| i as usize); let w = close(five(v), five(self.p[i[0]]), five(self.p[i[1]]), five(self.p[i[2]])); let at = self.p[i[0]] * w[0] + self.p[i[1]] * w[1] + self.p[i[2]] * w[2]; let d = v.distance(at); if d < best.0 { best = (d, at, (self.n[i[0]] * w[0] + self.n[i[1]] * w[1] + self.n[i[2]] * w[2]).normalize_or_zero()); } } (best.0, (v - best.1).dot(best.2), best.2) }
}
/// Edges used by one triangle only, after joining points in the same place.
fn rim(pos: &[[f32; 3]], tris: &[[u16; 3]]) -> Vec<[usize; 2]> { let mut id = std::collections::HashMap::new(); let w: Vec<usize> = pos.iter().enumerate().map(|(i, p)| *id.entry(p.map(|x| (x * 500.0).round() as i32)).or_insert(i)).collect(); let mut e: std::collections::HashMap<(usize, usize), u32> = Default::default(); for t in tris { for k in 0..3 { let (a, b) = (w[t[k] as usize], w[t[(k + 1) % 3] as usize]); if a != b { *e.entry((a.min(b), a.max(b))).or_default() += 1; } } } e.into_iter().filter(|x| x.1 == 1).map(|x| [x.0.0, x.0.1]).collect() }
fn see(s: &Shape, v: &[[f32; 3]]) -> Vec<[f32; 3]> { v.iter().map(|p| s.view.map_or(*p, |m| m.apply((*p).into()).into())).collect() }
fn normal(p: &[[f32; 3]], t: [u16; 3]) -> glam::Vec3 { let q = t.map(|i| glam::Vec3::from(p[i as usize])); (q[1] - q[0]).cross(q[2] - q[0]) }
type P5 = [f32; 5];
fn dot(a: P5, b: P5) -> f32 { (0..5).map(|k| a[k] * b[k]).sum() }
fn sub(a: P5, b: P5) -> P5 { [0, 1, 2, 3, 4].map(|k| a[k] - b[k]) }
/// Closest point of a triangle, as weights of its corners. Any number of dimensions.
fn close(p: P5, a: P5, b: P5, c: P5) -> [f32; 3] {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a)); let (d1, d2) = (dot(ab, ap), dot(ac, ap)); if d1 <= 0.0 && d2 <= 0.0 { return [1.0, 0.0, 0.0]; }
    let bp = sub(p, b); let (d3, d4) = (dot(ab, bp), dot(ac, bp)); if d3 >= 0.0 && d4 <= d3 { return [0.0, 1.0, 0.0]; }
    let vc = d1 * d4 - d3 * d2; if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 { let v = d1 / (d1 - d3).max(1e-12); return [1.0 - v, v, 0.0]; }
    let cp = sub(p, c); let (d5, d6) = (dot(ab, cp), dot(ac, cp)); if d6 >= 0.0 && d5 <= d6 { return [0.0, 0.0, 1.0]; }
    let vb = d5 * d2 - d1 * d6; if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 { let w = d2 / (d2 - d6).max(1e-12); return [1.0 - w, 0.0, w]; }
    let va = d3 * d6 - d5 * d4; if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 { let w = (d4 - d3) / (d4 - d3 + d5 - d6).max(1e-12); return [0.0, 1.0 - w, w]; }
    let d = 1.0 / (va + vb + vc); let (v, w) = (vb * d, vc * d); [1.0 - v - w, v, w]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names() { assert_eq!((name_of("Bijin NPCs SE.highpoly"), name_of("Bijin NPCs SE"), plain("Vale.jslot.highpoly"), plain("X")), (Some("Bijin NPCs SE"), None, "Vale.jslot", "X")); assert_eq!(copy::made("Lydia.copied.highpoly"), Some("Lydia")); assert_eq!(copy::made("Bijin NPCs SE.highpoly"), Some("Bijin NPCs SE")); }
    fn sheet(n: usize, z: impl Fn(f32, f32) -> f32) -> Shape { let mut s = Shape::bare(); let p = |i: usize| i as f32 / n as f32; for y in 0..=n { for x in 0..=n { let (x, y) = (p(x), p(y)); s.pos.push([x * 4.0, y * 4.0, z(x, y)]); s.uv.push([x, y]); } } for y in 0..n { for x in 0..n { let a = (y * (n + 1) + x) as u16; let b = a + n as u16 + 1; s.tris.push([a, a + 1, b]); s.tris.push([a + 1, b + 1, b]); } } s }
    #[test] fn sculpt_moves_over() { let hill = |x: f32, y: f32| (x * 3.0).sin() * (y * 3.0).sin(); let (plain, old, new) = (sheet(8, |_, _| 0.0), sheet(8, hill), sheet(32, |_, _| 0.0)); for smooth in [0, 3] { let v = lay(&old, &plain, &new, &[], smooth); for (p, u) in v.iter().zip(&new.uv) { assert!((p[2] - hill(u[0], u[1])).abs() < 0.04 && (p[0] - u[0] * 4.0).abs() < 1e-3, "{p:?} {u:?}"); } } }
    #[test] fn nothing_sculpted_nothing_moved() { let s = sheet(8, |x, _| x); let new = sheet(32, |x, _| x); let v = lay(&s, &s, &new, &[], 3); assert!(v.iter().zip(&new.pos).all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5))); }
}
