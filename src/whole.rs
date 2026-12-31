//! The whole person in the big preview, with what they wear. Only to look at: nothing here changes or saves anything.
use super::*;
use npcstudio::outfit::{self, Body};

/// What a body depends on: race, skin and weight. The outfit is the same as long as the person is.
#[derive(PartialEq, Clone, Copy)] struct Of { race: Key, skin: Key, weight: u32 }
impl Of { fn new(h: &Head) -> Of { Of { race: h.race.key, skin: h.npc.skin, weight: h.npc.weight.to_bits() } } /// it can stand in for the other until that is read
    fn near(&self, o: &Of) -> bool { (self.race, self.skin) == (o.race, o.skin) } }
/// The head with the body under it, as it is on the graphics card. `state`: before the changes, without clothes, without headgear, and whose body.
struct Made { state: (bool, bool, bool, Of), /// so many of the pieces are the head
    n: usize, head: Head, drawn: Drawn, /// where the feet are, and the shape of the picture the camera was set for
    low: f32, wide: f32 }
#[derive(Default)]
pub struct Whole { on: bool, /// without clothes: only for the person who is open, the next one is dressed again
    bare: bool, no_hat: bool, /// goes up when someone else is opened, or the same person again
    visit: u64, /// the body with the changes and the one before them
    bodies: [Option<(Of, Arc<Body>)>; 2], /// one is being read
    asked: bool, made: Option<Made>, /// the whole person is on screen, with a camera of their own
    showing: bool, cam: Camera, cam_to: Camera, /// where that camera goes back to
    rest: Camera }
#[derive(PartialEq, Clone, Copy)] pub enum View { Head, Waiting, Whole }
/// So far away the user can go, and farther where a narrow picture needs it.
const FARTHEST: f32 = 700.0;
/// The camera that has a person of this height in the picture; `low` is where the feet are, as seen from the head.
fn fit(low: f32, wide: f32) -> Camera { const TOP: f32 = 11.0; let tall = (TOP - low).max(40.0); Camera { dist: (tall * 0.5 / 13f32.to_radians().tan() * 1.12 * (0.62 / wide.max(0.1)).max(1.0)), pan: [0.0, (TOP + low) / 2.0 - 0.8], ..Default::default() } }
impl Whole {
    pub fn new(on: bool) -> Whole { Whole { on, ..Default::default() } }
    fn body(&self, before: bool) -> Option<Arc<Body>> { let i = before as usize; self.bodies[i].as_ref().or(self.bodies[1 - i].as_ref()).map(|b| b.1.clone()) }
    /// Take in someone who is this high. The camera stays where the user put it. `now`: without gliding there, as when the window changes its size.
    fn frame(&mut self, low: f32, wide: f32, now: bool) {
        let to = fit(low, wide); if self.rest == Camera::default() { self.cam = to; self.cam_to = to; } else if (self.cam_to.dist, self.cam_to.pan) == (self.rest.dist, self.rest.pan) { for c in [Some(&mut self.cam_to), Some(&mut self.cam).filter(|_| now)].into_iter().flatten() { c.dist = to.dist; c.pan = to.pan; } } self.rest = to;
    }
    pub fn busy(&self) -> bool { self.on && self.asked }
}
impl App {
    /// The camera of the big preview, where it is going, where it goes back to and how far away it can be.
    pub(super) fn aim(&mut self) -> (&mut Camera, &mut Camera, Camera, f32) { let w = &mut self.whole; if w.showing && self.choose.is_none() { (&mut w.cam, &mut w.cam_to, w.rest, FARTHEST.max(w.rest.dist)) } else { (&mut self.cam, &mut self.cam_to, Camera::default(), 120.0) } }
    /// The textures may have made room for others.
    pub(super) fn whole_stale(&mut self, gl: &glow::Context) { if let Some(m) = self.whole.made.take() { self.r.free(gl, m.drawn); self.drawn_state = None; } }
    /// The face changed. The body under it stays on the graphics card; `same`: the pieces of the head are the same ones, only moved.
    pub(super) fn whole_face(&mut self, gl: &glow::Context, same: bool) {
        let w = &mut self.whole; let (Some(m), Some(o)) = (w.made.as_mut().filter(|m| !m.state.0), &self.open) else { return }; let Some(b) = w.bodies[0].as_ref().filter(|b| b.0 == m.state.3) else { self.whole_stale(gl); return };
        match b.1.face(&mut m.head, m.n, &o.head, m.state.1, !m.state.2) { Some(n) => { if same && n == m.n { self.r.update_some(gl, &m.head, &m.drawn, n); } else { self.r.swap(gl, &m.head, &mut m.drawn, m.n, n); } m.n = n; } None => self.whole_stale(gl) }
    }
    /// Someone else is open now, or the same person with another face.
    pub(super) fn whole_left(&mut self, gl: &glow::Context) { self.whole_stale(gl); let w = &mut self.whole; w.visit += 1; w.bodies = [None, None]; w.asked = false; w.bare = false; }
    /// Get the whole person ready, if that is wanted. The body is read in the background.
    pub(super) fn whole_view(&mut self, gl: &glow::Context, wide: f32) -> View {
        let v = self.whole_made(gl, wide); if v != View::Waiting && self.whole.showing != (v == View::Whole) { self.whole.showing = v == View::Whole; self.drawn_state = None; } v
    }
    fn whole_made(&mut self, gl: &glow::Context, wide: f32) -> View {
        let (Some(c), Some(o)) = (self.core.clone(), &self.open) else { return View::Head }; let w = &mut self.whole; if !w.on { return View::Head; } let i = self.compare as usize; let h = if self.compare { &*o.orig } else { &o.head }; let of = Of::new(h);
        if w.bodies[i].as_ref().is_none_or(|b| b.0 != of) {
            // the other one may be the same, and one of another weight is shown until this one is read
            let near = |f: &dyn Fn(&Of) -> bool| [i, 1 - i].into_iter().filter_map(|i| w.bodies[i].clone()).find(|b| f(&b.0)); let have = near(&|b| *b == of).or_else(|| near(&|b| b.near(&of))); w.bodies[i] = have.clone();
            if have.as_ref().is_none_or(|b| b.0 != of) && !w.asked { w.asked = true; let (visit, n, r, new) = (w.visit, h.npc.clone(), h.race.clone(), have.is_none());
                self.push(Job::Task("body", Box::new(move |c, _| { let v = guard(|| { let b = outfit::body(&c.game, &c.cache, &c.store, &n, &r); let f = if new { b.files(&c.game) } else { Default::default() }; if new { for x in &b.notes { log(&format!("body of {}: {x}", n.edid)); } } Some((b, f)) });
                    Box::new(move |a: &mut App, gl: &glow::Context, _: &mut eframe::Frame| { if a.whole.visit != visit { return; } a.whole.asked = false; let (b, f) = v.unwrap_or_default(); a.r.add_files(gl, &f, false); a.whole.bodies[i] = Some((of, Arc::new(b))); }) }))); }
            if have.is_none() { return View::Waiting; } }
        let w = &mut self.whole; let (of, b) = w.bodies[i].clone().unwrap(); let state = (self.compare, w.bare, w.no_hat, of);
        if let Some(m) = w.made.as_mut().filter(|m| m.state == state) { if m.wide != wide { m.wide = wide; let low = m.low; w.frame(low, wide, true); self.drawn_state = None; } return View::Whole; }
        let Some(head) = b.under(h, w.bare, !w.no_hat) else { return View::Head }; let n = b.head(h, w.bare, !w.no_hat).map_or(0, |h| h.pieces.len()); let r = &self.r; let f = read_files(&c.game.vfs, &head, |f| r.has(f, false)); self.r.add_files(gl, &f, false);
        let mut drawn = self.r.upload(gl, &head); drawn.whole = true; if let Some(m) = w.made.take() { self.r.free(gl, m.drawn); } self.drawn_state = None;
        let low = outfit::low(&head); w.frame(low, wide, false); if w.cam != w.cam_to { self.ctx.request_repaint(); } w.made = Some(Made { state, n, head, drawn, low, wide }); View::Whole
    }
    /// Draw what the big preview shows.
    pub(super) fn whole_draw(&mut self, gl: &glow::Context, t: &Target) {
        if let Some(m) = self.whole.made.as_ref().filter(|_| self.whole.showing) { self.r.draw(gl, &m.head, &m.drawn, t, self.whole.cam, self.light, false); return; }
        // until the body is there, the head is already in its place
        let cam = if self.whole.showing { self.whole.cam } else { self.cam }; let Some(o) = &self.open else { return }; let (h, d) = if self.compare { (&*o.orig, &o.orig_drawn) } else { (&o.head, &o.drawn) }; self.r.draw(gl, h, d, t, cam, self.light, false);
    }
    /// Head or full body, and what they wear.
    pub(super) fn whole_bar(&mut self, ui: &mut Ui) {
        let before = self.compare; let w = &mut self.whole; ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(2.0, 2.0); if chip(ui, !w.on, "Head") { w.on = false; } if chip(ui, w.on, "Full body") { w.on = true; }
            let Some(b) = w.body(before).filter(|_| w.on) else { return }; if b.allowed(true) && chip(ui, w.bare, if b.covered { "Hide clothes" } else { "Show body" }) { w.bare = !w.bare; } if b.allowed(w.bare) && !w.bare && b.headgear() && chip(ui, w.no_hat, "Hide headgear") { w.no_hat = !w.no_hat; } });
        let Some(b) = w.body(before).filter(|_| w.on) else { return };
        let say = if b.random { "The game picks at random what they wear, so only the head is shown." } else if b.is_empty() { "The body could not be read, so only the head is shown." } else if b.child && !b.covered { "No clothes were found for this child, so only the head is shown." } else if !b.covered && !w.bare { "Their outfit does not cover the body, so only the head is shown." } else if b.example && !w.bare { "In game they can wear something else: their outfit is picked from a list." } else { return };
        ui.add(Label::new(RichText::new(say).size(12.5).color(MUTED)).wrap());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A narrower picture takes in the whole person again, unless the user moved the camera, and then the way back still does.
    #[test] fn another_size() {
        let mut w = Whole::default(); w.frame(-110.0, 1.0, false); w.cam_to.yaw = 0.5; w.cam.yaw = 0.5; w.frame(-110.0, 0.3, true); let to = fit(-110.0, 0.3); assert!(to.dist > fit(-110.0, 1.0).dist); for c in [w.cam, w.cam_to] { assert_eq!((c.dist, c.pan, c.yaw), (to.dist, to.pan, 0.5)); } assert!(w.rest == to);
        w.cam_to.dist = 90.0; w.frame(-110.0, 1.0, true); assert!(w.cam_to.dist == 90.0 && w.rest == fit(-110.0, 1.0));
    }
    /// Only a body of the same race and skin can stand in for another.
    #[test] fn who_stands_in() { let k = |id| Key { plugin: 0, id }; let a = Of { race: k(1), skin: k(2), weight: 50f32.to_bits() }; assert!(a.near(&Of { weight: 0, ..a }) && a != Of { weight: 0, ..a }); assert!(!a.near(&Of { skin: k(3), ..a }) && !a.near(&Of { race: k(3), ..a })); }
    #[test] fn everyone_fits() { for low in [-121.0f32, -70.0, 0.0] { for wide in [0.1f32, 0.2, 0.4, 0.8, 2.0] { let c = fit(low, wide); let half = c.dist * 13f32.to_radians().tan(); let mid = c.pan[1] + 0.8; assert!(mid + half > 11.0 && mid - half < low && half * wide > (11.0 - low) * 0.3, "{low} {wide}"); } } }
}
