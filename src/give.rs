//! Outside of the window: whether Vortex started this program, the game it manages, showing files and folders, and picking a folder.
use std::path::{Path, PathBuf};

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
