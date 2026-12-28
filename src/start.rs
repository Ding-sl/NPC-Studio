//! Before anything can be shown: reading the load order, why it did not work, and a word to people who started the program outside MO2.
use super::*;

/// How mods get into the game on this PC, as far as it can be told.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Mo2, /// MO2 is there, but the program was not started from it
    Forgot, Vortex, Other }
/// `--way mo2|forgot|vortex|other` pretends one of them, for trying the words out.
pub fn way(c: &Core) -> Way {
    static W: std::sync::OnceLock<Way> = std::sync::OnceLock::new();
    *W.get_or_init(|| match arg("--way").as_deref() { Some("mo2") => Way::Mo2, Some("forgot") => Way::Forgot, Some("vortex") => Way::Vortex, Some("other") => Way::Other,
        _ if c.store.own_folder || inside_mo2() => Way::Mo2, _ if mo2_running() => Way::Forgot, _ if vortex(&c.store.dir) => Way::Vortex, _ if mo2_used() => Way::Forgot, _ => Way::Other })
}
/// Vortex leaves a list of what it put into the Data folder.
fn vortex(data: &std::path::Path) -> bool { std::fs::read_dir(data).is_ok_and(|r| r.flatten().any(|e| { let n = e.file_name().to_string_lossy().to_ascii_lowercase(); n.starts_with("vortex.deployment") && n.ends_with(".json") })) }
/// An MO2 instance was set up for Skyrim Special Edition, or MO2 was used at all.
fn mo2_used() -> bool {
    #[cfg(windows)] { if winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Software\\Mod Organizer Team\\Mod Organizer").is_ok() { return true; } std::env::var_os("LOCALAPPDATA").and_then(|p| std::fs::read_dir(PathBuf::from(p).join("ModOrganizer")).ok()).is_some_and(|r| r.flatten().any(|e| e.path().join("ModOrganizer.ini").is_file())) }
    #[cfg(not(windows))] false
}
/// What the program that manages the mods is called in a sentence.
pub fn manager(c: &Core) -> &'static str { match way(c) { Way::Mo2 | Way::Forgot => "MO2", Way::Vortex => "Vortex", Way::Other => "your mod manager" } }
/// How to make our plugin load last, as a sentence.
pub fn to_the_end(c: &Core) -> String { let p = npcstudio::save::PLUGIN; match way(c) { Way::Mo2 => format!("In MO2, drag {p} to the bottom of the plugin list"), Way::Vortex => format!("In Vortex, open Plugins and give {p} the group Late Loaders or a rule to load after everything else"), _ => format!("Make {p} load after all other plugins") } }
fn page(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| { ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { let w = (ui.available_width() - 48.0).min(600.0); let side = (ui.available_width() - w) / 2.0; ui.add_space(((ui.available_height() - 380.0) / 2.5).max(24.0));
        ui.horizontal_top(|ui| { ui.spacing_mut().item_spacing.x = 0.0; ui.add_space(side); ui.vertical(|ui| { ui.set_width(w); ui.spacing_mut().item_spacing = vec2(8.0, 8.0); add(ui, w); }); }); }); });
}
fn steps(ui: &mut Ui, w: f32, title: &str, v: &[&str]) { Frame::new().fill(PANEL).corner_radius(8).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| { ui.set_width(w - 32.0); ui.label(RichText::new(title).font(bold(15.0)).color(Color32::WHITE)); for (i, t) in v.iter().enumerate() { ui.horizontal_top(|ui| { ui.add_sized([16.0, 18.0], Label::new(RichText::new(format!("{}", i + 1)).color(ICE))); ui.add(Label::new(*t).wrap()); }); } }); }
const ADD: [&str; 3] = ["In MO2, press the button with the gears at the top.", "Press +, choose Add from file, and pick NPC Studio.exe. Press OK.", "Pick NPC Studio in the list at the top right and press Run."];
impl App {
    pub(super) fn starting(&mut self, ui: &mut Ui) {
        if let Some(e) = &self.error { page(ui, |ui, w| {
            ui.label(RichText::new("NPC Studio could not start").font(display(28.0)).color(Color32::WHITE)); ui.add_space(4.0); banner(ui, WARN, e); ui.add_space(4.0);
            if !inside_mo2() && (cfg!(not(windows)) || mo2_used()) { steps(ui, w, "If you use Mod Organizer 2, start NPC Studio from there", &ADD); }
            ui.label(RichText::new("Details are in NPC Studio log.txt, next to the program.").size(13.0).color(MUTED)); ui.add_space(12.0); ui.horizontal(|ui| if ui.add(Button::new(RichText::new("Close").color(BG).strong()).fill(ICE).min_size(vec2(120.0, 36.0))).clicked() { log("closed"); std::process::exit(0); });
        }); return; }
        CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| { let c = ui.max_rect().center(); let t = self.start.elapsed().as_secs_f32();
            ui.painter().text(c, Align2::CENTER_CENTER, "Reading your load order", display(24.0), TEXT); ui.painter().text(c + vec2(0.0, 32.0), Align2::CENTER_CENTER, if t < 20.0 { "This takes a few seconds." } else { "Still reading. Large mod lists on slow drives can take a minute or two." }, FontId::proportional(14.0), MUTED);
            let w = 180.0; let t = (t * 0.7).fract(); let y = c.y + 62.0; ui.painter().line_segment([pos2(c.x - w / 2.0, y), pos2(c.x + w / 2.0, y)], Stroke::new(3.0, LINE)); let x = c.x - w / 2.0 + t * (w - 50.0); ui.painter().line_segment([pos2(x, y), pos2(x + 50.0, y)], Stroke::new(3.0, ICE)); ui.ctx().request_repaint_after(std::time::Duration::from_millis(30)); });
    }
    /// Started on its own although there is an MO2: without this, people would wonder where their mods are and save into the game's own folder.
    pub(super) fn wrong_door(&mut self, ui: &mut Ui) {
        page(ui, |ui, w| {
            ui.label(RichText::new("Start NPC Studio from MO2").font(display(28.0)).color(Color32::WHITE)); ui.label(RichText::new("It was started on its own, so it can't see your MO2 mods. It would show the game without them, and save into Skyrim's Data folder instead of a mod.").size(15.0).color(MUTED)); ui.add_space(8.0);
            steps(ui, w, "How to start it from MO2", &ADD); ui.add_space(12.0);
            ui.horizontal(|ui| { if ui.add(Button::new(RichText::new("Close").color(BG).strong()).fill(ICE).min_size(vec2(120.0, 36.0))).clicked() { log("closed"); std::process::exit(0); } if ui.add(Button::new("Go on without MO2").min_size(vec2(0.0, 36.0))).clicked() { self.alone = true; } });
        });
    }
}
