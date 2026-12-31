//! With Vortex: which other mods have faces, and whose would be in the game if ours were not there. Vortex only lists the mod that wins each file, so what lies below our own files has to be worked out, and what was there before we came is remembered.
use super::*;
use crate::{esp::{Db, Key}, face::{facegen_paths, Npc}, save::{self, By, Store}};
use std::{borrow::Cow, collections::HashSet, sync::{Arc, Mutex}};

/// What Vortex leaves in a mod's folder when it moves the file itself into the game.
const NOTE: &str = ".vortex_lnk";
/// A file that was in the game's folder before Vortex put another in its place.
const ASIDE: &str = ".vortex_backup";
/// Our list of who had each face before we did, beside the originals.
const FILE: &str = "mods below.txt";
const HEAD: &str = "# Which mod gives each of these faces when NPC Studio is not there: file | mod. NPC Studio needs this list to work with Vortex.";
const PARTS: [&str; 2] = ["meshes\\actors\\character\\facegendata", "textures\\actors\\character\\facegendata"];

/// Where a file really is. `notes`: its mod may only have a note that says so.
pub fn real(p: &Path, notes: bool) -> Option<PathBuf> { if p.is_file() { return Some(p.into()); } if !notes { return None; } let mut n = p.as_os_str().to_owned(); n.push(NOTE); follow(Path::new(&n)) }
fn follow(note: &Path) -> Option<PathBuf> { let b = std::fs::read(note).ok()?; let Json::Object(o) = parse(&String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)))? else { return None }; o.into_iter().find_map(|x| match x { (k, Json::Text(t)) if k == "target" => Some(PathBuf::from(t)), _ => None }).filter(|p| p.is_file()) }
/// A file of a mod, as `save::find`.
pub fn find(root: &Path, f: &str, notes: bool) -> Option<PathBuf> { save::find(root, f).or_else(|| if notes { follow(&save::find(root, &format!("{f}{NOTE}"))?) } else { None }) }

struct One { dir: PathBuf, folder: String, plain: String, number: Option<String>, /// what the player sees, and what is saved: another one for each mod
    label: String, /// place of its last plugin in the load order
    at: Option<(bool, usize)> }
impl One {
    fn new(dir: PathBuf) -> One { let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let (plain, number) = parts_of(&folder); One { number, label: plain.clone(), plain, folder, dir, at: None } }
    /// Is this the mod with that saved name? 0: no; higher is surer.
    fn fits(&self, saved: &str) -> u8 {
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b); if same(&self.label, saved) { return 3; } let long = self.number.as_ref().map(|n| format!("{} ({n})", self.plain)); if same(&self.folder, saved) || long.is_some_and(|l| same(&l, saved)) { return 2; }
        (same(&self.plain, saved) || ({ let (p, n) = parts_of(saved); same(&self.plain, &p) && n.is_some() && self.number == n })) as u8
    }
}
pub struct Below { mods: Vec<One>, /// every face file and skin -> the mods that have it (their place in `mods`) and where
    files: HashMap<String, Vec<(usize, PathBuf)>>, list: Arc<Deployed>, /// the folder of our mod; empty: ours is not in Vortex
    ours: String, /// who had a file before we did, as it was saved
    before: HashMap<String, String>, /// worked out already
    first: Mutex<HashMap<String, Option<usize>>> }

/// Find the mods with faces when Vortex is used. Nothing happens otherwise, or while its list can't be read.
pub fn fill(st: &mut Store, game: &Path, lists: &Path) {
    if st.by != By::Vortex || !st.own_folder { return; } let Some(list) = st.vortex.clone().or_else(|| Deployed::read(&game.join("Data")).map(Arc::new)) else { return }; use rayon::prelude::*;
    let ours = st.vortex.as_ref().and(st.dir.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let notes = list.method == Method::Move; let before = real(&st.own().join(FILE), notes).and_then(|p| std::fs::read(p).ok()).map(|b| read(&String::from_utf8_lossy(&b))).unwrap_or_default();
    let put: HashMap<String, usize> = crate::setup::lines(&lists.join("plugins.txt")).iter().filter_map(|l| l.strip_prefix('*')).enumerate().map(|(i, l)| (l.to_ascii_lowercase(), i)).collect();
    // one mod: its plugins, and its faces with the place of each
    type Files = Vec<(String, PathBuf)>; let open = |folder: &str| -> Option<(One, Files, Vec<String>)> { let mut m = One::new(list.staging.join(folder)); let mut v: Files = vec![]; for d in PARTS { if let Some(p) = save::find_dir(&m.dir, d) { let mut x = HashMap::new(); crate::vfs::walk(&p, d, &mut x); v.extend(x); } } if v.is_empty() { return None; }
        let short = |s: &str| s.strip_suffix(NOTE).map(|s| s.to_string()); if notes { for (f, p) in &mut v { if let Some(s) = short(f) { *f = s; *p = PathBuf::from(short(&p.to_string_lossy())?); } } }
        let plugins: Vec<String> = std::fs::read_dir(&m.dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_ascii_lowercase()).map(|n| if notes { short(&n).unwrap_or(n) } else { n }).filter(|n| crate::setup::is_plugin(n)).collect();
        if plugins.iter().any(|p| p.eq_ignore_ascii_case(&st.plugin)) { return None; } m.at = plugins.iter().filter_map(|p| Some((p.ends_with(".esp"), *put.get(p)?))).max(); Some((m, v, plugins)) };
    let mut mods: Vec<(One, Files)> = list.mods().par_iter().filter(|m| !m.eq_ignore_ascii_case(&ours)).filter_map(|m| open(m)).map(|x| (x.0, x.1)).collect();
    // a mod with nothing but faces that we all cover is not in the list any more, just like one that is switched off. It counts when it is remembered and Vortex has put every file of it into the game, from whichever mod
    let names: HashSet<&String> = before.values().filter(|n| !mods.iter().any(|m| m.0.fits(n) > 0)).collect(); if !names.is_empty() { let listed: HashSet<String> = list.mods().into_iter().collect(); let all: Vec<String> = std::fs::read_dir(&list.staging).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.eq_ignore_ascii_case(&ours) && !listed.contains(n)).collect();
        mods.extend(all.iter().filter(|n| { let m = One::new(PathBuf::from(n)); names.iter().any(|s| m.fits(s) > 0) }).filter_map(|n| open(n)).filter(|(m, v, plugins)| v.iter().map(|x| &x.0).chain(plugins).all(|f| list.files.contains_key(f)) && v.iter().any(|x| before.get(&x.0).is_some_and(|s| m.fits(s) > 0))).map(|x| (x.0, x.1))); }
    // the mod whose plugin loads last first; the rest the way Vortex goes without rules: by name, the last one wins
    mods.sort_by(|a, b| b.0.at.cmp(&a.0.at).then_with(|| b.0.folder.cmp(&a.0.folder)));
    let twin = |i: usize, f: &dyn Fn(&One) -> Option<String>| { let me = f(&mods[i].0); me.is_none() || mods.iter().enumerate().any(|(j, m)| j != i && f(&m.0) == me) }; let label: Vec<String> = (0..mods.len()).map(|i| { let m = &mods[i].0; let plain = |m: &One| Some(m.plain.to_lowercase()); if !twin(i, &plain) { return m.plain.clone(); } match &m.number { Some(n) if !twin(i, &|m| Some((m.plain.to_lowercase(), m.number.clone()?)).map(|x| format!("{} {}", x.0, x.1))) => format!("{} ({n})", m.plain), _ => m.folder.clone() } }).collect();
    let mut files: HashMap<String, Vec<(usize, PathBuf)>> = HashMap::new(); for (i, (m, v)) in mods.iter_mut().enumerate() { m.label = label[i].clone(); for (f, p) in std::mem::take(v) { let v = files.entry(f).or_default(); if v.last().is_none_or(|x| x.0 != i) { v.push((i, p)); } } } let mods: Vec<One> = mods.into_iter().map(|m| m.0).collect();
    st.below = mods.iter().map(|m| m.dir.clone()).collect(); st.others = Some(Arc::new(Below { mods, files, list, ours, before, first: Default::default() }));
}
impl Below {
    /// The mod with this saved name. When several fit: the one whose file has these contents, else the first that has the file at all.
    fn named(&self, saved: &str, f: &str, kept: impl Fn() -> Option<Vec<u8>>) -> Option<usize> {
        let best = self.mods.iter().map(|m| m.fits(saved)).max().filter(|b| *b > 0)?; let v: Vec<usize> = (0..self.mods.len()).filter(|i| self.mods[*i].fits(saved) == best).collect(); if v.len() == 1 { return Some(v[0]); }
        self.like(f, &kept()).filter(|i| v.contains(i)).or_else(|| self.files.get(f)?.iter().map(|x| x.0).find(|i| v.contains(i))).or(v.first().copied())
    }
    fn like(&self, f: &str, kept: &Option<Vec<u8>>) -> Option<usize> { let kept = kept.as_ref()?; let notes = self.list.method == Method::Move; self.files.get(f)?.iter().find(|x| real(&x.1, notes).is_some_and(|p| std::fs::metadata(&p).is_ok_and(|m| m.len() == kept.len() as u64) && std::fs::read(&p).is_ok_and(|b| b == *kept))).map(|x| x.0) }
    /// The mod that Vortex says has this file in the game, when it is not ours.
    fn winner(&self, f: &str) -> Option<usize> { let o = self.list.files.get(f).filter(|o| !o.source.eq_ignore_ascii_case(&self.ours))?; self.files.get(f)?.iter().map(|x| x.0).find(|i| self.mods[*i].folder.eq_ignore_ascii_case(&o.source)) }
    /// Where a skin for the face of this mod can come from: the mod itself, then the mods below it.
    pub fn with(&self, dir: &Path, skin: &str) -> impl Iterator<Item = PathBuf> + '_ {
        let me = self.mods.iter().position(|m| m.dir == dir); let face = |v: &str| self.files.get(v).map(|v| v.iter().map(|x| x.0).collect::<Vec<_>>()).unwrap_or_default(); let (mesh, mut v) = (mesh_of(skin), face(skin)); let top = self.first.lock().unwrap().get(&mesh).copied().flatten();
        // the winner of the face is above the others, whatever the order of the plugins says
        let at = |i: usize| (Some(i) != top, i); v.retain(|i| me.is_some_and(|m| at(*i) >= at(m))); v.sort_by_key(|i| at(*i)); v.into_iter().map(|i| self.mods[i].dir.clone())
    }
    pub fn path(&self, dir: &Path, f: &str) -> Option<&PathBuf> { self.files.get(f)?.iter().find(|x| self.mods[x.0].dir == dir).map(|x| &x.1) }
    /// Every face file and skin of these mods.
    pub fn files(&self) -> impl Iterator<Item = &String> { self.files.keys() }
}
fn read(s: &str) -> HashMap<String, String> { s.trim_start_matches('\u{feff}').lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('|')).map(|(f, m)| (crate::norm(f.trim()), m.trim().to_string())).filter(|x| !x.0.is_empty() && !x.1.is_empty()).collect() }
/// The face file that a skin belongs to; a face file itself stays as it is.
fn mesh_of(f: &str) -> String { match f.strip_prefix("textures\\").and_then(|r| r.strip_suffix(".dds")) { Some(r) => format!("meshes\\{}.nif", r.replacen("\\facetint\\", "\\facegeom\\", 1)), None => f.into() } }

impl Store {
    /// Vortex's list of whose file is in the game, when it was read.
    pub fn deployed(&self) -> Option<Arc<Deployed>> { self.vortex.clone().or_else(|| self.others.as_ref().map(|o| o.list.clone())) }
    /// May files of a mod be somewhere else, with a note in their place?
    pub fn notes(&self) -> bool { self.by == By::Vortex && self.vortex.as_ref().or(self.others.as_ref().map(|o| &o.list)).is_none_or(|l| l.method == Method::Move) }
    /// Saves go to a folder the user picked and nobody knows the mods: the only other face is the one in the game now.
    pub fn alone(&self) -> bool { self.by != By::Mo2 && self.own_folder && self.others.is_none() }
    /// The mods below ours that can have this file, the one that wins first. With Vortex only those that do have it.
    pub fn under(&self, f: &str) -> Cow<'_, [PathBuf]> {
        let Some(o) = &self.others else { return Cow::Borrowed(&self.below) }; let f = crate::norm(f); let Some(have) = o.files.get(&f) else { return Cow::Owned(vec![]) }; let known = o.first.lock().unwrap().get(&f).copied();
        let first = known.unwrap_or_else(|| { let kept = || if real(&self.look_file(&mesh_of(&f)), self.notes()).is_some() { None } else { real(&self.keep(&f), self.notes()).and_then(|p| std::fs::read(p).ok()) }; // with a face chosen here the original is that one
            let r = if have.len() == 1 { None } else { o.winner(&f).or_else(|| o.named(o.before.get(&f)?, &f, kept).filter(|i| have.iter().any(|x| x.0 == *i))).or_else(|| o.like(&f, &kept())) }; o.first.lock().unwrap().insert(f.clone(), r); r });
        Cow::Owned(first.into_iter().chain(have.iter().map(|x| x.0).filter(|i| Some(*i) != first)).map(|i| o.mods[i].dir.clone()).collect())
    }
    /// The face in the game now when the user puts our files there by hand, unless it is ours.
    pub(crate) fn loose_below(&self, vfs: &crate::vfs::Vfs, f: &str) -> Option<PathBuf> { let p = vfs.base(&crate::norm(f))?; let mine = self.dir.join(save::os(f)); let ours = mine.is_file() && (vfs.base(&crate::norm(&self.plugin)).is_some() || std::fs::read(&mine).ok() == std::fs::read(&p).ok()); (!ours).then_some(p) }
    /// What a mod is called, for the player and in our own lists.
    pub fn label(&self, dir: &Path) -> String { if let Some(m) = self.others.as_ref().and_then(|o| o.mods.iter().find(|m| m.dir == dir)) { return m.label.clone(); } if self.alone() { return "The game's Data folder".into(); } dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
    /// The mod a saved name stands for, as it is called now: with Vortex its folder has another name after an update.
    pub(crate) fn called(&self, saved: &str, f: &str) -> Option<String> { let o = self.others.as_ref()?; o.named(saved, f, || std::fs::read(real(&self.keep(f), self.notes())?).ok()).map(|i| o.mods[i].label.clone()) }
    /// Our list of who is below us, as it should be on disk for these people. What Vortex says now counts; a face we already cover keeps the mod that was remembered, even one that is switched off at the moment.
    pub(crate) fn below_list(&self, db: &Db, looks: &HashMap<Key, Npc>) -> Option<(PathBuf, String)> {
        let o = self.others.as_ref()?; let mut v: std::collections::BTreeMap<String, String> = o.before.iter().filter(|x| o.list.files.get(x.0).is_some_and(|p| p.source.eq_ignore_ascii_case(&o.ours))).map(|(a, b)| (a.clone(), b.clone())).collect();
        for f in looks.keys().flat_map(|k| { let (a, b) = facegen_paths(db, *k); [a, b] }) { let n = match o.winner(&f) { Some(i) => Some(o.mods[i].label.clone()), None => o.before.get(&f).cloned().or_else(|| self.under(&f).first().map(|d| self.label(d))) }; if let Some(n) = n { v.insert(f, n); } }
        let p = self.own().join(FILE); if v.is_empty() && real(&p, self.notes()).is_none() { return None; } let mut s = format!("{HEAD}\r\n"); for (f, m) in v { s += &format!("{f} | {m}\r\n"); } Some((p, s))
    }
    /// The game after the next deploy, whatever lies in its folder right now: our files, and in place of those that are not ours any more what comes back.
    pub(crate) fn lay_over(&self, vfs: &mut crate::vfs::Vfs) {
        use crate::vfs::Over; if self.by == By::Mo2 || !self.own_folder || self.dir.as_os_str().is_empty() { return; } let notes = self.notes(); vfs.notes = notes;
        for (f, p) in crate::vfs::scan(&self.dir) { let (f, p) = match f.strip_suffix(NOTE).filter(|_| notes) { Some(s) => (s.to_string(), PathBuf::from(p.to_string_lossy().trim_end_matches(NOTE))), None => (f, p) }; vfs.over.insert(f, Over { at: vec![p], only: false }); }
        if let Some(o) = self.others.as_ref().filter(|o| !o.ours.is_empty()) { for f in o.list.files.iter().filter(|x| x.1.source.eq_ignore_ascii_case(&o.ours) && crate::vfs::seen(x.0)).map(|x| x.0) {
            let e = vfs.over.entry(f.clone()).or_insert_with(|| { let q = self.dir.join(save::os(f)); let mut at = vec![q]; if let Some(p) = self.under(f).first().and_then(|d| o.path(d, f)) { at.push(p.clone()); } at.push(o.list.data.join(format!("{}{ASIDE}", save::os(f)))); Over { at, only: false } }); e.only = true; } }
        let me = self.dir.join(&self.plugin); vfs.over.entry(self.plugin.to_ascii_lowercase()).or_insert(Over { at: vec![me], only: true }).only = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn numbers() { for (a, b) in [("KS Hair-164775-1-1-1764871289", Some("164775")), ("High Poly Head 266 4.4.0 2026-12-04T04-21Z 8gJHTOXyw", Some("266")), ("NPC Studio Output", None), ("Bijin 2026-12-04T04-21Z abc", None), ("3DNPC-29194-4-5-4-1650000000", Some("29194"))] { assert_eq!(parts_of(a).1.as_deref(), b, "{a}"); } }
    #[test] fn saved_names() {
        let m = |f: &str, l: &str| One { label: l.into(), ..One::new(PathBuf::from(f)) }; let (a, b) = (m("KS Hair-111-1-0-1764871289", "KS Hair (111)"), m("KS Hair-222-1-0-1764871290", "KS Hair (222)")); assert_eq!([a.fits("KS Hair (111)"), b.fits("KS Hair (111)"), a.fits("KS Hair"), b.fits("KS Hair-222-9-9-1964871290"), a.fits("KS Hair-222-9-9-1964871290"), a.fits("Other")], [3, 0, 1, 1, 0, 0]);
        let c = m("KS Hair-111-2-0-1864871289", "KS Hair"); assert_eq!([c.fits("KS Hair (111)"), c.fits("KS Hair"), c.fits("KS Hair (222)")], [2, 3, 0]); assert_eq!(read("# x\r\na\\B.nif | KS Hair\r\nhalf").get("a\\b.nif").map(|s| s.as_str()), Some("KS Hair"));
        assert_eq!(mesh_of("textures\\actors\\character\\facegendata\\facetint\\a.esm\\1.dds"), "meshes\\actors\\character\\facegendata\\facegeom\\a.esm\\1.nif");
    }
}
