//! The first page: the Output Path and Start NPC Studio.
use super::*;
use npcstudio::spot::Spot;
use std::{path::Path, time::{Duration, Instant}};

/// What is shown before the load order is read.
#[derive(PartialEq)]
pub enum Front { /// the game is being looked for
    Looking, Page, /// Start was pressed, and edits of an older version move to their new place
    Moving, /// nothing to ask, or everything was answered
    Gone }
pub struct Welcome { spot: Spot, go: mpsc::Sender<Spot>, /// what stands in the field, and what stood there when it was last looked at
    path: String, seen: String, /// Start was pressed; it goes on as soon as the place is ready
    going: bool, /// what the user tried last did not work
    wrong: Option<String>, /// a folder window is open, or a folder is being tried
    picking: bool, /// answers to older questions no longer count
    turn: u32, asking: bool, asked: Instant }
/// What an answer from the background does to the page.
type After = Box<dyn FnOnce(&mut Welcome) + Send>;

/// Show the page. `go` gets the place when Start is pressed; `wrong`: why the last start stopped.
pub fn welcome(spot: Spot, go: mpsc::Sender<Spot>, wrong: Option<String>) -> Done {
    Done::Apply(Box::new(move |app, _, _| { app.letters.need_all([spot.game.to_string_lossy().as_ref(), spot.dir.to_string_lossy().as_ref()]); app.front = Front::Page; let mut w = Welcome { spot, go, path: String::new(), seen: String::new(), going: false, wrong, picking: false, turn: 0, asking: false, asked: Instant::now() }; w.show(); app.welcome = Some(w); }))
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
enum Ask { Start, Game, Pick, Typed }
impl Welcome {
    /// The place in the field, unless something else is being typed there.
    fn show(&mut self) {
        let s = &self.spot; let p = s.dir.to_string_lossy().into_owned(); if self.path == self.seen { self.path = p.clone(); } self.seen = p;
    }
    fn typed(&self) -> bool { self.path.trim() != self.seen }
    fn draw(&mut self, ui: &mut Ui, w: f32) -> Option<Ask> {
        let mut ask = None; let idle = !self.picking && !self.going; let lost = self.spot.game.as_os_str().is_empty();
        ui.label(RichText::new("NPC Studio").font(display(28.0)).color(Color32::WHITE)); ui.add_space(12.0);
        if lost { let mut none = String::new(); if field(ui, w, "Game Path", &mut none, "The folder with SkyrimSE.exe", idle).1 { ask = Some(Ask::Game); } }
        else { let (done, browse) = field(ui, w, "Output Path", &mut self.path, "The folder to save your faces in", idle); if browse { ask = Some(Ask::Pick); } else if done && self.typed() { ask = Some(Ask::Typed); } }
        let s = &self.spot; let v: Vec<&String> = [&self.wrong, &s.trouble, &s.warning].into_iter().flatten().filter(|t| !self.going || Some(*t) != s.warning.as_ref()).take(if lost { 1 } else { 2 }).collect();
        if !v.is_empty() { ui.add_space(4.0); for t in v { banner(ui, WARN, &sentence(t)); } } ui.add_space(12.0);
        let can = !lost && !self.going && (s.ready() || self.typed()); let enter = can && ask.is_none() && ui.input(|i| i.key_pressed(Key_::Enter)) && ui.ctx().memory(|m| m.focused().is_none()); if button(ui, "Start NPC Studio", can) || enter { ask = Some(Ask::Start); }
        ui.add_space(24.0); ask
    }
}
impl App {
    /// The page is up and waits for the user.
    pub(super) fn greeting(&self) -> bool { self.front == Front::Page && self.welcome.is_some() }
    pub(super) fn welcome_page(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let Some(w) = &mut self.welcome else { return }; let mut ask = None; start::page(ui, |ui, width| ask = w.draw(ui, width));
        match ask {
            Some(Ask::Start) => { w.going = true; w.wrong = None; if w.typed() && !w.picking { self.typed(); } }
            Some(Ask::Typed) => self.typed(),
            Some(Ask::Pick) => { let at = w.spot.near(); let q = give::ask("Output Path", &at, frame); w.pick(); self.ask_spot(move |s| { let p = give::folder(q); let r = p.as_deref().map(|p| s.choose(Some(p))); chosen(r) }); }
            Some(Ask::Game) => { let at = w.spot.game.clone(); let q = give::ask("The folder with SkyrimSE.exe", &at, frame); w.pick(); self.ask_spot(move |s| { let r = give::folder(q).map(|p| other_game(&p).map(|n| *s = n)); chosen(r) }); }
            None => {}
        }
        // Start was pressed: a folder that was typed is tried first
        let Some(w) = &mut self.welcome else { return };
        if w.going && !w.picking {
            if w.spot.ready() { let w = self.welcome.take().unwrap(); log(&format!("start, {:?} {}", w.spot.kind, w.spot.dir.display())); self.front = if w.spot.old > 0 { Front::Moving } else { Front::Gone }; self.start = Instant::now(); let _ = w.go.send(w.spot); return; }
            w.going = false; }
        // things change in Vortex while this page is open
        let Some(w) = &mut self.welcome else { return }; if !w.picking && !w.asking && w.asked.elapsed() >= Duration::from_secs(1) {
            w.asked = Instant::now(); self.ask_spot(move |s| { s.again(); Box::new(|_| {}) }); if let Some(w) = &mut self.welcome { w.asking = true; }
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }
    /// Use the folder that was typed; nothing typed: back to the usual one.
    fn typed(&mut self) { let Some(w) = &mut self.welcome else { return }; let t = w.path.trim().trim_matches('"').to_string(); w.pick(); self.ask_spot(move |s| { let r = s.choose((!t.is_empty()).then(|| Path::new(&t))); let bad = r.is_err(); let f = chosen(Some(r)); Box::new(move |w| { f(w); if bad { w.going = false; } }) }); }
    /// Do something slow with the place in the background, then change the page. A newer question makes the answer worthless.
    fn ask_spot(&mut self, f: impl FnOnce(&mut Spot) -> After + Send + 'static) {
        let Some(w) = &mut self.welcome else { return }; w.turn += 1; w.asking = false; let turn = w.turn; let mut s = w.spot.clone(); let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let r: After = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut s))).unwrap_or_else(|_| Box::new(|w| { w.picking = false; w.going = false; w.wrong = Some("Something unexpected went wrong. Details are in NPC Studio log.txt.".into()); }));
            for n in s.notes.drain(..) { log(&n); } let _ = tx.send(Done::Apply(Box::new(move |app, _, _| { let Some(w) = app.welcome.as_mut().filter(|w| w.turn == turn) else { return }; app.letters.need_all([s.game.to_string_lossy().as_ref(), s.dir.to_string_lossy().as_ref()]); w.spot = s; w.asking = false; r(w); w.show(); }))); ctx.request_repaint(); });
    }
}
impl Welcome { fn pick(&mut self) { self.picking = true; self.wrong = None; } }
/// None: the folder window was closed without picking one.
fn chosen(r: Option<Result<(), String>>) -> After { Box::new(move |w| { w.picking = false; match r { Some(Err(e)) => { log(&format!("not a place to save: {e}")); w.wrong = Some(e); } Some(Ok(())) => w.path = w.seen.clone(), None => {} } }) }
