//! Test only: saves people in a setup made by tools/vx.py the way the program does when it is started without MO2.
//! `probe vsave <root> <editor ID>...` gives each of them other hair and saves; `-<editor ID>` takes someone out again. HAIR=n picks the n-th style that fits (1 when not set), PAINT=1 adds war paint, so that they get a skin of their own, KILL=n cuts the save off after n steps on disk, FAIL=n lets the disk refuse everything from then on, AT=n runs the command in DO before step n, as Vortex or another program might.
//! `probe vlook <root>` changes nothing and tells what the program sees.
//! `probe vmove <root>` does what the welcome page does with edits of 1.0.0: before our mod is in Vortex the button that makes it, afterwards Start. KILL and FAIL as above.
//! `probe vspot <root>` prints the place that was found; `probe vpick <root> <folder>|usual` picks one. MEANWHILE=<command> runs between looking and saving.
use npcstudio::{esp::Key, face, home, save::{self, Store}, scene, setup::{self, Game}};
use npcstudio::spot::{Kind, Spot};
use std::{collections::HashMap, path::{Path, PathBuf}};

/// What `find_spot` in main.rs does, with <root> in place of what Windows says. What the program remembers goes where LOCALAPPDATA points.
fn spot(root: &Path) -> Spot { let game = root.join("game"); let pc = home::Pc { local: root.join("appdata"), docs: root.join("user").join("Documents") }; let lists = home::plain(&game, &pc); Spot::find(&game, &lists, &home::Pc { local: std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or(pc.local.clone()), ..pc }) }
/// What `open_game` in main.rs does without MO2.
#[allow(dead_code)] // for the reading checks
pub fn open(root: &Path) -> (Game, Store) { let (g, st, _) = open_at(root); (g, st) }
fn open_at(root: &Path) -> (Game, Store, Option<Spot>) {
    if let Ok(p) = std::env::var("PROTO") { let game = root.join("game"); let pc = home::Pc { local: root.join("appdata"), docs: root.join("user").join("Documents") }; let (g, st) = sketch(&game, &home::plain(&game, &pc), &p); return (g, st, None); }
    let s = spot(root); let mut st = s.store(); if std::env::var("SIDE").is_ok_and(|v| v == "in") { st.side = PathBuf::new(); } if s.kind == Kind::Nowhere { st.dir = root.join("nowhere"); st.own_folder = false; } (s.open(&st), st, Some(s))
}
/// The lines for vxtest.py about the place.
fn tell(s: &Spot) { if s.off { println!("off\t{}", s.warning.as_deref().unwrap_or("")); } if s.old > 0 { println!("old\t{}", s.old); } if let Some(w) = &s.warning { println!("warning\t{w}"); } if let Some(w) = &s.trouble { println!("place\t{w}"); } for n in &s.notes { println!("log\t{n}"); } }
/// Stop dead, or let the disk refuse everything, after that many steps.
fn cut() { let num = |n: &str| std::env::var(n).ok().and_then(|s| s.parse::<usize>().ok()); if let Some(n) = num("KILL") { std::panic::set_hook(Box::new(|_| {})); save::safe::KILL.store(n, std::sync::atomic::Ordering::Relaxed); } if let Some(n) = num("FAIL") { save::safe::FAIL.store(n, std::sync::atomic::Ordering::Relaxed); } }
fn place(a: &[String], root: &Path) {
    let mut s = spot(root); let r = match a[1].as_str() { "vpick" => { cut(); let p = PathBuf::from(&a[3]); s.choose((a[3] != "usual").then_some(p.as_path())).map(|_| String::new()) }
        "vmove" => { cut(); match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| if s.kind == Kind::Nowhere { s.hand_over().map(|z| format!("ZIP\t{}", z.display())) } else { s.settle().map(|n| format!("MOVED\t{n}")) })) { Ok(r) => r, Err(_) => { println!("CUT OFF"); std::process::exit(3); } } } _ => Ok(String::new()) };
    println!("kind\t{:?}\t{:?}\t{}", s.kind, s.by, s.dir.display()); tell(&s); match r { Ok(t) => println!("{t}"), Err(e) => { println!("REFUSED\t{e}"); std::process::exit(1); } }
}
/// Not for the program: the simplest way to save into our Vortex mod, to show that the checks in tools/vxtest.py can be passed and which ones need more than this. PROTO=<our mod folder>|<folder of a mod with faces, winner first>|...
fn sketch(game: &Path, lists: &home::Lists, p: &str) -> (Game, Store) {
    let mut v = p.split('|').map(PathBuf::from); let dir = v.next().unwrap(); let below: Vec<PathBuf> = v.collect(); let mut roots = vec![game.join("Data")]; roots.extend(below.iter().rev().cloned()); roots.push(dir.clone());
    let st = Store { dir, plugin: save::PLUGIN.into(), own_folder: true, below, ..Default::default() }; (setup::open(game, &lists.dir, Some(&lists.ini), roots, &st), st)
}
/// The n-th hair that fits this person and that all files are there for.
fn hair(g: &Game, c: &face::Cache, o: &scene::Head, n: usize) -> Option<face::Npc> {
    let db = &g.db; let sex = if o.npc.female { 4 } else { 2 }; let mine = scene::own(db, o, &o.npc, 3); let mut all: Vec<Key> = db.all(b"HDPT"); all.sort();
    all.into_iter().filter_map(|k| face::head_part(db, k)).filter(|h| h.kind == 3 && h.flags & 9 == 1 && h.flags & sex != 0 && !h.model.is_empty() && Some(h.key) != mine && face::allowed(db, h, o.npc.race) && g.vfs.read(&h.model).is_some_and(|d| npcstudio::nifw::Doc::parse(&d).is_some()))
        .filter_map(|h| { let mut m = o.npc.clone(); scene::set_own(g, c, o, &mut m, 3, Some(h.key)); let d = scene::dress(g, c, o, &m, None); scene::missing(g, o, &d).is_empty().then_some(m) }).nth(n.max(1) - 1)
        .map(|mut m| { if std::env::var("PAINT").is_ok() { if let Some(t) = o.race.sex[m.female as usize].tints.iter().find(|t| t.kind == 7) { m.tints.retain(|x| x.index != t.index); m.tints.push(face::Tint { index: t.index, color: [90, 20, 20, 0], value: 0.7, preset: -1 }); } } m })
}
pub fn run(a: &[String]) {
    let root = PathBuf::from(&a[2]); let root = std::fs::canonicalize(&root).unwrap_or(root); if ["vmove", "vspot", "vpick"].contains(&a[1].as_str()) { return place(a, &root); } let (g, st, at) = open_at(&root); let c = face::Cache::default(); let db = &g.db; let num = |n: &str| std::env::var(n).ok().and_then(|s| s.parse::<usize>().ok());
    let saved = st.looks(db); println!("saves to\t{}", st.dir.display()); println!("in our mod\t{}\tswitched on\t{}\tloads after ours\t{}", saved.len(), !g.ours_off, g.after_ours.join(", ")); if let Some(s) = &at { tell(s); } if let Some(t) = st.safe.trouble() { println!("TROUBLE\t{t}"); std::process::exit(2); } for n in st.safe.notes() { println!("note\t{n}"); }
    if st.vortex.is_some() { let p: Vec<_> = saved.keys().map(|k| face::facegen_paths(db, *k)).collect(); let t = std::time::Instant::now(); let s = npcstudio::standing::standing(&st, &root.join("game/Data"), &home::plain(&root.join("game"), &home::Pc { local: root.join("appdata"), docs: root.join("user").join("Documents") }).dir, &p);
        println!("standing\t{s:?}\t{:?}", t.elapsed()); if s.off { println!("off\tour mod is not in the game"); } for (m, n) in &s.beaten { println!("beaten\t{n}\t{m}"); } if s.lost > 0 { println!("lost\t{}", s.lost); } if s.waiting > 0 { println!("waiting\t{}", s.waiting); } }
    if a[1] == "vlook" { let mut v: Vec<_> = saved.iter().map(|x| (db.label(*x.0), x.1.edid.clone(), g.vfs.source(&face::facegen_paths(db, *x.0).0), scene::load(&g, &c, &st, *x.0, true).is_some_and(|o| o.exported))).collect(); v.sort(); for (l, e, p, ok) in v { println!("person\t{e}\t{l}\tface from\t{}\treadable\t{ok}", p.map(|p| p.display().to_string()).unwrap_or_default()); } return; }
    if let Some(s) = at.filter(|s| !s.ready()) { println!("REFUSED\t{}", s.trouble.unwrap_or("no place to save".into())); std::process::exit(1); } // the welcome page does not let anyone start
    let mut edits = HashMap::new(); for e in &a[3..] { let (off, e) = match e.strip_prefix('-') { Some(e) => (true, e), None => (false, e.as_str()) }; let k = db.find(b"NPC_", e).unwrap_or_else(|| panic!("nobody is called {e}")); let o = scene::load(&g, &c, &st, k, true).unwrap_or_else(|| panic!("{e} has no face")); edits.insert(k, if off { o.npc.clone() } else { hair(&g, &c, &o, num("HAIR").unwrap_or(1)).unwrap_or_else(|| panic!("no hair fits {e}")) }); }
    if let Ok(c) = std::env::var("MEANWHILE") { assert!(std::process::Command::new("sh").arg("-c").arg(c).stdout(std::process::Stdio::null()).status().is_ok_and(|s| s.success())); } cut();
    if let Some(n) = num("AT") { *save::safe::MEANWHILE.lock().unwrap() = Some((n, || { let o = std::process::Command::new("sh").arg("-c").arg(std::env::var("DO").unwrap()).output().unwrap(); println!("MEANWHILE\t{}", String::from_utf8_lossy(&o.stdout).trim().replace('\n', "; ")); })); }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| save::save(&g, &c, &st, &saved, &edits, &|_, _| {}))) {
        Err(_) => { println!("CUT OFF"); std::process::exit(3); }
        Ok(Err(e)) => { println!("REFUSED\t{e}"); std::process::exit(1); }
        Ok(Ok(r)) => { for (k, w) in &r.refused { println!("refused\t{}\t{w}", db.edid(*k)); } for w in &r.warnings { println!("warning\t{w}"); } println!("SAVED\t{}\ttaken out\t{}\tneeds\t{}", r.people, r.removed, r.needs.join(", ")); match save::verify(&g, &st, &r.looks) { Ok(_) => println!("read back\tgood"), Err(e) => println!("read back\tBAD {e}") } } }
}
