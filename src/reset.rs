//! Everyone back to how the mods made them: the line in the list, the question before it, and the way back until it is saved.
use super::{*, choose::{older, place_of, Crowd, Step}};
use npcstudio::chosen::Pick;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub struct Reset { keys: Vec<Key>, /// everyone who was edited, not only those in a filtered list
    all: bool, names: String, /// people who stay in the mod because of a hidden face
    fixed: usize, /// faces read so far, once it has begun
    work: Option<Arc<AtomicUsize>>, /// the choice, the waiting look and the changes from before
    was: Vec<(Option<Pick>, Option<Npc>, Vec<Npc>)> }
fn some_names(v: &[String]) -> String { let more = v.len().saturating_sub(4); let v = &v[..v.len() - if more > 1 { more } else { 0 }]; if more > 1 { format!("{} and {more} more", v.join(", ")) } else if let [a @ .., b] = v { if a.is_empty() { b.clone() } else { format!("{} and {b}", a.join(", ")) } } else { String::new() } }

impl App {
    pub(super) fn resetting(&self) -> bool { self.reset.as_ref().is_some_and(|r| r.work.is_some()) }
    /// Does this person look different from what their mods give them? A reset that is not saved yet has nothing left to take back.
    pub(super) fn is_back(c: &Core, k: Key, n: &Npc) -> bool { !c.store.is_chosen(k) && !older(c, k) && scene::base_npc(&c.game.db, &c.store, k).is_some_and(|mut b| { save::tidy(&mut b); same_look(&b, n) }) }
    /// Under the number of edited people: take all of it back.
    pub(super) fn reset_line(&mut self, ui: &mut Ui) {
        if self.who != Who::Edited || self.saving.is_some() || self.group.as_ref().is_some_and(|g| g.editing()) { return; } let c = self.core.clone().unwrap(); let all = self.home.is_none() && self.search.trim().is_empty();
        let keys: Vec<Key> = if all { self.edited.iter().copied().collect() } else { self.list.iter().map(|i| c.people[*i].key).filter(|k| self.edited.contains(k)).collect() }; if keys.is_empty() { return; } let n = keys.len();
        let t = match (all, n) { (true, 1) => "Reset to default".into(), (true, _) => format!("Reset all {n} to default"), (false, 1) => "Reset this person to default".into(), _ => format!("Reset these {n} to default") };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover()); let hit = grouping::word(ui, Id::unique("reset all"), rect.right_center(), &t, 12.0, "Back to how your mods made them. You are asked first.").1;
        if hit { let place: HashMap<Key, usize> = c.people.iter().enumerate().map(|(i, p)| (p.key, i)).collect(); let mut keys = keys; keys.sort_by_key(|k| (place.get(k).copied().unwrap_or(usize::MAX), *k)); let looks = |k: &Key| c.look(*k).map(|n| if n.name.is_empty() { n.edid } else { n.name });
            let mut names: Vec<String> = vec![]; for s in keys.iter().filter_map(|k| place.get(k).map(|i| c.people[*i].name.clone()).or_else(|| looks(k))) { if !names.contains(&s) { names.push(s); } } self.reset = Some(Reset { keys, all, names: some_names(&names), fixed: self.fixed.len(), work: None, was: vec![] }); }
    }
    /// The question, and how far it is.
    pub(super) fn reset_asks(&mut self, ctx: &Context) {
        let Some(r) = &self.reset else { return }; let (n, who) = (r.keys.len(), if r.keys.len() == 1 { "this person" } else { "these people" }); let (mut go, mut stay) = (false, false);
        Modal::new(Id::unique("reset question")).frame(Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(8).inner_margin(20)).show(ctx, |ui| { ui.set_width(420.0); ui.spacing_mut().item_spacing.y = 8.0; let title = |ui: &mut Ui, t: String| ui.label(RichText::new(t).font(display(19.0)).color(Color32::WHITE));
            if let Some(w) = &r.work { title(ui, "Resetting".into()); ui.label(format!("{} of {n}", w.load(Relaxed).min(n))); ctx.request_repaint_after(std::time::Duration::from_millis(80)); return; }
            title(ui, format!("Reset {} to default?", if r.all && n > 1 { format!("all {n} edited people") } else { finish::people(n) })); ui.label(RichText::new(&r.names).color(MUTED));
            ui.label(format!("Every change you made to {who} is taken back: hair, colors, skin, face shape, chosen faces and RaceMenu presets. They look the way your mods made them again."));
            if r.fixed > 0 { ui.label(match r.fixed { 1 => "The person under Fixed stays as is. Without that, parts of the face would be missing in game.".into(), f => format!("The {f} people under Fixed stay as they are. Without that, parts of their faces would be missing in game.") }); }
            ui.horizontal_top(|ui| { let (s, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover()); notices::sign(ui.painter(), s.center(), WARN); ui.add(Label::new(RichText::new("You can undo this until you save. After saving, these changes are gone for good.").color(WARN)).wrap()); }); ui.add_space(4.0);
            ui.horizontal(|ui| { go = ui.add(Button::new(RichText::new(format!("Reset {}", finish::people(n))).color(BG).strong()).fill(WARN)).clicked(); stay = ui.button("Keep my changes").clicked(); }); });
        if go { self.reset_go(); } else if stay { self.reset = None; }
    }
    fn reset_go(&mut self) {
        let c = self.core.clone().unwrap(); if self.saving.is_some() { self.reset = None; return; } let Some(mut r) = self.reset.take() else { return }; let st = &c.store; let n = Arc::new(AtomicUsize::new(0)); r.work = Some(n.clone());
        for k in &r.keys { let was = c.pending.lock().unwrap().get(k).cloned(); let had = c.saved.lock().unwrap().get(k).cloned(); let here = (*k, place_of(&st.pick(*k), older(&c, *k)));
            match was.clone().or(if st.pick_moved(*k) { None } else { had }) { Some(n) => { self.faced.looks.insert(here, n); } None => { self.faced.looks.remove(&here); } } // the edits stay with a chosen face, as when one is taken off by hand
            let past = self.open.as_mut().filter(|o| o.key == *k).map(|o| std::mem::take(&mut o.undo)).unwrap_or_default(); r.was.push((st.choose(*k, Pick::order()), was, past)); }
        let (keys, ctx) = (r.keys.clone(), self.ctx.clone()); self.reset = Some(r); self.loading = None; self.queue.jobs.lock().unwrap().retain(|j| !matches!(j, Job::Open(_) | Job::Thumb(_))); self.thumbs.retain(|_, t| !matches!(t, Thumb::Waiting));
        self.push(Job::Task("reset", Box::new(move |c, _| { use rayon::prelude::*;
            let v: Vec<Option<(Npc, bool)>> = keys.par_iter().map(|k| { let o = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene::load(&c.game, &c.cache, &c.store, *k, false).map(|o| (o.npc, o.fix.is_some())))).unwrap_or(None).or_else(|| scene::base_npc(&c.game.db, &c.store, *k).map(|n| (n, false))); n.fetch_add(1, Relaxed); ctx.request_repaint(); o.map(|(mut n, f)| { save::tidy(&mut n); (n, f) }) }).collect();
            Box::new(move |a: &mut App, gl: &glow::Context, _: &mut eframe::Frame| a.reset_done(gl, v)) as Apply })));
    }
    fn reset_done(&mut self, gl: &glow::Context, v: Vec<Option<(Npc, bool)>>) {
        let (Some(c), Some(r)) = (self.core.clone(), self.reset.take()) else { return }; let st = &c.store; let mut steps = vec![];
        for ((k, base), (pick, look, past)) in r.keys.into_iter().zip(v).zip(r.was) { let had = c.saved.lock().unwrap().get(&k).cloned(); let moved = st.pick_moved(k); self.faced.looks.remove(&(k, place_of(&st.pick(k), older(&c, k))));
            // a face that a later plugin hides stays in the mod, or it would be hidden again
            let next = base.filter(|(n, fix)| moved || match &had { Some(h) => !same_look(h, n), None => *fix && !self.misfits.contains(&k) }).map(|x| x.0);
            self.wait_for(k, next.clone()); self.forget(gl, k); if next.is_none() && had.is_none() { self.thumbs.insert(k, Thumb::Waiting); self.push(Job::Thumb(k)); } /* one begun before must not stay */ steps.push(Step { key: k, pick, look, after: next.or(had), past, all: Some(Crowd::Reset) }); }
        log(&format!("reset {} people", steps.len())); self.message = Some((true, if steps.len() == 1 { "1 person is back to default.".into() } else { format!("{} people are back to default.", steps.len()) })); if !steps.is_empty() { self.faced.undo.push(steps); } self.faced.past = None; self.group = None; self.dirty = true;
        if let Some(k) = self.target() { self.reopened(k); }
    }
    /// In the bar until it is saved. True when it was pressed.
    pub(super) fn reset_undo(&mut self, ui: &mut Ui) -> bool {
        let Some(v) = self.faced.undo.iter().rev().find(|v| v.iter().any(|s| s.all.is_some())) else { return false }; if self.saving.is_some() { return false; }
        let high = v[0].all == Some(Crowd::High); ui.add(Button::new(if high { "Undo high poly" } else { "Undo reset" }).min_size(vec2(0.0, 32.0))).on_hover_text(if high { format!("Back to the heads that {} had before", finish::people(v.len())) } else { format!("Brings back your changes to {}", finish::people(v.len())) }).clicked()
    }
    /// Everyone gets their changes back, except who was changed again since then.
    pub(super) fn reset_revert(&mut self, gl: &glow::Context) {
        if self.saving.is_some() { return; } let Some(i) = self.faced.undo.iter().rposition(|v| v.iter().any(|s| s.all.is_some())) else { return }; let v = self.faced.undo.remove(i); let c = self.core.clone().unwrap(); let later: HashSet<Key> = self.faced.undo[i..].iter().flatten().map(|s| s.key).collect();
        let v: Vec<Step> = v.into_iter().filter(|s| !later.contains(&s.key) && match (c.look(s.key), &s.after) { (Some(a), Some(b)) => same_look(&a, b), (None, None) => true, _ => false }).collect(); let open = self.target().filter(|k| v.iter().any(|s| s.key == *k)); self.message = None; self.close_picker(gl); self.back(gl, v); if let Some(k) = open { self.reopened(k); }
    }
}
#[cfg(test)]
mod tests { use super::some_names;
    #[test] fn names() { let v = |n: usize| (0..n).map(|i| ((b'A' + i as u8) as char).to_string()).collect::<Vec<_>>(); for (n, t) in [(0, ""), (1, "A"), (2, "A and B"), (5, "A, B, C, D and E"), (6, "A, B, C, D and 2 more")] { assert_eq!(some_names(&v(n)), t); } }
}
