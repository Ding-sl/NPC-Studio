//! Saving from the window, the bar along the top, and the finish screen.
use super::*;
use npcstudio::save::{Report, PLUGIN};

#[derive(Default)]
pub struct Finish { checks: Option<Box<Checks>>, pub failed: Option<String>, checking: usize, /// people the last save left out
    refused: Vec<Key> }
impl Finish { pub fn busy(&self) -> bool { self.checking > 0 } }
pub(super) fn people(n: usize) -> String { if n == 1 { "1 person".into() } else { format!("{n} people") } }
fn faces(n: usize) -> String { if n == 1 { "1 of your faces".into() } else { format!("{n} of your faces") } }
fn main_button(t: &str) -> Button<'_> { Button::new(RichText::new(t).color(BG).strong()).fill(ICE) }
/// A tick or a warning sign, then what was checked.
pub(super) fn check_row(ui: &mut Ui, ok: bool, t: &str) {
    ui.horizontal_top(|ui| { let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover()); let (p, c) = (ui.painter(), r.center());
        if ok { p.line(vec![c + vec2(-5.5, 0.5), c + vec2(-1.5, 4.5), c + vec2(6.0, -4.5)], Stroke::new(2.2, GOOD)); } else { notices::sign(p, c, WARN); }
        ui.add(Label::new(RichText::new(t).color(if ok { TEXT } else { WARN })).wrap()); });
}
/// Some names in a sentence, not all of a long list.
fn names(v: &[(String, usize)]) -> String { let n: Vec<&str> = v.iter().map(|x| x.0.as_str()).collect(); match n.len() { 0 => String::new(), 1..=3 => match n.split_last() { Some((l, r)) if !r.is_empty() => format!("{} and {l}", r.join(", ")), _ => n[0].into() }, m => format!("{} and {} more", n[..2].join(", "), m - 2) } }
/// How to make Vortex put things into the game, in the words of the newer and the older versions.
pub(super) const DEPLOY: &str = "Open Mods, press the ... button and choose Manual apply (Deploy). In an older Vortex, press Deploy Mods.";
pub(super) fn rule(c: &Core, v: &[(String, usize)]) -> String { format!("Open Mods and find {}. Click the lightning bolt in its Dependencies column, choose \"after\" for {}, and press Save.", our_mod(c), names(v)) }
/// What was checked, and what is left to do in the mod manager.
fn verdict(c: &Core, k: &Checks) -> (Vec<(bool, String)>, Vec<String>) {
    let (mut v, mut todo) = (vec![], vec![]); let on = k.now.plugin_on; let name = our_mod(c); let way = start::way(c); let vortex = k.now.standing.as_ref().filter(|_| way == By::Vortex);
    v.push(match &k.broken { None => (true, "The saved files were read back and are fine".into()), Some(e) => (false, format!("The saved files have a problem: {}", e.trim_end_matches('.'))) });
    let mo2 = way == By::Mo2; let own = mo2 && c.store.own_folder; let bottom = if mo2 { format!("On the right, drag {PLUGIN} to the bottom of the list.") } else { let t = start::to_the_end(c, k.hidden.as_ref().map(|h| h.0.as_str())); match t.strip_prefix("In Vortex, o").filter(|_| vortex.is_some()) { Some(t) => format!("O{t}."), None => format!("{t}.") } };
    if let Some(s) = vortex {
        if s.lost > 0 { v.push((false, format!("The faces of {} are gone from your mod. Press Save to make them again", people(s.lost)))); }
        if s.off { v.push((false, "Your mod is not in the game yet".into())); todo.push(format!("Open Mods and enable {name}. If it is not in the list, restart Vortex and press Apply Changes.")); } else if s.waiting > 0 { v.push((false, if s.waiting == 1 { "1 of your faces is not in the game yet".into() } else { format!("{} are not in the game yet", faces(s.waiting)) })); } else { v.push((true, "Your mod is in the game".into())); }
        for (m, n) in s.beaten.iter().take(5) { v.push((false, format!("{m} hides {}", faces(*n)))); } if !s.beaten.is_empty() { todo.push(rule(c, &s.beaten)); }
        if s.off || s.waiting > 0 || !s.beaten.is_empty() { todo.push(if todo.is_empty() { DEPLOY.into() } else { DEPLOY.replacen("Open Mods, press", "On the same page, press", 1) }); }
        v.push((on, format!("{PLUGIN} is {}", if on { "switched on" } else { "not switched on yet" }))); if !on { todo.push(format!("Open Plugins and enable {PLUGIN}.")); }
    } else if by_hand(c) {
        v.push((k.now.there, if k.now.there { "What you saved is in the game" } else { "What you saved is not in the game yet" }.into())); if !k.now.there { todo.push(format!("Add this folder to {} as a mod, or copy everything in it into Skyrim's Data folder: {}", start::manager(c), c.store.dir.display())); }
        v.push((on, format!("{PLUGIN} is {}", if on { "switched on" } else { "not switched on yet" }))); if !on { todo.push(format!("Switch on {PLUGIN} in {}.", start::manager(c))); }
    }
    else if on { v.push((true, "The mod and its plugin are switched on".into())); } else if k.mod_on && own { v.push((false, format!("{PLUGIN} is not switched on yet"))); todo.push(format!("On the right, tick {PLUGIN} and keep it at the bottom of the list.")); }
    else if own { v.push((false, "The mod is not switched on yet".into())); todo.push(format!("On the left, tick {name}. If it is not there, press F5.")); todo.push(format!("On the right, tick {PLUGIN} and keep it at the bottom of the list.")); }
    else if inside_mo2() { v.push((false, "The mod is not switched on yet".into())); todo.push("On the left, right-click Overwrite and choose Create Mod.".into()); todo.push(format!("Tick the new mod on the left and {PLUGIN} on the right.")); }
    else { v.push((false, "The plugin is not switched on yet".into())); todo.push(format!("Switch on {PLUGIN} in {}.", start::manager(c))); }
    if !k.missing.is_empty() { let m = k.missing.join(" and "); v.push((false, format!("{PLUGIN} needs {m}, which is switched off. The game will not start without it"))); todo.push(if vortex.is_some() { format!("Open Plugins and enable {m} again.") } else { format!("Switch {m} on again.") }); }
    if on {
        if !k.late.is_empty() { v.push((false, format!("{PLUGIN} loads before {}, which it needs. The game will crash like this", k.late.join(" and ")))); } else if k.missing.is_empty() && k.broken.is_none() { v.push((true, format!("{PLUGIN} loads after everything it needs"))); }
        if let Some((p, n)) = &k.hidden { v.push((false, format!("{p} loads later and hides {}", faces(*n)))); } if !k.late.is_empty() || k.hidden.is_some() { todo.push(bottom); }
        if k.covered > 0 && vortex.is_none() && !by_hand(c) { v.push((false, format!("Another mod's files hide {}", faces(k.covered)))); todo.push(if mo2 { format!("On the left, drag {name} to the bottom of the list.") } else { "Look for a mod that brings faces for the same people, and switch it off.".into() }); }
    }
    (v, todo)
}
/// Edits go into a folder that the user brings into the game on their own.
fn by_hand(c: &Core) -> bool { c.spot.as_ref().is_some_and(|s| s.kind == npcstudio::spot::Kind::Folder) && start::way(c) != By::Mo2 }
/// People in our mod whose face file is gone, for example after the mod was installed again.
fn lost(c: &Core) -> Vec<Key> { let s = c.saved.lock().unwrap(); let k: Vec<Key> = s.keys().copied().collect(); let f: Vec<_> = k.iter().map(|k| facegen_paths(&c.game.db, *k)).collect(); let v: Vec<Key> = k.into_iter().zip(c.store.gone(&f)).filter(|x| x.1).map(|x| x.0).collect(); if v.is_empty() && arg("--standing").is_some() { s.keys().take(2).copied().collect() } else { v } }
impl App {
    pub(super) fn saved(&mut self, r: Report) {
        let c = self.core.clone().unwrap(); log(&format!("saved {} people, removed {}, to {}. {:?}", r.people, r.removed, c.store.dir.display(), r.warnings));
        // anything changed while this save was running is still waiting
        let sent = std::mem::take(&mut self.sent); c.pending.lock().unwrap().retain(|k, n| r.refused.iter().any(|x| x.0 == *k) || sent.get(k).is_none_or(|s| !same_look(s, n))); let none = !r.refused.is_empty() && sent.len() == r.refused.len(); for k in sent.into_keys().filter(|k| !r.refused.iter().any(|x| x.0 == *k)) { if r.looks.contains_key(&k) { self.session.insert(k); } else { self.session.remove(&k); } }
        *c.saved.lock().unwrap() = r.looks; self.dirty = true; self.faces_saved(); let on = !c.game.ours_off && c.game.db.plugin_index(&c.store.plugin).is_some();
        let on = on && c.spot.as_ref().is_none_or(|s| s.by == By::Mo2 || s.kind == npcstudio::spot::Kind::Data); let bad = r.warnings; self.needs = Some(r.needs.clone()); self.recheck(Some(&r.needs)); self.looked = None; self.look_outside();
        if !r.refused.is_empty() { for x in &r.refused { log(&format!("not saved: {}", x.1)); } let left = self.refusal(&r.refused); if let Some(f) = &mut self.finish { f.failed = Some(left); f.refused = r.refused.iter().map(|x| x.0).collect(); } else { self.message = Some((false, format!("{} {left} What you changed there is still here.", if none { "Not saved." } else { "Saved, but not everyone." }))); } self.close_after = false; return; }
        self.message = Some(if !bad.is_empty() { (false, format!("Saved, but: {}", bad.join(" "))) } else if r.people == 0 { (true, "Saved. Nobody is edited any more.".into()) } else { (true, format!("Saved. {} in your mod.{}", people(r.people), if on { "" } else { " Press Finish to see what is left to do." })) });
        if self.finish.is_some() { if c.pending.lock().unwrap().is_empty() { self.check(); } else { let x = self.ctx.clone(); self.save_all(&x); } }
    }
    /// Why some people were left out of a save.
    fn refusal(&self, v: &[(Key, String)]) -> String { let mut t: Vec<String> = v.iter().take(3).map(|x| format!("{}.", x.1.trim_end_matches('.'))).collect(); if v.len() > 3 { t.push(format!("And {} more, listed in NPC Studio log.txt.", v.len() - 3)); } t.join(" ") }
    /// Give up the changes that can't be saved.
    fn drop_refused(&mut self) {
        let c = self.core.clone().unwrap(); let v = self.finish.as_mut().map(|f| { f.failed = None; std::mem::take(&mut f.refused) }).unwrap_or_default(); for k in &v { c.pending.lock().unwrap().remove(k); c.store.put_pick(*k, c.store.pick_saved(*k)); self.push(Job::Thumb(*k)); } self.dirty = true;
        if let Some(k) = self.open.as_ref().map(|o| o.key).filter(|k| v.contains(k)) { self.choose(k); } self.finish();
    }
    /// The mods that saved people need are gone for good: their own hair and parts come back, and people from those mods leave.
    fn go_without(&mut self, off: &[String]) {
        let c = self.core.clone().unwrap(); for p in off { c.store.safe.go_without(p); } for k in npcstudio::save::torn(&c.game, &c.store).0 { let Some(b) = scene::base_npc(&c.game.db, &c.store, k) else { continue }; let Some(n) = c.look(k) else { continue }; let mut n = npcstudio::save::without_missing(&c.game.db, &b, &n).0; npcstudio::save::tidy(&mut n); c.pending.lock().unwrap().insert(k, n); self.push(Job::Thumb(k)); }
        self.dirty = true; let open = self.open.as_ref().map(|o| o.key).filter(|k| c.pending.lock().unwrap().contains_key(k)); if let Some(k) = open { self.choose(k); } self.finish();
    }
    /// Save what is waiting, then show how things stand.
    pub(super) fn finish(&mut self) {
        let Some(c) = self.core.clone() else { return }; self.closing = false; let f = self.finish.get_or_insert_with(Finish::default); f.failed = None; f.refused.clear(); f.checks = None; if self.saving.is_some() { return; } if !npcstudio::save::behind(&c.game, &c.store).is_empty() { c.store.safe.ask(); }
        if c.pending.lock().unwrap().is_empty() && !c.store.safe.asked() { self.check(); } else { let x = self.ctx.clone(); self.save_all(&x); }
    }
    /// Without MO2 the mod manager can be used while this program is open: look again every two seconds, in the background, as long as something is left to do.
    pub(super) fn look_outside(&mut self) {
        let Some(c) = self.core.clone() else { return }; if c.store.by == By::Mo2 && arg("--standing").is_none() || self.looking { return; } self.ctx.request_repaint_after(std::time::Duration::from_secs(2)); if self.looked.is_some_and(|t| t.elapsed().as_secs_f32() < 1.9) { return; } self.looking = true; self.looked = Some(std::time::Instant::now()); let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let o = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| outside(&c))).ok(); let _ = tx.send(Done::Apply(Box::new(move |app, _, _| { app.looking = false; if let Some(o) = o { app.outside_is(o); } }))); ctx.request_repaint(); });
    }
    fn outside_is(&mut self, o: Outside) {
        let Some(c) = self.core.clone() else { return }; if let Some(k) = self.finish.as_mut().and_then(|f| f.checks.as_mut()).filter(|k| k.now != o) { k.late = late(&k.needs, &o.after); k.hidden = hidden(&c, &o.after); k.now = o.clone(); }
        if self.outside.as_ref() == Some(&o) { return; } log(&format!("the mod manager now: {o:?}"));
        // faces that are gone wait to be saved again
        let gone = |o: &Outside| o.standing.as_ref().map_or(0, |s| s.lost); if gone(&o) > 0 && self.outside.as_ref().map_or(0, gone) == 0 && self.saving.is_none() { let s = c.saved.lock().unwrap().clone(); for k in lost(&c) { if let Some(n) = s.get(&k) { c.pending.lock().unwrap().entry(k).or_insert_with(|| n.clone()); } } self.dirty = true; }
        self.outside = Some(o); let n = self.needs.clone(); self.recheck(n.as_deref());
    }
    fn check(&mut self) {
        let (Some(c), Some(f)) = (self.core.clone(), &mut self.finish) else { return }; f.checks = None; if c.saved.lock().unwrap().is_empty() { if self.close_after { leave(); } return; } f.checking += 1; let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| checks(&c))).unwrap_or_else(|_| Checks { broken: Some("they could not be checked. Details are in NPC Studio log.txt.".into()), missing: vec![], mod_on: true, late: vec![], hidden: None, covered: 0, needs: vec![], now: Outside { plugin_on: true, there: true, ..Default::default() } }); let _ = tx.send(Done::Checked(Box::new(r))); ctx.request_repaint(); });
    }
    pub(super) fn checked(&mut self, r: Box<Checks>) {
        let (Some(c), Some(f)) = (&self.core, &mut self.finish) else { return }; f.checking = f.checking.saturating_sub(1); if f.checking > 0 { return; }
        if self.close_after { if verdict(c, &r).0.iter().all(|x| x.0) { leave(); } self.close_after = false; } let now = r.now.clone(); f.checks = Some(r); if c.store.by != By::Mo2 || arg("--standing").is_some() { self.outside_is(now); }
    }
    /// Always on top of the window: what is not saved yet, and the way out.
    /// Put everyone whose face is hidden by a later plugin on the list to save, looking as their face file does.
    fn fix_misfits(&mut self) {
        let c = self.core.clone().unwrap(); let mut p = c.pending.lock().unwrap(); for k in std::mem::take(&mut self.misfits) { if p.contains_key(&k) { continue; } if let Some(o) = scene::load(&c.game, &c.cache, &c.store, k, false) { let mut n = o.npc.clone(); npcstudio::save::tidy(&mut n); p.insert(k, n); } }
        self.dirty = true;
    }
    pub(super) fn bar(&mut self, ui: &mut Ui, gl: &glow::Context) {
        let c = self.core.clone().unwrap(); let n = c.pending.lock().unwrap().len(); let s = c.saved.lock().unwrap().len(); let (mut save, mut finish, mut fix, mut undo, mut back) = (false, false, false, false, false);
        Panel::top("bar").resizable(false).frame(Frame::new().fill(PANEL).inner_margin(Margin { left: 16, right: 12, top: 8, bottom: 8 })).show(ui, |ui| {
            ui.horizontal(|ui| { let (col, t) = match (self.saving, n, self.message.clone()) { (Some((a, b)), ..) => (ICE, if a < b { format!("Saving {} of {b}", a + 1) } else { "Checking the files".into() }), (_, 1.., _) => (WARN, format!("{} changed, not saved yet", people(n))), (_, _, Some((true, m))) => (GOOD, m), (_, _, _) if s > 0 => (GOOD, match self.fixed.len().min(s) { 0 => format!("{} edited, everything is saved", people(s)), f if f == s => format!("{} fixed, nobody edited, everything is saved", people(f)), f => format!("{} edited and {f} fixed, everything is saved", people(s - f)) }), _ => (MUTED, "Nothing changed yet".into()) };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { let idle = self.saving.is_none(); let t2 = if n > 0 { "Save and finish" } else { "Finish" }; let b = if (n > 0 || !self.session.is_empty()) && idle { main_button(t2) } else { Button::new(t2) };
                    if ui.add_enabled(idle, b.min_size(vec2(0.0, 32.0))).on_hover_text(if n > 0 { "Save, check the mod and see what is left to do before you play" } else { "Check the mod and see what is left to do before you play" }).clicked() { finish = true; }
                    if n > 0 && ui.add_enabled(idle, Button::new("Save").min_size(vec2(0.0, 32.0))).on_hover_text("Save and stay here (Ctrl+S)").clicked() { save = true; }
                    undo = self.group_undo(ui); back = self.reset_undo(ui); fix = self.notice_button(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| { let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover()); ui.painter().circle_filled(r.center(), 4.0, col); ui.add(Label::new(RichText::new(t).color(if col == MUTED { MUTED } else { TEXT })).truncate()); }); }); }); });
        if undo { self.group_revert(gl); } if back { self.reset_revert(gl); } if fix { self.fix_misfits(); } if finish { self.finish(); } else if save { let x = ui.ctx().clone(); self.save_all(&x); }
    }
    pub(super) fn finish_screen(&mut self, ui: &mut Ui) {
        let c = self.core.clone().unwrap(); let saved: HashSet<Key> = c.saved.lock().unwrap().keys().copied().collect(); let waiting = c.pending.lock().unwrap().len(); let (mut stay, mut out, mut again, mut give_up, mut without) = (false, false, false, false, false); let mut go = None; let mut ask = vec![]; let picks = self.group.as_ref().filter(|g| g.grid() || g.editing()).map(|g| g.picked()).unwrap_or(0);
        self.look_outside(); let f = self.finish.as_ref().unwrap(); let busy = self.saving.is_some() || f.busy(); let result = f.checks.as_ref().map(|k| verdict(&c, k)); let ready = result.as_ref().is_some_and(|r| r.0.iter().all(|x| x.0)); let now = f.checks.as_ref().and_then(|k| k.now.standing.as_ref()).filter(|_| start::way(&c) == By::Vortex); let vortex = now.is_some(); let gone = now.is_some_and(|s| s.lost > 0);
        let title = if let Some((a, b)) = self.saving { if a < b { format!("Saving {} of {b}", a + 1) } else { "Checking the files".into() } } else if f.failed.is_some() { if f.refused.is_empty() || f.refused.len() == waiting && self.session.is_empty() { "Not saved".into() } else { "Saved, but not everyone".into() } } else if f.busy() { "Checking the files".into() } else if saved.is_empty() { if c.store.dir.join(PLUGIN).exists() { "Saved".into() } else { "Nothing to save yet".into() } } else if ready { "Ready to play".into() } else if f.checks.as_ref().is_some_and(|k| k.broken.is_some()) { "The saved mod needs attention".into() } else if self.session.is_empty() { "Almost ready".into() } else { "Saved, almost ready".to_string() };
        CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| { ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { let w = (ui.available_width() - 48.0).min(600.0); let side = (ui.available_width() - w) / 2.0; ui.add_space(((ui.available_height() - 560.0) / 2.5).max(24.0));
            ui.horizontal_top(|ui| { ui.spacing_mut().item_spacing.x = 0.0; ui.add_space(side); ui.vertical(|ui| { ui.set_width(w); ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                ui.label(RichText::new(title).font(display(28.0)).color(Color32::WHITE));
                if busy { let (r, _) = ui.allocate_exact_size(vec2(w, 14.0), Sense::hover()); let y = r.center().y; ui.painter().line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(3.0, LINE)); let k = match self.saving { Some((a, b)) if b > 0 => a as f32 / b as f32, _ => 1.0 }; ui.painter().line_segment([pos2(r.left(), y), pos2(r.left() + w * k.max(0.02), y)], Stroke::new(3.0, ICE)); return; }
                if let Some(e) = &f.failed { ui.add_space(4.0); banner(ui, WARN, e); ui.label(format!("Your changes to {} are still here. Fix the problem and try again.", people(waiting))); ui.add_space(12.0); ui.horizontal(|ui| { again = ui.add(main_button("Try again").min_size(vec2(0.0, 36.0))).clicked(); stay = ui.add(Button::new("Keep editing").min_size(vec2(0.0, 36.0))).clicked(); if !f.refused.is_empty() { give_up = ui.add(Button::new(if f.refused.len() == 1 { "Go on without this change" } else { "Go on without these changes" }).min_size(vec2(0.0, 36.0))).on_hover_text("These people stay as they were before").clicked(); } }); return; }
                let mut show: Vec<&Person> = c.people.iter().filter(|p| self.session.contains(&p.key)).collect(); let now = show.len(); if now == 0 { show = c.people.iter().filter(|p| saved.contains(&p.key)).collect(); }
                let line = if saved.is_empty() { if c.store.dir.join(PLUGIN).exists() { "Nobody is edited any more. Everyone looks the way your mods made them.".into() } else { "You haven't changed anyone. Pick someone and change their look first.".into() } } else if now > 0 && now < saved.len() { format!("{} saved just now, {} in your mod in all.", people(now), saved.len()) } else if now > 0 { format!("{} saved in your mod.", people(now)) } else { format!("{} in your mod. Nothing new to save.", people(saved.len())) };
                ui.label(RichText::new(line).size(15.0).color(MUTED)); ui.add_space(4.0);
                if !show.is_empty() { ui.horizontal(|ui| { let k = ((w - 60.0) / (CARD.x + 8.0)) as usize; for p in show.iter().take(k) { let t = self.thumbs.get(&p.key); if t.is_none() { ask.push(p.key); } let (r, _) = card(ui, vec2(CARD.x, CARD.y + 38.0), t, &p.name, &p.race, false, "No face"); if r.on_hover_text(format!("Go back to {}", p.name)).clicked() { go = Some(p.key); } } if show.len() > k { ui.label(RichText::new(format!("and {} more", show.len() - k)).color(MUTED)); } }); }
                if let Some((rows, todo)) = &result { for (ok, t) in rows { check_row(ui, *ok, t); } ui.add_space(8.0);
                    if todo.is_empty() { if ready { ui.label(if start::way(&c) == By::Mo2 { "Nothing left to do. Start the game from MO2 as usual." } else { "Nothing left to do. Start the game as usual." }); } } else { Frame::new().fill(PANEL).corner_radius(8).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| { ui.set_width(w - 32.0); ui.label(RichText::new(match start::way(&c) { By::Mo2 => "Left to do in MO2", By::Vortex if vortex => "Left to do in Vortex", _ => "Left to do" }).font(bold(15.0)).color(Color32::WHITE)); for (i, t) in (if start::way(&c) == By::Mo2 { Some("Press Back to MO2.") } else if vortex || by_hand(&c) { None } else { Some("Close NPC Studio.") }).into_iter().chain(todo.iter().map(|s| s.as_str())).enumerate() { ui.horizontal_top(|ui| { ui.add_sized([16.0, 18.0], Label::new(RichText::new(format!("{}", i + 1)).color(ICE))); ui.add(Label::new(t).wrap()); }); } }); if by_hand(&c) && f.checks.as_ref().is_some_and(|k| !k.now.there) { if ui.horizontal(|ui| choose::link(ui, "Open the folder", true).clicked()).inner { let d = c.store.dir.clone(); std::thread::spawn(move || give::show(&d)); } } } }
                if let Some(k) = f.checks.as_ref().filter(|k| !k.missing.is_empty()) { let m = k.missing.join(" and "); if ui.add(Button::new(RichText::new(format!("I don't use {} any more", if k.missing.len() == 1 { m.as_str() } else { "these mods" })).color(ICE)).fill(Color32::TRANSPARENT)).on_hover_text(format!("People in your mod get their own hair and other parts back instead of those from {m}, and people that were added by it are taken out of your mod.")).clicked() { without = true; } }
                if picks > 0 { check_row(ui, false, &format!("What you picked in the group for {} is not in use yet", people(picks))); }
                ui.add_space(12.0); ui.horizontal(|ui| { if gone { again = ui.add(main_button("Save").min_size(vec2(120.0, 36.0))).clicked(); } out = ui.add(if gone { Button::new("Close") } else { main_button(if start::way(&c) == By::Mo2 { "Back to MO2" } else { "Close" }) }.min_size(vec2(if gone { 0.0 } else { 120.0 }, 36.0))).on_hover_text("Closes NPC Studio").clicked(); stay = ui.add(Button::new("Keep editing").min_size(vec2(0.0, 36.0))).clicked(); }); ui.add_space(24.0);
            }); }); }); });
        if !busy && !self.closing && ui.input(|i| i.key_pressed(Key_::Escape)) { stay = true; }
        for k in ask { self.thumbs.insert(k, Thumb::Waiting); self.push(Job::Thumb(k)); }
        let missing = f.checks.as_ref().map(|k| k.missing.clone()).unwrap_or_default(); self.group_quit(ui.ctx()); if out && waiting == 0 && picks > 0 { let g = self.group.as_mut().unwrap(); g.ask_to_quit(); out = false; } self.group_asks(ui.ctx(), None);
        if give_up { self.drop_refused(); } else if without { self.go_without(&missing); } else if again { self.finish(); } else if out { if waiting == 0 { leave(); } else { self.finish(); } } else if stay || go.is_some() { self.finish = None; self.close_after = false; if let Some(k) = go { if self.open.as_ref().map(|o| o.key) != Some(k) { self.choose(k); } } }
    }
}
fn leave() -> ! { log("closed"); std::process::exit(0) }
