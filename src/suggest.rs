//! Fitting looks for many people at once.
use crate::{dds, esp::*, face::*, nif, rooted, save::Store, scene::{self, Head}, setup::Game};
use rayon::prelude::*;
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex}};

/// What may change, and where new parts may come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish { pub hair: bool, pub beard: bool, pub brows: bool, /// a new face (shape and skin), for people whose own face was never exported by a mod
    pub face: bool, /// hair that moves
    pub physics: bool, /// only parts of these plugins; empty: all
    pub from: HashMap<u32, HashSet<u16>>, /// only these parts, when not empty (favorites)
    pub only: HashSet<Key>, /// the same seed gives the same looks
    pub seed: u64 }
impl Default for Wish { fn default() -> Self { Wish { hair: true, beard: true, brows: true, face: true, physics: false, from: HashMap::new(), only: HashSet::new(), seed: 1 } } }
impl Wish { /// may this part be used, going by the mods and favorites that were picked
    pub fn takes(&self, h: &HeadPart) -> bool { self.from.get(&h.kind).is_none_or(|m| m.is_empty() || m.contains(&h.key.plugin)) && (self.only.is_empty() || self.only.contains(&h.key)) }
    /// only some mods or favorites were picked for this kind: then something further off is better than nothing
    fn narrow(&self, kind: u32) -> bool { !self.only.is_empty() || self.from.get(&kind).is_some_and(|m| !m.is_empty()) } }
/// A new look for one person, ready to be waiting for Save.
#[derive(Clone, Debug)]
pub struct Idea { pub key: Key, pub look: Npc, /// nothing fitting was found (the reason in plain words), `look` is then what they wear now
    pub none: Option<String> }

// ---- what hair looks like, from its mesh ----
/// Coverage seen from the front, the side and above, in cells of a fixed grid around the head, plus a few plain numbers.
#[derive(Clone, Debug, Default)]
pub struct Form { pub front: Vec<f32>, pub side: Vec<f32>, pub top: Vec<f32>, /// how far down it hangs (the chin is at about -5, the shoulders at -11)
    pub low: f32, pub high: f32, /// where the last seventh of it ends: a thin pigtail does not count here
    pub bulk: f32, /// how much of the top of the head it covers; low on balding people and shaved sides
    pub crown: f32, /// the same for the sides above the ears
    pub sides: f32, /// share of strongly colored spots: flowers, ribbons
    pub trim: f32, /// widest extent to one side
    pub wide: f32, /// how much of the eyes is covered, 0 to 1
    pub eyes: f32, /// how bright and how colorful the texture is before the hair color goes on
    pub light: f32, pub vivid: f32, pub area: f32, pub tris: usize, pub physics: bool }
struct Box2 { x: (f32, f32), z: (f32, f32), y: (f32, f32), cell: f32, /// only what lies in front of this counts for the front view
    from: f32 }
fn frame(kind: u32) -> Box2 { match kind { 3 => Box2 { x: (-12.0, 12.0), z: (-22.0, 18.0), y: (-16.0, 12.0), cell: 2.0, from: 2.0 }, 4 => Box2 { x: (-7.0, 7.0), z: (-17.0, 3.0), y: (-4.0, 12.0), cell: 1.0, from: 0.0 }, _ => Box2 { x: (-6.0, 6.0), z: (2.0, 8.0), y: (2.0, 12.0), cell: 0.5, from: 0.0 } } }
/// The small copy of a texture that ends every file: enough to know where hair is see-through, and quick to read.
pub struct Small { w: usize, h: usize, px: Vec<u8> }
fn small(g: &Game, f: &str) -> Option<Small> {
    use std::io::{Read, Seek, SeekFrom}; let p = g.vfs.source(f)?; let loose = !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bsa"));
    let pick = |d: &dds::Dds| { let (mut w, mut h, mut at) = (d.w, d.h, 0usize); for _ in 1..d.mips { if w.max(h) <= 128 { break; } at += d.fmt.size(w, h); w = (w / 2).max(1); h = (h / 2).max(1); } (w, h, at, d.fmt.size(w, h)) };
    let go = |head: &[u8], body: &[u8]| { let d = dds::parse(head)?; let (w, h, at, n) = pick(&d); let i = dds::Dds { w, h, mips: 1, fmt: d.fmt, cube: false, data: body.get(at..at + n)? }.decode()?; Some(Small { w, h, px: i.px }) };
    if loose { let mut s = std::fs::File::open(&p).ok()?; let mut b = vec![0u8; 148]; let n = s.read(&mut b).ok()?; b.truncate(n); let (n, at, whole) = { let d = dds::parse(&b)?; let (_, _, at, n) = pick(&d); (n, at, b.len() - d.data.len()) }; let mut v = vec![0u8; n]; s.seek(SeekFrom::Start((whole + at) as u64)).ok()?; s.read_exact(&mut v).ok()?;
        let d = dds::parse(&b)?; let (w, h, _, _) = pick(&d); let i = dds::Dds { w, h, mips: 1, fmt: d.fmt, cube: false, data: &v }.decode()?; return Some(Small { w, h, px: i.px }); }
    let b = g.vfs.read(f)?; let d = dds::parse(&b)?; go(&b, d.data)
}
/// Adds up shapes into a `Form`. Every triangle is covered with sample points, each counting as much as its share of the area that is not see-through.
pub struct Gauge { kind: u32, f: Form, light: f64, vivid: f64, eye: [[f32; 24]; 2], rows: Vec<f32> }
impl Gauge {
    pub fn new(kind: u32) -> Gauge { let b = frame(kind); let n = |r: (f32, f32)| ((r.1 - r.0) / b.cell) as usize; Gauge { kind, f: Form { front: vec![0.0; n(b.x) * n(b.z)], side: vec![0.0; n(b.y) * n(b.z)], top: vec![0.0; n(b.x) * n(b.y)], ..Default::default() }, light: 0.0, vivid: 0.0, eye: [[0.0; 24]; 2], rows: vec![0.0; 120] } }
    pub fn add(&mut self, s: &nif::Shape, t: Option<&Small>) {
        let b = frame(self.kind); let n = |r: (f32, f32)| ((r.1 - r.0) / b.cell) as usize; let (nx, ny, nz) = (n(b.x), n(b.y), n(b.z)); let p: Vec<glam::Vec3> = s.pos.iter().map(|p| s.view.map(|m| m.apply((*p).into())).unwrap_or((*p).into())).collect(); let step = b.cell * b.cell * 0.08;
        for t3 in &s.tris { let [i, j, k] = t3.map(|v| v as usize); let (Some(&p0), Some(&p1), Some(&p2)) = (p.get(i), p.get(j), p.get(k)) else { continue }; let area = (p1 - p0).cross(p2 - p0).length() * 0.5; if !area.is_finite() || area <= 0.0 { continue; } self.f.tris += 1;
            let m = ((area / step).sqrt().ceil() as usize).clamp(1, 24); let w = area / (m * m) as f32; let uv = |i: usize| s.uv.get(i).copied().unwrap_or([0.0; 2]); let (u0, u1, u2) = (uv(i), uv(j), uv(k));
            for a in 0..m { for c in 0..2 * a + 1 { // m*m equal small triangles
                let (r, q) = ((a as f32 + if c % 2 == 0 { 0.667 } else { 0.333 }) / m as f32, (c / 2) as f32 + if c % 2 == 0 { 0.333 } else { 0.667 }); let e2 = q / m as f32; let e1 = r - e2; let e0 = 1.0 - r; let v = p0 * e0 + p1 * e1 + p2 * e2;
                let (mut o, mut col) = (1.0f32, None); if let Some(t) = t { let f = |k: usize| u0[k] * e0 + u1[k] * e1 + u2[k] * e2; let x = ((f(0).rem_euclid(1.0) * t.w as f32) as usize).min(t.w - 1); let y = ((f(1).rem_euclid(1.0) * t.h as f32) as usize).min(t.h - 1); let c = &t.px[(y * t.w + x) * 4..][..4]; if s.alpha.is_some_and(|a| a.0 & 0x201 != 0) { o = c[3] as f32 / 255.0; } col = Some([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]); }
                let w = w * o; if w <= 0.0 { continue; } self.f.area += w; if let Some(c) = col { let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); self.light += ((c[0] + c[1] + c[2]) / 3.0 * w) as f64; self.vivid += ((hi - lo) * w) as f64; if hi - lo > 0.38 { self.f.trim += w; } }
                let at = |x: f32, r: (f32, f32), n: usize| { let i = (x - r.0) / b.cell; (i >= 0.0 && i < n as f32).then_some(i as usize) }; let (x, y, z) = (at(v.x, b.x, nx), at(v.y, b.y, ny), at(v.z, b.z, nz));
                if let (Some(x), Some(z), true) = (x, z, v.y > b.from) { self.f.front[z * nx + x] += w; } if let (Some(y), Some(z)) = (y, z) { self.f.side[z * ny + y] += w; } if let (Some(x), Some(y), true) = (x, y, v.z > 5.0) { self.f.top[y * nx + x] += w; }
                if v.y > 7.0 && (1.4..4.4).contains(&v.x.abs()) && (1.8..3.8).contains(&v.z) { let i = ((v.x.abs() - 1.4) * 2.0) as usize + ((v.z - 1.8) * 2.0) as usize * 6; self.eye[(v.x > 0.0) as usize][i.min(23)] += w; } let r = (v.z + 80.0) as i32; if (0..120).contains(&r) { self.rows[r as usize] += w; } self.f.wide = self.f.wide.max(if o > 0.4 { v.x.abs() } else { 0.0 });
            } } }
    }
    pub fn done(mut self) -> Form {
        let c = frame(self.kind).cell; let k = 1.6 / (c * c); for v in self.f.front.iter_mut().chain(&mut self.f.top) { *v = 1.0 - (-*v * k).exp(); } for v in &mut self.f.side { *v = 1.0 - (-*v * k * 0.5).exp(); }
        let a = self.f.area.max(1e-6); self.f.eyes = self.eye.map(|e| e.iter().map(|w| 1.0 - (-w * 6.4).exp()).sum::<f32>() / 24.0).into_iter().fold(0.0, f32::max); self.f.light = (self.light / a as f64) as f32; self.f.vivid = (self.vivid / a as f64) as f32;
        let least = match self.kind { 3 => 4.0f32, 4 => 0.5, _ => 0.1 }; let edge = |v: &mut dyn Iterator<Item = (usize, &f32)>, share: f32| { let mut sum = 0.0; let need = (a * share).max(least); for (i, w) in v { sum += w; if sum >= need { return i as f32 - 80.0; } } 0.0 };
        self.f.low = edge(&mut self.rows.iter().enumerate(), 0.03); self.f.bulk = edge(&mut self.rows.iter().enumerate(), 0.14); self.f.high = edge(&mut self.rows.iter().enumerate().rev(), 0.03) + 1.0; self.f.trim /= a;
        if self.kind == 3 { let (mut t, mut n) = (0.0, 0); for y in 7..12 { for x in 4..8 { t += self.f.top[y * 12 + x]; n += 1; } } self.f.crown = t / n as f32; let (mut t, mut n) = (0.0, 0); for z in 13..15 { for y in 6..9 { t += self.f.side[z * 14 + y]; n += 1; } } self.f.sides = t / n as f32; } self.f
    }
}
/// How different two forms look, 0 = the same.
pub fn apart(a: &Form, b: &Form) -> f32 {
    let d = |x: &[f32], y: &[f32]| { let (mut d, mut n) = (0.0, 0.0); for (p, q) in x.iter().zip(y) { d += (p - q).abs(); n += p.max(*q); } if n > 0.0 { d / n } else { 0.0 } }; (d(&a.front, &b.front) + d(&a.side, &b.side) + d(&a.top, &b.top)) / 3.0
}

/// How much of a beard or of the brows lies under the skin, 0 to 1. Faces sculpted by hand are not where the parts expect them.
fn buried(g: &Game, h: &Head, slot: u32) -> f32 {
    let at = |s: &nif::Shape, p: [f32; 3]| -> glam::Vec3 { s.view.map(|m| m.apply(p.into())).unwrap_or(p.into()) }; let skin: Vec<(glam::Vec3, glam::Vec3)> = h.pieces.iter().filter(|p| p.slot == 1).flat_map(|p| { let v: Vec<glam::Vec3> = p.shape.pos.iter().map(|v| at(&p.shape, *v)).collect(); let mut n = vec![glam::Vec3::ZERO; v.len()]; for t in &p.shape.tris { let [i, j, k] = t.map(|x| x as usize); if i.max(j).max(k) < v.len() { let c = (v[j] - v[i]).cross(v[k] - v[i]); n[i] += c; n[j] += c; n[k] += c; } } v.into_iter().zip(n.into_iter().map(|n| n.normalize_or_zero())) }).filter(|v| v.0.y > 0.0).collect(); if skin.is_empty() { return 0.0; }
    let (mut under, mut all) = (0.0, 0.0); for p in h.pieces.iter().filter(|p| p.slot == slot && p.shape.mat.is_some()) { let s = &p.shape; let t = small(g, &p.tex[0]); let step = (s.tris.len() / 250).max(1);
        for q in s.tris.iter().step_by(step) { let [i, j, k] = q.map(|v| v as usize); let n = s.pos.len(); if i >= n || j >= n || k >= n { continue; } let (a, b, c) = (at(s, s.pos[i]), at(s, s.pos[j]), at(s, s.pos[k])); let mid = (a + b + c) / 3.0; if mid.y < 2.0 { continue; }
            let mut w = (b - a).cross(c - a).length(); if let (Some(t), Some(u), Some(v), Some(x)) = (&t, s.uv.get(i), s.uv.get(j), s.uv.get(k)) { let m = [0, 1].map(|d| ((u[d] + v[d] + x[d]) / 3.0).rem_euclid(1.0)); w *= t.px[(((m[1] * t.h as f32) as usize).min(t.h - 1) * t.w + ((m[0] * t.w as f32) as usize).min(t.w - 1)) * 4 + 3] as f32 / 255.0; }
            let Some(near) = skin.iter().min_by(|x, y| x.0.distance_squared(mid).total_cmp(&y.0.distance_squared(mid))) else { continue }; all += w; if (mid - near.0).dot(near.1) < -0.02 { under += w; } } }
    if all > 0.0 { under / all } else { 0.0 }
}

// ---- who someone is ----
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Age { Young, Adult, Middle, Old }
/// Age and trade, read from names the game's own records use: race, voice, skin and hair color.
pub fn age_from(race: &str, voice: &str, skin: &str, gray: bool) -> Age {
    let l = |s: &str| s.to_ascii_lowercase(); let (race, voice, skin) = (l(race), l(voice), l(skin)); if race.contains("elder") || voice.contains("old") || skin.ends_with("old") || skin.contains("headmaleold") || skin.contains("headfemaleold") { return Age::Old; }
    if skin.contains("age50") { return if gray { Age::Old } else { Age::Middle }; } if skin.contains("age40") || gray { return Age::Middle; } if voice.contains("young") { Age::Young } else { Age::Adult }
}
fn grayish(c: Option<[f32; 3]>) -> bool { c.is_some_and(|c| { let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2])); hi > 0.36 && c[2] >= c[0] && hi - lo < 0.3 }) }
/// (voice, class) names of a person.
fn trade(db: &Db, l: Loc) -> (String, String) { let d = db.data(l); let f = |t: &Tag| subs(&d).iter().find(|s| &s.0 == t).map(|s| db.edid(db.resolve(l.plugin, u32le(s.1)))).unwrap_or_default(); (f(b"VTCK"), f(b"CNAM")) }

// ---- choosing ----
/// The same numbers for the same seed, whoever else is asked about.
fn dice(seed: u64, who: Key, what: u64) -> f32 { (mix(seed ^ mix(((who.plugin as u64) << 32 | who.id as u64) ^ mix(what))) >> 40) as f32 / (1u64 << 24) as f32 }
fn mix(mut x: u64) -> u64 { x = x.wrapping_add(0x9e37_79b9_7f4a_7c15); x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9); x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb); x ^ (x >> 31) }
/// Give everyone one thing so that the sum of the costs is lowest (Hungarian method). `cost[i][j]`; there must be at least as many things as people.
fn assign(cost: &[Vec<f32>]) -> Vec<usize> {
    let n = cost.len(); if n == 0 { return vec![]; } let m = cost[0].len(); let (mut u, mut v, mut p, mut way) = (vec![0f64; n + 1], vec![0f64; m + 1], vec![0usize; m + 1], vec![0usize; m + 1]);
    for i in 1..=n { p[0] = i; let mut j0 = 0; let mut min = vec![f64::MAX; m + 1]; let mut used = vec![false; m + 1];
        loop { used[j0] = true; let i0 = p[j0]; let (mut d, mut j1) = (f64::MAX, 0); for j in 1..=m { if used[j] { continue; } let c = cost[i0 - 1][j - 1] as f64 - u[i0] - v[j]; if c < min[j] { min[j] = c; way[j] = j0; } if min[j] < d { d = min[j]; j1 = j; } }
            for j in 0..=m { if used[j] { u[p[j]] += d; v[j] -= d; } else { min[j] -= d; } } j0 = j1; if p[j0] == 0 { break; } }
        loop { let j1 = way[j0]; p[j0] = p[j1]; j0 = j1; if j0 == 0 { break; } } }
    let mut out = vec![0; n]; for j in 1..=m { if p[j] > 0 { out[p[j] - 1] = j - 1; } } out
}
/// One thing a person could wear: its style (parts that look the same share one), and how badly it suits them (0 is best).
#[derive(Clone, Debug)]
pub struct Offer { pub part: Key, pub style: u64, pub cost: f32 }
/// Spread the offers over everyone: no style twice where that can be avoided. `twice` is what a second, third... person with the same style costs, `taken` the styles worn by others already.
/// `turn` walks on for one person without touching the others: their next choices come from offers that no one else in the group is shown.
pub fn spread(who: &[Key], offers: &[Vec<Offer>], turn: &[u32], taken: &HashMap<u64, usize>, twice: f32, seed: u64) -> Vec<Vec<Key>> {
    const NO: f32 = 1000.0; let mut styles: Vec<u64> = offers.iter().flatten().map(|o| o.style).collect(); styles.sort(); styles.dedup(); let at: HashMap<u64, usize> = styles.iter().enumerate().map(|(i, s)| (*s, i)).collect();
    let asked: Vec<usize> = (0..who.len()).filter(|i| !offers[*i].is_empty()).collect(); if asked.is_empty() { return vec![vec![]; who.len()]; }
    // the best part of every style for each person
    let best: Vec<HashMap<u64, &Offer>> = offers.iter().map(|v| { let mut m: HashMap<u64, &Offer> = HashMap::new(); for o in v { m.entry(o.style).and_modify(|b| if o.cost < b.cost { *b = o; }).or_insert(o); } m }).collect();
    let copies = asked.len().div_ceil(styles.len()).max(4).min(asked.len()); let m = styles.len() * copies; let cost: Vec<Vec<f32>> = asked.iter().map(|i| { let mut row = vec![NO; m.max(asked.len())]; for (s, o) in &best[*i] { let q = at[s]; for c in 0..copies { row[c * styles.len() + q] = o.cost + twice * (c + taken.get(s).copied().unwrap_or(0)) as f32; } } row }).collect();
    let got = assign(&cost); let mut first: Vec<Option<u64>> = vec![None; who.len()]; for (r, i) in asked.iter().enumerate() { let j = got[r]; if j < m && cost[r][j] < NO { first[*i] = Some(styles[j % styles.len()]); } }
    let shown: HashSet<u64> = first.iter().flatten().copied().collect(); let mut claim: HashMap<u64, (f32, usize)> = HashMap::new(); for (i, b) in best.iter().enumerate() { for s in b.keys() { let d = dice(seed, who[i], *s ^ 77); let e = claim.entry(*s).or_insert((d, i)); if d > e.0 || (d == e.0 && i < e.1) { *e = (d, i); } } }
    (0..who.len()).map(|i| { let mut v: Vec<&Offer> = best[i].values().copied().collect(); if v.is_empty() { return vec![]; }
        let class = |o: &Offer| if Some(o.style) == first[i] { 0 } else if shown.contains(&o.style) || taken.contains_key(&o.style) { 3 } else if claim[&o.style].1 == i { 1 } else { 2 };
        v.sort_by(|a, b| class(a).cmp(&class(b)).then(a.cost.total_cmp(&b.cost)).then(a.style.cmp(&b.style))); let n = v.len(); (0..n).map(|q| v[(q + turn[i] as usize) % n].part).collect() }).collect()
}
fn style(f: &Form) -> u64 { mix((f.tris as u64) << 32 | (f.area * 4.0).round() as u64) }

#[derive(Clone, Copy)]
struct Kind { female: bool, age: Age, gray: bool, soldier: bool }
struct Person { key: Key, /// the first of several records of one and the same person, else themselves
    like: Key, head: Head, look: Npc, is: Kind, /// gets a new face, and its shape can change too
    face: Option<bool>, worn: HashMap<u32, Form>, /// the parts it comes from
    keys: Vec<Key> }
/// Some people exist more than once in the game: before and after a quest, alive and as a corpse. They get one new look, not several.
pub fn same_person(a: &Npc, b: &Npc) -> bool { a.flags & b.flags & 32 != 0 && !a.name.is_empty() && a.name == b.name && a.race == b.race && a.female == b.female && crate::save::same_look(a, &Npc { tints: a.tints.clone(), ..b.clone() }) } // versions of someone can differ in a layer of dirt
/// How badly a part suits someone who wears `w` now. None: not at all.
/// `loose` lets through what is only further from their own look, at a price; what would look wrong stays out.
fn suits(kind: u32, f: &Form, w: &Form, p: Kind, loose: bool) -> Option<f32> {
    let mut far = 0.0; macro_rules! no { () => { if !loose { return None; } far += 0.25; } }
    let mut c = apart(f, w); let hue = (f.vivid - w.vivid).abs() * 2.0 + (f.light - w.light).abs(); let female = p.female; let detail = ((f.tris.max(1) as f32 / 1500.0).log2() / 5.0).clamp(0.0, 1.0);
    match kind {
        3 => {
            // length: by the bulk of it, and a little by its longest strands; men and guards are held closer to what they have
            let (longer, tail) = (w.bulk - f.bulk, w.low - f.low); let most = if p.soldier { if female { 3.0 } else { 1.5 } } else if !female { 3.0 } else if w.bulk <= -4.0 { 8.0 } else { 5.0 }; if longer > most || longer < if !female && w.wide < 7.0 { -8.5 } else { -5.0 } { no!(); } c += if female { 0.03 } else { 0.05 } * (longer.abs().min(5.0) - 1.0).max(0.0) + if female { 0.004 } else { 0.015 } * (tail.abs().min(8.0) - 2.0).max(0.0);
            let bare = (f.crown - w.crown).abs().max((f.sides - w.sides).abs()); if bare > 0.4 || f.sides - f.crown > 0.05 && w.crown - f.crown > 0.08 || w.sides - w.crown > 0.05 && f.crown - w.crown > 0.08 { no!(); } c += 0.5 * (bare - 0.08).max(0.0); if female && f.area < 600.0 && w.area > 800.0 || !female && w.area < 700.0 && w.wide < 6.6 && f.wide > 7.1 { no!(); }
            // nobody goes bald overnight: hair that is thin on top only for the old and for those who have it already
            let thin = |h: &Form| h.crown < 0.8 && h.sides - h.crown > 0.07; if thin(f) && !thin(w) && p.age < Age::Old { return None; }
            // the game's tight curls and rows have a much darker texture than its straight hair
            if w.light < 0.4 && w.tris < 3000 && w.area > 500.0 && (f.light > w.light + 0.08 || f.tris > 3000) { no!(); }
            let eyes = f.eyes - w.eyes.max(0.12); if eyes > if female { 0.45 } else if loose { 0.25 } else { 0.10 } { return None; } c += 0.5 * eyes.max(0.0); c += 0.03 * (f.wide - w.wide.max(8.5)).max(0.0) + 0.1 * ((f.high - w.high).abs() - 1.0).max(0.0);
            c += 1.5 * ((f.light - 0.47).abs() - 0.12).max(0.0) + 1.5 * (f.vivid - 0.16).max(0.0); if f.trim > 0.002 { c += 0.2; } if p.age == Age::Old { c += 0.03 * (f.wide - 8.0).max(0.0) + 0.3 * f.eyes; } let had = ((w.tris.max(1) as f32 / 1500.0).log2() / 5.0).clamp(0.0, 1.0); c += 0.35 * (had - detail - 0.1).max(0.0); if w.light > 0.2 { c += 0.8 * (hue - 0.15).max(0.0); } if p.gray { c += 3.0 * (f.vivid - w.vivid - 0.02).max(0.0); } c -= 0.10 * detail; if c > if !female && w.area < 700.0 && w.wide < 6.6 && w.crown > 0.7 { 0.6 } else { 0.4 } { no!(); } // few parts come close to a plain crop
        }
        4 => { let longer = w.low - f.low; let full = (f.area.max(1.0) / w.area.max(1.0)).ln().abs(); // a beard with another basic color stands out against the hair
            if longer.abs() > 2.5 || full > 1.1 || hue > 0.24 { no!(); } c += 0.4 * (hue - 0.08).max(0.0) + 0.05 * longer.abs() + 0.15 * full; if c > 0.55 { no!(); } }
        // no brows at all on a face nobody worked on: ordinary ones, neither thin nor bushy
        _ if w.area == 0.0 => c = 0.2 * (f.area - if female { 2.0 } else { 3.2 }).abs(),
        _ => { let full = (f.area.max(0.1) / w.area.max(0.1)).ln(); if female && f.area > (w.area * 1.15).max(2.6) { return None; } c += 0.3 * full.abs() + if female { 0.4 * full.max(0.0) } else { 0.0 }; if c > 0.8 { no!(); } }
    }
    Some(c + far)
}

// ---- faces ----
/// Someone made by hand whose face can be lent: the shape and the layers on the skin.
pub struct Donor { pub key: Key, race: String, female: bool, age: Age, sliders: Vec<f32>, presets: [u32; 4], tints: Vec<Tint>, odd: f32 }
/// Nobody ever worked on this face: no slider moved, no nose, eye or mouth type chosen, and at most a skin tone, dirt or one more layer.
pub fn untouched(n: &Npc, r: &Race) -> bool {
    let moved = n.sliders.iter().take(18).filter(|v| v.is_finite() && v.abs() < 1e6 && v.abs() > 1e-3).count(); let types = n.presets.is_some_and(|p| [0, 2, 3].iter().any(|i| p[*i] != 0 && p[*i] != u32::MAX)); let kind = |i: u16| r.sex[n.female as usize].tints.iter().find(|m| m.index == i).map(|m| m.kind).unwrap_or(99);
    moved <= 1 && !types && n.tints.iter().filter(|t| t.value > 0.01 && ![6, 14].contains(&kind(t.index))).count() <= 1
}
fn plain_race(e: &str) -> String { e.to_ascii_lowercase().replace("vampire", "") }
fn donors(g: &Game, st: &Store) -> Vec<Donor> {
    let db = &g.db; let me = db.plugin_index(&st.plugin); let races: HashMap<Key, Race> = db.all(b"RACE").into_iter().filter_map(|k| race(db, k).filter(|r| r.flags & 2 != 0 && r.flags & 4 == 0).map(|r| (k, r))).collect();
    // the first record is the one its author exported the face with; what replacers put on top is often sculpted and not in the sliders
    db.all(b"NPC_").par_iter().filter_map(|k| { let l = *db.recs.get(k)?.1.iter().find(|l| Some(l.plugin) != me)?; let mut n = npc_from(db, *k, l); if n.template_flags & 1 != 0 && n.template.is_some() { return None; } let r = races.get(&n.race)?; crate::save::tidy(&mut n); let p = n.presets?; if n.sliders.iter().take(18).filter(|v| v.abs() > 0.02).count() < 6 || [0, 2, 3].iter().any(|i| p[*i] == 0 || p[*i] > 60) { return None; }
        if r.edid.to_ascii_lowercase().contains("vampire") { return None; } let (voice, _) = trade(db, l); let age = age_from(&r.edid, &voice, &db.edid(n.face_tex), grayish(hair_tint_of(db, &n, r)));
        // features at the end of their range look like a caricature, and some of the ready-made noses, eyes and mouths are meant for elves, orcs and trolls of men
        let ends: f32 = n.sliders.iter().take(18).map(|v| (v.abs() - 0.5).max(0.0)).sum(); let odd = ends + if human(&r.edid) { [0, 2, 3].iter().filter(|i| (**i != 3 || !n.female) && harsh(n.female, **i, p[**i])).count() as f32 * 2.5 } else { 0.0 }; Some(Donor { key: *k, race: plain_race(&r.edid), female: n.female, age, sliders: n.sliders[..18].to_vec(), presets: p, tints: n.tints, odd }) }).collect()
}
fn human(race: &str) -> bool { let r = race.to_ascii_lowercase(); ["nord", "breton", "imperial", "redguard", "elder"].iter().any(|h| r.contains(h)) }
/// Ready-made features of the game's own heads that look out of place on people: 0 noses, 2 eyes, 3 mouths.
fn harsh(female: bool, what: usize, i: u32) -> bool { match (what, female) { (0, true) => [6, 8, 12].contains(&i) || (21..=30).contains(&i), (0, false) => [7, 8, 12, 19].contains(&i) || (21..=30).contains(&i), (2, true) => [2, 6, 7, 8, 10, 14, 17].contains(&i) || (21..=28).contains(&i), (2, false) => [6, 7, 8].contains(&i) || (21..=32).contains(&i), (3, true) => ![1, 5, 13, 17, 18, 23, 25, 27, 28, 29, 30, 31].contains(&i), (3, false) => [4, 7, 14, 16, 17, 18, 27].contains(&i), _ => false } }
/// Two shapes into one: mostly the first, softened, with nothing at the end of its range.
fn blend(a: &[f32], b: &[f32], part: f32, female: bool) -> Vec<f32> {
    // the furthest each may go down and up: a deep scowl, a heavy jaw or a turned-up nose suits nobody
    let (low, high): ([f32; 18], [f32; 18]) = if female { ([-0.5, -0.4, -0.5, -0.5, -0.4, -0.5, -0.5, -0.3, -0.5, -0.15, -0.4, -0.5, -0.4, -0.4, -0.5, -0.4, -0.4, -0.4], [0.35, 0.25, 0.3, 0.3, 0.35, 0.6, 0.4, 0.4, 0.4, 0.5, 0.3, 0.3, 0.4, 0.4, 0.3, 0.3, 0.3, 0.4]) } else { ([-0.7, -0.6, -0.6, -0.6, -0.5, -0.7, -0.7, -0.4, -0.6, -0.4, -0.6, -0.6, -0.5, -0.6, -0.6, -0.5, -0.5, -0.5], [0.6, 0.35, 0.6, 0.7, 0.6, 0.7, 0.6, 0.5, 0.6, 0.6, 0.5, 0.6, 0.5, 0.6, 0.7, 0.6, 0.5, 0.5]) };
    (0..18).map(|i| (a.get(i).copied().unwrap_or(0.0) * (1.0 - part) + b.get(i).copied().unwrap_or(0.0) * part).clamp(low[i], high[i])).collect()
}
/// (layer kind, how often it is there, weakest, strongest) by sex and age. Kinds as the game numbers them: 0 freckles (tattoos share it and are told apart by name), 1 lips, 2 cheeks, 3 eyeliner, 4 above the eyes, 5 below, 8 frown lines, 9 lower cheeks, 10 nose, 11 chin, 13 forehead, 14 dirt.
/// Never war paint (7), and not the neck (12): the body would not match.
fn layers(female: bool, age: Age, fair: bool) -> Vec<(u16, f32, f32, f32)> {
    let old = age >= Age::Middle; if female { vec![(1, 1.0, 0.22, 0.45), (2, 0.8, 0.14, 0.30), (3, if old { 0.4 } else { 0.8 }, 0.25, 0.55), (4, 0.6, 0.12, 0.30), (5, if old { 0.7 } else { 0.3 }, 0.10, 0.25), (8, if old { 0.8 } else { 0.0 }, 0.15, 0.35), (9, 0.4, 0.08, 0.20), (10, 0.5, 0.10, 0.25), (13, if old { 0.5 } else { 0.2 }, 0.08, 0.20), (0, if fair && !old { 0.45 } else { 0.08 }, 0.25, 0.50), (14, 0.06, 0.10, 0.25)] }
    else { vec![(1, 0.6, 0.10, 0.25), (2, 0.6, 0.12, 0.30), (4, 0.6, 0.12, 0.30), (5, if old { 0.8 } else { 0.5 }, 0.12, 0.30), (8, if old { 0.9 } else { 0.35 }, 0.15, 0.40), (9, 0.5, 0.10, 0.28), (10, 0.7, 0.14, 0.34), (11, 0.3, 0.08, 0.20), (13, if old { 0.7 } else { 0.35 }, 0.10, 0.25), (0, if fair && !old { 0.35 } else { 0.08 }, 0.25, 0.50), (14, 0.15, 0.12, 0.30)] }
}
/// The skin layers of a new face. The color comes from the lender where it is one that suits skin, the strength stays within what looks natural.
fn skin(n: &Npc, r: &Race, from: &Donor, age: Age, fair: bool, seed: u64) -> Vec<Tint> {
    let list = &r.sex[n.female as usize].tints; let kind = |i: u16| list.iter().find(|m| m.index == i).map(|m| m.kind).unwrap_or(99); let beast = ["khajiit", "argonian"].iter().any(|b| r.edid.to_ascii_lowercase().contains(b)); let pale = ["darkelf", "orc", "highelf"].iter().any(|b| r.edid.to_ascii_lowercase().contains(b));
    let mut out: Vec<Tint> = n.tints.iter().filter(|t| t.value > 0.0).cloned().collect();
    for (k, often, low, high) in layers(n.female, age, fair) {
        if out.iter().any(|t| kind(t.index) == k) { continue; } let ok = |m: &&TintMask| m.kind == k && !m.file.is_empty() && (k != 0 || { let f = m.file.to_ascii_lowercase(); f.contains("frec") || f.contains("frek") }); let lent = from.tints.iter().find(|t| t.value > 0.02 && list.iter().any(|m| m.index == t.index && ok(&m)));
        let d = |x: u64| dice(seed, n.key, 1000 + k as u64 * 8 + x); if beast && lent.is_none() || d(0) > (often + if lent.is_some() { 0.25 } else { -0.1 }).min(1.0) { continue; }
        let Some(m) = lent.and_then(|t| list.iter().find(|m| m.index == t.index)).or_else(|| { let v: Vec<&TintMask> = list.iter().filter(ok).collect(); (!v.is_empty()).then(|| v[(d(1) * v.len() as f32) as usize % v.len()]) }) else { continue };
        let usual = match k { 3 => [24, 18, 16], 0 | 14 => [72, 46, 30], 1 if n.female => [146, 58, 54], _ => [150, 72, 64] }; let c = lent.map(|t| [t.color[0], t.color[1], t.color[2]]).filter(|c| k == 3 || k != 1 && c[0] > c[2] && c[0] > 40 && c[0] < 200 || k == 1 && c[0] > 90 && c[0] < 190 && c[0] as f32 > c[2] as f32 * 1.2).unwrap_or(usual);
        let dark = 1.0 - 0.5 * (1.0 - (c[0] as f32 / 150.0).min(1.0)); let v = (low + (high - low) * d(2)) * if pale { 0.6 } else { 1.0 } * if k == 3 { 1.0 } else { dark }; out.push(Tint { index: m.index, color: [c[0], c[1], c[2], 0], value: (v * 100.0).round() / 100.0, preset: -1 });
    }
    let at = |i: u16| list.iter().position(|m| m.index == i).unwrap_or(999); out.sort_by_key(|t| at(t.index)); out
}

/// What is worked out once per session: the shape of every hair, who can lend a face.
pub struct Stock { parts: Vec<HeadPart>, donors: Vec<Donor>, forms: Mutex<HashMap<Key, Option<Arc<Form>>>> }
impl Stock {
    pub fn new(g: &Game, c: &Cache, st: &Store, parts: &[HeadPart], tick: &(dyn Fn(usize, usize) + Sync)) -> Stock { let _ = c; tick(0, 1); let donors = donors(g, st); tick(1, 1); Stock { donors, parts: parts.iter().filter(|p| [3, 4, 6].contains(&p.kind) && p.flags & 9 == 1).cloned().collect(), forms: Default::default() } }
    /// Looks for everyone in `who`, given what each has on now (saved or waiting; their own look when missing). `now` may name more people than `who`: what those wear counts as taken. `turn` is 0 at first and goes up with every "another one" for that person.
    /// Parts are measured when they are first needed, so the first call takes longest.
    pub fn ideas(&self, g: &Game, c: &Cache, st: &Store, who: &[Key], now: &HashMap<Key, Npc>, wish: &Wish, turn: &HashMap<Key, u32>, tick: &(dyn Fn(usize, usize) + Sync)) -> Vec<Idea> {
        let db = &g.db; let kinds: Vec<u32> = [(3, wish.hair), (4, wish.beard), (6, wish.brows)].into_iter().filter(|x| x.1).map(|x| x.0).collect();
        let done = AtomicUsize::new(0); let total = AtomicUsize::new(who.len() * 2); let step = || { tick(done.fetch_add(1, Ordering::Relaxed) + 1, total.load(Ordering::Relaxed)); };
        let mut folk: Vec<Result<Person, (Key, Option<Npc>, String)>> = who.par_iter().map(|k| { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.person(g, c, st, *k, now.get(k), wish))).unwrap_or(Err("This person could not be opened.".into())); step(); r.map_err(|e| (*k, now.get(k).cloned().or_else(|| scene::base_npc(db, st, *k)), e)) }).collect();
        let turned = |k: &Key| turn.get(k).copied().unwrap_or(0); let mut firsts: Vec<(Npc, u32)> = vec![]; for p in folk.iter_mut().flatten() { let t = turned(&p.key); match firsts.iter().find(|f| f.1 == t && same_person(&f.0, &p.look)) { Some(f) => p.like = f.0.key, None => { let mut n = p.look.clone(); n.key = p.key; firsts.push((n, t)); } } }
        // which parts anyone here could wear
        let mut lists: HashMap<(Key, Key), bool> = HashMap::new(); let people: Vec<&Person> = folk.iter().flatten().collect(); let mut can: Vec<Vec<usize>> = vec![];
        for p in &people { let sex = if p.look.female { 4 } else { 2 }; can.push(self.parts.iter().enumerate().filter(|(_, h)| kinds.contains(&h.kind) && h.flags & sex != 0 && wish.takes(h) && (p.worn.contains_key(&h.kind) || h.kind == 6 && p.face.is_some()) && *lists.entry((h.races, p.look.race)).or_insert_with(|| allowed(db, h, p.look.race))).map(|x| x.0).collect()); }
        let mut need: Vec<usize> = can.iter().flatten().copied().chain(self.parts.iter().enumerate().filter(|x| kinds.contains(&x.1.kind) && people.iter().any(|p| p.keys.contains(&x.1.key))).map(|x| x.0)).collect(); need.sort(); need.dedup(); { let f = self.forms.lock().unwrap(); need.retain(|i| !f.contains_key(&self.parts[*i].key)); } total.fetch_add(need.len(), Ordering::Relaxed);
        need.par_iter().for_each(|i| { self.form(g, &self.parts[*i]); step(); }); let forms: HashMap<Key, Arc<Form>> = self.forms.lock().unwrap().iter().filter_map(|(k, f)| Some((*k, f.clone()?))).collect();
        let keys: Vec<Key> = people.iter().map(|p| p.key).collect(); let turns: Vec<u32> = keys.iter().map(turned).collect(); let first: Vec<usize> = people.iter().enumerate().map(|(i, p)| keys.iter().position(|k| *k == p.like).unwrap_or(i)).collect(); let mut picks: Vec<HashMap<u32, Vec<Key>>> = vec![HashMap::new(); people.len()];
        for kind in &kinds {
            let mut taken: HashMap<u64, usize> = HashMap::new(); for (k, n) in now { if !who.contains(k) { for q in &n.parts { if let (Some(h), Some(f)) = (self.parts.iter().find(|h| h.key == *q && h.kind == *kind), forms.get(q)) { let _ = h; *taken.entry(style(f)).or_default() += 1; } } } }
            let worn: Vec<Vec<u64>> = people.iter().map(|p| p.keys.iter().filter_map(|k| forms.get(k)).map(|f| style(f)).collect()).collect(); let mut wears: HashMap<u64, usize> = HashMap::new(); for s in worn.iter().flatten() { *wears.entry(*s).or_default() += 1; }
            // moving hair is only here when it was asked for, so it goes first among equals
            let offers: Vec<Vec<Offer>> = people.par_iter().zip(&can).zip(&worn).map(|((p, can), mine)| { if p.like != p.key { return vec![]; } let none; let w = match p.worn.get(kind) { Some(w) => w, None if *kind == 6 && p.face.is_some() => { none = Form::default(); &none } None => return vec![] }; let mut v: Vec<Offer> = can.iter().map(|i| &self.parts[*i]).filter(|h| h.kind == *kind).filter_map(|h| { let f = forms.get(&h.key)?; if f.physics && !wish.physics { return None; } let s = style(f); if mine.contains(&s) || p.keys.contains(&h.key) { return None; }
                Some(Offer { part: h.key, style: s, cost: suits(*kind, f, w, p.is, wish.narrow(*kind))? - if f.physics { 0.12 } else { 0.0 } + 0.10 * dice(wish.seed, p.key, s) + if wears.contains_key(&s) { 0.05 } else { 0.0 } }) }).collect(); v.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.part.cmp(&b.part))); v }).collect();
            for (i, v) in spread(&keys, &offers, &turns, &taken, if *kind == 3 { 0.3 } else { 0.06 }, wish.seed).into_iter().enumerate() { picks[i].insert(*kind, v); } for i in 0..first.len() { if first[i] != i { let v = picks[first[i]][kind].clone(); picks[i].insert(*kind, v); } }
        }
        // a lender for everyone whose face nobody ever worked on
        let near = |p: &Person, d: &Donor| -> Option<f32> { if d.female != p.look.female || d.race != plain_race(&p.head.race.edid) || d.key == p.key { return None; } let years = (d.age as i32 - p.is.age as i32).abs() as f32; if years > 1.0 && (d.age == Age::Old || p.is.age == Age::Old) { return None; } Some(0.12 * d.odd + 0.15 * years + 0.5 * dice(wish.seed, p.key, mix((d.key.plugin as u64) << 32 | d.key.id as u64)) + if now.contains_key(&d.key) || who.contains(&d.key) { 1.0 } else { 0.0 }) };
        let lend: Vec<Vec<Offer>> = people.iter().map(|p| if p.face.is_none() || p.like != p.key { vec![] } else { let mut v: Vec<Offer> = self.donors.iter().enumerate().filter_map(|(i, d)| Some(Offer { part: Key { plugin: 0, id: i as u32 }, style: i as u64, cost: near(p, d)? })).collect(); v.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.style.cmp(&b.style))); v }).collect();
        let mut faces = spread(&keys, &lend, &turns, &HashMap::new(), 2.0, wish.seed); for i in 0..first.len() { if first[i] != i { faces[i] = faces[first[i]].clone(); } }
        let mut out: HashMap<Key, Idea> = people.par_iter().zip(&picks).zip(&faces).zip(&turns).map(|(((p, picks), faces), turn)| { let i = self.finish(g, c, p, picks, faces, *turn, &kinds, wish); step(); (p.key, i) }).collect();
        for f in &folk { if let Err((k, n, why)) = f { if let Some(n) = n { out.insert(*k, Idea { key: *k, look: n.clone(), none: Some(why.clone()) }); } } } who.iter().filter_map(|k| out.remove(k)).collect()
    }
    fn person(&self, g: &Game, c: &Cache, st: &Store, k: Key, now: Option<&Npc>, wish: &Wish) -> Result<Person, String> {
        let db = &g.db; let bad = || "This person has no face that can be changed.".to_string(); let mut head = scene::load(g, c, st, k, wish.face).ok_or_else(bad)?; crate::save::tidy(&mut head.npc); let r = &head.race; if r.flags & 4 != 0 { return Err("Children keep their look.".into()); } if r.flags & 2 == 0 || !head.pieces.iter().any(|p| p.part.as_ref().is_some_and(|q| q.kind == 1)) { return Err(bad()); }
        let look = now.cloned().unwrap_or_else(|| head.npc.clone()); let d = if crate::save::same_look(&look, &head.npc) { None } else { Some(scene::dress(g, c, &head, &look, None)) }; let h = d.as_ref().unwrap_or(&head);
        let keys: Vec<Key> = h.pieces.iter().filter_map(|p| p.part.as_ref()).chain(&parts(db, &look, r)).filter(|q| [3, 4, 6].contains(&q.kind)).map(|q| q.key).collect(); let mut worn = HashMap::new(); for kind in [3, 4, 6] { let mut m = Gauge::new(kind); let mut n = 0; for p in h.pieces.iter().filter(|p| p.slot == kind && p.shape.mat.is_some()) { m.add(&p.shape, small(g, &p.tex[0]).as_ref()); n += 1; } if n == 0 { continue; } let f = m.done(); if f.area > if kind == 3 { 60.0 } else { 0.5 } { worn.insert(kind, f); } }
        let (voice, class) = scene::base_loc(db, st, k).map(|l| trade(db, l)).unwrap_or_default(); let gray = grayish(scene::hair_now(db, h, 3)); let age = age_from(&r.edid, &voice, &db.edid(look.face_tex), gray); let low = (voice + " " + &class).to_ascii_lowercase(); let soldier = ["guard", "soldier", "commander"].iter().any(|w| low.contains(w));
        let own = |h: &Head| h.pieces.iter().filter_map(|p| p.part.as_ref()).find(|q| q.kind == 1).is_some_and(|q| g.official(&db.plugins[q.key.plugin as usize].name)); let sculpted = head.match_rms.is_some_and(|r| r > 0.1);
        let face = (wish.face && own(&head) && !sculpted && untouched(&head.npc, r) && untouched(&look, r)).then_some(head.morphable); Ok(Person { key: k, like: k, is: Kind { female: look.female, age, gray, soldier }, look, face, worn, keys, head })
    }
    /// Put the choices on, one kind at a time, and go on to the next choice when something does not load.
    fn finish(&self, g: &Game, c: &Cache, p: &Person, picks: &HashMap<u32, Vec<Key>>, faces: &[Key], turn: u32, kinds: &[u32], wish: &Wish) -> Idea {
        let mut n = p.look.clone(); let mut any = false; if let (Some(shape), Some(a)) = (p.face, faces.first()) { let (a, b) = (&self.donors[a.id as usize], &self.donors[faces[1.min(faces.len() - 1)].id as usize]); let seed = wish.seed ^ mix(turn as u64 + 5); any = true;
            if shape { let last = n.sliders.get(18).copied().unwrap_or(0.0); n.sliders = blend(&a.sliders, &b.sliders, 0.2 + 0.2 * dice(seed, p.like, 11), n.female); n.sliders.push(last); let mut t = a.presets;
                // most of the game's mouths for women hang at the corners; elves, orcs and beasts keep their own eyes, the other shapes were not made for them
                if n.female && harsh(true, 3, t[3]) { let good: Vec<u32> = (1..33).filter(|i| !harsh(true, 3, *i)).collect(); t[3] = good[(dice(seed, p.like, 12) * good.len() as f32) as usize % good.len()]; }
                if !human(&p.head.race.edid) { t[2] = p.look.presets.map_or(u32::MAX, |q| q[2]); for v in &mut n.sliders[..18] { *v *= 0.65; } } n.presets = Some(t); }
            let fair = hair_tint_of(&g.db, &n, &p.head.race).is_some_and(|c| c[0] > c[2] * 1.15 && c[0] > 0.36); n.tints = skin(&Npc { key: p.like, ..n.clone() }, &p.head.race, a, p.is.age, fair, seed); }
        for kind in kinds { let deep = if *kind != 3 && p.worn.contains_key(kind) && picks.get(kind).is_some_and(|v| !v.is_empty()) { buried(g, &scene::dress(g, c, &p.head, &p.look, None), *kind) } else { 1.0 }; for k in picks.get(kind).into_iter().flatten().take(10) { let mut m = n.clone(); scene::set_own(g, c, &p.head, &mut m, *kind, Some(*k)); if m.parts == n.parts { continue; } let h = scene::dress(g, c, &p.head, &m, None); if *kind != 3 && deep < 0.3 && buried(g, &h, *kind) > deep + 0.08 { continue; } if scene::missing(g, &p.head, &h).is_empty() && h.pieces.iter().any(|x| x.new && x.slot == *kind) { n = m; any = true; break; } } }
        // all that was asked for is hair that moves, and that is off
        let moves = || !wish.physics && wish.hair && { let f = self.forms.lock().unwrap(); let v: Vec<bool> = self.parts.iter().filter(|h| h.kind == 3 && wish.takes(h)).filter_map(|h| f.get(&h.key)?.as_ref().map(|f| f.physics)).collect(); !v.is_empty() && v.iter().all(|m| *m) };
        let none = (!any).then(|| if kinds.is_empty() { if wish.face { "This face was made by hand and stays." } else { "Nothing is picked to change." }.to_string() } else if !p.worn.contains_key(&3) && kinds == [3] { "Bald people stay bald.".to_string() } else if kinds == [4] && !p.worn.contains_key(&4) { "People without a beard stay without one.".into() } else if moves() { "Hair that moves is off.".into() } else if kinds == [3] && !wish.from.is_empty() && !self.parts.iter().any(|h| h.kind == 3 && wish.takes(h) && h.flags & if p.look.female { 4 } else { 2 } != 0) { format!("There is no hair for {} in what you picked.", if p.look.female { "women" } else { "men" }) } else if !wish.only.is_empty() { "None of your favorites fit this person.".into() } else if kinds.iter().any(|k| wish.narrow(*k)) { "Nothing in these mods fits this person.".into() } else { "Nothing similar enough was found.".into() }); Idea { key: p.key, look: n, none }
    }
    /// The form of a part with everything that belongs to it. None when something of it is missing or it cannot be saved.
    pub fn form(&self, g: &Game, p: &HeadPart) -> Option<Arc<Form>> { if let Some(f) = self.forms.lock().unwrap().get(&p.key) { return f.clone(); } let f = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| measure(g, p))).unwrap_or(None).map(Arc::new); self.forms.lock().unwrap().insert(p.key, f.clone()); f }
}
/// Does this hair move? None when it can't be read.
pub fn moves(g: &Game, p: &HeadPart) -> Option<bool> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| measure(g, p))).ok()?.map(|f| f.physics) }
fn measure(g: &Game, p: &HeadPart) -> Option<Form> {
    let db = &g.db; let mut all = vec![p.clone()]; let mut i = 0; while i < all.len() && all.len() < 24 { for e in all[i].extra.clone() { if let Some(h) = head_part(db, e) { if !all.iter().any(|a| a.key == h.key) { all.push(h); } } } i += 1; }
    let mut m = Gauge::new(p.kind); let mut physics = false; let mut tinted = 0usize; let mut plain = 0usize;
    for q in &all { if q.model.is_empty() || q.model == "meshes\\" { continue; } let raw = g.vfs.read(&q.model)?; let n = nif::parse(&raw)?; if n.bsver != 100 { return None; } let w = crate::nifw::PHYSICS.as_bytes(); physics |= raw.windows(w.len()).any(|x| x == w); let set = texset(db, q.texset);
        for s in &n.shapes { let Some(mat) = &s.mat else { continue }; let tex = |slot: usize| set.as_ref().map(|t| t[slot].clone()).filter(|t| !t.is_empty()).or_else(|| mat.tex.get(slot).filter(|t| !t.is_empty()).map(|t| rooted("textures", t))); let t = tex(0)?; if g.vfs.source(&t).is_none() || tex(1).is_some_and(|t| g.vfs.source(&t).is_none()) { return None; }
            if mat.kind == 6 { tinted += s.tris.len(); } else { plain += s.tris.len(); } m.add(s, small(g, &t).as_ref()); } }
    if tinted == 0 || plain > tinted { return None; } let mut f = m.done(); f.physics = physics; Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(id: u32) -> Key { Key { plugin: 1, id } }
    fn offers(v: &[(u64, f32)]) -> Vec<Offer> { v.iter().map(|x| Offer { part: key(x.0 as u32), style: x.0, cost: x.1 }).collect() }
    fn man() -> Kind { Kind { female: false, age: Age::Adult, gray: false, soldier: false } }
    /// Hair of an ordinary cut that ends at `bulk`.
    fn hair(bulk: f32) -> Form { Form { low: bulk - 2.0, high: 12.0, bulk, crown: 1.0, sides: 1.0, wide: 7.5, light: 0.46, vivid: 0.12, area: 2400.0, tris: 1700, ..Gauge::new(3).f } }
    #[test]
    fn one_person_in_several_records() {
        let a = Npc { name: "Cicero".into(), flags: 32, ..Default::default() }; let is = |b: &Npc| same_person(&a, b); assert!(is(&Npc { key: Key { plugin: 1, id: 2 }, ..a.clone() }));
        assert!(!is(&Npc { flags: 0, ..a.clone() })); assert!(!is(&Npc { name: "Nazir".into(), ..a.clone() })); assert!(!is(&Npc { female: true, ..a.clone() })); assert!(!is(&Npc { parts: vec![Key { plugin: 0, id: 7 }], ..a.clone() }));
    }
    #[test] fn cheapest_together() { assert_eq!(assign(&[vec![1.0, 2.0, 9.0], vec![1.0, 5.0, 9.0]]), vec![1, 0]); assert!(assign(&[]).is_empty()); }
    #[test] fn nobody_shares_while_enough_is_there() {
        let who: Vec<Key> = (0..6).map(key).collect(); let o: Vec<Vec<Offer>> = (0..6).map(|i| offers(&(1..9).map(|s| (s, 0.1 + 0.02 * ((s + i) % 3) as f32 + if s == 1 { 0.0 } else { 0.05 })).collect::<Vec<_>>())).collect();
        let v = spread(&who, &o, &[0; 6], &HashMap::new(), 0.3, 1); let first: HashSet<Key> = v.iter().map(|x| x[0]).collect(); assert_eq!(first.len(), 6);
        // what someone outside the group wears comes last
        let v = spread(&who, &o, &[0; 6], &HashMap::from([(1, 1)]), 0.3, 1); assert!(v.iter().all(|x| x[0] != key(1)));
    }
    #[test] fn another_one_changes_one_person() {
        let who: Vec<Key> = (0..4).map(key).collect(); let o: Vec<Vec<Offer>> = (0..4).map(|_| offers(&(1..13).map(|s| (s, 0.1 + s as f32 * 0.01)).collect::<Vec<_>>())).collect(); let a = spread(&who, &o, &[0; 4], &HashMap::new(), 0.3, 1); let mut seen = HashSet::from([a[2][0]]);
        for t in 1..8 { let b = spread(&who, &o, &[0, 0, t, 0], &HashMap::new(), 0.3, 1); for i in [0, 1, 3] { assert_eq!(a[i][0], b[i][0]); assert_ne!(b[2][0], a[i][0]); } assert!(seen.insert(b[2][0])); }
        assert_eq!(spread(&who, &o, &[0; 4], &HashMap::new(), 0.3, 1).iter().map(|x| x[0]).collect::<Vec<_>>(), a.iter().map(|x| x[0]).collect::<Vec<_>>());
    }
    #[test] fn nothing_to_offer() { assert_eq!(spread(&[key(1), key(2)], &[vec![], offers(&[(5, 0.1)])], &[0, 3], &HashMap::new(), 0.3, 1), vec![vec![], vec![key(5)]]); }
    #[test] fn hair_stays_in_character() {
        let ok = |f: &Form, w: &Form, p: Kind| suits(3, f, w, p, false).is_some(); let short = hair(-1.0); assert!(ok(&hair(-2.0), &short, man())); assert!(!ok(&hair(-6.0), &short, man())); // not from short to long
        let guard = Kind { soldier: true, ..man() }; assert!(ok(&hair(-3.0), &short, man()) && !ok(&hair(-3.0), &short, guard)); // a guard's grows even less
        let thin = Form { crown: 0.1, sides: 0.95, ..short.clone() }; assert!(!ok(&short, &thin, man()) && !ok(&thin, &short, man())); assert!(ok(&thin, &thin, man())); // balding stays balding, and nobody goes bald
        let fringe = Form { eyes: 0.3, ..short.clone() }; assert!(!ok(&fringe, &short, man())); assert!(ok(&fringe, &short, Kind { female: true, ..man() })); let odd = Form { vivid: 0.5, light: 0.8, ..short.clone() }; assert!(!ok(&odd, &short, man())); // textures with a color of their own
        let curls = Form { light: 0.26, vivid: 0.09, ..short.clone() }; assert!(!ok(&short, &curls, man()) && ok(&curls, &curls, man()));
        let brown = Form { vivid: 0.2, ..short.clone() }; let c = |p: Kind| suits(3, &brown, &short, p, false).unwrap(); assert!(c(Kind { gray: true, ..man() }) > c(man()));
    }
    #[test] fn beards_keep_their_length_and_color() {
        let b = |low: f32, area: f32, vivid: f32| Form { low, area, vivid, light: 0.35, tris: 700, ..Gauge::new(4).f }; let ok = |f: Form| suits(4, &f, &b(-6.0, 60.0, 0.14), man(), false).is_some();
        assert!(ok(b(-7.0, 70.0, 0.14))); assert!(!ok(b(-12.0, 90.0, 0.14))); assert!(!ok(b(-6.0, 10.0, 0.14))); assert!(!ok(b(-6.0, 60.0, 0.0)));
    }
    #[test] fn brows_of_women_stay_thin() { let b = |area: f32| Form { area, tris: 150, ..Gauge::new(6).f }; let she = Kind { female: true, ..man() }; assert!(suits(6, &b(2.2), &b(2.0), she, false).is_some()); assert!(suits(6, &b(4.0), &b(2.0), she, false).is_none()); assert!(suits(6, &b(4.0), &b(2.5), man(), false).is_some()); }
    #[test] fn ages() { assert_eq!(age_from("ElderRace", "", "", false), Age::Old); assert_eq!(age_from("NordRace", "FemaleOldKindly", "", false), Age::Old); assert_eq!(age_from("NordRace", "MaleYoungEager", "", false), Age::Young); assert_eq!(age_from("NordRace", "MaleEvenToned", "", false), Age::Adult); }
    #[test] fn only_faces_nobody_touched() {
        let r = Race { sex: [0, 1].map(|_| crate::face::RaceSex { tints: vec![TintMask { index: 3, kind: 6, ..Default::default() }, TintMask { index: 4, kind: 7, ..Default::default() }, TintMask { index: 5, kind: 1, ..Default::default() }], ..Default::default() }), ..Default::default() }; let t = |i: u16| Tint { index: i, value: 0.5, ..Default::default() };
        let mut n = Npc::default(); assert!(untouched(&n, &r)); n.tints = vec![t(3)]; assert!(untouched(&n, &r)); n.sliders = vec![0.0; 19]; n.presets = Some([0, u32::MAX, 0, u32::MAX]); assert!(untouched(&n, &r));
        let mut a = n.clone(); a.sliders[2] = 0.3; a.sliders[5] = -0.4; assert!(!untouched(&a, &r)); let mut a = n.clone(); a.presets = Some([4, u32::MAX, 0, 0]); assert!(!untouched(&a, &r)); n.tints = vec![t(3), t(4), t(5)]; assert!(!untouched(&n, &r));
    }
    #[test] fn borrowed_faces_stay_mild() {
        let v = blend(&[1.0; 18], &[-1.0; 18], 0.0, true); assert!(v.iter().all(|x| *x > 0.0 && *x <= 0.6)); assert!(blend(&[-1.0; 18], &[-1.0; 18], 0.3, false).iter().all(|x| *x >= -0.7)); assert_eq!(blend(&[0.2; 18], &[0.4; 18], 0.5, false)[0], 0.3); assert!((1..33).filter(|i| !harsh(true, 3, *i)).count() >= 10);
        for f in [false, true] { for a in [Age::Young, Age::Old] { for (k, often, low, high) in layers(f, a, true) { assert!(k != 7 && k != 12 && often <= 1.0 && low < high && high <= 0.6); } } }
    }
    #[test]
    fn picked_mods() { let part = |kind, plugin| HeadPart { kind, key: Key { plugin, id: 1 }, ..Default::default() }; let w = Wish { from: [(3, HashSet::from([5, 6]))].into_iter().collect(), ..Default::default() };
        assert!(w.takes(&part(3, 5)) && w.takes(&part(3, 6)) && !w.takes(&part(3, 7))); assert!(w.takes(&part(4, 7)) && w.takes(&part(6, 7))); assert!(w.narrow(3) && !w.narrow(4)); }
}
