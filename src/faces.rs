//! Every face a person could have: one for each mod that ships a face file for them, together with the plugin data that belongs to it.
use crate::{esp::*, face::*, nif, save::{tidy, Store}, setup::Game};
use std::{collections::{BTreeSet, HashMap}, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Source { /// a mod folder
    Folder(PathBuf), /// index into the archives
    Archive(usize), /// made here, from a preset
    Made(std::sync::Arc<crate::preset::Made>) }
/// One face a person can have.
#[derive(Clone, Debug)]
pub struct Version { /// the mod in words: its folder in MO2, or the archive's name; "Skyrim" for the game's own
    pub from: String, pub official: bool, pub source: Source, /// the record whose look belongs to this face file
    pub loc: Loc, /// that look, naming every piece of the face
    pub look: Npc, /// how much of the file and that record agree, 1 = every piece
    pub fit: f32, /// other mods that ship the same face
    pub also: Vec<String>, /// what the game shows without our mod
    pub top: bool }

/// Pieces a record asks for, by name.
pub fn asked(db: &Db, n: &Npc) -> Option<BTreeSet<String>> { let r = race(db, n.race)?; Some(parts(db, n, &r).iter().filter(|p| !p.model.is_empty() && p.model != "meshes\\").map(|p| p.edid.to_ascii_lowercase()).collect()) }
fn worn(n: &nif::Nif) -> BTreeSet<String> { n.shapes.iter().filter(|s| !s.hidden).map(|s| s.name.to_ascii_lowercase()).collect() }
impl Source {
    pub fn read(&self, g: &Game, f: &str) -> Option<Vec<u8>> { match self { Source::Folder(r) => crate::vortex::find(r, f, g.vfs.notes).and_then(|p| std::fs::read(p).ok()), Source::Archive(i) => g.vfs.archives.get(*i)?.read(f), Source::Made(m) => Some(if f.starts_with("textures") { m.skin.clone() } else { m.mesh.clone() }) } }
    /// Does a plugin come with this mod?
    fn holds(&self, g: &Game, plugin: &str) -> bool { match self { Source::Folder(r) => crate::vortex::find(r, plugin, g.vfs.notes).is_some(), Source::Archive(i) => g.vfs.archives.get(*i).and_then(|a| a.path.file_stem()).is_some_and(|s| { let s = s.to_string_lossy().to_ascii_lowercase(); plugin.to_ascii_lowercase().rsplit_once('.').is_some_and(|p| p.0 == s) }), Source::Made(_) => false } }
}
pub(crate) fn stem(v: &crate::vfs::Vfs, i: usize) -> String { let n = v.archives[i].path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); if n.to_ascii_lowercase().starts_with("skyrim - ") { "Skyrim".into() } else { n.strip_suffix(" - Textures").map(|s| s.to_string()).unwrap_or(n) } }
impl Version {
    /// The exported skin that goes with this face: from the same mod, else from whatever lies below it.
    pub fn skin(&self, g: &Game, st: &Store, f: &str) -> Option<Vec<u8>> { if matches!(self.source, Source::Made(_)) { return self.source.read(g, f); } if self.top { return st.beneath(&g.vfs, f).map(|x| x.0); } skin_of(g, st, &self.source, f) }
}
fn skin_of(g: &Game, st: &Store, s: &Source, f: &str) -> Option<Vec<u8>> {
    let n = g.vfs.archives.len(); if let (Some(o), Source::Folder(me)) = (&st.others, s) { return o.with(me, f).find_map(|r| Source::Folder(r).read(g, f)).or_else(|| g.vfs.archives.iter().rev().find_map(|a| a.read(f))); } let all = st.below.iter().map(|r| Source::Folder(r.clone())).chain((0..n).rev().map(Source::Archive));
    if let Source::Archive(i) = s { let me = stem(&g.vfs, *i); if let Some(b) = (0..n).rev().filter(|j| stem(&g.vfs, *j) == me).find_map(|j| g.vfs.archives[j].read(f)) { return Some(b); } }
    all.skip_while(|x| x != s).find_map(|s| s.read(g, f))
}
/// Two exported skins that nobody could tell apart: mods often ship the game's own face again, saved by another program.
fn alike(a: &[u8], b: &[u8]) -> bool { a == b || { let d = |x: &[u8]| crate::dds::parse(x)?.decode(); d(a).zip(d(b)).is_some_and(|(a, b)| a.w > 0 && a.h > 0 && b.w > 0 && b.h > 0 && (0..64 * 64).all(|q| { let p = |i: &crate::dds::Image| { let (x, y) = ((q % 64 * 2 + 1) * i.w / 128, (q / 64 * 2 + 1) * i.h / 128); let p = (y * i.w + x) * 4; [i.px[p], i.px[p + 1], i.px[p + 2]] }; let (a, b) = (p(&a), p(&b)); (0..3).all(|k| a[k].abs_diff(b[k]) < 10) })) } }
/// The same shapes and colors. Only on the face itself do the finer textures count; patches that repair those of the eyes are not another face.
fn same_mesh(a: &nif::Nif, b: &nif::Nif) -> bool { a.shapes.len() == b.shapes.len() && a.shapes.iter().all(|x| b.shapes.iter().any(|y| x.name.eq_ignore_ascii_case(&y.name) && x.hidden == y.hidden && x.pos.len() == y.pos.len() && x.pos.iter().zip(&y.pos).all(|(p, q)| (0..3).all(|k| (p[k] - q[k]).abs() < 0.004)) && match (&x.mat, &y.mat) { (Some(m), Some(n)) => m.kind == n.kind && m.tint.unwrap_or_default().iter().zip(n.tint.unwrap_or_default()).all(|(a, b)| (a - b).abs() < 0.01) && (0..m.tex.len().max(n.tex.len())).filter(|i| *i == 0 || (m.kind == 4 && *i != 6)).all(|i| { let t = |m: &Vec<String>| m.get(i).map(|t| crate::rooted("textures", t)).unwrap_or_default(); t(&m.tex) == t(&n.tex) }), (None, None) => true, _ => false })) }
/// The record names every piece the file has, so that the face in game is the one in the picture: a part only the file has takes the place of the one only the record has.
fn complete(g: &Game, n: &mut Npc, has: &BTreeSet<String>) {
    let db = &g.db; let Some(r) = race(db, n.race) else { return }; let all = parts(db, n, &r); let extra: Vec<HeadPart> = has.iter().filter(|h| !all.iter().any(|p| p.edid.eq_ignore_ascii_case(h))).filter_map(|h| head_part(db, *g.parts_by_name.get(h)?)).collect();
    for q in extra.iter().filter(|q| q.kind != 1 && !extra.iter().any(|x| x.key != q.key && x.extra.contains(&q.key))) { if (2..=6).contains(&q.kind) && q.flags & 8 == 0 { n.parts.retain(|k| !head_part(db, *k).is_some_and(|p| p.kind == q.kind && p.flags & 8 == 0 && !has.contains(&p.edid.to_ascii_lowercase()))); } n.parts.push(q.key); }
}
/// All faces of one person, the one the game shows first. The same face shipped by several mods is listed once, and faces the game could not show are left out.
pub fn versions(g: &Game, st: &Store, k: Key) -> Vec<Version> {
    let db = &g.db; let (f, skin) = facegen_paths(db, k); let me = db.plugin_index(&st.plugin); let Some(r) = db.recs.get(&k).filter(|r| &r.0 == b"NPC_") else { return vec![] }; if !known(g, st, &f) { return vec![]; }
    let recs: Vec<(Loc, Npc, BTreeSet<String>)> = r.1.iter().rev().filter(|l| Some(l.plugin) != me).filter_map(|l| { let n = npc_from(db, k, *l); let a = asked(db, &n)?; Some((*l, n, a)) }).collect(); let Some(now) = recs.first().map(|r| r.1.female) else { return vec![] };
    let mut out: Vec<(Version, Vec<u8>, nif::Nif)> = vec![]; let mut first = true; let mut all: Vec<Source> = st.under(&f).iter().map(|r| Source::Folder(r.clone())).chain((0..g.vfs.archives.len()).rev().map(Source::Archive)).collect(); if st.alone() { all = the_one(g, st, &f); }
    for s in all {
        let Some(b) = s.read(g, &f) else { continue }; let top = std::mem::take(&mut first); let from = match &s { Source::Folder(r) => st.label(r), Source::Archive(i) => stem(&g.vfs, *i), Source::Made(_) => continue };
        if let Some(v) = out.iter_mut().find(|v| v.1 == b && alike(&v.0.skin(g, st, &skin).unwrap_or_default(), &skin_of(g, st, &s, &skin).unwrap_or_default())) { v.0.also.push(from); continue; }
        let Some(m) = nif::parse(&b).filter(|m| m.shapes.iter().any(|s| !s.hidden && !s.pos.is_empty())) else { continue }; /* one in the old format is copied as it is */ if !top && m.bsver != 83 && crate::nifw::Doc::parse(&b).is_none() { continue; } let has = worn(&m);
        let official = matches!(s, Source::Archive(_)) && (from == "Skyrim" || ["esm", "esl", "esp"].iter().any(|e| g.official(&format!("{from}.{e}"))));
        // the record that fits best; between equals the one that comes with the same mod, then the latest
        let fit = |a: &BTreeSet<String>| a.intersection(&has).count() as f32 / a.union(&has).count().max(1) as f32; let mut best: Option<(f32, bool, usize)> = None;
        for (i, (l, n, a)) in recs.iter().enumerate() { if n.female != now { continue; } let x = (fit(a), s.holds(g, &db.plugins[l.plugin as usize].name)); if best.is_none_or(|b| x.0 > b.0 + 1e-4 || (x.0 > b.0 - 1e-4 && x.1 && !b.1)) { best = Some((x.0, x.1, i)); } }
        // without a record that names its head the game would show a body without a face
        let Some((fit, _, i)) = best else { continue }; let mut look = recs[i].1.clone(); tidy(&mut look); let head = race(db, look.race).is_some_and(|r| parts(db, &look, &r).iter().any(|p| p.kind == 1 && has.contains(&p.edid.to_ascii_lowercase()))); if !top && !head { continue; }
        if let Some(v) = out.iter_mut().find(|v| same_mesh(&v.2, &m) && alike(&v.0.skin(g, st, &skin).unwrap_or_default(), &skin_of(g, st, &s, &skin).unwrap_or_default())) { v.0.also.push(from); continue; }
        if head { complete(g, &mut look, &has); }
        out.push((Version { from, official, source: s, loc: recs[i].0, look, fit, also: vec![], top }, b, m));
    }
    out.into_iter().map(|v| v.0).collect()
}
/// Nobody knows the mods: only the face that is in the game without ours.
fn the_one(g: &Game, st: &Store, f: &str) -> Vec<Source> { match st.loose_below(&g.vfs, f).and(g.vfs.folder()) { Some(d) => vec![Source::Folder(d)], None => (0..g.vfs.archives.len()).rev().find(|i| g.vfs.archives[*i].files.contains_key(f)).map(Source::Archive).into_iter().collect() } }
/// Can we tell where this face comes from? Not when it lies loose in the game's own folder.
fn known(g: &Game, st: &Store, f: &str) -> bool { st.own_folder && (st.alone() || g.vfs.loose(f).is_none() || st.in_mod(f) || crate::vortex::find(&st.dir, f, g.vfs.notes).is_some()) }
/// Which mods have a face file for each person, the first one wins; "Skyrim" stands for the game and its official content. Only looks at names, so it is quick.
pub fn counts(g: &Game, st: &Store) -> HashMap<Key, Vec<String>> {
    if !st.own_folder || st.alone() { return HashMap::new(); } let db = &g.db; let mut at: HashMap<String, Key> = HashMap::new(); for k in db.all(b"NPC_") { at.insert(facegen_paths(db, k).0, k); } let mut out: HashMap<Key, Vec<String>> = HashMap::new(); const DIR: &str = "meshes\\actors\\character\\facegendata\\facegeom";
    if let Some(o) = &st.others { for f in o.files().filter(|f| f.starts_with(DIR)) { if let Some(k) = at.get(f) { out.insert(*k, st.under(f).iter().map(|r| st.label(r)).collect()); } } }
    for r in st.below.iter().filter(|_| st.others.is_none()) { let Some(d) = crate::save::find_dir(r, DIR) else { continue }; for p in std::fs::read_dir(d).into_iter().flatten().flatten() { let p1 = p.file_name().to_string_lossy().to_ascii_lowercase(); for f in std::fs::read_dir(p.path()).into_iter().flatten().flatten() { if let Some(k) = at.get(&format!("{DIR}\\{p1}\\{}", f.file_name().to_string_lossy().to_ascii_lowercase())) { out.entry(*k).or_default().push(st.label(r)); } } } }
    for a in g.vfs.archives.iter().rev() { let n = a.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let n = if n.to_ascii_lowercase().starts_with("skyrim - ") || ["esm", "esl", "esp"].iter().any(|e| g.official(&format!("{n}.{e}"))) { "Skyrim".to_string() } else { n }; for f in a.files.keys().filter(|f| f.starts_with(DIR)) { if let Some(k) = at.get(f) { { let v = out.entry(*k).or_default(); if !v.contains(&n) { v.push(n.clone()); } } } } }
    out
}
