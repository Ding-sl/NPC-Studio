//! Copying someone's look onto the person who is open: the list on the left stays the list of people, but shows only faces that fit, and a click copies instead of opening.
use super::*;
use npcstudio::{chosen::Pick, copy};

pub struct Copying { /// who gets the look
    key: Option<Key>, reading: Option<Key>, /// whose face fits them
    pub fit: HashSet<Key>, /// a copy is being made of this one
    making: Option<Key>, /// the last one copied in this list
    from: Option<Key>, said: Option<(Key, String)>, /// what the list showed before
    before: (String, Who, Option<Home>) }
impl Copying { pub fn busy(&self) -> bool { self.key.is_none() || self.making.is_some() } pub fn marked(&self) -> Option<Key> { self.making.or(self.from) } }
/// The name of the person someone's face was copied from.
pub(super) fn worn_copy(c: &Core, k: Key) -> Option<String> { c.store.pick(k).filter(|p| p.is_face()).and_then(|p| copy::name_of(npcstudio::high::plain(&p.from)).map(|n| n.to_string())) }

impl App {
    pub(super) fn open_copying(&mut self, gl: &glow::Context) {
        if self.saving.is_some() { return; } self.close_picker(gl); self.close_shelf(gl); self.close_copying(); self.palette = None;
        let before = (std::mem::take(&mut self.search), std::mem::replace(&mut self.who, Who::People), self.home.take()); self.copying = Some(Copying { key: None, reading: None, fit: HashSet::new(), making: None, from: None, said: None, before }); self.dirty = true; self.scrolled = 0.0;
    }
    pub(super) fn close_copying(&mut self) { if let Some(c) = self.copying.take() { (self.search, self.who, self.home) = c.before; self.dirty = true; self.follow = true; } }
    fn read_copying(&mut self, k: Key) {
        let c = self.copying.as_mut().unwrap(); c.reading = Some(k); c.from = None; self.push(Job::Task("people to copy", Box::new(move |c, _| { let folk: Vec<Key> = c.people.iter().map(|p| p.key).collect(); let fit = guard(|| Some(copy::donors(&c.game, &c.cache, &c.store, k, &folk))).unwrap_or_default();
            Box::new(move |a: &mut App, _: &glow::Context, _: &mut eframe::Frame| { let want = a.target(); let Some(c) = &mut a.copying else { return }; if c.reading == Some(k) { c.reading = None; } if want == Some(k) { c.key = Some(k); c.fit = fit; a.dirty = true; } }) as Apply })));
    }
    /// Give the open person the look of `of`, unsaved changes included.
    pub(super) fn copy_from(&mut self, of: Key) {
        let Some(s) = &mut self.copying else { return }; let Some(k) = s.key else { return }; if s.making.is_some() || self.loading.is_some() || self.saving.is_some() { return; } s.making = Some(of); s.said = None;
        self.push(Job::Task("copy", Box::new(move |c, _| { let look = c.look(of); let r = guard(|| Some(copy::wear(&c.game, &c.cache, &c.store, k, of, look))).unwrap_or_else(|| Err("This face could not be copied.".into())); let name = c.people.iter().find(|p| p.key == of).map(|p| p.name.clone()).unwrap_or_default();
            Box::new(move |a: &mut App, _: &glow::Context, _: &mut eframe::Frame| { let ok = a.saving.is_none() && a.target() == Some(k); let Some(s) = &mut a.copying else { return }; if s.making == Some(of) { s.making = None; } if !ok { return; }
                match r { Ok(mut w) => { s.from = Some(of); let left = std::mem::take(&mut w.left).join(" "); if !left.is_empty() { log(&format!("copy: {left}")); s.said = Some((k, left)); } a.use_face(k, Some(Pick::copied(&name, w)), true); } Err(e) => { log(&format!("copy: {e}")); s.said = Some((k, e)); } } }) as Apply })));
    }
    /// Above the list. False: there is nothing to show yet.
    pub(super) fn copying_head(&mut self, ui: &mut Ui) -> bool {
        let c = self.core.clone().unwrap(); let Some(k) = self.target() else { self.close_copying(); return true }; let s = self.copying.as_ref().unwrap(); if s.key != Some(k) && s.reading != Some(k) { self.read_copying(k); }
        let worn = worn_copy(&c, k); let name = self.target_name(); let s = self.copying.as_ref().unwrap(); let ready = s.key == Some(k); let idle = ready && s.making.is_none() && self.loading.is_none() && self.saving.is_none(); let (mut done, mut off) = (false, false);
        ui.add_space(8.0); ui.horizontal(|ui| { ui.label(RichText::new("Copy a look").font(display(22.0)).color(Color32::WHITE)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ui.add(Button::new(RichText::new("Done").color(BG).strong()).fill(ICE)).clicked() { done = true; } }); });
        ui.add(Label::new(RichText::new(format!("onto {name}")).color(MUTED)).truncate());
        ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if worn.is_some() { off = choose::link(ui, "Take off", idle).on_hover_text("Back to the face your mods give this person. You can undo this.").clicked(); } ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(match &worn { Some(w) => RichText::new(format!("Copied from {w}")).size(13.0), None => RichText::new("Click someone to copy how they look").size(13.0).color(MUTED) }).truncate())); }));
        if let Some((_, t)) = s.said.as_ref().filter(|x| x.0 == k) { ui.add(Label::new(RichText::new(t).size(13.0).color(WARN)).wrap()); }
        let none = ready && s.fit.is_empty(); if !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(Key_::Escape)) { done = true; }
        if none { ui.add_space(12.0); ui.add(Label::new("Nobody has a face that fits this person. Children keep their look, and people and beasts have different heads.").wrap()); }
        if off { let s = self.copying.as_mut().unwrap(); s.from = None; s.said = None; self.to_order(k); } if done { self.close_copying(); return true; } ready && !none
    }
}
