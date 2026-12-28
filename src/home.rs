//! Finds Skyrim and the load order on someone's PC: which MO2 instance and profile started us, which copy of the game it uses, and where each edition of the game keeps its lists.
use crate::setup::setting;
use std::path::{Path, PathBuf};

/// What each edition adds to the name of its folders in AppData and My Games: Steam, GOG, Epic, Microsoft Store.
const EDITIONS: [&str; 4] = ["", " GOG", " EPIC", " MS"];
const NAME: &str = "Skyrim Special Edition";
/// The edition of a game folder, by what its store puts there.
fn edition(game: &Path) -> &'static str { let has = |f: &str| game.join(f).exists(); if has("Galaxy64.dll") { " GOG" } else if has("EOSSDK-Win64-Shipping.dll") { " EPIC" } else if has("appxmanifest.xml") { " MS" } else { "" } }

/// The folders of this PC that matter here.
#[derive(Default, Clone, Debug)]
pub struct Pc { pub local: PathBuf, pub docs: PathBuf }
#[derive(Clone, Debug, PartialEq)]
pub struct Mo2 { pub ini: PathBuf, pub mods: PathBuf, pub over: PathBuf, pub game: Option<PathBuf>, /// the profile that is switched on
    pub prof: PathBuf }
#[derive(Clone, Debug, PartialEq)]
pub struct Lists { pub dir: PathBuf, pub ini: PathBuf }

impl Mo2 {
    pub fn read(ini: &Path) -> Option<Mo2> {
        let get = |k: &str| setting(ini, k).filter(|v| !v.is_empty()); let base = get("base_directory").unwrap_or_else(|| ini.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
        let dir = |k: &str, d: &str| PathBuf::from(get(k).map(|m| m.replace("%BASE_DIR%", &base)).unwrap_or_else(|| format!("{base}/{d}")));
        ini.is_file().then(|| Mo2 { ini: ini.into(), mods: dir("mod_directory", "mods"), over: dir("overwrite_directory", "overwrite"), game: get("gamePath").map(PathBuf::from).filter(|g| g.join("Data").is_dir()), prof: dir("profiles_directory", "profiles").join(get("selected_profile").unwrap_or_else(|| "Default".into())) })
    }
    fn ini_of(&self, pc: &Pc) -> PathBuf {
        let own = setting(&self.prof.join("settings.ini"), "LocalSettings").is_some_and(|v| v.eq_ignore_ascii_case("true")); let mine = self.prof.join("skyrim.ini"); if own && mine.is_file() { return mine; } user_ini(pc, self.game.as_deref())
    }
}
fn user_ini(pc: &Pc, game: Option<&Path>) -> PathBuf {
    let at = |e: &str| pc.docs.join("My Games").join(format!("{NAME}{e}")).join("Skyrim.ini"); let own = game.map(edition).unwrap_or(""); std::iter::once(own).chain(EDITIONS).map(at).find(|p| p.is_file()).unwrap_or_else(|| at(own))
}
/// Started from MO2: which of its instances and profiles is it? MO2 puts the plugin list of the profile where the game looks for it, so the profile with the same list is the one. (A shortcut can start a profile that is not the selected one, and a portable MO2 can be used for an instance elsewhere.)
pub fn inside(inis: &[PathBuf], pc: &Pc) -> Option<(Mo2, Lists)> {
    let all: Vec<Mo2> = inis.iter().filter_map(|i| Mo2::read(i)).collect(); let list = |d: &Path| std::fs::read(d.join("plugins.txt")).ok(); let there = |d: &Path| pc.local.join(d);
    let seen: Vec<(PathBuf, Vec<u8>)> = EDITIONS.iter().map(|e| there(Path::new(&format!("{NAME}{e}")))).filter_map(|d| list(&d).map(|b| (d, b))).collect(); let same = |p: &Path| list(p).is_some_and(|b| seen.iter().any(|s| s.1 == b));
    let done = |m: Mo2| { let l = Lists { dir: m.prof.clone(), ini: m.ini_of(pc) }; Some((m, l)) };
    if let Some(m) = all.iter().find(|m| same(&m.prof)) { return done(m.clone()); }
    for m in &all { let mut v: Vec<PathBuf> = m.prof.parent().and_then(|d| std::fs::read_dir(d).ok()).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default(); v.sort(); if let Some(p) = v.into_iter().find(|p| same(p)) { return done(Mo2 { prof: p, ..m.clone() }); } }
    // the list we see is nobody's: it changed since, or it can't be seen. The selected profile is the best guess
    all.iter().find(|m| m.prof.join("plugins.txt").is_file()).cloned().and_then(done)
}
/// Not started from MO2: the lists of the game itself.
pub fn plain(game: &Path, pc: &Pc) -> Lists {
    let at = |e: &str| pc.local.join(format!("{NAME}{e}")); let own = edition(game); let dir = if at(own).join("plugins.txt").is_file() { at(own) } else { EDITIONS.iter().map(|e| at(e)).find(|d| d.join("plugins.txt").is_file()).unwrap_or_else(|| at(own)) }; Lists { dir, ini: user_ini(pc, Some(game)) }
}
/// Why this can't be the game NPC Studio is made for.
pub fn wrong_game(game: &Path) -> Option<String> {
    let has = |f: &str| game.join(f).is_file(); if has("SkyrimSE.exe") { return None; }
    for (f, n) in [("SkyrimVR.exe", "Skyrim VR"), ("TESV.exe", "the older Skyrim from 2011"), ("Fallout4.exe", "Fallout 4"), ("Starfield.exe", "Starfield")] { if has(f) { return Some(format!("NPC Studio is made for Skyrim Special Edition and Anniversary Edition, but {} holds {n}.", game.display())); } } None
}
/// Steam's list of folders it keeps games in.
pub fn steam_libraries(vdf: &str) -> Vec<PathBuf> { vdf.lines().filter_map(|l| { let mut q = l.trim().split('"').skip(1).step_by(2); (q.next()?.eq_ignore_ascii_case("path")).then(|| q.next()).flatten().map(|p| PathBuf::from(p.replace("\\\\", "\\"))) }).collect() }
/// Where Epic put something, from one of its manifest files.
pub fn epic_folder(item: &str) -> Option<PathBuf> { let l = item.lines().find(|l| l.trim_start().starts_with("\"InstallLocation\""))?; let v = l.split_once(':')?.1.trim().trim_end_matches(','); Some(PathBuf::from(v.trim_matches('"').replace("\\\\", "\\").replace("\\/", "/"))) }
/// The game that Vortex manages, from a copy of what it knows (it writes one every hour): settings, gameMode, discovered, skyrimse, path.
pub fn vortex_game(json: &str) -> Option<PathBuf> {
    use crate::vortex::{parse, Json}; let mut j = parse(json)?; for k in ["settings", "gameMode", "discovered", "skyrimse", "path"] { let Json::Object(o) = j else { return None }; j = o.into_iter().find(|x| x.0 == k)?.1; } match j { Json::Text(t) if !t.is_empty() => Some(t.into()), _ => None }
}
/// Is this a folder with the game in it?
pub fn is_game(p: &Path) -> bool { p.join("SkyrimSE.exe").is_file() && p.join("Data").is_dir() }
/// The game folder a file of ours is in or below.
pub fn around(p: &Path) -> Option<PathBuf> { p.ancestors().find(|d| is_game(d)).map(|d| d.into()) }

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("nps-home-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn put(p: PathBuf, s: &[u8]) -> PathBuf { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(&p, s).unwrap(); p }
    #[test]
    fn stock_game_and_profiles() {
        let d = dir("mo2"); let game = d.join("List/Stock Game"); std::fs::create_dir_all(game.join("Data")).unwrap(); let q = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        let port = put(d.join("List/ModOrganizer.ini"), format!("[General]\ngameName=Skyrim Special Edition\nselected_profile=@ByteArray(Main)\ngamePath=@ByteArray({})\n", q(&game)).as_bytes());
        put(d.join("List/profiles/Main/plugins.txt"), b"*a.esp\r\n"); put(d.join("List/profiles/Other/plugins.txt"), b"*b.esp\r\n"); put(d.join("List/profiles/Other/settings.ini"), b"[General]\nLocalSettings=true\n"); put(d.join("List/profiles/Other/skyrim.ini"), b"[General]\n");
        let glob = put(d.join("local/ModOrganizer/SSE/ModOrganizer.ini"), "[General]\nselected_profile=@ByteArray(\\x41nd\\xc3\\xa9)\n[Settings]\nbase_directory=X:/nowhere\nprofiles_directory=%BASE_DIR%/p\n".as_bytes());
        let m = Mo2::read(&glob).unwrap(); assert_eq!(m.prof, PathBuf::from("X:/nowhere/p").join("Andé")); assert_eq!(m.mods, PathBuf::from("X:/nowhere/mods")); assert_eq!(m.game, None);
        let pc = Pc { local: d.join("local"), docs: d.join("docs") }; let ini = put(d.join("docs/My Games/Skyrim Special Edition GOG/Skyrim.ini"), b"");
        // the selected profile, seen in the folder of the GOG version
        put(d.join("local/Skyrim Special Edition GOG/plugins.txt"), b"*a.esp\r\n"); let inis = [glob, port]; let (m, l) = inside(&inis, &pc).unwrap(); assert_eq!((m.game.as_deref(), l.dir, l.ini), (Some(game.as_path()), d.join("List/profiles/Main"), ini));
        // started with another profile than the selected one
        put(d.join("local/Skyrim Special Edition GOG/plugins.txt"), b"*b.esp\r\n"); let l = inside(&inis, &pc).unwrap().1; assert_eq!((l.dir, l.ini), (d.join("List/profiles/Other"), d.join("List/profiles/Other/skyrim.ini")));
        // nothing fits: the selected one that exists
        put(d.join("local/Skyrim Special Edition GOG/plugins.txt"), b"*c.esp\r\n"); assert_eq!(inside(&inis, &pc).unwrap().1.dir, d.join("List/profiles/Main")); assert!(inside(&[], &pc).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn stores() {
        let d = dir("stores"); let g = d.join("lib/Skyrim"); put(g.join("SkyrimSE.exe"), b""); put(g.join("Data/Tools/NPC Studio.exe"), b""); put(g.join("EOSSDK-Win64-Shipping.dll"), b""); let pc = Pc { local: d.join("l"), docs: d.join("m") };
        assert_eq!(plain(&g, &pc).dir, d.join("l/Skyrim Special Edition EPIC")); put(d.join("l/Skyrim Special Edition/plugins.txt"), b""); assert_eq!(plain(&g, &pc).dir, d.join("l/Skyrim Special Edition"));
        assert_eq!(around(&g.join("Data/Tools/NPC Studio.exe")), Some(g.clone())); assert!(wrong_game(&g).is_none()); put(d.join("vr/SkyrimVR.exe"), b""); assert!(wrong_game(&d.join("vr")).is_some_and(|e| e.contains("Skyrim VR")));
        assert_eq!(steam_libraries("\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\Games\"\n"), [PathBuf::from("C:\\Program Files (x86)\\Steam"), PathBuf::from("E:\\Games")]);
        assert_eq!(vortex_game(r#"{"settings": {"window": {"size": 3}, "gameMode": {"discovered": {"fallout4": {"path": "D:\\F4"}, "skyrimse": {"tools": {}, "path": "E:\\Games\\Skyrim 2"}}}}, "persistent": {}}"#), Some("E:\\Games\\Skyrim 2".into())); assert_eq!(vortex_game(r#"{"settings": {"gameMode": {"discovered": {"skyrimse": {}}}}}"#), None);
        assert_eq!(epic_folder("{\n\t\"FormatVersion\": 0,\n\t\"InstallLocation\": \"D:\\\\Epic\\\\Skyrim\",\n}"), Some(PathBuf::from("D:\\Epic\\Skyrim"))); let _ = std::fs::remove_dir_all(&d);
    }
}
