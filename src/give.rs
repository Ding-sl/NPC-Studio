//! Outside of the window: finding Vortex, giving it a mod to install, and showing files and folders.
use std::path::{Path, PathBuf};

/// Vortex.exe, and whether it is running.
pub struct Vortex { pub exe: PathBuf, pub running: bool }

/// Every running program: its number, the one that started it, its file name.
#[cfg(windows)]
fn programs() -> Vec<(u32, u32, String)> {
    use windows_sys::Win32::{Foundation::*, System::Diagnostics::ToolHelp::*}; let mut v = vec![];
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); if s == INVALID_HANDLE_VALUE { return v; } let mut e: PROCESSENTRY32W = std::mem::zeroed(); e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(s, &mut e); while ok != 0 { let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0); v.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n]))); ok = Process32NextW(s, &mut e); } CloseHandle(s);
    }
    v
}
#[cfg(windows)]
fn file_of(id: u32) -> Option<PathBuf> {
    use windows_sys::Win32::{Foundation::*, System::Threading::*};
    unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id); if h.is_null() { return None; } let mut b = [0u16; 1024]; let mut l = 1024u32; let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut l) != 0; CloseHandle(h); ok.then(|| PathBuf::from(String::from_utf16_lossy(&b[..l as usize]))) }
}
/// Where Vortex is: the running one (the one that started us first), the one that opens links of Nexus Mods, what Windows can uninstall, the usual folder.
#[cfg(windows)]
pub fn vortex() -> Option<Vortex> {
    use winreg::{enums::*, RegKey}; let is = |p: &Path| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Vortex.exe")) && p.is_file();
    let all = programs(); let me = std::process::id(); let parent = all.iter().find(|p| p.0 == me).map(|p| p.1); let mut run: Vec<u32> = all.iter().filter(|p| p.2.eq_ignore_ascii_case("Vortex.exe")).map(|p| p.0).collect(); run.sort_by_key(|p| Some(*p) != parent);
    let running = !run.is_empty(); let found = |exe: PathBuf| Some(Vortex { exe, running }); if let Some(p) = run.into_iter().filter_map(file_of).find(|p| is(p)) { return found(p); }
    if let Some(p) = RegKey::predef(HKEY_CLASSES_ROOT).open_subkey("nxm\\shell\\open\\command").and_then(|k| k.get_value::<String, _>("")).ok().and_then(|c| program(&c)).filter(|p| is(p)) { return found(p); }
    for (root, k) in [(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"), (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"), (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall")] {
        let Ok(k) = RegKey::predef(root).open_subkey(k) else { continue };
        for e in k.enum_keys().flatten().filter_map(|n| k.open_subkey(n).ok()) { let get = |v: &str| e.get_value::<String, _>(v).ok().filter(|v| !v.is_empty()); if !get("DisplayName").is_some_and(|n| named(&n)) { continue; }
            let dir = get("InstallLocation").map(PathBuf::from).into_iter().chain(get("UninstallString").and_then(|c| program(&c)).and_then(|p| p.parent().map(|p| p.into()))).map(|d| d.join("Vortex.exe"));
            if let Some(p) = get("DisplayIcon").and_then(|c| program(&c)).into_iter().chain(dir).find(|p| is(p)) { return found(p); } } }
    ["ProgramW6432", "ProgramFiles"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join("Black Tree Gaming Ltd").join("Vortex").join("Vortex.exe")).find(|p| is(p)).and_then(found)
}
/// For tests: `--vortex <file>` stands for Vortex.exe.
#[cfg(not(windows))]
pub fn vortex() -> Option<Vortex> { super::arg("--vortex").map(|p| Vortex { exe: p.into(), running: true }) }
/// Vortex started this program, straight or through a script.
#[cfg(windows)]
pub fn from_vortex() -> bool { let all = programs(); let mut id = std::process::id(); for _ in 0..3 { let Some(up) = all.iter().find(|p| p.0 == id).and_then(|p| all.iter().find(|q| q.0 == p.1 && q.0 != id)) else { return false }; if up.2.eq_ignore_ascii_case("Vortex.exe") { return true; } id = up.0; } false }
#[cfg(not(windows))]
pub fn from_vortex() -> bool { super::flag("--from-vortex") }
/// The copy of the game that Vortex manages. Its own database is in use while it runs, but it leaves a readable copy of it in its folder every hour.
pub fn vortex_game() -> Option<PathBuf> {
    let mut v: Vec<(Option<std::time::SystemTime>, PathBuf)> = [("APPDATA", "Vortex"), ("ProgramData", "vortex")].iter().filter_map(|(v, n)| Some(PathBuf::from(std::env::var_os(v)?).join(n))).flat_map(|d| ["state_backups_full", "state_backups"].map(|n| d.join("temp").join(n))).filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|r| r.flatten()).filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).map(|e| (e.metadata().and_then(|m| m.modified()).ok(), e.path())).collect();
    v.sort(); v.into_iter().rev().take(4).find_map(|x| npcstudio::home::vortex_game(&String::from_utf8_lossy(&std::fs::read(x.1).ok()?)).filter(|g| npcstudio::home::is_game(g)))
}
/// "Vortex" or "Vortex 1.9.12", not another program whose name only starts like it.
#[cfg_attr(not(windows), allow(dead_code))]
fn named(n: &str) -> bool { let n = n.trim().to_ascii_lowercase(); n.strip_prefix("vortex").is_some_and(|r| r.is_empty() || r.starts_with(' ') && r.trim().starts_with(|c: char| c.is_ascii_digit())) }
/// The program in a command line or an icon entry: `"C:\a b\X.exe" "-d" "%1"`, `C:\a b\X.exe,0`.
#[cfg_attr(not(windows), allow(dead_code))]
fn program(c: &str) -> Option<PathBuf> { let c = c.trim(); if let Some(q) = c.strip_prefix('"') { return q.split('"').next().filter(|p| !p.is_empty()).map(PathBuf::from); } let i = c.to_ascii_lowercase().find(".exe")?; Some(PathBuf::from(&c[..i + 4])) }
/// Vortex takes the zip the way it takes one that is dropped on its Mods page. A Vortex that is already open gets it too.
pub fn install(v: &Vortex, zip: &Path) -> std::io::Result<()> {
    use std::process::{Command, Stdio}; let mut c = Command::new(&v.exe); c.arg("--install-archive").arg(zip).env_remove("ELECTRON_RUN_AS_NODE").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()); if let Some(d) = v.exe.parent() { c.current_dir(d); } c.spawn().map(|_| ())
}
/// A window of the Explorer with this file marked, or this folder open.
pub fn show(p: &Path) {
    super::log(&format!("showing {}", p.display()));
    #[cfg(windows)] { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new("explorer.exe"); if p.is_dir() { c.arg(p); } else { c.raw_arg(format!("/select,\"{}\"", p.display())); } let _ = c.spawn(); }
}
/// A folder window that is ready to open. It belongs to our window, so it can't get lost behind it.
#[cfg(windows)]
pub fn ask(title: &str, at: &Path, window: &eframe::Frame) -> rfd::FileDialog { let d = rfd::FileDialog::new().set_title(title).set_parent(window); match at.ancestors().find(|p| p.is_dir()) { Some(p) => d.set_directory(p), None => d } }
/// Waits for the answer: not in the window's thread.
#[cfg(windows)]
pub fn folder(ask: rfd::FileDialog) -> Option<PathBuf> { ask.pick_folder() }
/// For tests: `--pick-folder <folder>` is what the user picks.
#[cfg(not(windows))]
pub fn ask(_: &str, _: &Path, _: &eframe::Frame) {}
#[cfg(not(windows))]
pub fn folder(_: ()) -> Option<PathBuf> { super::arg("--pick-folder").map(|p| p.into()) }

#[cfg(test)]
#[test]
fn programs_in_words() {
    assert_eq!(program("\"C:\\Program Files\\Black Tree Gaming Ltd\\Vortex\\Vortex.exe\" \"-d\" \"%1\""), Some("C:\\Program Files\\Black Tree Gaming Ltd\\Vortex\\Vortex.exe".into())); assert_eq!(program("D:\\Mod tools\\Vortex\\Vortex.exe,0"), Some("D:\\Mod tools\\Vortex\\Vortex.exe".into())); assert_eq!(program("rundll32"), None);
    assert!(named("Vortex") && named("Vortex 2.12.0") && !named("Vortex Wireless Setup") && !named("VortexBox"));
}
