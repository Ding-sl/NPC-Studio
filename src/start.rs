//! Before anything can be shown: reading the load order, why it did not work, and a word to people who started the program outside MO2.
use super::{welcome::Front, *};

/// What puts mods into the game on this PC. `--way mo2|vortex|other` pretends one of them, for trying the words out.
pub fn way(c: &Core) -> By {
    static W: std::sync::OnceLock<Option<By>> = std::sync::OnceLock::new();
    W.get_or_init(|| match arg("--way").as_deref() { Some("mo2") => Some(By::Mo2), Some("vortex") => Some(By::Vortex), Some("other") => Some(By::Other), _ => None }).unwrap_or(c.store.by)
}
/// An MO2 instance was set up for Skyrim Special Edition, or MO2 was used at all.
pub(super) fn mo2_used() -> bool {
    #[cfg(windows)] { if winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Software\\Mod Organizer Team\\Mod Organizer").is_ok() { return true; } std::env::var_os("LOCALAPPDATA").and_then(|p| std::fs::read_dir(PathBuf::from(p).join("ModOrganizer")).ok()).is_some_and(|r| r.flatten().any(|e| e.path().join("ModOrganizer.ini").is_file())) }
    #[cfg(not(windows))] false
}
/// What the program that manages the mods is called in a sentence.
pub fn manager(c: &Core) -> &'static str { match way(c) { By::Mo2 => "MO2", By::Vortex => "Vortex", By::Other => "your mod manager" } }
/// How to make our plugin load after what it needs, or after the plugin `over` that hides faces, as a sentence.
pub fn to_the_end(c: &Core, over: Option<&str>) -> String { let p = npcstudio::save::PLUGIN; match (way(c), over) { (By::Mo2, _) => format!("In MO2, drag {p} to the bottom of the plugin list"), (By::Vortex, None) => "In Vortex, open Plugins and press Sort Now".into(), (By::Vortex, Some(o)) => format!("In Vortex, open Plugins and press Manage Rules. Add: {p}, Must Load After, {o}. Then press Sort Now"), _ => format!("Make {p} load after all other plugins") } }
pub(super) fn page(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| { ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { let w = (ui.available_width() - 48.0).min(600.0); let side = (ui.available_width() - w) / 2.0; ui.add_space(((ui.available_height() - 380.0) / 2.5).max(24.0));
        ui.horizontal_top(|ui| { ui.spacing_mut().item_spacing.x = 0.0; ui.add_space(side); ui.vertical(|ui| { ui.set_width(w); ui.spacing_mut().item_spacing = vec2(8.0, 8.0); add(ui, w); }); }); }); });
}
pub(super) fn steps(ui: &mut Ui, w: f32, title: &str, v: &[&str]) { Frame::new().fill(PANEL).corner_radius(8).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| { ui.set_width(w - 32.0); ui.label(RichText::new(title).font(bold(15.0)).color(Color32::WHITE)); for (i, t) in v.iter().enumerate() { ui.horizontal_top(|ui| { ui.add_sized([16.0, 18.0], Label::new(RichText::new(format!("{}", i + 1)).color(ICE))); ui.add(Label::new(*t).wrap()); }); } }); }
pub(super) const ADD: [&str; 3] = ["In MO2, press the button with the gears at the top.", "Press +, choose Add from file, and pick NPC Studio.exe. Press OK.", "Pick NPC Studio in the list at the top right and press Run."];
impl App {
    pub(super) fn starting(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        if let Some(e) = &self.error { page(ui, |ui, w| {
            ui.label(RichText::new("NPC Studio could not start").font(display(28.0)).color(Color32::WHITE)); ui.add_space(4.0); banner(ui, WARN, e); ui.add_space(4.0);
            if !inside_mo2() && (cfg!(not(windows)) || mo2_used()) { steps(ui, w, "If you use Mod Organizer 2, start NPC Studio from there", &ADD); }
            ui.label(RichText::new("Details are in NPC Studio log.txt, next to the program.").size(13.0).color(MUTED)); ui.add_space(12.0); ui.horizontal(|ui| if ui.add(Button::new(RichText::new("Close").color(BG).strong()).fill(ICE).min_size(vec2(120.0, 36.0))).clicked() { log("closed"); std::process::exit(0); });
        }); return; }
        if self.front == Front::Page { return self.welcome_page(ui, frame); }
        CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| { let c = ui.max_rect().center(); let t = self.start.elapsed().as_secs_f32(); if self.front == Front::Looking && t < 0.5 { return; }
            ui.painter().text(c, Align2::CENTER_CENTER, match self.front { Front::Looking => "Looking for your game", Front::Moving => "Moving your earlier edits", Front::Page | Front::Gone => "Reading your load order" }, display(24.0), TEXT); ui.painter().text(c + vec2(0.0, 32.0), Align2::CENTER_CENTER, if t < 20.0 { "This takes a few seconds." } else { "Still reading. Large mod lists on slow drives can take a minute or two." }, FontId::proportional(14.0), MUTED);
            welcome::moving(ui, c.x - 90.0, 180.0, c.y + 62.0, t); });
    }
}
