//! The whole person in the big preview, with what they wear. Only to look at: nothing here changes or saves anything.
use super::*;
use npcstudio::outfit::{self, Body};

/// The head with the body under it, as it is on the graphics card. `state`: before the changes, without clothes, without headgear.
struct Made { state: (bool, bool, bool), head: Head, drawn: Drawn }
#[derive(Default)]
pub struct Whole { on: bool, /// without clothes: only for the person who is open, the next one is dressed again
    bare: bool, no_hat: bool, /// whose body it is, and at which weight
    body: Option<(Key, f32, Body)>, asked: Option<Key>, made: Option<Made>, /// the whole person is on screen, with a camera of their own
    showing: bool, cam: Camera, cam_to: Camera, /// where that camera goes back to
    rest: Camera }
#[derive(PartialEq, Clone, Copy)] pub enum View { Head, Waiting, Whole }
const FARTHEST: f32 = 700.0;
/// The camera that has a person of this height in the picture; `low` is where the feet are, as seen from the head.
fn fit(low: f32, wide: f32) -> Camera { const TOP: f32 = 11.0; let tall = (TOP - low).max(40.0); Camera { dist: (tall * 0.5 / 13f32.to_radians().tan() * 1.12 * (0.62 / wide.max(0.1)).max(1.0)).min(FARTHEST), pan: [0.0, (TOP + low) / 2.0 - 0.8], ..Default::default() } }
impl Whole {
    pub fn new(on: bool) -> Whole { Whole { on, ..Default::default() } }
    pub fn busy(&self) -> bool { self.on && self.asked.is_some() && self.body.is_none() }
}
impl App {
    /// The camera of the big preview, where it is going, where it goes back to and how far away it can be.
    pub(super) fn aim(&mut self) -> (&mut Camera, &mut Camera, Camera, f32) { let w = &mut self.whole; if w.showing && self.choose.is_none() { (&mut w.cam, &mut w.cam_to, w.rest, FARTHEST) } else { (&mut self.cam, &mut self.cam_to, Camera::default(), 120.0) } }
    /// The look changed, or its textures may have made room for others.
    pub(super) fn whole_stale(&mut self, gl: &glow::Context) { if let Some(m) = self.whole.made.take() { self.r.free(gl, m.drawn); self.drawn_state = None; } }
    /// Someone else is open now, or the same person with another face.
    pub(super) fn whole_left(&mut self, gl: &glow::Context) { self.whole_stale(gl); let w = &mut self.whole; w.body = None; w.asked = None; w.bare = false; }
    /// Get the whole person ready, if that is wanted. The body is read in the background.
    pub(super) fn whole_view(&mut self, gl: &glow::Context, wide: f32) -> View {
        let v = self.whole_made(gl, wide); if v != View::Waiting && self.whole.showing != (v == View::Whole) { self.whole.showing = v == View::Whole; self.drawn_state = None; } v
    }
    fn whole_made(&mut self, gl: &glow::Context, wide: f32) -> View {
        let (Some(c), Some(o)) = (self.core.clone(), &self.open) else { return View::Head }; if !self.whole.on { return View::Head; } let k = o.key;
        if self.whole.body.as_ref().is_none_or(|b| b.0 != k) { if self.whole.asked != Some(k) { let (n, r) = (o.now.clone(), o.orig.race.clone()); self.whole.asked = Some(k);
                self.push(Job::Task("body", Box::new(move |c, _| { let v = guard(|| { let b = outfit::body(&c.game, &c.cache, &c.store, &n, &r); let f = b.files(&c.game); for x in &b.notes { log(&format!("body of {}: {x}", n.edid)); } Some((b, f)) });
                    Box::new(move |a: &mut App, gl: &glow::Context, _: &mut eframe::Frame| { if a.whole.asked != Some(k) || a.whole.body.is_some() { return; } let (b, f) = v.unwrap_or_default(); a.r.add_files(gl, &f, false); a.whole.body = Some((k, n.weight, b)); }) }))); } return View::Waiting; }
        let w = &mut self.whole; let state = (self.compare, w.bare, w.no_hat); if w.made.as_ref().is_some_and(|m| m.state == state) { return View::Whole; }
        let h = if self.compare { &*o.orig } else { &o.head }; let b = w.body.as_mut().unwrap(); if !b.2.allowed(w.bare) { return View::Head; }
        if b.1 != h.npc.weight { b.2 = guard(|| Some(outfit::body(&c.game, &c.cache, &c.store, &h.npc, &h.race))).unwrap_or_default(); b.1 = h.npc.weight; }
        let Some(head) = b.2.under(h, w.bare, !w.no_hat) else { return View::Head }; let r = &self.r; let f = read_files(&c.game.vfs, &head, |f| r.has(f, false)); self.r.add_files(gl, &f, false);
        let mut drawn = self.r.upload(gl, &head); drawn.whole = true; if let Some(m) = w.made.take() { self.r.free(gl, m.drawn); } self.drawn_state = None;
        // the camera stays where the user put it; otherwise it takes in the new person
        let to = fit(outfit::low(&head), wide); if w.rest == Camera::default() { w.cam = to; w.cam_to = to; } else if (w.cam_to.dist, w.cam_to.pan) == (w.rest.dist, w.rest.pan) { w.cam_to.dist = to.dist; w.cam_to.pan = to.pan; } w.rest = to;
        w.made = Some(Made { state, head, drawn }); View::Whole
    }
    /// Draw what the big preview shows.
    pub(super) fn whole_draw(&mut self, gl: &glow::Context, t: &Target) {
        if let Some(m) = self.whole.made.as_ref().filter(|_| self.whole.showing) { self.r.draw(gl, &m.head, &m.drawn, t, self.whole.cam, self.light, false); return; }
        let Some(o) = &self.open else { return }; let (h, d) = if self.compare { (&*o.orig, &o.orig_drawn) } else { (&o.head, &o.drawn) }; self.r.draw(gl, h, d, t, self.cam, self.light, false);
    }
    /// Head or full body, and what they wear.
    pub(super) fn whole_bar(&mut self, ui: &mut Ui) {
        let w = &mut self.whole; ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(2.0, 2.0); if chip(ui, !w.on, "Head") { w.on = false; } if chip(ui, w.on, "Full body") { w.on = true; }
            let Some((_, _, b)) = w.body.as_ref().filter(|_| w.on) else { return }; if b.allowed(true) && chip(ui, w.bare, if b.covered { "Hide clothes" } else { "Show body" }) { w.bare = !w.bare; } if b.allowed(w.bare) && !w.bare && b.headgear() && chip(ui, w.no_hat, "Hide headgear") { w.no_hat = !w.no_hat; } });
        let Some((_, _, b)) = w.body.as_ref().filter(|_| w.on) else { return };
        let say = if b.random { "The game picks at random what they wear, so only the head is shown." } else if b.is_empty() { "The body could not be read, so only the head is shown." } else if b.child && !b.covered { "No clothes were found for this child, so only the head is shown." } else if !b.covered && !w.bare { "Their outfit does not cover the body, so only the head is shown." } else if b.example && !w.bare { "In game they can wear something else: their outfit is picked from a list." } else { return };
        ui.add(Label::new(RichText::new(say).size(12.5).color(MUTED)).wrap());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn everyone_fits() { for low in [-121.0f32, -70.0, 0.0] { for wide in [0.4f32, 0.8, 2.0] { let c = fit(low, wide); let half = c.dist * 13f32.to_radians().tan(); let mid = c.pan[1] + 0.8; assert!(mid + half > 11.0 && mid - half < low && half * wide > (11.0 - low) * 0.3, "{low} {wide}"); } } }
}
