//! Letters the program's own typeface does not have: Chinese, Japanese, Korean, Thai and others. They come from the fonts of Windows, and only when a name needs them.
use super::*;

/// A kind of writing, its letters, and the font files that have them, best first, with the place of the font inside the file.
type Script = (&'static str, fn(u32) -> bool, &'static [(&'static str, u32)]);
/// Japanese comes before Chinese: the two share many characters but draw some differently, and only Japanese also has kana.
const SCRIPTS: [Script; 5] = [
    ("japanese", |c| matches!(c, 0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9f), &[("meiryo.ttc", 0), ("YuGothR.ttc", 0), ("YuGothM.ttc", 0), ("msgothic.ttc", 0), ("fonts-japanese-gothic.ttf", 0), ("droid/DroidSansFallbackFull.ttf", 0)]),
    ("korean", |c| matches!(c, 0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7af), &[("malgun.ttf", 0), ("gulim.ttc", 0), ("droid/DroidSansFallbackFull.ttf", 0), ("wqy/wqy-zenhei.ttc", 0)]),
    ("chinese", |c| matches!(c, 0x2e80..=0x303f | 0x3100..=0x312f | 0x31a0..=0x31bf | 0x3400..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xff65 | 0x20000..=0x3ffff), &[("msyh.ttc", 0), ("msyh.ttf", 0), ("msjh.ttc", 0), ("simsun.ttc", 0), ("wqy/wqy-zenhei.ttc", 0)]),
    ("thai", |c| matches!(c, 0xe00..=0xeff), &[("LeelawUI.ttf", 0), ("leelawui.ttf", 0), ("tahoma.ttf", 0), ("freefont/FreeSerif.ttf", 0)]),
    ("other", |c| matches!(c, 0x530..=0xdff | 0xf00..=0x10ff | 0x1200..=0x1cff | 0x2c00..=0x2ddf | 0xa640..=0xa6ff | 0xfb00..=0xfefe), &[("segoeui.ttf", 0), ("tahoma.ttf", 0), ("arial.ttf", 0), ("dejavu/DejaVuSans.ttf", 0)])];

#[derive(Default)]
pub struct Letters { seen: [bool; SCRIPTS.len()], more: Vec<(String, Arc<FontData>)>, new: bool }
impl Letters {
    /// Look at text that is going to be shown.
    pub fn need(&mut self, t: &str) {
        if t.is_ascii() { return; }
        for c in t.chars().filter(|c| *c as u32 > 0x52f) { for (i, (_, is, _)) in SCRIPTS.iter().enumerate() { if !self.seen[i] && is(c as u32) { self.seen[i] = true; self.new = true; } } }
    }
    pub fn need_all<'a>(&mut self, v: impl IntoIterator<Item = &'a str>) { for t in v { self.need(t); } }
    /// True when fonts were added and the window has to be told.
    pub fn renew(&mut self) -> bool {
        if !std::mem::take(&mut self.new) { return false; } self.more.clear(); let dirs = folders();
        for (i, (name, _, files)) in SCRIPTS.iter().enumerate() { if !self.seen[i] { continue; }
            let found = files.iter().find_map(|(f, n)| dirs.iter().find_map(|d| std::fs::read(d.join(f)).ok()).filter(|b| b.len() > 1000).map(|b| (f, FontData { index: *n, ..FontData::from_owned(b) })));
            match found { Some((f, d)) => { log(&format!("letters: {name} from {f}")); self.more.push((name.to_string(), Arc::new(d))); } None => log(&format!("letters: no font for {name}")) } }
        !self.more.is_empty()
    }
    pub fn more(&self) -> &[(String, Arc<FontData>)] { &self.more }
}
fn folders() -> Vec<PathBuf> {
    #[cfg(windows)] { let mut v = vec![PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts")]; if let Some(p) = std::env::var_os("LOCALAPPDATA") { v.push(PathBuf::from(p).join("Microsoft\\Windows\\Fonts")); } v }
    #[cfg(not(windows))] { vec!["/usr/share/fonts/truetype".into()] }
}
#[cfg(test)]
#[test]
fn letters_are_told_apart() {
    let on = |t: &str| { let mut l = Letters::default(); l.need(t); SCRIPTS.iter().zip(l.seen).filter(|x| x.1).map(|x| x.0.0).collect::<Vec<_>>() };
    assert!(on("Brynjólfur Łukasz Čapek Şahin").is_empty() && on("Лидия Λυδία").is_empty()); assert_eq!(on("莉迪亞"), ["chinese"]); assert_eq!(on("リディア"), ["japanese"]); assert_eq!(on("리디아"), ["korean"]); assert_eq!(on("ลิเดีย"), ["thai"]); assert_eq!(on("לידיה ليديا"), ["other"]);
}
