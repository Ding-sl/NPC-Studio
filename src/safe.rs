//! Keeps the saved mod whole: one program at a time, a save that is cut off is put back at the next start, and a good copy of the plugin for when the real one gets damaged.
use super::*;
use crate::links;
use std::{collections::HashSet, fs::File, io::{Error, ErrorKind}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, Mutex}};

#[derive(Default)]
pub struct Safe { /// why nothing may be saved at all
    trouble: Mutex<Option<String>>, /// what was put right at the start
    notes: Mutex<Vec<String>>, /// our plugin as this program last read or wrote it
    seen: Mutex<Option<Vec<u8>>>, told: AtomicBool, /// saved in this session already; and: save even if nobody waits for it
    fresh: AtomicBool, asked: AtomicBool, /// switched-off mods the user goes on without
    without: Mutex<HashSet<String>> }
const UNDONE: &str = "unfinished"; const GOOD: &str = "last good"; const LIST: &str = "list.txt"; const END: &str = "end";
const HEAD: &str = "# NPC Studio is saving. If this folder is still here afterwards, the save was cut off, and NPC Studio puts everything back when it starts.";
/// Test only: after this many steps on disk the save stops dead, in the middle of a file (KILL), or the disk refuses everything (FAIL).
pub static KILL: AtomicUsize = AtomicUsize::new(usize::MAX); pub static FAIL: AtomicUsize = AtomicUsize::new(usize::MAX);
const CUT: &str = "cut off by the test";
fn down(n: &AtomicUsize) -> bool { n.load(Relaxed) != usize::MAX && n.try_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(1))) == Ok(0) }
/// Test only: something else that happens before the step with this number.
pub static MEANWHILE: Mutex<Option<(usize, fn())>> = Mutex::new(None);
fn dead() -> bool { let f = { let mut m = MEANWHILE.lock().unwrap(); match m.as_mut() { Some((0, f)) => { let f = *f; *m = None; Some(f) } Some((n, _)) => { *n -= 1; None } None => None } }; if let Some(f) = f { f(); } down(&KILL) }
/// The same for a step that writes nothing. True when the disk refuses it.
pub(crate) fn cut() -> bool { if dead() { std::panic::panic_any(CUT); } down(&FAIL) }
fn step(p: &Path, b: &[u8]) -> std::io::Result<()> { if dead() { let _ = std::fs::write(p, &b[..b.len() / 2]); std::panic::panic_any(CUT); } if down(&FAIL) { return Err(ErrorKind::StorageFull.into()); } Ok(()) }

/// What went wrong with a file, in words that say what to do.
pub fn why(p: &Path, e: &Error) -> String {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match (e.raw_os_error().filter(|_| cfg!(windows)), e.kind()) {
        (Some(32 | 33), _) => format!("{n} is in use by another program. Close Skyrim and any other tool that has it open, then save again"),
        (Some(39 | 112), _) | (_, ErrorKind::StorageFull | ErrorKind::QuotaExceeded) => format!("The drive with {} is full. Make some room, then save again", p.parent().unwrap_or(p).display()),
        (_, ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem) => format!("Windows does not let NPC Studio change {}. It may be write-protected, open in another program, or blocked by your antivirus", p.display()),
        _ => format!("{} could not be written ({e})", p.display()) }
}
/// Write a file and make sure it arrived. A write-protected file in our own mod is made writable first.
pub(crate) fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    let e = |x: Error| why(p, &x); if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(e)?; } step(p, b).map_err(e)?;
    let mut r = std::fs::write(p, b); if r.as_ref().is_err_and(|x| x.kind() == ErrorKind::PermissionDenied) { if let Ok(m) = std::fs::metadata(p) { let mut m = m.permissions(); if m.readonly() { #[allow(clippy::permissions_set_readonly_false)] m.set_readonly(false); if std::fs::set_permissions(p, m).is_ok() { r = std::fs::write(p, b); } } } }
    r.map_err(e)?; if std::fs::read(p).map_err(e)? == b { Ok(()) } else { Err(format!("{} did not save correctly", p.display())) }
}
pub(crate) fn remove(p: &Path) -> std::io::Result<()> { if dead() { std::panic::panic_any(CUT); } if down(&FAIL) { return Err(ErrorKind::PermissionDenied.into()); } match std::fs::remove_file(p) { Err(e) if e.kind() == ErrorKind::NotFound => Ok(()), r => r } }
/// Out of the memory of Windows and onto the disk, in case the power goes.
fn flush(p: &Path) { let _ = std::fs::OpenOptions::new().write(true).open(p).and_then(|f| f.sync_all()); }

pub enum Do<'a> { Write(Box<dyn Fn() -> Result<std::borrow::Cow<'a, [u8]>, String> + 'a>), Remove, /// take our copy away; where that is not possible, put this original back in its place
    Withdraw(Option<PathBuf>) }
/// The same in the game's own Data folder. Mod managers such as Vortex put links there, and writing through one would change the mod it belongs to: the link goes first.
fn place(st: &Store, p: &Path, b: &[u8]) -> Result<(), String> { if shared(st, p) { return links::put(st, p, b); } if !st.own_folder { let _ = std::fs::remove_file(p); } write(p, b) }
/// Is this a file that Vortex puts into the game?
fn shared(st: &Store, p: &Path) -> bool { st.vortex.is_some() && p.starts_with(&st.dir) }
/// Everything a save changes, done as one: all of it, or nothing. Later entries for the same file replace earlier ones.
pub fn all_or_nothing(st: &Store, plan: Vec<(PathBuf, Do)>) -> Result<Vec<String>, String> {
    let mut last: HashMap<PathBuf, usize> = HashMap::new(); for (i, (p, _)) in plan.iter().enumerate() { last.insert(p.clone(), i); } let room = st.own().join(UNDONE); let mut warnings = vec![];
    // our plugin is what a running game holds on to: find out before anything is touched
    let ours = st.dir.join(&st.plugin); let known = last.contains_key(&ours); let ours = st.real(&ours); if known && ours.exists() { if let Err(e) = std::fs::OpenOptions::new().write(true).open(&ours) { if !std::fs::metadata(&ours).is_ok_and(|m| m.permissions().readonly()) { return Err(why(&ours, &e)); } } }
    // 1: what was there goes aside
    let mut todo = vec![]; let mut list = format!("{HEAD}\r\n"); let put_aside = (|| { for (i, (p, d)) in plan.iter().enumerate() { if last[p] != i { continue; } let at = st.real(p); let old = std::fs::read(&at).ok(); if old.is_none() && at.exists() { return Err(why(p, &ErrorKind::PermissionDenied.into())); }
        match d { Do::Write(f) => if old.is_some() && old.as_deref() == Some(&*f()?) { continue; }, _ => if old.is_none() { continue; } } let (own, rel) = match p.strip_prefix(&st.dir) { Ok(r) => (false, r), Err(_) => (true, p.strip_prefix(st.own()).map_err(|_| "A file outside the mod was about to change.")?) }; let rel = rel.to_string_lossy();
        match &old { Some(o) => { let q = room.join(todo.len().to_string()); write(&q, o)?; flush(&q); list += &format!("{} | {} | {rel}\r\n", if own { "own old" } else { "old" }, todo.len()); } None => list += &format!("{} | - | {rel}\r\n", if own { "own new" } else { "new" }) } todo.push(i); }
        if todo.is_empty() { return Ok(()); } write(&room.join(LIST), format!("{list}{END}\r\n").as_bytes())?; flush(&room.join(LIST)); Ok::<(), String>(()) })();
    if let Err(e) = put_aside { let _ = std::fs::remove_file(room.join(LIST)); let _ = std::fs::remove_dir_all(&room); return Err(e); } if todo.is_empty() { return Ok(warnings); }
    // 2: the change itself
    let done = (|| { for i in &todo { let (p, d) = &plan[*i]; match d { Do::Write(f) => place(st, p, &f()?)?, Do::Remove | Do::Withdraw(_) if shared(st, p) => links::take(st, p)?, Do::Remove => { let _ = remove(p); } Do::Withdraw(keep) => if !(st.own_folder && remove(p).is_ok()) { match keep.as_ref().and_then(|k| std::fs::read(k).ok()) { Some(o) => place(st, p, &o)?, None => warnings.push(format!("{} could not be removed.", p.display())) } } } } Ok::<(), String>(()) })();
    if let Err(e) = done { return Err(if put_back(st) { e } else { format!("{e}. Some files could not be put back; NPC Studio tries again the next time you start it") }); }
    { use rayon::prelude::*; let new: Vec<&PathBuf> = todo.iter().map(|i| &plan[*i]).filter(|x| matches!(x.1, Do::Write(_))).map(|x| &x.0).collect(); new.par_iter().for_each(|p| flush(&st.real(p))); }
    // 3: from here on the new state counts
    if let Err(e) = remove(&room.join(LIST)) { let e = why(&room.join(LIST), &e); put_back(st); return Err(e); } let _ = std::fs::remove_dir_all(&room); Ok(warnings)
}
/// Everything as it was before a save that did not get to its end. True when nothing is left to do.
fn put_back(st: &Store) -> bool {
    let room = st.own().join(UNDONE); if !room.exists() { return true; } let d = std::fs::read(room.join(LIST)).unwrap_or_default(); let s = String::from_utf8_lossy(&d); let v: Vec<&str> = s.lines().collect();
    if v.last() == Some(&END) { let v: Vec<(&str, &str, PathBuf)> = v.iter().filter(|l| !l.starts_with('#')).filter_map(|l| { let mut x = l.splitn(3, " | "); let (what, n) = (x.next()?, x.next()?); let (what, root) = match what.strip_prefix("own ") { Some(w) => (w, st.own()), None => (what, st.dir.clone()) }; Some((what, n, root.join(os(x.next()?)))) }).collect(); let mut ok = true;
        // first what is too much, then what was replaced: that needs the room
        for (_, _, p) in v.iter().filter(|x| x.0 == "new") { ok &= if shared(st, p) { links::take(st, p).is_ok() } else { remove(p).is_ok() || !p.exists() }; }
        for (_, n, p) in v.iter().filter(|x| x.0 == "old") { let Ok(b) = std::fs::read(room.join(n)) else { ok = false; continue }; if std::fs::read(st.real(p)).is_ok_and(|x| x == b) { if shared(st, p) { links::join(st, p); } continue; } ok &= place(st, p, &b).is_ok(); flush(&st.real(p)); }
        if !ok || remove(&room.join(LIST)).is_err() { return false; } } // without its last line the list was not finished, and nothing was changed yet
    let _ = std::fs::remove_dir_all(&room); true
}
static HELD: Mutex<Vec<(PathBuf, File)>> = Mutex::new(vec![]);
/// Only one program may work on a mod: the second one would write its older list of people over the first one's.
fn alone(dir: &Path) -> bool {
    let d = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.into()); let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner()); if held.iter().any(|h| h.0 == d) { return true; }
    let n = d.to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)); let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(std::env::temp_dir().join(format!("NPC Studio {n:016x}.lock"))) else { return true };
    if matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)) { return false; } held.push((d, f)); true
}
impl Safe {
    pub fn trouble(&self) -> Option<String> { self.trouble.lock().unwrap().clone() }
    pub fn notes(&self) -> Vec<String> { self.notes.lock().unwrap().clone() }
    /// Go on without a mod that is switched off: what needs it leaves with the next save.
    pub fn go_without(&self, p: &str) { self.without.lock().unwrap().insert(p.to_lowercase()); }
    pub fn is_without(&self, p: &str) -> bool { self.without.lock().unwrap().contains(&p.to_lowercase()) }
    /// Save the next time even when no change is waiting.
    pub fn ask(&self) { self.asked.store(true, Relaxed); }
    pub fn asked(&self) -> bool { self.asked.load(Relaxed) || !self.without.lock().unwrap().is_empty() }
    pub fn fresh(&self) -> bool { self.fresh.load(Relaxed) }
}
impl Store {
    pub(super) fn good(&self, f: &str) -> PathBuf { self.own().join(GOOD).join(f) }
    /// Before anything of ours is read: finish what a crash left behind, and make sure our plugin can be read.
    pub fn prepare(&self) {
        if self.dir.as_os_str().is_empty() { return; } let stop = |s: String| *self.safe.trouble.lock().unwrap() = Some(s); let note = |s: String| self.safe.notes.lock().unwrap().push(s);
        if !alone(&self.dir) { return stop("NPC Studio is already open. Go on in that window, or save and close it there before you start it again.".into()); }
        let room = self.own().join(UNDONE); if room.exists() { let cut = room.join(LIST).exists(); if !put_back(self) { return stop(format!("The last save was cut off, and {} could not be put back to how it was. Close Skyrim and any tool that has files of this folder open, make sure the drive is not full, and start NPC Studio again.", self.dir.display())); } if cut { note("The last save was cut off before it was done. Your mod is back to how it was before that save, so make those changes again.".into()); } }
        let ours = self.real(&self.dir.join(&self.plugin)); let now = match std::fs::read(&ours) { Ok(b) => Some(b), Err(e) if e.kind() == ErrorKind::NotFound => None, Err(_) => return stop(format!("{} could not be opened. Close Skyrim and any other tool that has it open, and start NPC Studio again.", ours.display())) };
        // Vortex empties a mod that is installed again or updated. After a save that took everyone out, the copy is empty too
        if self.vortex.is_some() && now.as_deref().is_none_or(|b| espw::read(b).is_some_and(|o| o.is_empty())) { if let Some(last) = std::fs::read(self.good(&self.plugin)).ok().filter(|b| espw::read(b).is_some_and(|o| !o.is_empty())) {
            if place(self, &self.dir.join(&self.plugin), &last).is_err() { return stop(format!("{} is empty. NPC Studio has a good copy but could not put it back. Close Skyrim and any other tool that has it open, and start NPC Studio again.", ours.display())); }
            *self.safe.seen.lock().unwrap() = Some(last); return note("Your mod was empty, so the people from your last save were put back.".into()); } }
        *self.safe.seen.lock().unwrap() = now.clone(); let Some(b) = now.filter(|b| espw::read(b).is_none()) else { return };
        let last = std::fs::read(self.good(&self.plugin)).ok().filter(|b| espw::read(b).is_some()); let Some(last) = last else { return stop(format!("{} is damaged and there is no good copy of it. Nothing was changed. Put back a copy of your own, or move that file somewhere else to start over.", ours.display())) };
        let aside = self.good(&format!("damaged {}", self.plugin)); if write(&aside, &b).and_then(|_| write(&ours, &last)).is_err() { return stop(format!("{} is damaged. NPC Studio has a good copy but could not put it back. Close Skyrim and any other tool that has it open, and start NPC Studio again.", ours.display())); }
        *self.safe.seen.lock().unwrap() = Some(last); note(format!("{} was damaged, so the copy from your last save was put back.", self.plugin));
    }
    /// Our plugin on disk right before a save. An error the first time it is not what this program knows.
    pub(super) fn on_disk(&self) -> Result<Option<Vec<u8>>, String> {
        if let Some(t) = self.safe.trouble() { return Err(t); } links::check(self)?; if !put_back(self) { return Err("An earlier save could not be taken back completely. Close Skyrim and any tool that has files of your mod open, then save again".into()); }
        let p = self.real(&self.dir.join(&self.plugin)); let now = match std::fs::read(&p) { Ok(b) => Some(b), Err(e) if e.kind() == ErrorKind::NotFound => None, Err(e) => return Err(why(&p, &e)) };
        if now != *self.safe.seen.lock().unwrap() && !self.safe.told.swap(true, Relaxed) { return Err(if now.is_none() { format!("{} was removed while NPC Studio was open. Save once more to write it again", self.plugin) } else { format!("{} was changed by another program while NPC Studio was open. Save once more to replace that with what you see here", self.plugin) }); } Ok(now)
    }
    /// The save is on disk: remember it, and keep a copy for bad days.
    pub(super) fn saved(&self, raw: &[u8]) {
        *self.safe.seen.lock().unwrap() = Some(raw.to_vec()); self.safe.told.store(false, Relaxed); self.safe.asked.store(false, Relaxed); self.safe.fresh.store(true, Relaxed); self.safe.without.lock().unwrap().clear(); let same = |a: &Path, b: &[u8]| std::fs::read(a).is_ok_and(|a| a == b);
        for (f, b) in [(self.plugin.as_str(), Some(raw.to_vec())), (crate::chosen::FILE, std::fs::read(self.own().join(crate::chosen::FILE)).ok())] { let p = self.good(f); if let Some(b) = b.filter(|b| !same(&p, b)) { let _ = write(&p, &b); } }
    }
    pub(crate) fn good_list(&self) -> Option<Vec<u8>> { std::fs::read(self.good(crate::chosen::FILE)).ok() }
}
#[cfg(test)]
#[test]
fn a_link_in_the_data_folder_is_replaced() {
    let d = std::env::temp_dir().join(format!("nps-link-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("data")).unwrap(); let (m, l) = (d.join("their mod.nif"), d.join("data/face.nif")); std::fs::write(&m, "theirs").unwrap(); std::fs::hard_link(&m, &l).unwrap();
    let st = Store { dir: d.join("data"), plugin: PLUGIN.into(), ..Default::default() }; all_or_nothing(&st, vec![(l.clone(), Do::Write(Box::new(|| Ok(b"ours".as_slice().into()))))]).unwrap(); assert_eq!((std::fs::read(&l).unwrap(), std::fs::read(&m).unwrap()), (b"ours".to_vec(), b"theirs".to_vec())); let _ = std::fs::remove_dir_all(&d);
}
