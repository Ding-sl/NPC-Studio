//! The high poly head of the person who is open: one row, one click, and back.
use super::*;
use npcstudio::{chosen::Pick, faces, high::{self, State}};

/// Where a face with the finer head came from: what to put back, while the program is open.
type Before = (Option<Pick>, Option<Npc>);
#[derive(Default)]
pub struct Finer { /// made one at a time
     making: Option<Key>, pub before: HashMap<Key, Before>, seen: Option<(Key, String, usize, State)> }
impl Finer { pub(super) fn making(&self) -> bool { self.making.is_some() } }
impl App {
    /// The mod their face is from, to remember it by.
    pub(super) fn head_from(&self, c: &Core, k: Key) -> String { match c.store.pick(k).filter(|p| p.is_face()) { Some(p) => p.from, None => c.faces.get(&k).and_then(|v| v.first()).cloned().unwrap_or_else(|| "your mods".into()) } }
    /// The row in the facts. Nothing for heads that have no high poly version, or without High Poly Head.
    pub(super) fn finer_row(&mut self, ui: &mut Ui, k: Key) {
        let c = self.core.clone().unwrap(); if !c.store.own_folder { return; } let Some(o) = self.open.as_ref().filter(|o| o.key == k && self.loading.is_none()) else { return }; let pick = c.store.pick(k).filter(|p| p.is_face()); let from = pick.as_ref().map(|p| p.from.clone()).unwrap_or_default(); let ours = high::name_of(&from).is_some();
        let n: usize = o.orig.pieces.iter().map(|p| p.shape.pos.len()).sum(); if self.finer.seen.as_ref().is_none_or(|s| (s.0, &s.1, s.2) != (k, &from, n)) { let s = high::state(&c.game, &c.cache, &o.orig); self.finer.seen = Some((k, from, n, s)); }
        let s = self.finer.seen.as_ref().unwrap().3; if s == State::No { return; } let busy = self.finer.making == Some(k); let idle = self.finer.making.is_none() && self.saving.is_none(); let mut go = false;
        ui.label(RichText::new("Head").size(12.5).color(MUTED)); ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if s == State::Can { go = choose::link(ui, "Make high poly", idle).on_hover_text("The same face on the smoother head of High Poly Head. You can undo this.").clicked(); } else if ours { go = choose::link(ui, "Put back", idle).on_hover_text("Back to the head they had before. You can undo this.").clicked(); }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(RichText::new(if busy { "Working…" } else if s == State::Fine { "High poly" } else { "Normal" }).size(12.5)).truncate())); })); ui.end_row();
        if go { if s == State::Can { self.make_finer(k); } else { self.unmake_finer(k); } }
    }
    pub(super) fn make_finer(&mut self, k: Key) {
        let c = self.core.clone().unwrap(); if self.finer.making.is_some() || self.saving.is_some() { return; } self.finer.making = Some(k); let look = c.look(k); let pick = c.store.pick(k); let from = self.head_from(&c, k);
        self.push(Job::Task("high poly head", Box::new(move |c, _| { let r = guard(|| Some(high::wear(&c.game, &c.cache, &c.store, k, look.clone()))).unwrap_or_else(|| Err("This face could not be changed.".into()));
            Box::new(move |a: &mut App, _: &glow::Context, _: &mut eframe::Frame| { a.finer.making = None; let c = a.core.clone().unwrap(); if a.saving.is_some() || a.target() != Some(k) { return; }
                // changed in the meantime: do it again with what they look like now
                let now = c.look(k); if c.store.pick(k).map(|p| p.from) != pick.as_ref().map(|p| p.from.clone()) { return; } if match (&now, &look) { (Some(x), Some(y)) => !same_look(x, y), (None, None) => false, _ => true } { a.make_finer(k); return; }
                match r { Ok(w) => { a.finer.before.insert(k, (pick, look)); a.use_face(k, Some(Pick::high(&from, w)), true); } Err(e) => { log(&format!("high poly head: {e}")); a.notices.retain(|n| n.kind != notices::Kind::Info); a.notices.push(notices::Notice::info(e.trim_end_matches('.'))); } } }) as Apply })));
    }
    /// The face they had before. After a restart that is the mod's own face; a preset or a copy has to be chosen again.
    fn unmake_finer(&mut self, k: Key) {
        let c = self.core.clone().unwrap(); if let Some((p, look)) = self.finer.before.remove(&k) { let place = (k, choose::place_of(&p, choose::older(&c, k))); match look { Some(n) => { self.faced.looks.insert(place, n); } None => { self.faced.looks.remove(&place); } } self.use_face(k, p, false); return; }
        let from = c.store.pick(k).map(|p| high::plain(&p.from).to_string()).unwrap_or_default(); let v = faces::versions(&c.game, &c.store, k).into_iter().find(|v| !v.top && (v.from == from || v.also.contains(&from))); match v { Some(v) => self.use_face(k, Some(Pick::new(&c.game.db, v)), true), None => self.to_order(k) }
    }
}
