//! Takes edits that version 1.0 saved straight into the game's Data folder to the place where edits go now, and leaves Data as it was before them. Vortex finds nothing that changed behind its back.
//! Two steps, because Vortex deploys as soon as our mod is installed there: `take_out` copies everything of ours to a room of its own and cleans up Data, `bring_in` puts it into the new place.
//! Either step can be cut off anywhere and goes on at the next start: what is left to do follows from the files that are there.
use crate::{bsa::Bsa, espw, face::facegen_names, save::{find, os, safe, Store, PLUGIN}, vortex::{Deployed, Method}};
use std::{io::{ErrorKind, Write}, path::{Path, PathBuf}, time::{Duration, SystemTime, UNIX_EPOCH}};

const ROOM: &str = "from Data"; const HALF: &str = "from Data, not finished"; const DONE: &str = "from Data, moved";
/// In the room while Data is not cleaned up: the plugin's name in Data, then every face file to look at.
const TODO: &str = "still to put back.txt"; /// in the room while a file of another mod is being written: which one
const NOW: &str = "being put back.txt"; const OWN: &str = "NPC Studio"; const TMP: &str = "npcstudio-tmp";
pub const ASIDE: &str = ".vortex_backup"; /// what Vortex adds to a note that says where a moved file is
pub const NOTE: &str = ".vortex_lnk";

/// For tests: the same counters that cut a save off, see `safe.rs`.
fn step() -> std::io::Result<()> { use std::sync::atomic::Ordering::Relaxed; let down = |n: &std::sync::atomic::AtomicUsize| n.load(Relaxed) != usize::MAX && n.try_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(1))) == Ok(0); if down(&safe::KILL) { std::panic::panic_any("cut off by the test"); } if down(&safe::FAIL) { return Err(ErrorKind::StorageFull.into()); } Ok(()) }
fn said<T>(p: &Path, r: std::io::Result<T>) -> Result<T, String> { r.map_err(|e| safe::why(p, &e).replace("then save again", "then try again")) }
fn open_up(p: &Path) { if let Ok(m) = std::fs::metadata(p) { let mut m = m.permissions(); if m.readonly() { #[allow(clippy::permissions_set_readonly_false)] m.set_readonly(false); let _ = std::fs::set_permissions(p, m); } } }
/// Write over a file, through every link to it, make sure it is on the disk, and read it back.
fn put(p: &Path, b: &[u8]) -> Result<(), String> { write(p, b)?; flush(p); if std::fs::read(p).is_ok_and(|x| x == b) { Ok(()) } else { Err(format!("{} did not save correctly", p.display())) } }
fn flush(p: &Path) { let _ = std::fs::OpenOptions::new().write(true).open(p).and_then(|f| f.sync_all()); }
fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    said(p, (|| { if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } open_up(p); let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(p)?; if let Err(e) = step() { let _ = f.write_all(&b[..b.len() / 2]); return Err(e); } f.write_all(b) })())
}
/// The copies are flushed together afterwards: one by one takes a long time.
fn copy(a: &Path, b: &Path) -> Result<(), String> { let d = said(a, std::fs::read(a))?; write(b, &d)?; if !std::fs::read(b).is_ok_and(|x| x == d) { return Err(format!("{} did not save correctly", b.display())); } if let Ok(t) = std::fs::metadata(a).and_then(|m| m.modified()) { let _ = set_time(b, t); } Ok(()) }
fn remove(p: &Path) -> Result<(), String> { said(p, (|| { step()?; open_up(p); match std::fs::remove_file(p) { Err(e) if e.kind() == ErrorKind::NotFound => Ok(()), r => r } })()) }
fn set_time(p: &Path, t: SystemTime) -> std::io::Result<()> { std::fs::OpenOptions::new().write(true).open(p)?.set_modified(t) }
/// Something else takes the place of a file in one go. Links go away, what they lead to stays.
fn instead(p: &Path, make: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<(), String> { let mut t = p.as_os_str().to_owned(); t.push("."); t.push(TMP); let t = PathBuf::from(t); let _ = std::fs::remove_file(&t); said(p, (|| { step()?; make(&t)?; step()?; if cfg!(windows) { open_up(p); } std::fs::rename(&t, p) })()).inspect_err(|_| { let _ = std::fs::remove_file(&t); }) }
/// Do two names lead to one and the same file on disk?
pub fn same_file(a: &Path, b: &Path) -> bool { matches!((id(a), id(b)), (Some(a), Some(b)) if a == b) }
#[cfg(not(windows))]
fn id(p: &Path) -> Option<(u64, u64)> { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino())) }
#[cfg(windows)]
fn id(p: &Path) -> Option<(u64, u64)> { use std::os::windows::io::AsRawHandle; use windows_sys::Win32::Storage::FileSystem::*; let f = std::fs::File::open(p).ok()?; unsafe { let mut i: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed(); (GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) != 0).then_some((i.dwVolumeSerialNumber as u64, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64)) } }
fn time(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }
fn files(d: &Path) -> Vec<PathBuf> { let mut v = vec![]; let mut todo = vec![d.to_path_buf()]; while let Some(d) = todo.pop() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if e.file_type().is_ok_and(|t| t.is_dir()) { todo.push(e.path()); } else { v.push(e.path()); } } } v.sort(); v }
/// Folders that are empty now, from here up to `top`, go away.
fn tidy(from: Option<&Path>, top: &Path) { let mut d = from; while let Some(x) = d.filter(|x| *x != top && x.starts_with(top)) { if std::fs::remove_dir(x).is_err() { return; } d = x.parent(); } }
fn beside(p: &Path, end: &str) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(end); s.into() }
fn is_empty(p: &Path) -> bool { p.as_os_str().is_empty() }

/// How many people are in a plugin of ours. None: there is none, or it can't be read.
pub fn people(p: &Path) -> Option<usize> { espw::read(&std::fs::read(p).ok()?).map(|o| o.who().len()) }
/// What an older version left in Data.
#[derive(Clone, PartialEq, Debug)]
pub enum Left { Nothing, /// the plugin, and how many people are in it
    Edits(PathBuf, usize), /// it can't be read, and neither can the copy of the last save
    Damaged }
/// Our plugin in Data, when Vortex did not put it there; or the one that Vortex put aside for its own.
pub fn left(data: &Path, list: Option<&Deployed>) -> Left {
    let (mine, aside) = (data.join(PLUGIN), data.join(format!("{PLUGIN}{ASIDE}"))); let theirs = list.is_some_and(|l| l.owner(PLUGIN).is_some()); let mut bad = false;
    for p in [Some(&mine).filter(|_| !theirs), Some(&aside)].into_iter().flatten().filter(|p| p.is_file()) { match people(p).or_else(|| if p == &mine { people(&data.join(OWN).join("last good").join(PLUGIN)) } else { None }) { Some(n) => return Left::Edits(p.clone(), n), None => bad = true } }
    if bad { Left::Damaged } else { Left::Nothing }
}
/// People who left Data already and are not in the new place yet.
pub fn waiting(room: &Path) -> Option<usize> { people(&room.join(ROOM).join(PLUGIN)) }
/// Step two was done, and only cleaning up after it was cut off.
pub fn arrived(room: &Path, st: &Store) -> bool { std::fs::read(room.join(ROOM).join(PLUGIN)).is_ok_and(|b| std::fs::read(seat(st, PLUGIN)).is_ok_and(|x| x == b)) }
/// Taking them out of Data did not get to its end.
pub fn cut_off(room: &Path) -> bool { room.join(ROOM).join(TODO).is_file() }

/// A face file of ours in Data, or where Vortex took it.
struct Look<'a> { data: &'a Path, list: Option<&'a Deployed>, /// when our plugin was saved the last time
    until: Option<SystemTime> }
impl Look<'_> {
    fn move_method(&self) -> bool { self.list.is_some_and(|l| l.method == Method::Move) }
    /// The file in Data, whatever its capitals.
    fn at(&self, f: &str) -> Option<PathBuf> { find(self.data, f) }
    /// The mod that Vortex names for this file has it here. With the move method it lies in Data itself.
    fn theirs(&self, f: &str) -> Option<PathBuf> { let l = self.list?; let p = l.files.get(f)?; if self.move_method() { return self.at(f); } find(&l.staging.join(&p.source), f) }
    fn named(&self, f: &str) -> bool { self.list.is_some_and(|l| l.files.contains_key(f)) }
    /// A file in another mod that can only be ours: it is not the one we replaced, and it was written between that and our last save. Vortex keeps the time when it takes a file over.
    fn swapped(&self, p: &Path, b: &[u8], kept: Option<&Path>) -> bool { let Some(k) = kept else { return false }; let slack = Duration::from_secs(2); std::fs::read(k).is_ok_and(|k| k != b) && matches!((time(p), time(k), self.until), (Some(t), Some(a), Some(z)) if t + slack >= a && t <= z + Duration::from_secs(120)) }
    /// Our file for someone in the old plugin.
    fn ours(&self, f: &str, kept: Option<&Path>) -> Option<PathBuf> {
        let d = self.at(f); let is_kept = |b: &[u8]| kept.and_then(|k| std::fs::read(k).ok()).is_some_and(|k| k == b);
        if self.named(f) {
            let aside = || find(self.data, &format!("{f}{ASIDE}")).filter(|p| std::fs::read(p).is_ok_and(|b| !is_kept(&b))); let s = self.theirs(f); let own = |p: &PathBuf| std::fs::read(p).is_ok_and(|b| self.swapped(p, &b, kept));
            if self.move_method() { return d.filter(own).or_else(aside); }
            if let (Some(d), Some(s)) = (&d, &s) { if !same_file(d, s) { let b = std::fs::read(d).ok()?; if !is_kept(&b) && std::fs::read(s).ok()? != b { return Some(d.clone()); } } }
            if s.is_none() { return d.filter(|p| std::fs::read(p).is_ok_and(|b| !is_kept(&b))); }
            return s.filter(own).or_else(aside);
        }
        d.filter(|p| std::fs::read(p).is_ok_and(|b| !is_kept(&b)))
    }
}
/// Files in `Data/NPC Studio` that this program writes.
fn known(rel: &str) -> bool { let r = crate::norm(rel); ["originals\\", "last good\\", "unfinished\\"].iter().any(|d| r.starts_with(d)) || r == crate::chosen::FILE }

/// Step one: everything of ours is copied out of Data and read back, then Data is put back as it was. Nothing in Data changes before the copy is whole.
pub fn take_out(data: &Path, room: &Path, list: Option<&Deployed>, notes: &mut Vec<String>) -> Result<(), String> {
    let half = room.join(HALF); let there = room.join(ROOM); let _ = std::fs::remove_dir_all(&half); let _ = std::fs::remove_dir_all(room.join(DONE));
    if !there.exists() {
        let mut from = match left(data, list) { Left::Edits(p, _) => p, _ => return Ok(()) }; let loose = from == data.join(PLUGIN);
        // finishes or takes back a save that was cut off, mends the plugin, and makes sure no other NPC Studio is at work there
        if loose { let st = Store { dir: data.into(), plugin: PLUGIN.into(), ..Default::default() }; st.prepare(); if let Some(t) = st.safe.trouble() { return Err(t); } notes.extend(st.safe.notes()); from = data.join(PLUGIN); }
        let raw = said(&from, std::fs::read(&from))?; let who = espw::read(&raw).ok_or("NPC Studio.esp in the game's Data folder can't be read")?.who(); let own = data.join(OWN); let look = Look { data, list, until: time(&from) };
        let mut todo = format!("{}\r\n", from.file_name().unwrap_or_default().to_string_lossy()); let mut names: Vec<String> = vec![]; for (p, i) in &who { let (a, b) = facegen_names(p, *i); names.extend([a, b]); }
        copy(&from, &half.join(PLUGIN))?;
        for f in &names { let kept = find(&own.join("originals"), f); match look.ours(f, kept.as_deref()) { Some(p) => copy(&p, &half.join(os(f)))?, None => if f.ends_with(".nif") { notes.push(format!("no face of ours any more: {f}")); } } }
        for p in files(&own) { let Ok(rel) = p.strip_prefix(&own) else { continue }; let rel = rel.to_string_lossy().into_owned(); if !known(&rel) { continue; } copy(&p, &half.join(OWN).join(&rel))?; let f = crate::norm(&rel); if let Some(f) = f.strip_prefix("originals\\") { if !f.ends_with(".txt") && !names.iter().any(|n| n == f) { names.push(f.into()); } } }
        for f in &names { todo += &format!("{f}\r\n"); } { use rayon::prelude::*; files(&half).par_iter().for_each(|p| flush(p)); } put(&half.join(TODO), todo.as_bytes())?; said(&there, step().and_then(|_| std::fs::rename(&half, &there)))?;
    }
    if there.join(TODO).is_file() { put_back(data, &there, list, notes)?; } Ok(())
}
fn put_back(data: &Path, room: &Path, list: Option<&Deployed>, notes: &mut Vec<String>) -> Result<(), String> {
    let s = said(&room.join(TODO), std::fs::read_to_string(room.join(TODO)))?; let mut l = s.lines(); let plugin = data.join(l.next().unwrap_or(PLUGIN)); let look = Look { data, list, until: None }; let mut archives: Option<Vec<Bsa>> = None; let read = |p: &Path| std::fs::read(p).ok();
    for f in l.filter(|f| !f.is_empty()) {
        let (ours, kept) = (read(&room.join(os(f))), find(&room.join(OWN).join("originals"), f).and_then(|p| read(&p))); let at = look.at(f); let is_ours = |b: &Option<Vec<u8>>| b.is_some() && *b == ours;
        if let Some(d) = &at { let _ = std::fs::remove_file(beside(d, &format!(".{TMP}"))); }
        if look.named(f) {
            let time = list.and_then(|l| l.files.get(f)).map(|p| UNIX_EPOCH + Duration::from_millis(p.time.max(0) as u64)); let journal = room.join(NOW); let begun = std::fs::read_to_string(&journal).is_ok_and(|s| s == f);
            match look.theirs(f) {
                // Vortex took our file over into that mod: its own file goes back, in place, so that every link stays whole
                Some(s) if begun || is_ours(&read(&s)) => match &kept { Some(k) => { put(&journal, f.as_bytes())?; put(&s, k)?; if let Some(t) = time { let _ = set_time(&s, t); } remove(&journal)?; } None => notes.push(format!("stays as it is, nobody knows what was there before: {}", s.display())) }, _ => {}
            }
            if !look.move_method() { if let (Some(d), Some(s)) = (&at, look.theirs(f)) { if !same_file(d, &s) { let now = read(d); if is_ours(&now) || now == kept || now == read(&s) { relink(d, &s, list, notes)?; } else { notes.push(format!("not ours, left alone: {}", d.display())); } } } }
            if let Some(p) = find(data, &format!("{f}{ASIDE}")).filter(|p| is_ours(&read(p))) { remove(&p)?; }
        } else if let Some(d) = &at {
            let now = read(d); let mine = is_ours(&now); if !mine && (now.is_none() || now != kept) { continue; }
            // straight from the game or from an archive of a mod: a loose copy of it would only get old
            let packed = kept.as_ref().is_some_and(|k| archives.get_or_insert_with(|| { let mut v: Vec<PathBuf> = std::fs::read_dir(data).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bsa"))).collect(); v.sort(); v.iter().filter_map(|p| Bsa::open(p).ok()).collect() }).iter().any(|a| a.read(f).as_ref() == Some(k)));
            match &kept { Some(k) if !packed => if mine { instead(d, |t| { std::fs::write(t, k)?; std::fs::File::options().write(true).open(t)?.sync_all() })?; }, _ => { remove(d)?; tidy(d.parent(), data); } }
        }
    }
    // our plugin and our own folder, as far as they are what was copied
    let copied = room.join(PLUGIN); if read(&plugin).is_some_and(|b| Some(b) == read(&copied)) { remove(&plugin)?; }
    let own = data.join(OWN); for p in files(&own) { let Ok(rel) = p.strip_prefix(&own) else { continue }; if known(&rel.to_string_lossy()) && read(&p) == read(&room.join(OWN).join(rel)) { remove(&p)?; tidy(p.parent(), data); } else { notes.push(format!("not ours, left alone: {}", p.display())); } }
    remove(&room.join(TODO))
}
/// The file of the mod is what the game sees again, the way Vortex does it.
fn relink(d: &Path, s: &Path, list: Option<&Deployed>, notes: &mut Vec<String>) -> Result<(), String> {
    let link = |t: &Path| if list.is_some_and(|l| l.method == Method::Symlink) { #[cfg(windows)] { std::os::windows::fs::symlink_file(s, t) } #[cfg(not(windows))] { std::os::unix::fs::symlink(s, t) } } else { std::fs::hard_link(s, t) };
    let Err(e) = instead(d, link) else { return Ok(()) }; if !d.exists() || !s.exists() { return Err(e); } notes.push(format!("no link to {}: {e}", s.display())); instead(d, |t| std::fs::copy(s, t).map(|_| ()))
}

pub enum Came { Nothing, /// this many people are in the new place now
    In(usize), /// the new place has other edits already; the older ones are in this folder
    Kept(usize, PathBuf) }
/// Step two: from the room into the place that saving uses from now on.
pub fn bring_in(room: &Path, st: &Store, notes: &mut Vec<String>) -> Result<Came, String> {
    let from = room.join(ROOM); if !from.is_dir() { return Ok(Came::Nothing); } let Some(raw) = std::fs::read(from.join(PLUGIN)).ok() else { return Err(format!("{} is missing or can't be read", from.join(PLUGIN).display())) }; let Some(old) = espw::read(&raw) else { return Err(format!("{} is damaged", from.join(PLUGIN).display())) }; let who = old.who();
    let finish = |to: PathBuf| said(&from, step().and_then(|_| std::fs::rename(&from, &to))).map(|_| to); if who.is_empty() { let _ = std::fs::remove_dir_all(finish(room.join(DONE))?); return Ok(Came::Nothing); }
    said(&st.dir, std::fs::create_dir_all(&st.dir))?; st.prepare(); if let Some(t) = st.safe.trouble() { return Err(t); } notes.extend(st.safe.notes()); let plugin = seat(st, PLUGIN); let now = std::fs::read(&plugin).ok();
    if now.as_ref() != Some(&raw) && now.as_deref().and_then(espw::read).is_some_and(|o| !o.who().is_empty()) { let n = (1..).find(|n| !room.join(kept(*n)).exists()).unwrap(); let to = finish(room.join(kept(n)))?; return Ok(Came::Kept(who.len(), to)); }
    let mut faces: Vec<(PathBuf, PathBuf)> = vec![]; let mut beside: Vec<(PathBuf, PathBuf)> = vec![]; let own = from.join(OWN); let kept = own.join("originals");
    for (p, i) in &who { let (a, b) = facegen_names(p, *i); let look = Path::new(&os(&a)).with_extension("txt"); for f in [&a, &b] { let s = from.join(os(f)); if s.is_file() { faces.push((s, seat(st, f))); } if let Some(k) = find(&kept, f) { beside.push((k, st.own().join("originals").join(os(f)))); } } if let Some(k) = find(&kept, &look.to_string_lossy().replace('/', "\\")) { beside.push((k, st.own().join("originals").join(look))); } }
    beside.push((own.join(crate::chosen::FILE), st.own().join(crate::chosen::FILE))); let mut good: Vec<(PathBuf, PathBuf)> = vec![]; for p in files(&own.join("last good")) { if let Ok(r) = p.strip_prefix(&own) { good.push((p.clone(), st.own().join(r))); } }
    let same = |a: &Path, b: &Path| matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b); let all: Vec<(PathBuf, PathBuf)> = faces.iter().cloned().chain([(from.join(PLUGIN), plugin.clone())]).collect(); let missing = || all.iter().find(|x| !same(&x.0, &x.1));
    if missing().is_some() { // the files beside the mod mean nothing without the plugin, so they come first and can be written again
        for (a, b) in beside.iter().filter(|x| x.0.is_file()) { copy(a, b)?; } { use rayon::prelude::*; beside.par_iter().filter(|x| x.0.is_file()).for_each(|x| flush(&x.1)); }
        if all.iter().all(|x| x.1.starts_with(&st.dir)) {
            let mut plan: Vec<(PathBuf, safe::Do)> = faces.iter().map(|(a, b)| (b.clone(), safe::Do::Write(Box::new(move || said(a, std::fs::read(a)).map(|b| b.into()))))).collect(); let r = &raw; plan.push((plugin.clone(), safe::Do::Write(Box::new(move || Ok(r.into()))))); notes.extend(safe::all_or_nothing(st, plan)?);
        } else { for (a, b) in &faces { copy(a, b)?; flush(b); } instead(&plugin, |t| { std::fs::write(t, &raw)?; std::fs::File::options().write(true).open(t)?.sync_all() })?; }
    }
    if let Some(x) = missing() { return Err(format!("{} did not arrive as it was. The faces are still in {}", x.1.display(), from.display())); }
    // the copy for bad days is only right beside a mod that has everyone
    for (a, b) in good.iter().filter(|x| !same(&x.0, &x.1)) { copy(a, b)?; }
    let _ = std::fs::remove_dir_all(finish(room.join(DONE))?); Ok(Came::In(who.len()))
}
fn kept(n: usize) -> String { if n == 1 { "kept from Data".into() } else { format!("kept from Data {n}") } }
/// Where a file of our mod really is: with Vortex's move method it can lie in Data, and the mod's folder says so in a note.
pub fn seat(st: &Store, f: &str) -> PathBuf {
    let p = if is_empty(&st.dir) { PathBuf::new() } else { find(&st.dir, f).unwrap_or_else(|| st.dir.join(os(f))) }; if st.vortex.as_ref().is_none_or(|v| v.method != Method::Move) || p.is_file() { return p; }
    find(&st.dir, &format!("{f}{NOTE}")).and_then(|n| target(&n)).filter(|t| t.is_file()).unwrap_or(p)
}
/// What such a note says.
pub fn target(note: &Path) -> Option<PathBuf> { let s = std::fs::read_to_string(note).ok()?; let crate::vortex::Json::Object(o) = crate::vortex::parse(s.trim_start_matches('\u{feff}'))? else { return None }; o.into_iter().find_map(|(k, v)| match v { crate::vortex::Json::Text(t) if k == "target" => Some(PathBuf::from(t)), _ => None }) }
