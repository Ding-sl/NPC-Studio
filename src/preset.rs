//! RaceMenu presets (.jslot): what a preset asks for, and the finished face it makes for someone.
//! A preset names its parts, colors, skin layers, the game's own sliders, RaceMenu's extra sliders and the sculpting; together they are baked into a face file like the ones mods ship.
use crate::{esp::*, face::*, nif::{Nif, Shape}, rooted, save::{tidy, Store}, scene::{base_loc_plain, bare, Moved}, setup::Game, text, vfs::Vfs};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc};

// ---- the file ----
#[derive(Clone, Debug, PartialEq)]
pub enum Json { Null, Bool(bool), Num(f64), Str(String), List(Vec<Json>), Map(Vec<(String, Json)>) }
impl Json {
    pub fn parse(s: &str) -> Option<Json> { let mut p = Reader { b: s.trim_start_matches('\u{feff}').as_bytes(), i: 0 }; let v = p.value(0)?; p.space(); (p.i == p.b.len()).then_some(v) }
    pub fn get(&self, k: &str) -> &Json { match self { Json::Map(m) => m.iter().find(|x| x.0 == k).map(|x| &x.1).unwrap_or(&Json::Null), _ => &Json::Null } }
    pub fn list(&self) -> &[Json] { match self { Json::List(v) => v, _ => &[] } }
    pub fn num(&self) -> Option<f64> { match self { Json::Num(n) => Some(*n), _ => None } }
    pub fn str(&self) -> &str { match self { Json::Str(s) => s, _ => "" } }
}
struct Reader<'a> { b: &'a [u8], i: usize }
impl Reader<'_> {
    fn space(&mut self) { while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) { self.i += 1; } }
    fn eat(&mut self, c: u8) -> bool { self.space(); let y = self.b.get(self.i) == Some(&c); self.i += y as usize; y }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> { self.b[self.i..].starts_with(w.as_bytes()).then(|| { self.i += w.len(); v }) }
    fn value(&mut self, deep: usize) -> Option<Json> {
        if deep > 64 { return None; } self.space();
        match *self.b.get(self.i)? {
            b'{' => { self.i += 1; let mut m = vec![]; if self.eat(b'}') { return Some(Json::Map(m)); } loop { self.space(); let k = self.string()?; if !self.eat(b':') { return None; } m.push((k, self.value(deep + 1)?)); if self.eat(b'}') { return Some(Json::Map(m)); } if !self.eat(b',') { return None; } } }
            b'[' => { self.i += 1; let mut v = vec![]; if self.eat(b']') { return Some(Json::List(v)); } loop { v.push(self.value(deep + 1)?); if self.eat(b']') { return Some(Json::List(v)); } if !self.eat(b',') { return None; } } }
            b'"' => self.string().map(Json::Str), b't' => self.word("true", Json::Bool(true)), b'f' => self.word("false", Json::Bool(false)), b'n' => self.word("null", Json::Null),
            _ => { let a = self.i; while self.b.get(self.i).is_some_and(|c| matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')) { self.i += 1; } std::str::from_utf8(&self.b[a..self.i]).ok()?.parse().ok().map(Json::Num) }
        }
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') { return None; } self.i += 1; let mut o: Vec<u8> = vec![];
        loop { let c = *self.b.get(self.i)?; self.i += 1; match c { b'"' => return String::from_utf8(o).ok(),
            b'\\' => { let e = *self.b.get(self.i)?; self.i += 1; match e { b'n' => o.push(b'\n'), b't' => o.push(b'\t'), b'r' => o.push(b'\r'), b'b' | b'f' => {},
                b'u' => { let mut n = self.hex()?; if (0xd800..0xdc00).contains(&n) && self.b[self.i..].starts_with(b"\\u") { self.i += 2; n = 0x10000 + ((n - 0xd800) << 10) + self.hex()?.checked_sub(0xdc00)?; } o.extend(char::from_u32(n).unwrap_or('?').to_string().bytes()); } e => o.push(e) } }
            c => o.push(c) } }
    }
    fn hex(&mut self) -> Option<u32> { let s = self.b.get(self.i..self.i + 4)?; self.i += 4; u32::from_str_radix(std::str::from_utf8(s).ok()?, 16).ok() }
}

/// What a preset file says. Records are named by plugin and id, because load orders differ.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preset {
    pub parts: Vec<(String, u32)>, pub weight: f32, pub hair: Option<[u8; 3]>, pub head_tex: Option<(String, u32)>, pub sliders: Vec<f32>, pub shapes: Option<[u32; 4]>,
    /// skin layers: texture, color, strength
    pub layers: Vec<(String, [u8; 3], f32)>, /// RaceMenu's extra sliders
    pub custom: Vec<(String, f32)>, /// sculpting: the shape file of a part, and how far each point was moved
    pub sculpt: Vec<(String, Vec<(usize, [f32; 3])>)>, /// the race whose war paints it lists, for when its head is not here to tell
    pub paints: String }
pub const EXT: &str = ".jslot";
fn named(s: &str) -> Option<(String, u32)> { let (p, i) = s.rsplit_once('|')?; Some((p.trim().to_string(), u32::from_str_radix(i.trim().trim_start_matches("0x"), 16).ok()? & 0xff_ffff)).filter(|x| !x.0.is_empty()) }
pub fn parse(d: &[u8]) -> Option<Preset> {
    // names in it can come from any Windows code page
    let j = Json::parse(&std::str::from_utf8(d).map(|s| s.to_string()).unwrap_or_else(|_| d.iter().map(|c| *c as char).collect()))?; let whole = |v: &Json| v.num().map(|n| if n < 0.0 { n as i64 as u32 } else { n as u32 }); let small = |v: &Json| v.num().map(|n| n as f32).filter(|n| n.is_finite());
    let (a, m) = (j.get("actor"), j.get("morphs")); if !matches!(m, Json::Map(_)) || j.get("headParts").list().is_empty() { return None; }
    // older files number the plugins and use that number in the ids
    let mods: HashMap<u32, &str> = j.get("mods").list().iter().filter_map(|x| Some((whole(x.get("index"))?, x.get("name").str()))).collect();
    let old = |id: u32| { let light = id >> 24 == 0xfe; mods.get(&if light { id >> 12 } else { id >> 24 }).map(|n| (n.to_string(), id & if light { 0xfff } else { 0xff_ffff })) };
    let mut p = Preset { weight: small(a.get("weight")).unwrap_or(50.0).clamp(0.0, 100.0), hair: whole(a.get("hairColor")).map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]), head_tex: named(a.get("headTexture").str()), ..Default::default() };
    p.parts = j.get("headParts").list().iter().filter_map(|x| named(x.get("formIdentifier").str()).or_else(|| old(whole(x.get("formId"))?))).collect();
    p.paints = j.get("tintInfo").list().iter().filter_map(|t| { let f = t.get("texture").str().to_ascii_lowercase(); let f = f.rsplit('\\').next()?; let f = &f[f.find("head")? + 4..]; f.find("warpaint").map(|i| f[..i].trim_matches('_').to_string()).filter(|r| !r.is_empty() && r != "human") }).next().unwrap_or_default();
    for t in j.get("tintInfo").list() { let Some(c) = whole(t.get("color")) else { continue }; let s = (c >> 24) as f32 / 255.0; if s > 0.0 && !t.get("texture").str().is_empty() { p.layers.push((rooted("textures", t.get("texture").str()), [(c >> 16) as u8, (c >> 8) as u8, c as u8], s)); } }
    let d = m.get("default"); p.sliders = d.get("morphs").list().iter().map(|v| small(v).filter(|v| v.abs() < 1e6).unwrap_or(0.0)).take(19).collect();
    if let [a, b, c, d] = d.get("presets").list().iter().map(|v| whole(v).filter(|v| *v != 255).unwrap_or(u32::MAX)).collect::<Vec<_>>()[..] { p.shapes = Some([a, b, c, d]); }
    p.custom = m.get("custom").list().iter().filter_map(|x| Some((x.get("name").str().to_string(), small(x.get("value")).filter(|v| *v != 0.0 && v.abs() < 1000.0)?))).collect();
    let by = m.get("sculptDivisor").num().filter(|d| *d > 0.0).unwrap_or(1.0);
    p.sculpt = m.get("sculpt").list().iter().map(|h| (rooted("meshes", h.get("host").str()), h.get("data").list().iter().filter_map(|v| { let n: Vec<f64> = v.list().iter().filter_map(|x| x.num()).collect(); let &[i, x, y, z] = n.as_slice() else { return None }; let q = [x, y, z].map(|v| (v / by) as f32); (i >= 0.0 && q.iter().all(|v| v.abs() < 1000.0)).then_some((i as usize, q)) }).collect::<Vec<_>>())).filter(|h| !h.1.is_empty()).collect();
    Some(p)
}

// ---- RaceMenu's extra sliders ----
/// What a slider does below and above zero; or, for one that counts, the word before the number.
#[derive(Clone, Debug, PartialEq)]
enum Slide { Two(String, String), Count(String) }
const DIR: &str = "meshes\\actors\\character\\facegenmorphs\\";
/// The sliders and shape files that RaceMenu and mods for it add.
#[derive(Default)]
pub struct Sliders { /// race -> its slider lists, each for men and women
    races: HashMap<String, Vec<Arc<[HashMap<String, Slide>; 2]>>>, /// shape file of a part -> more shape files for it
    more: HashMap<String, Vec<String>> }
fn pairs(s: &str) -> impl Iterator<Item = (String, Vec<String>)> + '_ { s.trim_start_matches('\u{feff}').lines().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(['#', '['])).filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim().to_ascii_lowercase(), b.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())) }
fn sliders(s: &str) -> [HashMap<String, Slide>; 2] {
    let mut o: [HashMap<String, Slide>; 2] = Default::default(); let mut sex = 0; let word = |s: &str| if s.eq_ignore_ascii_case("none") { String::new() } else { s.to_ascii_lowercase() };
    for l in s.lines() { let l = l.trim().to_ascii_lowercase(); if l.starts_with("[female") { sex = 1; } else if l.starts_with("[male") { sex = 0; } for (n, v) in pairs(&l) { let [_, kind, a, rest @ ..] = v.as_slice() else { continue }; let k = if kind.starts_with("slider") { let Some(b) = rest.first() else { continue }; Slide::Two(word(a), word(b)) } else if kind.starts_with("preset") { Slide::Count(word(a)) } else { continue }; o[sex].entry(n).or_insert(k); } } o
}
impl Sliders {
    pub fn read(v: &Vfs, order: &[String]) -> Sliders {
        let mut o = Sliders::default(); let file = |p: String| v.read(&p).map(|b| text(&b));
        for p in order { let dir = format!("{DIR}{}\\", p.to_ascii_lowercase());
            if let Some(s) = file(format!("{dir}morphs.ini")) { for (a, v) in pairs(&s) { if a.starts_with("extension") && v.len() > 1 { let e = o.more.entry(rooted("meshes", &v[0])).or_default(); for x in &v[1..] { let x = crate::norm(&format!("{DIR}morphs\\{x}")); if !e.contains(&x) { e.push(x); } } } } }
            if let Some(s) = file(format!("{dir}races.ini")) { let mut read: HashMap<String, Arc<[HashMap<String, Slide>; 2]>> = HashMap::new(); for (race, v) in pairs(&s) { for x in v { let f = match x.strip_prefix(':') { Some(x) => format!("{DIR}{x}"), None => format!("{dir}{x}") }; if !read.contains_key(&f) { let Some(s) = file(f.clone()) else { continue }; read.insert(f.clone(), Arc::new(sliders(&s))); } o.races.entry(race.clone()).or_default().push(read[&f].clone()); } } } }
        o
    }
    /// Shape changes, by name, that these slider values stand for; and how many of them are not known here.
    fn morphs(&self, race: &[&str], female: bool, v: &[(String, f32)]) -> (Vec<(String, f32)>, usize) {
        let sets = race.iter().find_map(|r| self.races.get(&r.to_ascii_lowercase())); let (mut o, mut lost) = (vec![], 0);
        for (n, x) in v { let n = n.to_ascii_lowercase(); let s = match sets { Some(s) => s.iter().find_map(|m| m[female as usize].get(&n)), None => { let mut r: Vec<&String> = self.races.keys().collect(); r.sort(); r.into_iter().find_map(|r| self.races[r].iter().find_map(|m| m[female as usize].get(&n))) } };
            match s { None => lost += 1, Some(Slide::Count(w)) => if *x >= 1.0 && !w.is_empty() { o.push((format!("{w}{}", *x as u32), 1.0)); }, Some(Slide::Two(a, b)) => { let w = if *x < 0.0 { a } else { b }; if !w.is_empty() { o.push((w.clone(), x.abs())); } } } } (o, lost)
    }
}

// ---- the face ----
/// A face made from a preset, in the form in which mods ship faces.
#[derive(Debug, PartialEq)]
pub struct Made { /// the name of the face file
    pub file: String, pub mesh: Blob, pub skin: Blob }
/// A finished file that waits for Save: in memory, or in the temporary folder when many people were changed at once. That one goes away with it.
#[derive(Debug, PartialEq)]
pub enum Blob { Here(Vec<u8>), Aside(PathBuf, usize) }
impl Blob {
    pub fn read(&self) -> Option<Vec<u8>> { match self { Blob::Here(b) => Some(b.clone()), Blob::Aside(p, n) => std::fs::read(p).ok().filter(|b| b.len() == *n) } }
    /// Out of memory, when there is a place for it.
    pub fn put_aside(&mut self) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); let Blob::Here(b) = self else { return }; let d = std::env::temp_dir().join(format!("NPC Studio {} faces", std::process::id())); let p = d.join(N.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string());
        let fine = std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&p, &*b)).is_ok() && std::fs::metadata(&p).is_ok_and(|m| m.len() == b.len() as u64); if fine { let n = b.len(); *self = Blob::Aside(p, n); } else { let _ = std::fs::remove_file(&p); } }
}
impl Drop for Blob { fn drop(&mut self) { if let Blob::Aside(p, _) = self { let _ = std::fs::remove_file(&*p); if let Some(d) = p.parent() { let _ = std::fs::remove_dir(d); } } } }
/// One preset on someone: the look, the finished files, and what could not be used, in words.
pub struct Worn { pub look: Npc, /// the record the look was laid over
    pub loc: Loc, pub made: Made, pub left: Vec<String> }
/// A preset file that can be chosen.
#[derive(Clone, Debug)]
pub struct Found { pub name: String, pub path: PathBuf, pub preset: Arc<Preset>, pub female: Option<bool>, /// the race it was made for
    pub race: Option<Key> }
/// The name of a preset from what is remembered about a chosen face, when it is one.
pub fn name_of(from: &str) -> Option<&str> { from.len().checked_sub(EXT.len()).filter(|i| from.is_char_boundary(*i) && from[*i..].eq_ignore_ascii_case(EXT)).map(|i| &from[..i]) }
fn key(db: &Db, r: &(String, u32)) -> Option<Key> { let i = db.plugin_index(&r.0)?; Some(Key { plugin: i, id: if db.plugins[i as usize].light { r.1 & 0xfff } else { r.1 } }) }
fn part(db: &Db, r: &(String, u32)) -> Option<HeadPart> { head_part(db, key(db, r)?) }
fn races(db: &Db, h: &HeadPart) -> Vec<Key> { if !h.races.is_some() { return vec![]; } db.winner(h.races).map(|(_, l)| subs(&db.data(l)).iter().filter(|s| &s.0 == b"LNAM").map(|s| db.resolve(l.plugin, u32le(s.1))).collect()).unwrap_or_default() }
/// Man or woman? The parts say so; if they are all missing, the names of the skin layers do.
fn sex(db: &Db, p: &Preset) -> Option<bool> {
    let mut n = 0i32; for h in p.parts.iter().filter_map(|r| part(db, r)) { match h.flags & 6 { 2 => n -= 1, 4 => n += 1, _ => {} } } if n != 0 { return Some(n > 0); }
    for l in &p.layers { let f = l.0.rsplit('\\').next().unwrap_or(""); if f.starts_with("female") { n += 1; } else if f.starts_with("male") { n -= 1; } } (n != 0).then_some(n > 0)
}
fn made_for(db: &Db, p: &Preset) -> Option<Key> { let mut v: Vec<Vec<Key>> = p.parts.iter().filter_map(|r| part(db, r)).filter(|h| h.kind == 1).map(|h| races(db, &h)).filter(|r| !r.is_empty()).collect(); v.sort_by_key(|r| r.len()); let Some(v) = v.first() else { return (!p.paints.is_empty()).then(|| db.find(b"RACE", &format!("{}Race", p.paints))).flatten() }; v.iter().find(|r| !db.edid(**r).to_ascii_lowercase().contains("vampire")).or(v.first()).copied() }
/// Every preset the game's RaceMenu would list.
pub fn find(g: &Game) -> Vec<Found> {
    use rayon::prelude::*; let mut v: Vec<Found> = g.vfs.files("skse\\plugins\\chargen").into_par_iter().filter(|f| f.0.ends_with(EXT)).filter_map(|(_, path)| read(&g.db, &path)).collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.path.cmp(&b.path))); v
}
pub fn read(db: &Db, path: &Path) -> Option<Found> { if std::fs::metadata(path).is_ok_and(|m| m.len() > 64 << 20) { return None; } let p = parse(&std::fs::read(path).ok()?)?; let name: String = path.file_stem()?.to_string_lossy().chars().map(|c| if c == '|' || c.is_control() { ' ' } else { c }).collect(); Some(Found { name: name.trim().into(), path: path.into(), female: sex(db, &p), race: made_for(db, &p), preset: Arc::new(p) }) }
/// The head a race and sex wear by themselves: how many points it has. Faces of people and of beasts cannot be exchanged.
pub fn head_size(g: &Game, c: &Cache, race_: Key, female: bool) -> Option<usize> { let r = race(&g.db, race_)?; r.sex[female as usize].parts.iter().filter_map(|p| head_part(&g.db, p.1)).filter(|h| h.kind == 1).find_map(|h| Some(c.tri(&g.vfs, &h.tris[2])?.verts.len())) }
pub fn fits(g: &Game, c: &Cache, f: &Found, race_: Key, female: bool) -> bool { f.female.is_none_or(|x| x == female) && f.race.is_none_or(|r| r == race_ || head_size(g, c, r, female) == head_size(g, c, race_, female)) }
fn and(v: &[String]) -> String { match v { [] => String::new(), [a] => a.clone(), [a @ .., b] => format!("{} and {b}", a.join(", ")) } }
/// A file that RaceMenu's export left beside the preset: the finished head (nif) or its skin (dds). Not one from before the preset was changed.
fn beside(g: &Game, f: &Found, ext: &str) -> Option<Vec<u8>> {
    let name = format!("{}.{ext}", f.path.file_stem()?.to_string_lossy()); let dir = f.path.parent()?; let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let p = [dir.parent().map(|d| d.join(&name)), Some(dir.join(&name)), g.vfs.source(&crate::norm(&format!("skse\\plugins\\chargen\\{name}")))].into_iter().flatten().find(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))?;
    if let (Some(a), Some(b)) = (time(&p), time(&f.path)) { if b.duration_since(a).is_ok_and(|d| d.as_secs() > 600) { return None; } } std::fs::read(p).ok()
}
/// The same points in the same order? Mods ship parts with other texture positions, and tools sort triangles.
fn same_mesh(a: &Shape, b: &Shape, named: bool) -> bool {
    let near = || a.uv.iter().zip(&b.uv).filter(|(a, b)| (0..2).all(|i| (a[i] - b[i]).abs() < 0.02)).count(); a.pos.len() == b.pos.len() && b.pos.iter().flatten().all(|v| v.is_finite() && v.abs() < 1000.0) && (a.tris == b.tris || (named && near() * 2 > a.pos.len()))
}
/// Give the pieces the shape of a finished head. `plain`: where their points were before any sliders. Parts that head does not have move along with the skin under them.
fn shape_from(h: &mut crate::scene::Head, plain: &[Vec<[f32; 3]>], n: &Nif) -> bool {
    let is_head = |p: &crate::scene::Piece| p.part.as_ref().is_some_and(|q| q.kind == 1); let Some(i) = h.pieces.iter().position(is_head) else { return false };
    let find = |p: &crate::scene::Piece| { let named = |s: &&Shape| s.name.eq_ignore_ascii_case(&p.shape.name); n.shapes.iter().filter(named).find(|s| same_mesh(&p.shape, s, true)).or_else(|| n.shapes.iter().filter(|_| (2..=6).contains(&kind_of(p))).find(|s| same_mesh(&p.shape, s, false))) };
    let Some(at) = find(&h.pieces[i]) else { return false };
    let skin = Moved::new(&h.pieces[i].shape, &plain[i], &at.pos);
    for (j, p) in h.pieces.iter_mut().enumerate() { if let Some(s) = find(p) { p.shape.pos = s.pos.clone(); continue; } let kind = kind_of(p); if ![2, 4, 5, 6].contains(&kind) { continue; } p.shape.pos.clone_from(&plain[j]);
        if kind == 2 && n.shapes.iter().any(|e| Moved::eyes(&mut p.shape, e)) { continue; } skin.carry(&mut p.shape, kind != 2); }
    true
}
fn kind_of(p: &crate::scene::Piece) -> u32 { p.part.as_ref().map_or(0, |q| q.kind) }
const KINDS: [&str; 7] = ["", "head", "eyes", "hair", "beard", "scars", "eyebrows"];

/// Make the face of a preset for one person. They stay who they are: race, name, body and gear are not touched.
pub fn wear(g: &Game, c: &Cache, st: &Store, s: &Sliders, k: Key, f: &Found) -> Result<Worn, String> {
    let (db, p) = (&g.db, &*f.preset); let loc = base_loc_plain(db, st, k).ok_or("This person could not be opened.")?; let now = npc_from(db, k, loc); let female = now.female; let mut left: Vec<String> = vec![];
    if !fits(g, c, f, now.race, female) { return Err(if f.female.is_some_and(|x| x != female) { format!("This preset is for a {}.", if female { "man" } else { "woman" }) } else { "This preset is for a race with another head.".into() }); }
    // people of another race get the face as it was made, on their own body
    let own = race(db, now.race).ok_or("This person has no race.")?; let r = f.race.filter(|r| *r != now.race && !p.parts.iter().filter_map(|x| part(db, x)).any(|h| h.kind == 1 && allowed(db, &h, now.race))).and_then(|r| race(db, r)).unwrap_or_else(|| own.clone());
    let mut n = Npc { race: r.key, parts: vec![], sliders: p.sliders.clone(), presets: p.shapes, tints: vec![], weight: p.weight, face_tex: NONE, ..now.clone() }; tidy(&mut n);
    // ---- parts ----
    let mut off: Vec<String> = vec![]; let mut lost = false; let mut hold: Vec<HeadPart> = vec![];
    for x in &p.parts { match part(db, x) {
        None => { let there = db.plugin_index(&x.0).is_some(); if !there && !off.iter().any(|o| o.eq_ignore_ascii_case(&x.0)) { off.push(x.0.clone()); } lost = true; }
        Some(h) => { let sexed = h.flags & 6 == 0 || h.flags & if female { 4 } else { 2 } != 0; if !sexed || !(allowed(db, &h, r.key) || allowed(db, &h, now.race)) || h.flags & 8 != 0 { continue; } if h.model.is_empty() || h.model == "meshes\\" || c.nif(&g.vfs, &h.model).is_some() { hold.push(h); } else { lost = true; let q = &db.plugins[h.key.plugin as usize].name; if !off.contains(q) { off.push(q.clone()); } } } } }
    let hold_head = hold.iter().any(|h| h.kind == 1) || p.parts.iter().filter_map(|x| part(db, x)).any(|h| h.kind == 1); for h in hold { if h.kind == 0 || !n.parts.iter().any(|k| head_part(db, *k).is_some_and(|q| q.kind == h.kind)) { n.parts.push(h.key); } }
    if lost { // what is missing stays as it was on this person, so nobody goes bald
        let have: Vec<u32> = n.parts.iter().filter_map(|k| head_part(db, *k)).map(|h| h.kind).collect(); let mut kept = vec![]; for h in now.parts.iter().filter_map(|k| head_part(db, *k)) { if (2..=6).contains(&h.kind) && h.kind != 5 && h.flags & 8 == 0 && !have.contains(&h.kind) && !kept.contains(&h.kind) && c.nif(&g.vfs, &h.model).is_some() { if h.kind != 4 { kept.push(h.kind); n.parts.push(h.key); } } }
        let what: Vec<String> = kept.iter().map(|k| KINDS[*k as usize].to_string()).collect(); let these = if off.is_empty() { "mods you don't have".to_string() } else { format!("{} you don't have ({})", if off.len() == 1 { "a mod" } else { "mods" }, off.join(", ")) };
        if !hold_head { left.push(format!("This preset was made for a head from {these}. Without it the face looks different.")); } else { left.push(if what.is_empty() { format!("A few of its parts are from {these} and were left out.") } else { format!("The {} of this preset {} from {these}, so this person keeps their own.", and(&what), if what.len() == 1 && kept == [3] { "is" } else { "are" }) }); }
    }
    if let Some(t) = p.head_tex.as_ref().and_then(|t| key(db, t)).filter(|t| texset(db, *t).is_some()) { n.face_tex = t; }
    // ---- colors ----
    let tint = p.hair.map(|h| h.map(|v| v as f32 / 255.0)); if let Some(h) = tint { if let Some(k) = nearest(db, &r.sex[female as usize].hair_colors, h) { n.hair_color = k; } }
    let mut extra: Vec<(String, Tint)> = vec![]; let mut dark = 0;
    for (file, col, v) in &p.layers { let t = Tint { index: 0, color: [col[0], col[1], col[2], 0], value: ((*v * 100.0).round() / 100.0).max(0.01), /* as finely as a plugin can say it */ preset: -1 };
        match r.sex[female as usize].tints.iter().find(|m| m.file == *file && !n.tints.iter().any(|t| t.index == m.index)) { Some(m) => n.tints.push(Tint { index: m.index, ..t }), None => if c.mask(&g.vfs, file).is_some() { extra.push((file.clone(), t)); } else { dark += 1; } } }
    n.qnam = skin_color(&n, &r).or(now.qnam);
    // ---- shape ----
    let mut h = bare(g, c, &n, &r).ok_or("Its head could not be built.")?; if let Some(t) = tint { for x in h.pieces.iter_mut().filter(|x| x.kind == crate::scene::Kind::Hair) { x.tint = t.map(|v| v * 2.0); } }
    let base = if r.morph_race.is_some() { db.edid(r.morph_race) } else { String::new() }; let (ms, unknown) = s.morphs(&[&r.edid, &base], female, &p.custom); let plain: Vec<_> = h.pieces.iter().map(|x| x.shape.pos.clone()).collect();
    let mut used = vec![false; p.sculpt.len()];
    for x in &mut h.pieces { let Some(q) = &x.part else { continue }; if q.tris[2].is_empty() { continue; } let pos = &mut x.shape.pos;
        for t in s.more.get(&q.tris[2]).into_iter().flatten().filter_map(|t| c.tri(&g.vfs, t)) { for (m, w) in &ms { apply(pos, &t, m, *w); } }
        // some sliders use shapes that the part has by itself
        if let Some(t) = c.tri(&g.vfs, &q.tris[2]) { for (m, w) in &ms { apply(pos, &t, m, *w); } }
        for (i, (_, d)) in p.sculpt.iter().enumerate().filter(|(_, s)| s.0 == q.tris[2]) { used[i] = true; for (j, v) in d { if let Some(p) = pos.get_mut(*j) { for a in 0..3 { p[a] += v[a]; } } } } }
    // what is not known here is in the head that its author exported
    let loose = !lost && used.iter().any(|u| !u);
    if (unknown > 0 || loose) && !beside(g, f, "nif").and_then(|d| crate::nif::parse(&d)).is_some_and(|x| { let y = shape_from(&mut h, &plain, &x);
        // people who wear ears of their own make the head's ears tiny; without those ears it gets its own back
        let ears = |q: &Shape| !h.pieces.iter().any(|p| p.shape.name.eq_ignore_ascii_case(&q.name)) && q.pos.len() > 20 && { let v = q.pos.iter().map(|p| q.view.map(|m| m.apply((*p).into()).x).unwrap_or(p[0])); v.clone().all(|x| x.abs() > 3.5) && v.clone().any(|x| x > 0.0) && v.clone().any(|x| x < 0.0) };
        if y && x.shapes.iter().any(ears) { let own: Vec<_> = p.custom.iter().filter(|c| c.0.contains("Ear")).cloned().collect(); let (e, _) = s.morphs(&[&r.edid, &base], female, &own); if let Some(p) = h.pieces.iter_mut().find(|p| kind_of(p) == 1) { let q = p.part.clone().unwrap(); for t in std::iter::once(&q.tris[2]).chain(s.more.get(&q.tris[2]).into_iter().flatten()).filter_map(|t| c.tri(&g.vfs, t)) { for (m, w) in &e { apply(&mut p.shape.pos, &t, m, -w); } } } }
        y }) { left.push(if unknown == 0 { "The shape can differ a little: part of its sculpting was made for another head mesh.".into() } else if s.races.is_empty() { "The shape can differ: RaceMenu is not switched on, so its extra sliders were left out.".into() } else { format!("The shape can differ: {unknown} of its {} extra sliders {} from a mod you don't have.", p.custom.len(), if unknown == 1 { "is" } else { "are" }) }); }
    // ---- the files ----
    let settled = crate::scene::settle(g, c, &now, &mut h); let (mp, tp) = facegen_paths(db, k); h.npc.key = k; let mesh = crate::save::mesh(g, &h, &h, Some(&tp))?;
    let size = extra.iter().filter_map(|e| c.mask(&g.vfs, &e.0)).map(|m| m.w.max(m.h)).max().unwrap_or(0).max(tint_size(g, c, &n, &r)).next_power_of_two().clamp(512, 2048); let mut px = compose(g, c, &n, &r, size); for (f, t) in &extra { if let Some(m) = c.mask(&g.vfs, f) { blend(&mut px, size, &m, t); } }
    // The skin its author exported shows their makeup and war paint, also from mods that are not here. It has to be the skin of this preset.
    let skin = beside(g, f, "dds").and_then(|d| crate::dds::parse(&d)?.decode()).filter(|i| i.w == i.h && i.w.is_power_of_two() && i.w >= 256 && alike(&px, size, i)); if skin.is_none() && dark > 0 { left.push(format!("{dark} skin {} from mods you don't have {} left out.", if dark == 1 { "layer" } else { "layers" }, if dark == 1 { "was" } else { "were" })); }
    let (size, px) = match skin { Some(i) => { let i = smaller(i, 2048); (i.w, i.px) } None => (size, rgba(&px)) };
    if settled { n = h.npc.clone(); } n.key = k; if !crate::body::usual(db, n.skin, now.race, female) { /* a body that a mod made for its own face */ n.skin = NONE; } Ok(Worn { look: n, loc, made: Made { file: mp, mesh: Blob::Here(mesh), skin: Blob::Here(crate::bc7::dds(size, &px)) }, left })
}
/// Is this the same face paint, give or take what other mods' textures change?
fn alike(px: &[[f32; 3]], size: usize, i: &crate::dds::Image) -> bool {
    let mut e = 0.0; for q in 0..64 * 64 { let at = |n: usize| ((q / 64 * 2 + 1) * n / 128) * n + (q % 64 * 2 + 1) * n / 128; let (a, b) = (px[at(size)], at(i.w) * 4); for k in 0..3 { e += (a[k] * 255.0 - i.px[b + k] as f32).powi(2); } } (e / 64.0 / 64.0 / 3.0).sqrt() < 22.0
}
/// Halve a square picture until it is no wider than `most`.
fn smaller(mut i: crate::dds::Image, most: usize) -> crate::dds::Image {
    use rayon::prelude::*; while i.w > most { let n = i.w / 2; let (w, src) = (i.w, &i.px); let mut px = vec![255u8; n * n * 4]; px.par_chunks_mut(n * 4).enumerate().for_each(|(y, row)| for (x, o) in row.chunks_exact_mut(4).enumerate() { for k in 0..3 { let at = |x: usize, y: usize| src[(y * w + x) * 4 + k] as u32; o[k] = ((at(x * 2, y * 2) + at(x * 2 + 1, y * 2) + at(x * 2, y * 2 + 1) + at(x * 2 + 1, y * 2 + 1) + 2) / 4) as u8; } }); i = crate::dds::Image { w: n, h: n, px }; } i
}
/// The color record closest to a color. The face itself gets the exact color; the record is what the menus show.
fn nearest(db: &Db, list: &[Key], c: [f32; 3]) -> Option<Key> { let d = |k: &Key| color(db, *k).map(|v| (0..3).map(|i| (v[i] - c[i]).powi(2)).sum::<f32>()); list.iter().filter_map(|k| Some((*k, d(k)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn json() {
        let j = Json::parse("\u{feff} {\"a\": [1, -2.5e1, 3.402823466385289e+38, true, null], \"b\\\"\\u00e9\\ud83d\\ude00\": {\"c\": \"x\\\\y\"}, \"e\": [], \"f\": {}}\r\n").unwrap();
        assert_eq!(j.get("a").list()[1].num(), Some(-25.0)); assert_eq!(j.get("b\"é😀").get("c").str(), "x\\y"); assert_eq!(j.get("nothing").get("c").str(), "");
        for s in ["", "{", "{\"a\"}", "[1,]", "[1 2]", "{\"a\":1}x", "\"a", "\"\\u12", "nul", &"[".repeat(5000)] { assert!(Json::parse(s).is_none(), "{s:.20}"); }
    }
    #[test] fn file() {
        let p = parse(br#"{"actor":{"hairColor":3154721,"headTexture":"Skyrim.esm|03B522","weight":60},"headParts":[{"formId":333347,"formIdentifier":"KS Hairdo's.esp|051623","type":0},{"formId":4261416960,"type":1},{"formId":752880,"type":2},{"formId":100663297,"type":3}],"mods":[{"index":0,"name":"Skyrim.esm"},{"index":1040384,"name":"no.esp"},{"index":1040385,"name":"Light.esl"}],
            "morphs":{"custom":[{"name":"RANs_Weight","value":-0.5},{"name":"X","value":0}],"default":{"morphs":[0.25,3.402823466385289e+38],"presets":[2,4294967295,255,3]},"sculpt":[{"host":"Actors\\A.tri","vertices":3,"data":[[2,10000,-5000,0]]}],"sculptDivisor":10000},"tintInfo":[{"color":4291743180,"index":0,"texture":"Actors\\T.dds"},{"color":16777215,"index":1,"texture":"Actors\\T\\FemaleHeadDarkElfWarPaint_01.dds"}]}"#).unwrap();
        assert_eq!(p.parts, [("KS Hairdo's.esp".to_string(), 0x51623), ("Light.esl".to_string(), 0x000), ("Skyrim.esm".to_string(), 752880)]); assert_eq!((p.weight, p.hair, p.head_tex.clone()), (60.0, Some([0x30, 0x23, 0x21]), Some(("Skyrim.esm".to_string(), 0x3b522))));
        assert_eq!((p.sliders.clone(), p.shapes), (vec![0.25, 0.0], Some([2, u32::MAX, u32::MAX, 3]))); assert_eq!(p.custom, [("RANs_Weight".to_string(), -0.5)]); assert_eq!(p.sculpt, [("meshes\\actors\\a.tri".to_string(), vec![(2, [1.0, -0.5, 0.0])])]); assert_eq!(p.layers.len(), 1); assert_eq!(p.paints, "darkelf"); assert_eq!((p.layers[0].0.as_str(), p.layers[0].1), ("textures\\actors\\t.dds", [0xce, 0xcd, 0xcc]));
        for s in ["{}", "[]", "x", r#"{"headParts":[],"morphs":{}}"#] { assert!(parse(s.as_bytes()).is_none()); }
    }
    #[test] fn slider_lists() {
        let s = sliders("# x\r\n[Male]\r\nA = 16, Slider, None, UpA\r\n[Female]\r\nA=16,Slider,DownF,UpF\r\nB = 16, Preset, Nose, 5\r\nC = 16, HeadPart, 3\r\nD=1\r\n"); let l = Sliders { races: [("nordrace".to_string(), vec![Arc::new(s)])].into(), more: HashMap::new() }; let v = |x: &[(&str, f32)]| x.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>();
        assert_eq!(l.morphs(&["NordRace"], true, &v(&[("a", -0.5), ("A", 2.0), ("b", 3.0), ("zz", 1.0)])), (v(&[("downf", 0.5), ("upf", 2.0), ("nose3", 1.0)]), 1)); assert_eq!(l.morphs(&["OtherRace"], false, &v(&[("a", -0.5), ("a", 0.5)])), (v(&[("upa", 0.5)]), 0));
    }
    #[test] fn names() { assert_eq!(name_of("My Nord.jslot"), Some("My Nord")); assert_eq!(name_of("a.JSLOT"), Some("a")); for s in ["Northbourne", "", "é", "jslot"] { assert_eq!(name_of(s), None); } }
}
