//! What Vortex did to the game: the list it keeps of every file it put into the Data folder, and the folder it keeps its mods in. Only looks, never writes.
use std::{collections::HashMap, path::{Path, PathBuf}};
#[path = "below.rs"]
mod below;
pub use below::{fill, find, real, Below};

/// The file name of Vortex's list for ordinary mods.
pub const LIST: &str = "vortex.deployment.json";
/// How Vortex puts files into the game. With `Move` the file itself is in Data, and the mod's folder has a note in its place that says where.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Method { #[default] Hardlink, Symlink, Move }
/// One file in Data that came from a mod.
#[derive(Clone, Debug, PartialEq)]
pub struct Put { /// the mod's folder below the staging folder
    pub source: String, /// when the mod's file was last changed, in milliseconds since 1970
    pub time: i64 }
#[derive(Clone, Debug, Default)]
pub struct Deployed { pub data: PathBuf, pub staging: PathBuf, pub method: Method, /// path below Data, as `norm` writes it -> which mod won it
    pub files: HashMap<String, Put> }
impl Deployed {
    /// None: no list there, or it can't be read.
    pub fn read(data: &Path) -> Option<Deployed> {
        let b = std::fs::read(data.join(LIST)).ok()?; let s = String::from_utf8_lossy(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)); let Json::Object(o) = parse(&s)? else { return None }; let text = |k: &str| match o.iter().find(|x| x.0 == k) { Some((_, Json::Text(t))) => Some(t.clone()), _ => None };
        let staging = PathBuf::from(text("stagingPath").filter(|s| !s.is_empty())?); let method = match text("deploymentMethod").unwrap_or_default() { m if m.starts_with("symlink") => Method::Symlink, m if m.starts_with("move") => Method::Move, _ => Method::Hardlink };
        let Some((_, Json::Array(v))) = o.iter().find(|x| x.0 == "files") else { return None }; let mut files = HashMap::new();
        for f in v { let Json::Object(f) = f else { continue }; let get = |k: &str| f.iter().find(|x| x.0 == k).map(|x| &x.1); let (Some(Json::Text(rel)), Some(Json::Text(source))) = (get("relPath"), get("source")) else { continue }; let target = match get("target") { Some(Json::Text(t)) if !t.is_empty() => format!("{t}\\"), _ => String::new() };
            files.insert(crate::norm(&format!("{target}{rel}")), Put { source: source.clone(), time: match get("time") { Some(Json::Number(n)) => *n as i64, _ => 0 } }); }
        Some(Deployed { data: data.into(), staging, method, files })
    }
    /// The folders of all mods that have at least one file in the game.
    pub fn mods(&self) -> Vec<String> { let mut v: Vec<String> = self.files.values().map(|p| p.source.clone()).collect::<std::collections::HashSet<_>>().into_iter().collect(); v.sort(); v }
    /// Whose file is in the game.
    pub fn owner(&self, f: &str) -> Option<&str> { self.files.get(&crate::norm(f)).map(|p| p.source.as_str()) }
}
/// The name of a mod without what Vortex or Nexus Mods add to its folder: `Name-164775-1-1-1764871289` and `Name 266 4.4.0 2026-12-04T04-21Z 8gJHTOXyw` are both `Name`. It stays the same when the mod is updated.
pub fn plain_name(folder: &str) -> String { parts_of(folder).0 }
/// That name, and the number of the mod on Nexus Mods.
fn parts_of(folder: &str) -> (String, Option<String>) {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // the newer form: number, version, day and time, a random word
    let w: Vec<&str> = folder.split(' ').collect(); if let Some(i) = w.iter().rposition(|x| { let b = x.as_bytes(); b.len() == 17 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && b[13] == b'-' && b[16] == b'Z' }) { if i + 2 == w.len() && i > 0 { let n = if i >= 3 && digits(w[i - 2]) { i - 2 } else if i >= 2 && digits(w[i - 1]) { i - 1 } else { i }; return (w[..n].join(" ").trim().to_string(), (n < i).then(|| w[n].to_string())); } }
    // the older form: number, version with dashes, seconds since 1970
    let p: Vec<&str> = folder.split('-').collect(); if p.len() >= 3 && digits(p[p.len() - 1]) && p[p.len() - 1].len() >= 9 { if let Some(i) = (1..p.len() - 1).find(|i| digits(p[*i]) && p[*i..].iter().all(|x| !x.contains(' ') && x.len() < 12)) { return (p[..i].join("-").trim().to_string(), Some(p[i].to_string())); } }
    (folder.trim().to_string(), None)
}
#[derive(Debug, PartialEq)]
pub(crate) enum Json { Object(Vec<(String, Json)>), Array(Vec<Json>), Text(String), Number(f64), Other }
/// A whole JSON text, or None when anything about it is wrong (Vortex may be writing it right now).
pub(crate) fn parse(s: &str) -> Option<Json> { let b = s.as_bytes(); let mut i = 0; let v = value(b, &mut i, 0)?; space(b, &mut i); (i == b.len()).then_some(v) }
fn space(b: &[u8], i: &mut usize) { while b.get(*i).is_some_and(|c| c.is_ascii_whitespace()) { *i += 1; } }
fn value(b: &[u8], i: &mut usize, deep: usize) -> Option<Json> {
    if deep > 64 { return None; } space(b, i);
    match *b.get(*i)? {
        b'{' => { *i += 1; let mut v = vec![]; space(b, i); if b.get(*i) == Some(&b'}') { *i += 1; return Some(Json::Object(v)); } loop { space(b, i); let k = string(b, i)?; space(b, i); if *b.get(*i)? != b':' { return None; } *i += 1; v.push((k, value(b, i, deep + 1)?)); space(b, i); match *b.get(*i)? { b',' => *i += 1, b'}' => { *i += 1; return Some(Json::Object(v)); } _ => return None } } }
        b'[' => { *i += 1; let mut v = vec![]; space(b, i); if b.get(*i) == Some(&b']') { *i += 1; return Some(Json::Array(v)); } loop { v.push(value(b, i, deep + 1)?); space(b, i); match *b.get(*i)? { b',' => *i += 1, b']' => { *i += 1; return Some(Json::Array(v)); } _ => return None } } }
        b'"' => string(b, i).map(Json::Text),
        _ => { let at = *i; while b.get(*i).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) { *i += 1; } let t = std::str::from_utf8(&b[at..*i]).ok()?; match t { "true" | "false" | "null" => Some(Json::Other), _ => t.parse().ok().map(Json::Number) } }
    }
}
fn string(b: &[u8], i: &mut usize) -> Option<String> {
    if *b.get(*i)? != b'"' { return None; } *i += 1; let mut o: Vec<u8> = vec![]; let hex = |i: usize| b.get(i..i + 4).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u16::from_str_radix(h, 16).ok());
    loop { match *b.get(*i)? { b'"' => { *i += 1; return String::from_utf8(o).ok(); }
        b'\\' => { let c = *b.get(*i + 1)?; *i += 2; match c { b'n' => o.push(b'\n'), b't' => o.push(b'\t'), b'r' => o.push(b'\r'), b'b' => o.push(8), b'f' => o.push(12), b'u' => { let mut u = vec![hex(*i)?]; *i += 4; if (0xd800..0xdc00).contains(&u[0]) && b.get(*i..*i + 2) == Some(b"\\u") { u.push(hex(*i + 2)?); *i += 6; } o.extend(String::from_utf16_lossy(&u).as_bytes()); } c => o.push(c) } }
        c => { o.push(c); *i += 1; } } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names() { for (a, b) in [("KS Hair-164775-1-1-1764871289", "KS Hair"), ("High Poly Head 266 4.4.0 2026-12-04T04-21Z 8gJHTOXyw", "High Poly Head"), ("NPC Studio Output", "NPC Studio Output"), ("Jenassa - DF-12345-1-0a-1700000000", "Jenassa - DF"), ("3DNPC-29194-4-5-4-1650000000", "3DNPC"), ("Mod 2-1", "Mod 2-1"), ("X-Men 2-0-5", "X-Men 2-0-5"), ("Bijin 2026-12-04T04-21Z abc", "Bijin")] { assert_eq!(plain_name(a), b, "{a}"); } }
    #[test] fn json() { assert_eq!(parse(r#" {"a":[1,-2.5e1,true,null],"b\"":"x\\y \u00e9 \ud83d\ude00"} "#), Some(Json::Object(vec![("a".into(), Json::Array(vec![Json::Number(1.0), Json::Number(-25.0), Json::Other, Json::Other])), ("b\"".into(), Json::Text("x\\y é 😀".into()))]))); for s in ["", "{", "[1,", "{\"a\":}", "\"x", "[1] 2", "{\"a\" 1}", "\"\\u12\""] { assert_eq!(parse(s), None, "{s}"); } }
}
