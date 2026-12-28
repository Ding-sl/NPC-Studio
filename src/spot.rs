//! Where edits are saved when the program was not started from MO2, worked out before anything is loaded: which mod manager is used, the folder, and what an older version left in the game's Data folder.
use crate::{esp::Db, espw, home::{Lists, Pc}, moving::{self, Came, Left}, save::{self, By, Store, MOD, PLUGIN}, settings::{self, inside, same, Settings, OURS, PICKED, STAGING}, setup::{self, Game}, vortex::{plain_name, Deployed, LIST}};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc, time::SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { /// the game's own Data folder: only without a mod manager
    Data, /// our mod in Vortex's folder of mods
    Mod, /// a folder the user picked
    Folder, /// Vortex is used and our mod is not there yet
    Nowhere }
#[derive(Clone, Debug)]
pub struct Spot { pub game: PathBuf, pub lists: Lists, pub by: By, pub kind: Kind, /// where saves go; empty for `Nowhere`
    pub dir: PathBuf, /// Vortex's folder of mods, when known
    pub staging: Option<PathBuf>, /// people that an older version saved into Data and that will move to the new place
    pub old: usize, /// something the user has to know before starting; the program can start all the same
    pub warning: Option<String>, /// why it can't start
    pub trouble: Option<String>, /// our mod is in Vortex's folder, but Vortex did not put it into the game
    pub off: bool, /// for the log
    pub notes: Vec<String>, /// the folder for settings of all programs of this user
    local: PathBuf, /// Vortex started this program, so it is used for this game whatever the Data folder looks like
    from_vortex: bool, list: List, /// Vortex's list as it was read the last time, and the mark of that file
    seen: Option<Mark>, /// folders in staging: when they changed, and whether our plugin is in them
    folders: HashMap<std::ffi::OsString, (Option<SystemTime>, bool)>, /// what the user did, in words, until something else is chosen
    said: Option<String>, /// the page is only tried out; the time is when our mod was "handed over"
    pretended: Option<Option<std::time::Instant>> }
/// Vortex's list of what it put into the game.
#[derive(Clone, Debug, Default)]
enum List { #[default] None, /// it is there and can't be read
    Damaged, Read(Arc<Deployed>) }
/// What a folder is that the user picked.
enum Pick { /// saving goes where it would go without a choice
    Usual, Folder(PathBuf), /// our mod in Vortex's folder of mods
    Ours(PathBuf), /// a mod there that nothing of anyone is in yet
    Empty(PathBuf) }
type Mark = (Option<SystemTime>, u64);
fn mark(p: &Path) -> Option<Mark> { std::fs::metadata(p).ok().map(|m| (m.modified().ok(), m.len())) }
/// Vortex writes this into the folder it keeps its mods in.
const TAG: &str = "__vortex_staging_folder";
const OFF: &str = "Your mod \"NPC Studio Output\" is switched off in Vortex, or not deployed yet. Enable it there and deploy, or your faces will not be in the game";

impl Spot {
    pub fn find(game: &Path, lists: &Lists, pc: &Pc) -> Spot { Self::find_for(game, lists, pc, false) }
    /// `from_vortex`: Vortex started this program.
    pub fn find_for(game: &Path, lists: &Lists, pc: &Pc, from_vortex: bool) -> Spot {
        let mut s = Spot { game: game.into(), lists: lists.clone(), by: By::Other, kind: Kind::Data, dir: game.join("Data"), staging: None, old: 0, warning: None, trouble: None, off: false, notes: vec![], local: pc.local.clone(), from_vortex, list: List::None, seen: None, folders: HashMap::new(), said: None, pretended: None };
        s.again(); if s.trouble.is_some() && matches!(s.list, List::Damaged) { std::thread::sleep(std::time::Duration::from_millis(400)); s.seen = None; s.again(); } /* it may be written right now */ s
    }
    /// The folder for what belongs to this copy of the game and is not part of the mod.
    fn room(&self) -> PathBuf { let n = self.game.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Skyrim".into()); self.local.join("NPC Studio").join(format!("{n} {}", settings::short(&self.game))) }
    fn data(&self) -> PathBuf { self.game.join("Data") }
    fn deployed(&self) -> Option<&Arc<Deployed>> { match &self.list { List::Read(d) => Some(d), _ => None } }
    fn remember(&mut self, what: &[(&str, Option<&str>)]) { if let Err(e) = settings::remember(&self.local, &self.game, what) { let n = format!("the settings could not be written: {e}"); if !self.notes.contains(&n) { self.notes.push(n); } } }
    /// Look again: our mod may have arrived in Vortex. Quick enough for once a second. True when something is different.
    pub fn again(&mut self) -> bool {
        if let Some(t) = self.pretended { let come = t.is_some_and(|t| t.elapsed().as_secs() >= 5) && self.kind == Kind::Nowhere; if come { self.kind = Kind::Mod; self.dir = self.staging.clone().unwrap_or_default().join(MOD); } return come; }
        let state = |s: &Spot| (s.by, s.kind, s.dir.clone(), s.staging.clone(), s.old, s.warning.clone(), s.trouble.clone()); let was = state(self); let data = self.data();
        if self.game.as_os_str().is_empty() || !data.is_dir() { self.trouble = Some("Skyrim Special Edition was not found. Press Change and pick the folder with SkyrimSE.exe in it".into()); return was != state(self); }
        // the list has a line for every file of every mod: it is only read when it changed
        let now = mark(&data.join(LIST)); if now.is_none() { self.list = List::None; } else if now != self.seen { self.list = Deployed::read(&data).map_or(List::Damaged, |d| List::Read(Arc::new(d))); } self.seen = now;
        let set = Settings::read(&self.local); let known = set.folder(&self.game, STAGING).filter(|p| p.is_dir()); let ours = set.get(&self.game, OURS); let list = self.deployed().cloned(); self.staging = list.as_ref().map(|l| l.staging.clone()).or(known);
        self.by = if !matches!(self.list, List::None) || self.staging.is_some() || self.from_vortex { By::Vortex } else { By::Other }; (self.trouble, self.warning, self.off) = (None, None, false);
        let why = if self.by == By::Other { None } else { match (&self.list, &self.staging) {
            (List::Damaged, _) => Some("Vortex's list of the files in the game can't be read. In Vortex, open Mods, press the ... button and choose Manual apply (Deploy). Then this page goes on".to_string()),
            (List::None, Some(_)) => Some("Vortex has taken all mods out of the game right now. In Vortex, open Mods, press the ... button and choose Manual apply (Deploy). Then this page goes on".into()),
            (List::None, None) => Some("Vortex has not put any mods into the game yet. In Vortex, open Mods, press the ... button and choose Manual apply (Deploy). Then this page goes on".into()),
            (List::Read(d), _) if !d.staging.is_dir() => Some(format!("The folder where Vortex keeps your mods, {}, can't be found. Is its drive connected?", d.staging.display())), _ => None } };
        let picked = set.folder(&self.game, PICKED); let within = |p: &Path| self.staging.as_ref().is_some_and(|s| inside(p, s));
        (self.kind, self.dir) = match picked {
            Some(p) if !within(&p) => { if p.is_dir() || p.parent().is_some_and(|u| u.is_dir()) { self.warning = why; } else { self.trouble = Some(format!("The folder you picked, {}, can't be found. Is its drive connected? You can also pick another folder", p.display())); } (Kind::Folder, p) }
            p if self.by == By::Vortex => { self.trouble = why; match self.ours(ours.as_deref(), p.filter(|p| p.is_dir())) { Some(p) => (Kind::Mod, p), None => (Kind::Nowhere, PathBuf::new()) } }
            _ => (Kind::Data, data.clone())
        };
        if let (Kind::Mod, Some(l)) = (self.kind, &list) { let n = self.dir.file_name().unwrap_or_default().to_string_lossy(); self.off = !l.files.values().any(|p| p.source.eq_ignore_ascii_case(&n)); if self.off { self.warning = Some(OFF.into()); } }
        if let Some(l) = &list { let (s, n) = (l.staging.to_string_lossy().into_owned(), self.dir.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|_| self.kind == Kind::Mod)); let mut v = vec![(STAGING, Some(s.as_str()))]; if n.is_some() { v.push((OURS, n.as_deref())); } if self.trouble.is_none() { self.remember(&v); } }
        // what an older version left
        let room = self.room(); let left = if self.fresh() { moving::left(&data, list.as_deref()) } else { Left::Nothing }; self.old = moving::waiting(&room).unwrap_or(0) + match left { Left::Edits(_, n) if !moving::cut_off(&room) => n, _ => 0 };
        let mut more = vec![]; if left == Left::Damaged { more.push("The game's Data folder has an NPC Studio.esp from an earlier version that can't be read. NPC Studio leaves it alone, so the faces in it do not move along".to_string()); }
        if self.old > 0 && self.kind != Kind::Nowhere && moving::people(&moving::seat(&self.as_seen(), PLUGIN)).unwrap_or(0) > 0 && !moving::arrived(&room, &self.as_seen()) { more.push(format!("Your mod has edits already, so the {} from the earlier version will not be mixed in. They are kept in {}", if self.old == 1 { "one".into() } else { self.old.to_string() }, room.display())); self.old = 0; }
        more.extend(self.said.clone()); if !more.is_empty() { self.warning = Some(self.warning.take().into_iter().chain(more).collect::<Vec<_>>().join(". ")); }
        was != state(self)
    }
    /// Can what is in Data be older than the place that saving uses? A copy that the user made of a folder they picked is no older version.
    fn fresh(&self) -> bool { match self.kind { Kind::Data => false, Kind::Folder => !self.dir.join(PLUGIN).is_file(), _ => true } }
    /// Our mod in Vortex's folder of mods: the one that is in the game, one the user picked there, the one from last time, else the newest.
    fn ours(&mut self, last: Option<&str>, picked: Option<PathBuf>) -> Option<PathBuf> {
        let staging = self.staging.clone()?; if let Some(p) = self.deployed().and_then(|l| l.files.get(&crate::norm(PLUGIN))).map(|p| staging.join(&p.source)).filter(|p| p.is_dir()) { return Some(p); }
        if picked.is_some() { return picked; } if let Some(p) = last.map(|n| staging.join(n)).filter(|p| has_ours(p)) { return Some(p); }
        let mut now = HashMap::new(); let mut found: Vec<PathBuf> = vec![];
        for e in std::fs::read_dir(&staging).ok()?.flatten() {
            let n = e.file_name(); let name = n.to_string_lossy().to_lowercase(); if name.ends_with(".installing") { continue; } let Ok(m) = e.metadata() else { continue }; if !m.is_dir() { continue; } let t = m.modified().ok();
            // thousands of folders: only those that changed, and what is called like our mod
            let hit = match self.folders.get(&n) { Some((old, hit)) if *old == t && t.is_some() && !name.starts_with("npc studio") => *hit, _ => has_ours(&e.path()) }; if hit { found.push(e.path()); } now.insert(n, (t, hit));
        }
        self.folders = now; let age = |p: &PathBuf| [PLUGIN.to_string(), format!("{PLUGIN}{}", moving::NOTE)].iter().filter_map(|f| std::fs::metadata(p.join(f)).ok()?.modified().ok()).max(); found.sort_by_key(|p| (age(p), std::fs::metadata(p).and_then(|m| m.modified()).ok(), p.clone())); found.pop()
    }
    /// What saving works with.
    pub fn store(&self) -> Store { let mut s = self.as_seen(); if s.vortex.is_some() { if let Some(d) = Deployed::read(&self.data()) { s.vortex = Some(Arc::new(d)); } } crate::vortex::fill(&mut s, &self.game, &self.lists.dir); s }
    /// The same with Vortex's list as it was read the last time.
    fn as_seen(&self) -> Store {
        let ours = self.kind == Kind::Mod; let vortex = self.deployed().filter(|_| ours).cloned();
        Store { by: self.by, dir: self.dir.clone(), plugin: PLUGIN.into(), own_folder: self.kind != Kind::Data, vortex, side: if ours { self.room() } else { PathBuf::new() }, ..Default::default() }
    }
    /// The game as it is with our mod on top.
    pub fn open(&self, st: &Store) -> Game { setup::open(&self.game, &self.lists.dir, Some(&self.lists.ini), vec![self.game.join("Data")], st) }
    pub fn ready(&self) -> bool { self.kind != Kind::Nowhere && self.trouble.is_none() }
    /// Save into this folder from now on; None: back to the usual place. Remembered for the next start, for this game.
    pub fn choose(&mut self, dir: Option<&Path>) -> Result<(), String> {
        let had = if matches!(self.kind, Kind::Mod | Kind::Folder) { (self.dir.clone(), moving::people(&moving::seat(&self.as_seen(), PLUGIN)).unwrap_or(0)) } else { Default::default() };
        let pick = match dir { None => Pick::Usual, Some(d) => self.fits(d)? }; let text = match &pick { Pick::Folder(p) | Pick::Empty(p) => Some(p.to_string_lossy().into_owned()), _ => None }; let name = match &pick { Pick::Ours(p) | Pick::Empty(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()), _ => None };
        // only in memory it would be forgotten at the next start, and that start would save somewhere else
        let mut what = vec![(PICKED, text.as_deref())]; if name.is_some() { what.push((OURS, name.as_deref())); } settings::remember(&self.local, &self.game, &what).map_err(|e| format!("NPC Studio could not write down your choice: {e}"))?;
        self.said = None; self.again(); if had.1 > 0 && !same(&had.0, &self.dir) && moving::people(&moving::seat(&self.as_seen(), PLUGIN)).unwrap_or(0) == 0 { self.said = Some(format!("The {} you edited before {} in {}", if had.1 == 1 { "person".into() } else { format!("{} people", had.1) }, if had.1 == 1 { "stays" } else { "stay" }, had.0.display())); self.again(); } Ok(())
    }
    /// Can faces be saved there?
    fn fits(&self, d: &Path) -> Result<Pick, String> {
        let data = self.data(); let no = |t: &str| Err(t.to_string()); if !d.is_absolute() { return no("Pick a folder on this PC"); } if d.is_file() { return no("That is a file. Pick a folder"); }
        if same(d, &data) { return if self.by == By::Vortex { no("That is the game's Data folder. Vortex looks after it and would ask about every face saved there. Pick another folder, or save into a mod in Vortex") } else { Ok(Pick::Usual) }; }
        if inside(d, &data) { return no("That folder is inside the game's Data folder. Pick one outside of it"); } if same(d, &self.game) { return no("That is the folder of the game itself. Pick another one, or make a new folder"); } if inside(&self.game, d) { return no("The game itself is inside that folder. Pick another one, or make a new folder"); } if d.parent().is_none() { return no("That is a whole drive. Pick a folder on it, or make a new one"); }
        // a folder of mods that Vortex marked as its own
        let staging = self.staging.clone(); let tag = d.ancestors().find(|a| a.join(TAG).is_file()).map(|a| a.to_path_buf()); let foreign = tag.filter(|t| !staging.as_ref().is_some_and(|s| same(s, t)));
        if let Some(t) = foreign { let ours = std::fs::read_to_string(t.join(TAG)).ok().and_then(|s| crate::vortex::parse(&s)).is_some_and(|j| matches!(j, crate::vortex::Json::Object(o) if o.iter().any(|(k, v)| k == "game" && *v == crate::vortex::Json::Text("skyrimse".into())))); return if ours && staging.is_none() { no("That folder belongs to Vortex, but Vortex has no mods in this game right now. In Vortex, open Mods, press the ... button and choose Manual apply (Deploy) first") } else { no("That folder belongs to Vortex, but not for this game. Pick another folder") }; }
        if let Some(s) = staging.filter(|s| inside(d, s)) {
            if same(d, &s) { return no("That is the folder where Vortex keeps all your mods. Pick another folder, or save into a mod in Vortex"); }
            let (r, base) = (settings::real(d), settings::real(&s)); let first = r.strip_prefix(&base).ok().and_then(|r| r.components().next()).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default(); let Some(m) = std::fs::read_dir(&s).ok().and_then(|r| r.flatten().find(|e| e.file_name().to_string_lossy().to_lowercase() == first)).map(|e| e.path()) else { return no("That folder is where Vortex keeps your mods. New mods have to be added in Vortex itself") };
            if let Some(n) = self.deployed().and_then(|l| l.owner(PLUGIN)).filter(|n| !same(&s.join(n), &m)) { return Err(format!("Vortex has another NPC Studio mod in the game: {}. Switch that one off in Vortex first", plain_name(n))); }
            if has_ours(&m) { return Ok(Pick::Ours(m)); } foreign_files(&m)?; writable(&m)?; return Ok(Pick::Empty(m));
        }
        if d.is_dir() && !d.join(PLUGIN).is_file() { foreign_files(d)?; } writable(d)?; Ok(Pick::Folder(d.into()))
    }
    /// Vortex: put old edits out of the way and make the small mod. Gives the zip that Vortex has to install. Takes a while when there are old edits: not in the window's thread.
    pub fn hand_over(&mut self) -> Result<PathBuf, String> {
        if let Some(t) = &mut self.pretended { std::thread::sleep(std::time::Duration::from_millis(700)); *t = Some(std::time::Instant::now()); return Ok(std::env::temp_dir().join(format!("{MOD}.zip"))); }
        self.again(); if let Some(t) = &self.trouble { return Err(t.clone()); } self.take_out()?;
        let b = espw::plugin(&Db::empty(), &Default::default(), &[], "NPC Studio", "Faces edited with NPC Studio")?; let z = self.local.join("NPC Studio").join(format!("{MOD}.zip")); let new = z.with_extension("new"); let e = |e: std::io::Error| save::safe::why(&z, &e).replace("then save again", "then try again"); std::fs::create_dir_all(z.parent().unwrap()).map_err(e)?;
        std::fs::write(&new, zip(PLUGIN, &b)).and_then(|_| std::fs::rename(&new, &z)).map_err(e)?; self.again(); Ok(z)
    }
    /// Old edits leave Data. Without Vortex's list nobody can tell whose files are there.
    fn take_out(&mut self) -> Result<(), String> { let room = self.room(); if !moving::cut_off(&room) && (moving::waiting(&room).is_some() || !self.fresh()) { return Ok(()); } if self.by == By::Vortex && self.deployed().is_none() { return match moving::left(&self.data(), None) { Left::Edits(..) => Err("An earlier version saved faces into the game's Data folder, and they can only be moved while Vortex has your mods in the game. In Vortex, open Mods, press the ... button and choose Manual apply (Deploy). Then start again".into()), _ => Ok(()) }; } let mut n = vec![]; let r = moving::take_out(&self.data(), &room, self.deployed().map(|d| &**d), &mut n); self.notes.extend(n); r }
    /// Right before loading: bring old edits to the new place. How many people moved.
    pub fn settle(&mut self) -> Result<usize, String> {
        if self.pretended.is_some() { return Ok(0); } self.again(); if let Some(t) = &self.trouble { return Err(t.clone()); } if self.kind == Kind::Nowhere { return Err("NPC Studio has no place to save yet".into()); } let mut moved = 0;
        // twice: something can wait from an earlier start, and Data can have more
        for _ in 0..2 { self.take_out()?; let mut n = vec![]; let r = moving::bring_in(&self.room(), &self.store(), &mut n); self.notes.extend(n); match r? { Came::In(n) => moved += n, Came::Kept(n, p) => self.notes.push(format!("{n} people were not mixed in, they are kept in {}", p.display())), Came::Nothing => break } }
        self.again(); Ok(moved)
    }
    /// For trying the page out: `--spot data|folder|add|mod|old|warning|trouble`. With `add`, the mod arrives five seconds after `hand_over`.
    pub fn pretend(&mut self, w: &str) {
        self.pretended = Some(None); let s = PathBuf::from("E:\\Skyrim Modding\\Vortex Staging"); let ours = s.join("NPC Studio Output"); self.game = "E:\\SteamLibrary\\steamapps\\common\\Skyrim Special Edition".into(); self.dir = self.game.join("Data");
        match w { "folder" => { self.kind = Kind::Folder; self.dir = "D:\\My mods\\NPC faces".into(); } "add" | "old" => { self.by = By::Vortex; self.kind = Kind::Nowhere; self.dir = PathBuf::new(); self.staging = Some(s); if w == "old" { self.old = 3; } } "mod" | "warning" => { self.by = By::Vortex; self.kind = Kind::Mod; self.staging = Some(s); self.dir = ours; if w == "warning" { self.warning = Some("Your mod \"NPC Studio Output\" is switched off in Vortex. Switch it on, or your faces will not be in the game".into()); } }
            "trouble" => self.trouble = Some("Vortex has taken all mods out of the game right now. In Vortex, open Mods, press the ... button and choose Manual apply (Deploy). Then start again".into()), _ => {} }
    }
}
/// Our plugin is in this mod, or a note that says where Vortex moved it.
fn has_ours(m: &Path) -> bool { m.join(PLUGIN).is_file() || m.join(format!("{PLUGIN}{}", moving::NOTE)).is_file() }
/// Another mod lives in this folder: its files would get mixed up with ours.
fn foreign_files(d: &Path) -> Result<(), String> {
    let end = |n: &str, e: &[&str]| { let n = n.to_lowercase(); let n = n.strip_suffix(moving::NOTE).unwrap_or(&n).to_string(); e.iter().any(|e| n.ends_with(e)) }; let names = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect::<Vec<_>>();
    let plugin = names(d).into_iter().find(|n| end(&n.0, &[".esp", ".esm", ".esl", ".bsa"])).map(|n| n.0); let faces = save::find_dir(d, "meshes\\actors\\character\\facegendata\\facegeom").is_some_and(|g| names(&g).iter().any(|p| names(&p.1).iter().any(|n| end(&n.0, &[".nif"]))));
    if plugin.is_none() && !faces { return Ok(()); } Err(format!("Another mod is in that folder ({}). Pick an empty folder, or make a new one", plugin.unwrap_or_else(|| "it has faces of its own".into())))
}
/// Make the folder when it is not there, and try a small file in it.
fn writable(d: &Path) -> Result<(), String> {
    let e = |x: std::io::Error| match x.kind() { std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => format!("Windows does not let NPC Studio write into {}. Pick another folder", d.display()), std::io::ErrorKind::StorageFull => format!("The drive with {} is full", d.display()), _ => format!("{} can't be used: {x}", d.display()) };
    std::fs::create_dir_all(d).map_err(e)?; let t = d.join("NPC Studio test.tmp"); let r = std::fs::write(&t, b"NPC Studio").and_then(|_| std::fs::read(&t)); let _ = std::fs::remove_file(&t); if r.map_err(e)? == b"NPC Studio" { Ok(()) } else { Err(format!("{} does not keep what is written into it. Pick another folder", d.display())) }
}
/// A zip with one file in it, stored as it is.
fn zip(name: &str, b: &[u8]) -> Vec<u8> {
    let mut c = flate2::Crc::new(); c.update(b); let (day, n) = ((2026 - 1980) << 9 | 1 << 5 | 1u16, name.len() as u16); let mut same = vec![]; for v in [0u16, 0, 0, day] { same.extend(v.to_le_bytes()); } for v in [c.sum(), b.len() as u32, b.len() as u32] { same.extend(v.to_le_bytes()); } same.extend(n.to_le_bytes()); same.extend([0, 0]);
    let mut o = b"PK\x03\x04\x14\0".to_vec(); o.extend(&same); o.extend(name.bytes()); o.extend(b); let at = o.len() as u32;
    o.extend(b"PK\x01\x02\x14\0\x14\0"); o.extend(&same); o.extend([0; 10]); o.extend(0u32.to_le_bytes()); o.extend(name.bytes()); let len = o.len() as u32 - at;
    o.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0"); o.extend(len.to_le_bytes()); o.extend(at.to_le_bytes()); o.extend([0, 0]); o
}
/// How our saved mod stands in Vortex, read from its list on disk. Cheap enough for every two seconds while the finish screen is open.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Standing { /// people whose saved face is not in the game yet: Vortex has to deploy
    pub waiting: usize, /// our mod is not deployed at all: it is switched off, or Vortex has not deployed since it was added
    pub off: bool, /// mods in Vortex whose files lie over ours, and for how many people
    pub beaten: Vec<(String, usize)>, /// NPC Studio.esp is switched on in Vortex's plugin list
    pub plugin_on: bool, /// people in our mod whose face files are gone, for example because the mod was reinstalled
    pub lost: usize }
