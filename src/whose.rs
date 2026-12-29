//! Which mod each part of a head comes from, only to show it. Vortex has a list of whose file is in the game; with MO2 the folders of the switched-on mods are looked through, first the one that wins.
use crate::{esp::Key, face::Cache, save::{self, Store}, scene::{Head, Kind}, setup::Game, spot::Spot, vortex::{plain_name, Deployed}};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex}};

const GAME: &str = "Skyrim";
const FACE: u32 = 1;
const HAIR: u32 = 3;
#[derive(Default)]
pub struct Whose { list: Option<Arc<Deployed>>, /// MO2's switched-on mods, highest priority first
    mods: Vec<PathBuf>, /// file -> its mod, once it was looked for
    known: Mutex<HashMap<String, Option<String>>> }
/// One thing on a head whose mod is wanted: 1 the skin of the face, 2 eyes, 3 hair, 4 beard, 5 scars, 6 brows.
#[derive(Clone, PartialEq, Debug)]
pub struct Ask { pub slot: u32, pub part: Key, pub model: String, /// how many points it has on this head
    pub points: usize, pub texture: String }
/// The mod something comes from, and the one its textures are from when that is another.
#[derive(Clone, PartialEq, Debug)]
pub struct Origin { pub slot: u32, pub of: String, pub textures: Option<String> }

/// What there is to ask about the head on screen.
pub fn asks(h: &Head) -> Vec<Ask> {
    [FACE, 2, HAIR, 4, 5, 6].into_iter().filter_map(|slot| { let p = h.pieces.iter().find(|p| if slot == FACE { p.kind == Kind::Face } else { p.slot == slot && p.part.as_ref().is_some_and(|q| q.kind == slot && q.flags & 8 == 0 && !q.no_scar()) })?;
        let (part, model) = p.part.as_ref().map(|q| (q.key, q.model.clone())).unwrap_or((crate::esp::NONE, String::new())); Some(Ask { slot, part, model, points: p.shape.pos.len(), texture: p.tex[0].clone() }) }).collect()
}
impl Whose {
    pub fn new(g: &Game, st: &Store, spot: Option<&Spot>) -> Whose { let mods = spot.map(|s| s.mods()).unwrap_or_default(); let list = if mods.is_empty() { st.deployed().or_else(|| Deployed::read(&g.vfs.folder()?).map(Arc::new)) } else { None }; Whose { list, mods, ..Default::default() } }
    /// The mod whose copy of this file the game uses. None: there is no such file, or nobody knows who put it there.
    pub fn file(&self, g: &Game, f: &str) -> Option<String> {
        let f = crate::norm(f); if f.is_empty() { return None; } if let Some(m) = self.known.lock().unwrap().get(&f) { return m.clone(); }
        let m = if g.vfs.loose(&f).is_some() { self.loose(&f) } else { (0..g.vfs.archives.len()).rev().find(|i| g.vfs.archives[*i].files.contains_key(&f)).and_then(|i| self.archive(g, &g.vfs.archives[i].path.file_name()?.to_string_lossy())) };
        self.known.lock().unwrap().insert(f, m.clone()); m
    }
    fn loose(&self, f: &str) -> Option<String> { use rayon::prelude::*; if let Some(l) = &self.list { return l.owner(f).map(plain_name); } self.mods.par_iter().find_first(|m| save::find(m, f).is_some())?.file_name().map(|n| n.to_string_lossy().into_owned()) }
    /// An archive is loaded by the plugin with its name. When nobody knows the mod, that name has to do.
    fn archive(&self, g: &Game, f: &str) -> Option<String> { let n = f.to_ascii_lowercase(); let n = n.strip_suffix(".bsa")?; let n = n.strip_suffix(" - textures").unwrap_or(n); let p = g.db.plugins.iter().find(|p| p.name.rsplit_once('.').is_some_and(|x| x.0.eq_ignore_ascii_case(n))); if n.starts_with("skyrim - ") || p.is_some_and(|p| g.official(&p.name)) { return Some(GAME.into()); } self.loose(f).or_else(|| Some(p?.name.rsplit_once('.')?.0.into())) }
    /// The mod that adds this part.
    fn adds(&self, g: &Game, k: Key) -> Option<String> { let p = &g.db.plugins.get(k.plugin as usize)?.name; if g.official(p) { Some(GAME.into()) } else { self.file(g, p) } }
    /// Hair is the only thing whose shape people look for. An exported face has its own copy of that shape: the mod that has the hair now counts only when it is the same one, else the mod that adds it.
    pub fn find(&self, g: &Game, c: &Cache, asks: &[Ask]) -> Vec<Origin> {
        asks.iter().filter_map(|a| { let t = self.file(g, &a.texture); if a.slot != HAIR { return Some(Origin { slot: a.slot, of: t?, textures: None }); }
            let same = c.nif(&g.vfs, &a.model).is_some_and(|n| n.shapes.iter().any(|s| s.pos.len() == a.points)); let of = if same { self.file(g, &a.model) } else { None }.or_else(|| self.adds(g, a.part)); match of { Some(of) => Some(Origin { slot: a.slot, textures: t.filter(|t| *t != of), of }), None => Some(Origin { slot: a.slot, of: t?, textures: None }) } }).collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::vortex::Put;
    use std::path::Path;
    fn put(p: PathBuf, b: &[u8]) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
    /// An archive with one empty file.
    fn bsa(dir: &str, f: &str) -> Vec<u8> { let mut v = b"BSA\0".to_vec(); for n in [105u32, 36, 3, 1, 1, 0, 0, 0] { v.extend(n.to_le_bytes()); } v.extend([0; 8]); v.extend(1u32.to_le_bytes()); v.extend([0; 12]); v.push(dir.len() as u8 + 1); v.extend(dir.as_bytes()); v.push(0); v.extend([0; 16]); v.extend(f.as_bytes()); v.push(0); v }
    /// A game with these plugins, and archives of the game, of Cool.esp and of Loner.esp in its Data folder.
    fn game(d: &Path) { let _ = std::fs::remove_dir_all(d); let mut p = b"TES4".to_vec(); p.extend([0; 20]); for n in ["Skyrim.esm", "Cool.esp", "Loner.esp"] { put(d.join("Data").join(n), &p); } put(d.join("lists/plugins.txt"), b"*Cool.esp\n*Loner.esp\n"); for (n, f) in [("Skyrim - Textures0.bsa", "game.dds"), ("Cool - Textures.bsa", "cool.dds"), ("Loner.bsa", "loner.dds")] { put(d.join("Data").join(n), &bsa("textures", f)); } }
    fn open(d: &Path, roots: Vec<PathBuf>) -> Game { crate::setup::open(d, &d.join("lists"), None, roots, &Store::default()) }
    fn ask(slot: u32, plugin: &str, g: &Game, texture: &str) -> Ask { Ask { slot, part: Key { plugin: g.db.plugin_index(plugin).unwrap(), id: 1 }, model: "meshes\\none.nif".into(), points: 9, texture: texture.into() } }
    fn from(slot: u32, of: &str, t: Option<&str>) -> Origin { Origin { slot, of: of.into(), textures: t.map(|t| t.into()) } }

    #[test] fn with_vortex() {
        let d = std::env::temp_dir().join(format!("nps-whose-v-{}", std::process::id())); game(&d); for f in ["skin.dds", "hand.dds", "cool.dds"] { put(d.join("Data/textures").join(f), b"x"); } let g = open(&d, vec![d.join("Data")]);
        let files = [("textures\\skin.dds", "Soft Skin-123-1-0-1700000000"), ("cool.esp", "Cool Hair"), ("cool - textures.bsa", "Cool Hair"), ("textures\\cool.dds", "Recolor")].map(|(f, m)| (f.to_string(), Put { source: m.into(), time: 0 })).into(); let w = Whose { list: Some(Arc::new(Deployed { files, ..Default::default() })), ..Default::default() };
        for (f, m) in [("Textures/Skin.dds", Some("Soft Skin")), ("textures\\cool.dds", Some("Recolor")), ("textures\\game.dds", Some("Skyrim")), ("textures\\loner.dds", Some("Loner")), ("textures\\hand.dds", None), ("textures\\nothing.dds", None), ("", None)] { for _ in 0..2 { assert_eq!(w.file(&g, f).as_deref(), m, "{f}"); } }
        // an archive counts for the mod that has it, and a loose file wins
        std::fs::remove_file(d.join("Data/textures/cool.dds")).unwrap(); let w = Whose { list: w.list.clone(), ..Default::default() }; assert_eq!(w.file(&open(&d, vec![d.join("Data")]), "textures\\cool.dds").as_deref(), Some("Cool Hair"));
        // hair without a mesh of the same shape is from the mod that adds it
        let c = Cache::default(); let v = [ask(1, "Skyrim.esm", &g, "textures\\skin.dds"), ask(HAIR, "Cool.esp", &g, "textures\\skin.dds"), ask(6, "Cool.esp", &g, "textures\\game.dds"), ask(2, "Skyrim.esm", &g, "textures\\nothing.dds")]; assert_eq!(w.find(&g, &c, &v), [from(1, "Soft Skin", None), from(HAIR, "Cool Hair", Some("Soft Skin")), from(6, "Skyrim", None)]);
        assert_eq!(w.find(&g, &c, &[ask(HAIR, "Skyrim.esm", &g, "textures\\game.dds")]), [from(HAIR, "Skyrim", None)]); assert_eq!(w.find(&g, &c, &[ask(HAIR, "Loner.esp", &g, "textures\\skin.dds")]), [from(HAIR, "Soft Skin", None)]); drop(g); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn with_mo2() {
        let d = std::env::temp_dir().join(format!("nps-whose-m-{}", std::process::id())); game(&d); let (mods, over) = (d.join("mods"), d.join("overwrite")); put(d.join("lists/modlist.txt"), b"# made by MO2\r\n+High\r\n-Off\r\n-Hair_separator\r\n+Low\r\n*DLC: Dawnguard\r\n");
        for (m, f) in [("High", "both.dds"), ("Low", "both.dds"), ("Low", "low.dds"), ("Off", "both.dds"), ("Off", "off.dds")] { put(mods.join(m).join("textures").join(f), b"x"); } put(over.join("textures/made.dds"), b"x"); put(d.join("Data/textures/hand.dds"), b"x"); let _ = std::fs::rename(d.join("Data/Cool - Textures.bsa"), mods.join("Low/Cool - Textures.bsa"));
        let on = crate::setup::mods_on(&d.join("lists"), &mods, &over); assert_eq!(on, [over.clone(), mods.join("High"), mods.join("Low")]); let g = open(&d, std::iter::once(d.join("Data")).chain(on.iter().rev().cloned()).collect()); let w = Whose { mods: on, ..Default::default() };
        for (f, m) in [("both", Some("High")), ("low", Some("Low")), ("made", Some("overwrite")), ("cool", Some("Low")), ("game", Some("Skyrim")), ("loner", Some("Loner")), ("hand", None), ("off", None)] { assert_eq!(w.file(&g, &format!("textures\\{f}.dds")).as_deref(), m, "{f}"); } drop(g); let _ = std::fs::remove_dir_all(&d);
    }
}
