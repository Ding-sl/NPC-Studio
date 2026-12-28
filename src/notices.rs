//! Things the user should know, one line each until opened.
use super::*;
use npcstudio::save::{Why, PLUGIN};

/// Worst first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind { Missing, Order, Message, Mended, NoFace, Hidden, Off, Behind, Misfits, Info }
#[derive(Clone)]
pub struct Notice { pub kind: Kind, short: String, full: String }
impl Notice { pub fn info(t: &str) -> Notice { Notice { kind: Kind::Info, short: t.into(), full: format!("{t}.") } } }
fn n_of(n: usize, one: &str, many: &str) -> String { if n == 1 { format!("1 {one}") } else { format!("{n} {many}") } }

/// Everything wrong with how the saved mod is loaded. `needs`: the plugins the mod uses, when it was saved just now.
/// `now`: how the mod manager has it at the moment, when that was looked at; `new`: nothing was saved since the start, so nobody has been told yet.
pub fn problems(c: &Core, needs: Option<&[String]>, now: Option<&Outside>, new: bool) -> Vec<Notice> {
    let mo2 = start::way(c) == By::Mo2; let after = now.map_or(&c.game.after_ours, |o| &o.after); let mut v = vec![]; let mut add = |kind, short: String, full: String| v.push(Notice { kind, short, full });
    if let Some(p) = c.game.db.plugin_index(&c.store.plugin).map(|i| &c.game.db.plugins[i as usize]).filter(|_| !c.game.ours_off) { let m: Vec<&str> = p.missing.iter().filter(|m| needs.is_none_or(|n| n.contains(m))).map(|m| m.as_str()).collect(); if !m.is_empty() { add(Kind::Missing, format!("The game will not start without {}", m.join(" and ")), format!("{} needs {}, which is switched off. Switch it on again in {} before you play.", p.name, m.join(" and "), start::manager(c))); } }
    if let Some(m) = order_problem(c, after, &needs.map(|n| n.to_vec()).unwrap_or_else(|| c.game.db.masters(&c.store.plugin))) { add(Kind::Order, format!("The game will crash, because {PLUGIN} loads too early"), m); }
    let fix: Vec<String> = c.store.to_repair().iter().filter_map(|k| c.people.iter().find(|p| p.key == *k)).map(|p| p.name.clone()).collect(); if !fix.is_empty() { add(Kind::NoFace, if fix.len() == 1 { format!("{} is missing parts of the face in game", fix[0]) } else { format!("{} people are missing parts of the face in game", fix.len()) }, if fix.len() == 1 { format!("{} was saved wrongly by an older version and is missing parts of the face in game, or all of it. Press Save to fix it.", fix[0]) } else { format!("{} were saved wrongly by an older version and are missing parts of the face in game, or all of it. Press Save to fix them.", fix.join(", ")) }); }
    if let Some((p, n)) = hidden(c, after) { add(Kind::Hidden, format!("{} hides {}", plain(&p), n_of(n, "of your faces", "of your faces")), format!("{p} loads after {PLUGIN} and overrides {n} of your edited faces. {}.", start::to_the_end(c, Some(&p)))); }
    let some = !c.saved.lock().unwrap().is_empty();
    if mo2 { if c.game.ours_off && some { add(Kind::Off, "Your saved faces are not switched on".into(), format!("Your saved faces are not switched on. In MO2, tick {} on the left and {PLUGIN} on the right.", npcstudio::save::MOD)); } }
    else if let Some(o) = now.filter(|_| some) {
        let s = o.standing.clone().unwrap_or_default(); let not = "Your saved faces are not in the game";
        if s.lost > 0 { add(Kind::NoFace, format!("The faces of {} are gone from your mod", finish::people(s.lost)), format!("The faces of {} are gone from your mod, for example because Vortex installed it again. Press Save to make them again.", finish::people(s.lost))); }
        if !s.beaten.is_empty() { let n = s.beaten.iter().map(|b| b.1).sum(); add(Kind::Hidden, if let [(m, _)] = &s.beaten[..] { format!("{m} hides {}", n_of(n, "of your faces", "of your faces")) } else { format!("Other mods hide {}", n_of(n, "of your faces", "of your faces")) }, format!("In the game, {} of your edited faces {} hidden by another mod. In Vortex, o{} Then deploy.", n, if n == 1 { "is" } else { "are" }, &finish::rule(&s.beaten)[1..])); }
        if new { if s.off { add(Kind::Off, not.into(), format!("{not}. In Vortex, open Mods and enable {}. If it is enabled already, press the ... button there and choose Manual apply (Deploy).", npcstudio::save::MOD)); }
            else if s.waiting > 0 { add(Kind::Off, format!("{} not in the game yet", n_of(s.waiting, "of your faces is", "of your faces are")), format!("Vortex has not put {} into the game yet. {}", n_of(s.waiting, "of your faces", "of your faces"), finish::DEPLOY)); }
            else if !o.there { add(Kind::Off, "What you saved is not in the game yet".into(), "What you saved is not in the game yet. Press Finish to see how to bring it there.".into()); }
            else if !o.plugin_on { add(Kind::Off, "Your saved faces are not switched on".into(), if start::way(c) == By::Vortex { format!("Your saved faces are not switched on. In Vortex, open Plugins and enable {PLUGIN}.") } else { format!("Your saved faces are not switched on. Switch on {PLUGIN} in {}.", start::manager(c)) }); } }
    }
    let n = npcstudio::save::behind(&c.game, &c.store).len(); if n > 0 { add(Kind::Behind, "Your mods changed since your last save".into(), format!("A mod changed something else about {} in your mod, such as gear or stats. Press Finish to bring your mod up to date. Their faces stay as they are.", n_of(n, "person", "people"))); }
    for t in c.store.safe.notes() { let s = t.split_once(['.', ',']).map(|x| x.0).unwrap_or(&t).to_string(); add(Kind::Mended, s, t); }
    test(c, &mut v); v
}
/// Test option `--warn missing,order,noface,hidden,off,misfits,fix,newer,look,skin`: show these without the load order that causes them.
pub fn faked(w: &str) -> bool { arg("--warn").is_some_and(|a| a.split(',').any(|x| x == w)) }
fn test(c: &Core, v: &mut Vec<Notice>) {
    let mut add = |w: &str, kind, short: &str, full: &str| if faked(w) { v.push(Notice { kind, short: short.into(), full: full.into() }); };
    add("missing", Kind::Missing, "The game will not start without Big Hair Pack.esp", "NPC Studio.esp needs Big Hair Pack.esp, which is switched off. Switch it on again in MO2 before you play."); add("order", Kind::Order, "The game will crash, because NPC Studio.esp loads too early", &format!("NPC Studio.esp must load after Big Hair Pack.esp, or the game will crash. {} before you play.", start::to_the_end(c, None)));
    add("noface", Kind::NoFace, "Lydia is missing parts of the face in game", "Lydia was saved wrongly by an older version and is missing parts of the face in game, or all of it. Press Save to fix it."); add("hidden", Kind::Hidden, "Some Overhaul hides 3 of your faces", "Some Overhaul.esp loads after NPC Studio.esp and overrides 3 of your edited faces. In MO2, drag NPC Studio.esp to the bottom of the plugin list."); add("off", Kind::Off, "Your saved faces are not switched on", "Your saved faces are not switched on. In MO2, tick NPC Studio Output on the left and NPC Studio.esp on the right."); let _ = c;
}
/// The same for the person being opened.
pub fn test_person(c: &Core, k: Key, o: &mut Arc<Head>, shown: &mut Head) {
    if arg("--warn").is_none() { return; } let h = Arc::make_mut(o); if faked("fix") { h.fix = Some(("Pretty Faces.esp".into(), "Some Overhaul.esp".into())); } if faked("skin") { shown.notes.push(scene::Note { bad: true, text: "The exported skin texture is missing. This face will look dark in game.".into() }); }
    if faked("newer") { if let Some(l) = c.game.db.recs.get(&k).and_then(|r| r.1.last()) { c.store.stale.write().unwrap().entry(k).or_insert(npcstudio::save::Stale { loc: *l, from: "Northbourne NPCs".into(), on_new: false, why: Why::Newer }); } }
}
/// A warning sign.
pub fn sign(p: &Painter, c: Pos2, col: Color32) { p.add(epaint::PathShape::closed_line(vec![c + vec2(0.0, -7.0), c + vec2(7.5, 6.0), c + vec2(-7.5, 6.0)], Stroke::new(1.8, col))); p.line_segment([c + vec2(0.0, -2.0), c + vec2(0.0, 1.8)], Stroke::new(1.8, col)); p.circle_filled(c + vec2(0.0, 4.0), 1.1, col); }
fn cut(ui: &Ui, t: &str, f: FontId, col: Color32, w: f32) -> Arc<Galley> { let mut j = text::LayoutJob::simple_singleline(t.into(), f, col); j.wrap = text::TextWrapping::truncate_at_width(w.max(0.0)); ui.painter().layout_job(j) }
fn turn(p: &Painter, c: Pos2, t: f32, col: Color32) { let r = emath::Rot2::from_angle(t * std::f32::consts::FRAC_PI_2); p.add(epaint::PathShape::line([vec2(-2.5, -4.5), vec2(2.5, 0.0), vec2(-2.5, 4.5)].iter().map(|v| c + r * *v).collect(), Stroke::new(1.8, col))); }

impl App {
    pub(super) fn hush(&mut self, k: Kind) { self.notices.retain(|n| n.kind != k); if k == Kind::Message { self.message = None; } else if k != Kind::Info { self.hushed.push(k); } }
    /// How the mod is loaded, looked at again after a save. What was hidden stays hidden, except what stops the game.
    pub(super) fn recheck(&mut self, needs: Option<&[String]>) { let Some(c) = &self.core else { return }; self.notices = problems(c, needs, self.outside.as_ref(), self.session.is_empty()); self.hushed.retain(|k| *k > Kind::Order); self.notices.retain(|n| !self.hushed.contains(&n.kind)); }
    fn all(&self) -> Vec<Notice> {
        let mut v = self.notices.clone(); if let Some((false, m)) = &self.message { let s = m.split_once(". ").map(|x| x.0).unwrap_or(m).trim_end_matches('.'); v.push(Notice { kind: Kind::Message, short: s.into(), full: m.clone() }); }
        if !self.misfits.is_empty() && self.saving.is_none() { let n = self.misfits.len(); v.push(Notice { kind: Kind::Misfits, short: format!("New faces of {} are partly hidden", n_of(n, "person", "people")), full: format!("{} got a new face from a mod, but a plugin that loads later hides parts of it in game.", n_of(n, "person", "people")) }); }
        v.sort_by_key(|n| n.kind); v
    }
    /// One button in the bar; everything it has to say floats below it. Returns true when "Fix them" was pressed.
    pub(super) fn notice_button(&mut self, ui: &mut Ui) -> bool {
        let v = self.all(); let Some(first) = v.first() else { return false }; let col = if first.kind == Kind::Info { ICE } else { WARN }; let t = if v.len() == 1 { first.short.clone() } else { format!("{} things to look at: {}", v.len(), first.short) };
        let g = cut(ui, &t, if first.kind <= Kind::Message { bold(13.0) } else { FontId::proportional(13.0) }, col, ui.available_width() * 0.62 - 62.0);
        let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 62.0, 32.0), Sense::click()); let id = Popup::default_response_id(&r); let was = Popup::is_id_open(ui.ctx(), id); let p = ui.painter(); p.rect_filled(rect, 6.0, ui.style().interact(&r).bg_fill);
        sign(p, rect.left_center() + vec2(18.0, 0.0), col); p.galley(pos2(rect.left() + 34.0, rect.center().y - g.size().y / 2.0), g, col); turn(p, rect.right_center() - vec2(14.0, 0.0), if was { 3.0 } else { 1.0 }, col);
        let r = r.on_hover_cursor(CursorIcon::PointingHand); let (mut fix, mut hide) = (false, None); let w = 460.0;
        Popup::from_toggle_button_response(&r).align(RectAlign::BOTTOM_END).width(w).close_behavior(PopupCloseBehavior::CloseOnClickOutside).frame(Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(8).inner_margin(Margin::symmetric(14, 12))).show(|ui| { ui.set_width(w); ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            for n in &v { let info = n.kind == Kind::Info; ui.horizontal_top(|ui| { let (s, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover()); sign(ui.painter(), s.center(), if info { ICE } else { WARN });
                ui.allocate_ui_with_layout(vec2(w - 20.0 - 90.0 - 16.0, 20.0), Layout::top_down(Align::Min), |ui| { ui.set_width(w - 126.0); ui.add(Label::new(RichText::new(&n.full).size(13.0)).wrap()); });
                ui.allocate_ui_with_layout(vec2(90.0, 28.0), Layout::right_to_left(Align::Min), |ui| if n.kind == Kind::Misfits { fix = ui.add(Button::new(RichText::new("Fix them").color(BG).strong()).fill(ICE)).on_hover_text("Keeps the new faces and adds them to your mod. Nothing else about these people changes.").clicked(); } else if ui.add(Button::new(RichText::new("Hide").color(ICE).size(13.0)).fill(Color32::TRANSPARENT)).clicked() { hide = Some(n.kind); }); }); } });
        if was { ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key_::Escape)); } if let Some(k) = hide { self.hush(k); } fix
    }
}
/// One line about the open person: an arrow that shows the rest, and what can be done about it at the right end.
fn line(ui: &mut Ui, id: &str, col: Color32, short: &str, full: &str, act: Option<(&str, &str)>) -> bool {
    let id = ui.make_persistent_id(("notice", id)); let mut st = collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false); let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click()); if r.clicked() { st.toggle(ui); } let mut done = false; let mut end = rect.right();
    if let Some((a, hint)) = act { let g = ui.painter().layout_no_wrap(a.into(), FontId::proportional(13.0), ICE); let b = Rect::from_min_max(pos2(rect.right() - g.size().x, rect.top()), rect.max); let q = ui.interact(b.expand2(vec2(4.0, 0.0)), id.with("act"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand); ui.painter().text(b.right_center(), Align2::RIGHT_CENTER, a, FontId::proportional(13.0), if q.hovered() { Color32::WHITE } else { ICE }); end = b.left() - 10.0; done = q.on_hover_text(hint).clicked(); }
    let c = if r.hovered() { Color32::WHITE } else { col }; turn(ui.painter(), pos2(rect.left() + 6.0, rect.center().y), st.openness(ui.ctx()), c); let g = cut(ui, short, FontId::proportional(13.0), c, end - rect.left() - 18.0); ui.painter().galley(pos2(rect.left() + 18.0, rect.center().y - g.size().y / 2.0), g, c); r.on_hover_cursor(CursorIcon::PointingHand);
    st.show_body_unindented(ui, |ui| { ui.horizontal(|ui| { ui.add_space(18.0); ui.add(Label::new(RichText::new(full).size(13.0).color(TEXT)).wrap()); }); ui.add_space(4.0); }); done
}
/// What was pressed in the lines about a person.
#[derive(Default)]
pub struct Pressed { pub fix: bool, pub newer: Option<bool>, pub go: Option<Key>, /// show all faces side by side
    pub choose: bool, /// other records of the same person, to give this look
    pub same: Vec<Key> }
pub fn about(ui: &mut Ui, c: &Core, o: &Open, old: Option<&npcstudio::save::Stale>) -> Pressed {
    let mut p = Pressed::default(); let (her, cap, she) = if o.person.female { ("her", "Her", "her") } else { ("his", "His", "him") };
    ui.scope(|ui| { ui.spacing_mut().item_spacing.y = 0.0;
        if let Some((from, by)) = &o.orig.fix { if !c.saved.lock().unwrap().contains_key(&o.key) && !c.pending.lock().unwrap().contains_key(&o.key) { p.fix = line(ui, "fix", WARN, &format!("Parts of {her} face are missing"), &format!("{} hides {her} face from {}. In game, parts of {her} face will be missing.", plain(by), plain(from)), Some(("Fix", "Keeps this face and adds it to your mod"))); } }
        if let Some(s) = old { if s.on_new { if line(ui, "newer", ICE, "Using the newer face", &format!("You are now building on the face from {}. Saving replaces your earlier edit.", s.from), Some(("Go back", "Go back to my earlier edit"))) { p.newer = Some(false); } } else if line(ui, "newer", WARN, "Newer face ready", &format!("{} gave {she} a new face after you edited {she}. This is {her} older face with your changes.", s.from), Some(("Use the new face", "Starts again from the new face"))) { p.newer = Some(true); } }
        if let Some((x, w)) = c.store.pick(o.key).and_then(|x| Some((x.clone(), x.news?))) { use npcstudio::chosen::News; match w { News::Changed => p.choose = line(ui, "news", WARN, "Newer version of this face", &format!("{} has another face for {she} now. This is the one you chose, as you saved it.", x.from), Some(("Compare", "See both side by side"))), News::Gone => { line(ui, "news", ICE, "The mod of this face is off", &format!("You chose this face from {}, which is not switched on any more. It is kept in your mod, so nothing changes in game.", x.from), None); } } }
        for n in &o.head.notes { let t = &n.text; let short = if t.starts_with("The exported skin texture") { format!("{cap} skin texture is missing") } else if t.starts_with("Two of your mods") { format!("Two mods don't match on {her} face") } else if t.starts_with("This face was made for") { "Made for another race".into() } else if t.starts_with("No exported face") { "Built from the plugin data".into() } else { t.trim_end_matches('.').to_string() }; line(ui, &short, if n.bad { WARN } else { ICE }, &short, t, None); }
        if o.head.notes.is_empty() && o.orig.morphable && o.orig.match_rms.is_some_and(|r| r > 0.08) { line(ui, "sculpted", ICE, "Hand-sculpted face", "Your changes go on top, so the sculpting is kept.", None); }
        let twins = choose::twins(c, o); if !twins.is_empty() { let n = twins.len(); if line(ui, "twins", ICE, &if n == 1 { format!("There is another {}", o.person.name) } else { format!("There are {n} more of {}", o.person.name) }, &format!("The game uses more than one version of {she}, at different times or places. This look is only on the one you are editing."), Some(("Same look", if n == 1 { "Gives the other one this look too" } else { "Gives the others this look too" }))) { p.same = twins; } }
        if let Some(q) = c.game.looks_from.get(&o.key).copied().or_else(|| faked("look").then(|| c.people[0].key)).and_then(|k| c.people.iter().find(|p| p.key == k)) { let n = if q.name == o.person.name { &q.edid } else { &q.name }; if line(ui, "look", MUTED, &format!("In game, looks like {n}"), &format!("With SkyPatcher, {her} look in game comes from {n}. Edit that person instead."), Some(("Open", &format!("Open {n}")))) { p.go = Some(q.key); } }
    }); p
}
