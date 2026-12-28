//! The first page when the program was not started from MO2: the Output Path and Start NPC Studio. With Vortex, the first start also adds our own mod there.
use super::*;
use npcstudio::{save::MOD, spot::{Kind, Spot}};
use std::{path::Path, time::{Duration, Instant}};

/// What is shown before the load order is read.
#[derive(PartialEq)]
pub enum Front { /// the game is being looked for
    Looking, Page, /// Start was pressed, and edits of an older version move to their new place
    Moving, /// nothing to ask, or everything was answered
    Gone }
enum Doing { Nothing, /// a folder window is open
    Picking, /// the mod for Vortex is being made
    Making, /// Vortex has it, or the user has to give it to Vortex: `sent`
    Waiting { zip: PathBuf, sent: bool, since: Instant } }
pub struct Welcome { spot: Spot, go: mpsc::Sender<Spot>, /// what stands in the field, and what stood there when it was last looked at
    path: String, seen: String, /// Start was pressed; it goes on as soon as the place is ready
    going: bool, /// what the user tried last did not work
    wrong: Option<String>, doing: Doing, /// our mod just arrived in Vortex
    added: Option<Instant>, /// answers to older questions no longer count
    turn: u32, asking: bool, asked: Instant }
/// What an answer from the background does to the page.
type After = Box<dyn FnOnce(&mut Welcome) + Send>;

/// Show the page. `go` gets the place when Start is pressed; `wrong`: why the last start stopped.
pub fn welcome(spot: Spot, go: mpsc::Sender<Spot>, wrong: Option<String>) -> Done {
    Done::Apply(Box::new(move |app, _, _| { app.letters.need_all([spot.game.to_string_lossy().as_ref(), spot.dir.to_string_lossy().as_ref()]); app.front = Front::Page; let mut w = Welcome { spot, go, path: String::new(), seen: String::new(), going: false, wrong, doing: Doing::Nothing, added: None, turn: 0, asking: false, asked: Instant::now() }; w.show(); app.welcome = Some(w); }))
}
/// Older edits are where they belong, now the load order is read.
pub fn settled() -> Done { Done::Apply(Box::new(|app, _, _| { app.front = Front::Gone; app.start = Instant::now(); })) }
pub fn moved(n: usize) -> Done { Done::Apply(Box::new(move |app, _, _| app.message = Some((true, format!("Ready. {} moved over from the game's Data folder.", finish::people(n)))))) }

fn sentence(t: &str) -> String { let t = t.trim(); if t.ends_with(['.', '!', '?']) { t.into() } else { format!("{t}.") } }
/// Inside a line, or its text would not be in the middle.
fn button(ui: &mut Ui, t: &str, on: bool) -> bool { ui.horizontal(|ui| ui.add_enabled(on, Button::new(RichText::new(t).color(BG).strong()).fill(ICE).min_size(vec2(180.0, 36.0))).clicked()).inner }
/// A name, a field for a folder, and Browse at its end. Returns (the text was finished with Enter or by leaving the field, Browse was pressed).
fn field(ui: &mut Ui, w: f32, name: &str, text: &mut String, hint: &str, on: bool) -> (bool, bool) {
    ui.label(RichText::new(name).font(bold(15.0)).color(Color32::WHITE)); let (mut done, mut browse) = (false, false);
    ui.horizontal(|ui| { let r = ui.add_enabled(on, TextEdit::singleline(text).hint_text(hint).desired_width(w - 96.0).margin(vec2(10.0, 9.0))); done = r.lost_focus(); browse = ui.add_enabled(on, Button::new("Browse").min_size(vec2(88.0, 36.0))).clicked(); }); (done, browse)
}
/// The line that moves while something is being waited for.
pub(super) fn moving(ui: &Ui, left: f32, w: f32, y: f32, t: f32) {
    let t = (t * 0.7).fract(); ui.painter().line_segment([pos2(left, y), pos2(left + w, y)], Stroke::new(3.0, LINE)); let x = left + t * (w - 50.0); ui.painter().line_segment([pos2(x, y), pos2(x + 50.0, y)], Stroke::new(3.0, ICE)); ui.ctx().request_repaint_after(Duration::from_millis(30));
}
/// What the page was asked to do.
enum Ask { Start, Game, Pick, Typed, Show(PathBuf) }
impl Welcome {
    fn idle(&self) -> bool { matches!(self.doing, Doing::Nothing | Doing::Waiting { .. }) }
    /// The place in the field, unless something else is being typed there.
    fn show(&mut self) {
        let s = &self.spot; let p = if s.kind == Kind::Nowhere { s.staging.as_ref().map(|d| d.join(MOD)).unwrap_or_default() } else { s.dir.clone() }; let p = p.to_string_lossy().into_owned(); if self.path == self.seen { self.path = p.clone(); } self.seen = p;
    }
    fn typed(&self) -> bool { self.path.trim() != self.seen }
    fn draw(&mut self, ui: &mut Ui, w: f32) -> Option<Ask> {
        let mut ask = None; let idle = self.idle() && !self.going; let lost = self.spot.game.as_os_str().is_empty();
        ui.label(RichText::new("NPC Studio").font(display(28.0)).color(Color32::WHITE)); ui.add_space(12.0);
        if lost { let mut none = String::new(); if field(ui, w, "Game Path", &mut none, "The folder with SkyrimSE.exe", idle).1 { ask = Some(Ask::Game); } }
        else { let (done, browse) = field(ui, w, "Output Path", &mut self.path, "", idle); if browse { ask = Some(Ask::Pick); } else if done && self.typed() { ask = Some(Ask::Typed); } }
        // right after it was added, Vortex is still putting our mod into the game
        let s = &self.spot; let early = s.off && self.added.is_some_and(|t| t.elapsed().as_secs() < 10); let v: Vec<&String> = [&self.wrong, &s.trouble, &s.warning].into_iter().flatten().filter(|t| !(early || self.going) || Some(*t) != s.warning.as_ref()).take(if lost { 1 } else { 2 }).collect();
        if !v.is_empty() { ui.add_space(4.0); for t in v { banner(ui, WARN, &sentence(t)); } } ui.add_space(12.0);
        let mut stop = false;
        if let Doing::Waiting { zip, sent, since } = &self.doing {
            let t = since.elapsed().as_secs_f32(); ui.label(RichText::new(if *sent { "Adding NPC Studio Output to Vortex" } else { "Vortex was not found" }).color(TEXT)); let (r, _) = ui.allocate_exact_size(vec2(w, 10.0), Sense::hover()); moving(ui, r.left(), r.width(), r.center().y, t * 180.0 / w);
            if !*sent || t > 8.0 { ui.add(Label::new(RichText::new("Drag this file onto the Mods page in Vortex. NPC Studio then starts by itself.").color(MUTED)).wrap()); ui.add_space(4.0); ui.horizontal(|ui| { if ui.add(Button::new("Show the file").min_size(vec2(0.0, 36.0))).clicked() { ask = Some(Ask::Show(zip.clone())); } if ui.add(Button::new("Cancel").min_size(vec2(0.0, 36.0))).clicked() { stop = true; } }); }
        } else { let can = !lost && !self.going && !matches!(self.doing, Doing::Making) && (s.trouble.is_none() || self.typed()); let enter = can && ask.is_none() && ui.input(|i| i.key_pressed(Key_::Enter)) && ui.ctx().memory(|m| m.focused().is_none()); if button(ui, "Start NPC Studio", can) || enter { ask = Some(Ask::Start); } }
        if stop { self.doing = Doing::Nothing; self.going = false; self.turn += 1; self.asking = false; } ui.add_space(24.0); ask
    }
}
impl App {
    /// The page is up and waits for the user.
    pub(super) fn greeting(&self) -> bool { self.front == Front::Page && self.welcome.as_ref().is_some_and(|w| !matches!(w.doing, Doing::Making)) }
    pub(super) fn welcome_page(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let Some(w) = &mut self.welcome else { return }; let mut ask = None; start::page(ui, |ui, width| ask = w.draw(ui, width));
        match ask {
            Some(Ask::Start) => { w.going = true; w.wrong = None; if w.typed() && w.idle() { self.typed(); } }
            Some(Ask::Typed) => self.typed(),
            Some(Ask::Pick) => { let at = if w.spot.kind == Kind::Nowhere { w.spot.game.clone() } else { w.spot.dir.clone() }; let q = give::ask("Output Path", &at, frame); w.pick(); self.ask_spot(move |s| { let p = give::folder(q); let r = p.as_deref().map(|p| s.choose(Some(p))); chosen(r) }); }
            Some(Ask::Game) => { let at = w.spot.game.clone(); let q = give::ask("The folder with SkyrimSE.exe", &at, frame); w.pick(); self.ask_spot(move |s| { let r = give::folder(q).map(|p| other_game(&p).map(|n| *s = n)); chosen(r) }); }
            Some(Ask::Show(p)) => { std::thread::spawn(move || give::show(&p)); }
            None => {}
        }
        // Start was pressed: with Vortex our mod has to be there first
        let Some(w) = &mut self.welcome else { return };
        if w.going && matches!(w.doing, Doing::Nothing) { let settled = !w.spot.off || w.added.is_none_or(|t| t.elapsed().as_secs() >= 10);
            if w.spot.kind == Kind::Nowhere && w.spot.trouble.is_none() { w.doing = Doing::Making; self.ask_spot(|s| match s.hand_over() { Err(e) => { log(&format!("no mod for Vortex: {e}")); Box::new(move |w| { w.doing = Doing::Nothing; w.going = false; w.wrong = Some(e); }) } Ok(zip) => { let sent = to_vortex(&zip); Box::new(move |w| w.doing = Doing::Waiting { zip, sent, since: Instant::now() }) } }); }
            else if w.spot.ready() && settled { let w = self.welcome.take().unwrap(); log(&format!("start, {:?} {}", w.spot.kind, w.spot.dir.display())); self.front = if w.spot.old > 0 { Front::Moving } else { Front::Gone }; self.start = Instant::now(); let _ = w.go.send(w.spot); return; }
            else if w.added.is_none_or(|t| t.elapsed().as_secs() >= 20) && w.spot.trouble.is_some() { w.going = false; } }
        // things change in Vortex while this page is open
        let Some(w) = &mut self.welcome else { return }; if w.idle() && !w.asking && w.asked.elapsed() >= Duration::from_secs(1) {
            w.asked = Instant::now(); self.ask_spot(move |s| { s.again(); Box::new(|w| if matches!(w.doing, Doing::Waiting { .. }) && w.spot.kind != Kind::Nowhere { w.doing = Doing::Nothing; w.added = Some(Instant::now()); w.wrong = None; }) }); if let Some(w) = &mut self.welcome { w.asking = true; }
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }
    /// Use the folder that was typed; nothing typed: back to the usual one.
    fn typed(&mut self) { let Some(w) = &mut self.welcome else { return }; let t = w.path.trim().trim_matches('"').to_string(); w.pick(); self.ask_spot(move |s| { let r = s.choose((!t.is_empty()).then(|| Path::new(&t))); let bad = r.is_err(); let f = chosen(Some(r)); Box::new(move |w| { f(w); if bad { w.going = false; } }) }); }
    /// Do something slow with the place in the background, then change the page. A newer question makes the answer worthless.
    fn ask_spot(&mut self, f: impl FnOnce(&mut Spot) -> After + Send + 'static) {
        let Some(w) = &mut self.welcome else { return }; w.turn += 1; w.asking = false; let turn = w.turn; let mut s = w.spot.clone(); let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let r: After = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut s))).unwrap_or_else(|_| Box::new(|w| { w.doing = Doing::Nothing; w.wrong = Some("Something unexpected went wrong. Details are in NPC Studio log.txt.".into()); }));
            for n in s.notes.drain(..) { log(&n); } let _ = tx.send(Done::Apply(Box::new(move |app, _, _| { let Some(w) = app.welcome.as_mut().filter(|w| w.turn == turn) else { return }; app.letters.need_all([s.game.to_string_lossy().as_ref(), s.dir.to_string_lossy().as_ref()]); w.spot = s; w.asking = false; r(w); w.show(); }))); ctx.request_repaint(); });
    }
}
impl Welcome { fn pick(&mut self) { self.doing = Doing::Picking; self.wrong = None; self.added = None; } }
/// None: the folder window was closed without picking one.
fn chosen(r: Option<Result<(), String>>) -> After { Box::new(move |w| { w.doing = Doing::Nothing; match r { Some(Err(e)) => { log(&format!("not a place to save: {e}")); w.wrong = Some(e); } Some(Ok(())) => w.path = w.seen.clone(), None => {} } }) }
/// True when Vortex was found and told to install the mod.
fn to_vortex(zip: &Path) -> bool {
    let Some(v) = give::vortex() else { log("Vortex.exe was not found"); return false }; let r = give::install(&v, zip); log(&format!("giving {} to {}, running: {}, {r:?}", zip.display(), v.exe.display(), v.running)); r.is_ok()
}
