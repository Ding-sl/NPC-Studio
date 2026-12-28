//! The favorites list: a small text file beside the program. Parts are written as plugin name and id, so changing the load order does not matter; skin layers by their texture file.
use std::{fs, io, io::Write, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Like { /// plugin file name and the id inside it
    Part(String, u32), /// texture file
    Paint(String) }
impl Like {
    pub fn part(plugin: &str, id: u32) -> Like { Like::Part(plugin.trim().into(), id & 0xff_ffff) }
    pub fn paint(file: &str) -> Like { Like::Paint(crate::norm(file.trim())) }
    pub fn same(&self, o: &Like) -> bool { match (self, o) { (Like::Part(a, i), Like::Part(b, j)) => i == j && a.eq_ignore_ascii_case(b), (Like::Paint(a), Like::Paint(b)) => a == b, _ => false } }
}
const HEAD: &str = "# Your favorites in NPC Studio. One on each line: the plugin and id of a part, or the texture of a war paint or dirt layer. The name at the end is only there to read.";
pub const FILE: &str = "NPC Studio favorites.txt";
const SPARE: &str = "NPC Studio favorites (damaged).txt";

/// One line of the file. None: not something we wrote.
fn line(l: &str) -> Option<(Like, String)> {
    let mut p = l.split('|').map(|x| x.trim()); let kind = p.next()?; let name = |p: &mut dyn Iterator<Item = &str>| p.collect::<Vec<_>>().join(" ");
    match kind.to_ascii_lowercase().as_str() {
        "part" => { let (a, i) = (p.next().filter(|a| a.contains('.') && !a.chars().any(|c| c.is_control() || c == '\u{fffd}'))?, p.next().filter(|i| (1..=8).contains(&i.len()))?); Some((Like::part(a, u32::from_str_radix(i, 16).ok()?), name(&mut p))) }
        "paint" => { let f = p.next().filter(|f| f.to_ascii_lowercase().ends_with(".dds") && !f.chars().any(|c| c.is_control() || c == '\u{fffd}'))?; Some((Like::paint(f), name(&mut p))) }
        _ => None }
}
/// Everything readable in the file, and whether something in it was not.
pub fn parse(d: &[u8]) -> (Vec<(Like, String)>, bool) {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&d[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>()); // some editors save text like this
    let s = match d { [0xff, 0xfe, ..] => wide(u16::from_le_bytes), [0xfe, 0xff, ..] => wide(u16::from_be_bytes), _ => String::from_utf8_lossy(d).trim_start_matches('\u{feff}').to_string() };
    let (mut v, mut bad): (Vec<(Like, String)>, bool) = (vec![], false);
    for l in s.lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) { match line(l) { Some(x) => if !v.iter().any(|y| y.0.same(&x.0)) { v.push(x); }, None => bad = true } } (v, bad)
}
pub fn write(v: &[(Like, String)]) -> String {
    let mut s = format!("{HEAD}\r\n"); for (l, n) in v { let n: String = n.chars().map(|c| if c.is_control() || c == '|' { ' ' } else { c }).collect(); s += &match l { Like::Part(p, i) => format!("Part | {p} | {i:06X} | {n}\r\n"), Like::Paint(f) => format!("Paint | {f} | {n}\r\n") }; } s
}
/// The list, and the changes that are not on disk yet.
#[derive(Default)]
pub struct Likes { list: Vec<(Like, String)>, waiting: Vec<(Like, String, bool)>, dirs: Vec<PathBuf>, read: bool }
impl Likes {
    /// `dirs`: where the file belongs, then where it goes when that folder cannot be written.
    pub fn open(dirs: Vec<PathBuf>) -> Likes { let mut l = Likes { dirs, ..Default::default() }; let _ = l.load(); l }
    pub fn all(&self) -> impl Iterator<Item = &Like> { self.list.iter().map(|x| &x.0) }
    pub fn has(&self, l: &Like) -> bool { self.list.iter().any(|x| x.0.same(l)) }
    /// Something is not on disk yet, or the file could not be read.
    pub fn behind(&self) -> bool { !self.waiting.is_empty() || !self.read }
    /// Star or unstar, and save. The change counts even when saving fails: it is tried again with the next `save`.
    pub fn set(&mut self, l: Like, name: &str, on: bool) -> io::Result<()> { self.waiting.retain(|w| !w.0.same(&l)); self.waiting.push((l, name.trim().into(), on)); self.apply(); self.save() }
    fn apply(&mut self) { for (l, n, on) in &self.waiting { let at = self.list.iter().position(|x| x.0.same(l)); match (at, on) { (None, true) => self.list.push((l.clone(), n.clone())), (Some(i), false) => { self.list.remove(i); } _ => {} } } }
    /// The newest file there is: with two folders the older one is left over from when the other could not be written.
    fn newest(&self) -> Option<PathBuf> { let mut v: Vec<_> = self.dirs.iter().map(|d| d.join(FILE)).filter_map(|p| fs::metadata(&p).ok().map(|m| (m.modified().ok(), p))).collect(); v.sort_by(|a, b| b.0.cmp(&a.0)); v.into_iter().next().map(|x| x.1) }
    /// Read the file again and put our own unsaved changes on top. Returns the file when it holds something unreadable.
    fn load(&mut self) -> io::Result<Option<PathBuf>> {
        let Some(p) = self.newest() else { self.read = true; return Ok(None) }; let d = fs::read(&p).inspect_err(|_| self.read = false)?;
        let (v, bad) = parse(&d); self.list = v; self.apply(); self.read = true; Ok(bad.then_some(p))
    }
    /// Another copy of the program may have changed the file, so it is read again first. The old file stays until the new one is complete.
    pub fn save(&mut self) -> io::Result<()> {
        let bad = self.load()?; if self.waiting.is_empty() { return Ok(()); }
        if let Some(p) = bad { let to = p.with_file_name(SPARE); let to = if to.exists() { self.dirs.last().map(|d| d.join(SPARE)).filter(|t| !t.exists()).unwrap_or(to) } else { to }; if !to.exists() { fs::copy(&p, to)?; } }
        let text = write(&self.list); let mut r = Err(io::Error::other("no folder")); for d in &self.dirs { r = put(d, &text); if r.is_ok() { break; } }
        if r.is_ok() { self.waiting.clear(); } r
    }
}
fn put(dir: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?; let (to, new) = (dir.join(FILE), dir.join(format!("{FILE}.new")));
    let r = (|| { let mut f = fs::File::create(&new)?; f.write_all(text.as_bytes())?; f.sync_all()?; drop(f); if fs::read(&new)? != text.as_bytes() { return Err(io::Error::other("the new file is not complete")); } fs::rename(&new, &to) })();
    if r.is_err() { let _ = fs::remove_file(&new); } r
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("npcs-likes-{}-{n}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
    #[test] fn kept_between_runs() {
        let d = dir("runs"); let mut l = Likes::open(vec![d.clone()]); assert!(!l.behind()); l.set(Like::part("KS Hairdo's.esp", 0xD62), "Amira", true).unwrap(); l.set(Like::paint("Textures/Actors\\Paint_01.DDS"), "Style 01", true).unwrap(); l.set(Like::part("Off.esp", 7), "", true).unwrap();
        let mut l = Likes::open(vec![d.clone()]); assert_eq!(l.all().count(), 3); assert!(l.has(&Like::part("ks hairdo's.ESP", 0xD62)) && l.has(&Like::paint("textures\\actors\\paint_01.dds")));
        l.set(Like::part("KS HAIRDO'S.esp", 0xD62), "", false).unwrap(); let l = Likes::open(vec![d.clone()]); assert_eq!(l.all().count(), 2); assert!(l.has(&Like::part("Off.esp", 7))); assert!(!d.join(format!("{FILE}.new")).exists()); let _ = fs::remove_dir_all(d);
    }
    #[test] fn a_damaged_file_keeps_what_is_readable() {
        let d = dir("bad"); let raw = b"Part | A.esp | 000801 | One\r\nPart | B.esp | zz\r\n\x00\xff\x13garbage\r\npart|C.esm|12\r\n".to_vec(); fs::write(d.join(FILE), &raw).unwrap();
        let mut l = Likes::open(vec![d.clone()]); assert_eq!(l.all().count(), 2); assert_eq!(fs::read(d.join(FILE)).unwrap(), raw, "only looking changes nothing");
        l.set(Like::part("D.esp", 1), "", true).unwrap(); assert_eq!(fs::read(d.join(SPARE)).unwrap(), raw); let (v, bad) = parse(&fs::read(d.join(FILE)).unwrap()); assert!(v.len() == 3 && !bad); let _ = fs::remove_dir_all(d);
    }
    #[test] fn a_folder_that_cannot_be_written() {
        let d = dir("back"); let main = d.join("file"); fs::write(&main, "not a folder").unwrap(); let back = d.join("user"); // creating anything inside a file fails, also for an administrator
        let mut l = Likes::open(vec![main.clone(), back.clone()]); l.set(Like::part("A.esp", 1), "", true).unwrap(); assert!(back.join(FILE).exists()); assert_eq!(Likes::open(vec![main.clone(), back.clone()]).all().count(), 1);
        let mut l = Likes::open(vec![main]); assert!(l.set(Like::part("A.esp", 1), "", true).is_err()); assert!(l.behind() && l.all().count() == 1); let _ = fs::remove_dir_all(d);
    }
    #[test] fn a_locked_file_is_never_replaced_by_an_empty_list() {
        let d = dir("lock"); fs::create_dir(d.join(FILE)).unwrap(); // reading a folder fails the way reading a locked file does
        let mut l = Likes::open(vec![d.clone(), d.join("user")]); assert!(l.behind()); assert!(l.set(Like::part("New.esp", 2), "", true).is_err()); assert!(!d.join("user").join(FILE).exists());
        fs::remove_dir(d.join(FILE)).unwrap(); fs::write(d.join(FILE), "Part | Old.esp | 1 |").unwrap(); l.save().unwrap(); assert!(!l.behind()); assert_eq!(Likes::open(vec![d.clone()]).all().count(), 2); let _ = fs::remove_dir_all(d);
    }
    #[test] fn two_programs_at_once() {
        let d = dir("two"); let (mut a, mut b) = (Likes::open(vec![d.clone()]), Likes::open(vec![d.clone()])); a.set(Like::part("A.esp", 1), "", true).unwrap(); b.set(Like::part("B.esp", 2), "", true).unwrap(); a.set(Like::part("C.esp", 3), "", true).unwrap(); assert_eq!(a.all().count(), 3); let _ = fs::remove_dir_all(d);
    }
    #[test] fn other_text_formats() { let s = "Part | Skyrim.esm | 0A042C | x\r\n"; let mut w = vec![0xff, 0xfe]; for u in s.encode_utf16() { w.extend(u.to_le_bytes()); } for d in [w, [b"\xef\xbb\xbf".as_slice(), s.as_bytes()].concat()] { assert_eq!(parse(&d), (vec![(Like::part("Skyrim.esm", 0xA042C), "x".into())], false)); } }
}
