//! Our mod inside Vortex's folder of mods. Vortex puts each file into the game's Data folder as a second name for the same file, as a link to it, or by moving it there and leaving a note. This keeps both sides together, so that Vortex never finds a file it has to ask about, and nobody else's file is touched.
use crate::{norm, save::{safe::{cut, remove, why, write}, Store}, vortex::{self, Deployed, Json, Method}};
use std::{io, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, SystemTime}};

/// What Vortex leaves in a mod's folder, behind the name of a file it moved into the game.
const NOTE: &str = ".vortex_lnk";
/// Tells files apart whatever name they are opened by. `names`: how many names the file has on its drive.
#[derive(Clone, Copy, Debug)]
pub struct Id { file: (u64, u64, u64), pub names: u64 }
#[cfg(unix)]
pub fn id(p: &Path) -> Option<Id> { use std::os::unix::fs::MetadataExt; let m = std::fs::metadata(p).ok()?; Some(Id { file: (m.dev(), m.ino(), m.len()), names: m.nlink() }) }
/// Asks for nothing but the facts, so it also works while another program has the file open for itself alone.
#[cfg(windows)]
pub fn id(p: &Path) -> Option<Id> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle}; use windows_sys::Win32::Storage::FileSystem::*;
    let f = std::fs::OpenOptions::new().access_mode(0).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(p).ok()?;
    let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() }; if unsafe { GetFileInformationByHandle(f.as_raw_handle() as _, &mut i) } == 0 { return None; }
    let two = |a: u32, b: u32| (a as u64) << 32 | b as u64; Some(Id { file: (i.dwVolumeSerialNumber as u64, two(i.nFileIndexHigh, i.nFileIndexLow), two(i.nFileSizeHigh, i.nFileSizeLow)), names: i.nNumberOfLinks as u64 })
}
/// Two names of one file.
pub fn same(a: &Path, b: &Path) -> bool { id(a).zip(id(b)).is_some_and(|(a, b)| a.file == b.file) }
/// Something has this name, even a link that leads nowhere.
fn taken(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok() }

/// Vortex's list as it was last read, and by what its file is known to be the same still. It can have hundreds of thousands of lines.
static SEEN: Mutex<Option<(PathBuf, SystemTime, u64, Arc<Deployed>)>> = Mutex::new(None);
/// Vortex's list as it is now, read again only when it changed. While it can't be read, because Vortex is writing it, the last one counts.
pub fn now(data: &Path) -> Option<Arc<Deployed>> { let mut w = SEEN.lock().unwrap_or_else(|e| e.into_inner()); let r = look(data, &mut w); r.or_else(|| w.as_ref().filter(|s| s.0 == data && data.join(vortex::LIST).is_file()).map(|s| s.3.clone())) }
fn look(data: &Path, w: &mut Option<(PathBuf, SystemTime, u64, Arc<Deployed>)>) -> Option<Arc<Deployed>> {
    let m = std::fs::metadata(data.join(vortex::LIST)).ok()?; let t = m.modified().ok()?; if let Some(s) = w.as_ref().filter(|s| s.0 == data && s.1 == t && s.2 == m.len()) { return Some(s.3.clone()); }
    let d = Arc::new(Deployed::read(data)?); *w = Some((data.into(), t, m.len(), d.clone())); Some(d)
}
/// Before a save: the list has to be there and whole. Vortex gets a moment to finish writing it.
pub(crate) fn check(st: &Store) -> Result<(), String> {
    let Some(was) = &st.vortex else { return Ok(()) }; const DO: &str = "Open Mods in Vortex, press the ... button, choose Manual apply (Deploy), and save again";
    let mut l = None; for i in 0..6 { if i > 0 { std::thread::sleep(Duration::from_millis(150)); } l = look(&was.data, &mut SEEN.lock().unwrap_or_else(|e| e.into_inner())); if l.is_some() { break; } }
    let Some(l) = l else { return Err(if was.data.join(vortex::LIST).exists() { format!("Vortex's list of the files in your game is damaged. {DO}") } else { format!("Vortex has taken your mods out of the game. {DO}") }) };
    if l.files.is_empty() && !was.files.is_empty() { return Err(format!("Vortex has taken your mods out of the game. {DO}")); }
    if l.staging != was.staging || !st.dir.is_dir() { return Err("Your mod is not where it was, because it was updated, removed or moved in Vortex. Start NPC Studio again".into()); } Ok(())
}
/// A path below a folder in the letters that are already there. Capitals make no difference on Windows.
fn below(root: &Path, rel: &str) -> PathBuf {
    if cfg!(windows) { return root.join(rel); } let mut p = root.to_path_buf();
    for x in rel.split('\\') { let q = p.join(x); p = if taken(&q) { q } else { std::fs::read_dir(&p).ok().and_then(|r| r.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(x))).map(|e| e.path()).unwrap_or(q) }; } p
}
fn note(p: &Path) -> PathBuf { let mut n = p.as_os_str().to_owned(); n.push(NOTE); n.into() }
/// Where the note for a file says it is.
fn target(p: &Path) -> Option<PathBuf> { let b = std::fs::read(note(p)).ok()?; let Json::Object(o) = vortex::parse(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}'))? else { return None }; o.into_iter().find_map(|x| match x { (k, Json::Text(t)) if k == "target" => Some(PathBuf::from(t)), _ => None }) }
/// Does a file lie in this folder? It need not be there any more.
fn inside(p: &Path, root: &Path) -> bool { let c = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into()); p.parent().is_some_and(|d| c(d).starts_with(c(root))) }
impl Store {
    /// A file of our mod as Vortex's list has it.
    fn rel(&self, p: &Path) -> Option<String> { Some(norm(&p.strip_prefix(&self.dir).ok()?.to_string_lossy())) }
    fn is_ours(&self, source: &str) -> bool { self.dir.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(source)) }
    /// Does Vortex's list say that this file in the game is from our mod?
    pub(crate) fn listed(&self, l: &Deployed, p: &Path) -> bool { self.rel(p).and_then(|r| l.files.get(&r)).is_some_and(|f| self.is_ours(&f.source)) }
    /// Where the content of a file of our mod is. That is the file itself, except when Vortex moved it into the game.
    pub fn real(&self, p: &Path) -> PathBuf {
        let Some(v) = self.vortex.as_ref().filter(|_| !p.exists()) else { return p.into() }; let Some(t) = target(p) else { return p.into() };
        // an old note can point at what is another mod's file by now
        let other = now(&v.data).is_some_and(|l| self.rel(p).and_then(|r| l.files.get(&r)).is_some_and(|f| !self.is_ours(&f.source))); if other || !inside(&t, &v.data) { p.into() } else { t }
    }
    /// The file in the game that is this file of our mod, under its other name or as a link to it.
    pub(crate) fn in_game(&self, p: &Path) -> Option<PathBuf> {
        let v = self.vortex.as_ref()?; let r = self.rel(p)?; let d = below(&v.data, &r); if !taken(&d) { return None; } let to = std::fs::read_link(&d).ok(); if to.as_deref() != Some(p) && !same(p, &d) { return None; }
        // programs that save room can have made our file and another mod's into one: then the list says whose link this is
        let other = now(&v.data).and_then(|l| l.files.get(&r).filter(|f| !self.is_ours(&f.source)).map(|f| below(&l.staging, &format!("{}\\{r}", f.source)))); other.is_none_or(|o| !same(&o, &d)).then_some(d)
    }
}
/// Give a file of ours its place in the game again when Vortex's list says that it has one and nothing is there. A missing link is something Vortex would ask about.
pub(crate) fn join(st: &Store, p: &Path) {
    let Some(l) = st.vortex.as_ref().and_then(|v| now(&v.data)).filter(|l| l.method != Method::Move && st.listed(l, p)) else { return }; let d = below(&l.data, &st.rel(p).unwrap()); if taken(&d) || !p.is_file() || !d.parent().is_some_and(|d| d.is_dir()) || cut() { return; }
    let _ = match l.method { Method::Symlink => symlink(p, &d), _ => std::fs::hard_link(p, &d) };
}
#[cfg(unix)] fn symlink(p: &Path, d: &Path) -> io::Result<()> { std::os::unix::fs::symlink(p, d) }
#[cfg(windows)] fn symlink(p: &Path, d: &Path) -> io::Result<()> { std::os::windows::fs::symlink_file(p, d) }
/// Remove a file, also a write-protected one.
fn away(p: &Path) -> io::Result<()> { let r = remove(p); if r.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied) { if let Ok(m) = std::fs::metadata(p) { let mut m = m.permissions(); if m.readonly() { #[allow(clippy::permissions_set_readonly_false)] m.set_readonly(false); if std::fs::set_permissions(p, m).is_ok() { return remove(p); } } } } r }
/// Write a file of our mod. One that is there stays the same file, so that the game has the new content at once.
pub(crate) fn put(st: &Store, p: &Path, b: &[u8]) -> Result<(), String> {
    let q = st.real(p); let e = |p: &Path| { let p = p.to_path_buf(); move |x| why(&p, &x) };
    if q.exists() {
        // a name more than Vortex gave it: some other file has become one with ours, and it must not change
        let d = if q == p { st.in_game(p) } else { None }; let linked = d.as_deref().is_some_and(|d| !d.is_symlink()); if id(&q).is_some_and(|i| i.names > 1 + linked as u64) { if let Some(d) = d.as_deref().filter(|_| linked) { away(d).map_err(e(d))?; } away(&q).map_err(e(&q))?; }
        if q != p { return moved(st, p, &q, b); } write(p, b)?; join(st, p); return Ok(());
    }
    if q != p { return moved(st, p, &q, b); }
    if let Some(l) = st.vortex.as_ref().and_then(|v| now(&v.data)).filter(|l| l.method == Method::Move && st.listed(l, p)) {
        // the note has to spell the place as Vortex does, or Vortex takes it for a changed file. Our plugin's own note shows how
        let root = target(&st.dir.join(&st.plugin)).and_then(|t| t.parent().map(|d| d.to_path_buf())).filter(|d| same(d, &l.data)).unwrap_or_else(|| { let s = l.data.to_string_lossy(); match s.strip_prefix("\\\\?\\") { Some(s) if cfg!(windows) && !s.starts_with("UNC") => s.into(), _ => l.data.clone() } });
        let d = below(&root, &p.strip_prefix(&st.dir).unwrap_or(p).to_string_lossy().replace('/', "\\")); if !taken(&d) && d.parent().is_some_and(|d| d.is_dir()) { write(&note(p), format!("{{\"target\":\"{}\"}}", d.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")).as_bytes())?; return moved(st, p, &d, b); } }
    write(p, b)?; join(st, p); Ok(())
}
/// Write a file that Vortex moved into the game. When Vortex takes it out again at that moment, the file is back in our mod, and what was written into the game is one too many.
fn moved(st: &Store, p: &Path, q: &Path, b: &[u8]) -> Result<(), String> { write(q, b)?; if st.real(p) == q { return Ok(()); } if st.vortex.as_ref().is_some_and(|v| now(&v.data).is_none_or(|l| st.listed(&l, p))) { let _ = away(q); } put(st, p, b) }
/// Take a file out of our mod and out of the game. All of it, or nothing.
pub(crate) fn take(st: &Store, p: &Path) -> Result<(), String> {
    let q = st.real(p); let e = |p: &Path, x: io::Error| Err(why(p, &x)); if q != p { if let Err(x) = away(&q) { return e(&q, x); } }
    else {
        let was = id(p); if let Some(d) = st.in_game(p) { if let Err(x) = away(&d) { return e(&d, x); } } if let Err(x) = away(p) { join(st, p); return e(p, x); }
        // Vortex can have put it into the game again between the two
        if let (Some(v), Some(r)) = (&st.vortex, st.rel(p)) { let d = below(&v.data, &r); if std::fs::read_link(&d).is_ok_and(|l| l == p) || id(&d).zip(was).is_some_and(|(a, b)| a.file == b.file) { let _ = away(&d); } }
    }
    let n = note(p); if n.exists() { if let Err(x) = away(&n) { return e(&n, x); } } if q != p { if let Err(x) = away(p) { return e(p, x); } } Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A game with one file of ours in it, and one of another mod.
    fn setup(n: &str, method: &str) -> (Store, PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("nps-links-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let (s, g) = (d.join("staging"), d.join("Data")); for x in [s.join("Ours/meshes"), s.join("Theirs/meshes"), g.join("meshes")] { std::fs::create_dir_all(x).unwrap(); }
        let json = |p: &Path| p.to_string_lossy().replace('\\', "\\\\"); let f = |n: &str, s: &str| format!("{{\"relPath\":\"meshes\\\\{n}\",\"source\":\"{s}\",\"target\":\"\",\"time\":1}}"); std::fs::write(g.join(vortex::LIST), format!("{{\"deploymentMethod\":\"{method}_activator\",\"stagingPath\":\"{}\",\"files\":[{},{},{}]}}", json(&s), f("a.nif", "Ours"), f("b.nif", "Theirs"), f("c.nif", "Ours"))).unwrap();
        std::fs::write(s.join("Theirs/meshes/b.nif"), "theirs").unwrap(); std::fs::hard_link(s.join("Theirs/meshes/b.nif"), g.join("meshes/b.nif")).unwrap(); let (p, q) = (s.join("Ours/meshes/a.nif"), g.join("meshes/a.nif")); std::fs::write(&p, "ours").unwrap(); if method == "hardlink" { std::fs::hard_link(&p, &q).unwrap(); } else { std::fs::rename(&p, &q).unwrap(); std::fs::write(note(&p), format!("{{\"target\":\"{}\"}}", json(&q))).unwrap(); }
        (Store { by: crate::save::By::Vortex, dir: s.join("Ours"), plugin: "x.esp".into(), own_folder: true, vortex: Deployed::read(&g).map(Arc::new), ..Default::default() }, d, g)
    }
    fn text(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or("-".into()) }
    fn protect(p: &Path) { let mut m = std::fs::metadata(p).unwrap().permissions(); m.set_readonly(true); std::fs::set_permissions(p, m).unwrap(); }
    #[test] fn both_names() {
        let (st, d, g) = setup("both", "hardlink"); let (p, q) = (st.dir.join("meshes/a.nif"), g.join("meshes/a.nif")); assert!(same(&p, &q) && id(&p).unwrap().names == 2 && !same(&p, &g.join("meshes/b.nif"))); assert_eq!(st.in_game(&p).as_deref().map(|x| x.is_file()), Some(true));
        protect(&p); put(&st, &p, b"new face").unwrap(); assert!(same(&p, &q)); assert_eq!(text(&q), "new face"); protect(&p); take(&st, &p).unwrap(); assert!(!taken(&p) && !taken(&q)); // gone from both
        put(&st, &p, b"again").unwrap(); assert!(same(&p, &q)); assert_eq!(id(&q).unwrap().names, 2); // Vortex's list still has it
        let b = st.dir.join("meshes/b.nif"); put(&st, &b, b"mine").unwrap(); assert_eq!((text(&g.join("meshes/b.nif")), id(&b).unwrap().names), ("theirs".into(), 1)); take(&st, &b).unwrap(); assert_eq!(text(&g.join("meshes/b.nif")), "theirs");
        // one file with another mod's: it has to become our own first
        let t = d.join("staging/Theirs/meshes/b.nif"); std::fs::remove_file(&p).unwrap(); std::fs::remove_file(&q).unwrap(); std::fs::hard_link(&t, &p).unwrap(); std::fs::hard_link(&t, &q).unwrap(); put(&st, &p, b"split").unwrap(); assert_eq!((text(&t), text(&g.join("meshes/b.nif")), text(&q), same(&p, &q)), ("theirs".into(), "theirs".into(), "split".into(), true));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn moved() {
        let (st, d, g) = setup("moved", "move"); let (p, q) = (st.dir.join("meshes/a.nif"), g.join("meshes/a.nif")); assert!(st.real(&p).is_file()); assert_ne!(st.real(&p), p); put(&st, &p, b"new face").unwrap(); assert_eq!((text(&q), p.exists()), ("new face".into(), false)); take(&st, &p).unwrap(); assert!(!taken(&q) && !taken(&note(&p)));
        put(&st, &p, b"again").unwrap(); assert_eq!((text(&q), text(&st.real(&p)), p.exists()), ("again".into(), "again".into(), false)); std::fs::remove_dir_all(&d).unwrap();
    }
    /// What Windows does with a file that another program has open. Prints it: `cargo test --lib in_use -- --nocapture`.
    #[cfg(windows)]
    #[test] fn in_use() {
        use std::os::windows::fs::OpenOptionsExt; let (st, d, g) = setup("inuse", "hardlink"); let (p, q) = (st.dir.join("meshes/a.nif"), g.join("meshes/a.nif"));
        for (n, share) in [("for itself alone", 0u32), ("others may read", 1), ("others may read and write", 3)] { let f = std::fs::OpenOptions::new().read(true).share_mode(share).open(&q).unwrap(); let i = same(&p, &q); let (w, t) = (put(&st, &p, b"changed"), take(&st, &p)); println!("open, {n}: known {i}, write {w:?}, take {t:?}, there {} {}, in the game: {}", p.exists(), q.exists(), same(&p, &q)); drop(f); assert!(i); if t.is_err() { assert!(same(&p, &q)); } put(&st, &p, b"ours").unwrap(); assert!(same(&p, &q)); }
        let f = std::fs::File::open(&q).unwrap(); let m = unsafe { memmap2::Mmap::map(&f).unwrap() }; let (w, t) = (put(&st, &p, b"x"), take(&st, &p)); println!("mapped: write {w:?}, take {t:?}, there {} {}", p.exists(), q.exists()); if t.is_err() { assert!(same(&p, &q)); } drop((m, f)); std::fs::remove_dir_all(&d).unwrap();
    }
}
