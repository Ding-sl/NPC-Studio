//! The filter above the people: a short list of big entries, and behind each of them the list of its mods, places or hairstyles.
use super::*;
use npcstudio::hairs::{Hairs, Seen};

/// The lists behind the big entries.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Page { Mods, Places, Hair }
impl Page {
    fn title(self) -> &'static str { match self { Page::Mods => "Mods", Page::Places => "Locations", Page::Hair => "Hairstyles" } }
    fn hint(self) -> &'static str { match self { Page::Mods => "Search mods", Page::Places => "Search locations", Page::Hair => "Search hairstyles" } }
    /// The list an entry is in. None: it is a big entry itself.
    fn of(h: &Home) -> Option<Page> { match h { Home::Adds(a) if a == SKYRIM => None, Home::Choice => None, Home::Adds(_) | Home::Faces(_) => Some(Page::Mods), Home::Place(_) => Some(Page::Places), Home::Hair(_) => Some(Page::Hair) } }
}
/// A hairstyle in words, and its place in the list.
struct Style { from: String, name: String, rank: usize }
#[derive(Default)]
pub(super) struct Menu { /// None until everyone's hair was looked up, right after the start
    hairs: Option<Box<Hairs>>, styles: HashMap<Key, Style>, holds: HashSet<String>, page: Option<Page>, search: String, /// go to the entry that is on, for so many frames: a list knows how long it is only after it was drawn once
    scroll: u8, open: bool, /// give the keyboard to the first entry, or to the list that was just left
    focus: Option<Option<Page>>, late: Vec<(Key, Seen)> }
enum Row { Head(String), Pick(Option<Home>, String, Option<usize>), Open(Page) }
const ROW: f32 = 30.0;
const GAP: f32 = 8.0;
const HEAD: f32 = 20.0;
/// Lists longer than this can be searched.
const SHORT: usize = 12;
const FRAMES: u8 = 4;
/// What the filter says when it is off.
const OFF: &str = "No filter";
/// Skyrim, its add-ons and Creation Club
const GAME: &str = "Base game";

impl Row { fn high(&self) -> f32 { if let Row::Head(_) = self { HEAD } else { ROW } } }
/// Leave off a word that starts every name of a mod: it says nothing. `group`: the mod of each name.
pub(super) fn shorten(names: &mut [String], group: &[String]) {
    let mut m: HashMap<&str, Vec<usize>> = HashMap::new(); for (i, g) in group.iter().enumerate() { m.entry(g).or_default().push(i); }
    for of in m.into_values().filter(|v| v.len() > 5) { let first = |i: usize| names[i].split_once(' ').map(|x| x.0); let w = first(of[0]); if w.is_some() && of.iter().all(|i| first(*i) == w) { for i in of { names[i] = names[i].split_once(' ').unwrap().1.to_string(); } } }
}
/// One hairstyle on its way to a name of its own.
struct Named { key: Key, from: String, name: String, edid: String, /// 2 men, 4 women
    sex: u8 }
/// Like `pretty`, without what only sorts a list or names a Creation Club pack: 0Selena_Elf -> Selena Elf, ccBGSSSE025_StaadaHair01 -> Staada 01
fn in_words(edid: &str) -> String { let edid = match edid.trim_start_matches('0').trim_start_matches(['_', ' ']) { s if s.starts_with(|c: char| c.is_alphabetic()) => s, _ => edid }; pretty(edid.split_once('_').filter(|x| x.0.get(..2).is_some_and(|c| c.eq_ignore_ascii_case("cc")) && x.0.ends_with(|c: char| c.is_ascii_digit()) && !x.1.is_empty()).map_or(edid, |x| x.1)) }
/// Names as in the hair menu, only that men's and women's hair stands in one list here, so a name can be there more often.
fn name_all(mut v: Vec<Named>) -> Vec<Named> {
    for sex in [2, 4] { let mut n: HashMap<String, usize> = HashMap::new(); for x in v.iter().filter(|x| x.sex & sex != 0) { *n.entry(x.name.clone()).or_default() += 1; } for x in v.iter_mut().filter(|x| x.sex & sex != 0) { if n.get(&x.name).is_some_and(|n| *n > 1) { x.name = in_words(&x.edid); } } }
    let from: Vec<String> = v.iter().map(|x| x.from.clone()).collect(); let mut names: Vec<String> = v.iter().map(|x| x.name.clone()).collect(); shorten(&mut names, &from); for (x, n) in v.iter_mut().zip(names) { x.name = n; }
    // lizards and cats have hair of their own that is only numbered
    for x in &mut v { if let Some(n) = x.name.strip_prefix("Style ") { let e = x.edid.to_lowercase(); if let Some(r) = ["Argonian", "Khajiit"].into_iter().find(|r| e.contains(&r.to_lowercase())) { x.name = format!("{r} {n}"); } } }
    for x in &mut v { if x.name.trim().is_empty() { x.name = "Without a name".into(); } }
    let who = |x: &Named| match x.sex & 6 { 2 => "men", 4 => "women", _ => "" }; let mut alike: HashMap<(String, String), Vec<usize>> = HashMap::new(); for (i, x) in v.iter().enumerate() { alike.entry((x.from.clone(), x.name.clone())).or_default().push(i); }
    for mut l in alike.into_values().filter(|l| l.len() > 1) { l.sort_by_key(|i| (v[*i].edid.to_lowercase(), v[*i].key)); let mut of: HashMap<&str, Vec<usize>> = HashMap::new(); for i in l { of.entry(who(&v[i])).or_default().push(i); }
        let one = of.len() == 1; for (w, l) in of { let w = if one { "" } else { w }; for (n, i) in l.iter().enumerate() { let t = match (w, l.len()) { ("", 1) => continue, (w, 1) => w.into(), ("", _) => format!("{}", n + 1), _ => format!("{w} {}", n + 1) }; v[*i].name += &format!(" ({t})"); } } }
    v.sort_by_cached_key(|x| (x.from != GAME, x.from.to_lowercase(), natural(&x.name), x.key)); v
}
fn styles(c: &Core, worn: impl Iterator<Item = Key>) -> HashMap<Key, Style> {
    let g = &c.game; let mut v: Vec<HeadPart> = c.parts.iter().filter(|h| h.kind == 3).cloned().collect(); let have: HashSet<Key> = v.iter().map(|h| h.key).collect(); let more: HashSet<Key> = worn.filter(|k| !have.contains(k)).collect(); v.extend(more.into_iter().filter_map(|k| head_part(&g.db, k)));
    name_all(v.into_iter().map(|h| { let p = &g.db.plugins[h.key.plugin as usize].name; Named { key: h.key, from: if g.official(p) { GAME.into() } else { origin(g, p) }, name: in_words(if h.name.len() < 3 { &h.edid } else { &h.name }), sex: h.flags & 6, edid: h.edid } }).collect()).into_iter().enumerate().map(|(rank, x)| (x.key, Style { from: x.from, name: x.name, rank })).collect()
}
/// Which rows are left when something is searched. The start of a word in a mod's name finds all of its hair.
fn matching(rows: Vec<Row>, search: &str) -> Vec<Row> {
    let q = search.to_lowercase(); let w: Vec<&str> = q.split_whitespace().collect(); if w.is_empty() { return rows; } let mut out: Vec<Row> = vec![]; let mut head = None;
    for r in rows { match r { Row::Head(t) => head = Some((t, false)), Row::Pick(Some(h), n, k) => { let from = match (&h, &head) { (Home::Hair(_), Some(t)) => t.0.as_str(), _ => "" }.to_lowercase(); let t = n.to_lowercase(); if !w.iter().all(|w| t.contains(w) || from.split_whitespace().any(|f| f.starts_with(w))) { continue; } if let Some((t, false)) = &head { out.push(Row::Head(t.clone())); } if let Some(h) = &mut head { h.1 = true; } out.push(Row::Pick(Some(h), n, k)); } r => out.push(r) } }
    out
}
/// Where every row starts, and where the last one ends.
fn tops(rows: &[Row]) -> (Vec<f32>, f32) { let mut y = 0.0; let v = rows.iter().map(|r| { let at = y; y += r.high() + GAP; at }).collect(); (v, (y - GAP).max(0.0)) }

/// The hair of everyone, looked up in the background when the program has started.
pub(super) fn look_up() -> Job {
    Job::Task("everyone's hair", Box::new(|c, _| { let t = std::time::Instant::now(); let keys: Vec<Key> = c.people.iter().map(|p| p.key).collect(); let h = Hairs::new(&c.game, &c.store, &keys); let s = styles(c, h.worn()); let holds = c.places.values().flatten().filter(|p| p.1).map(|p| p.0.clone()).collect(); log(&format!("hair of {} people and names of {} hairstyles in {:?}", keys.len(), s.len(), t.elapsed()));
        Box::new(move |a: &mut App, _: &glow::Context, _: &mut eframe::Frame| { let m = &mut a.menu; let mut h = Box::new(h); h.learn(std::mem::take(&mut m.late)); m.hairs = Some(h); m.styles = s; m.holds = holds; a.dirty = true; }) as Apply }))
}
/// Faces that wear something else than their records say.
pub fn hair_seen(v: Vec<(Key, Seen)>) -> Apply { Box::new(move |a, _, _| match &mut a.menu.hairs { Some(h) => { h.learn(v); a.dirty = true; } None => a.menu.late = v }) }

impl Menu {
    /// The hair of everyone in the order of the people, as they look now. Empty while it is not known yet.
    pub(super) fn wear(&mut self, c: &Core, pending: &HashMap<Key, Npc>, saved: &HashMap<Key, Npc>) -> Vec<Option<Key>> {
        let Some(h) = &mut self.hairs else { return vec![] }; let v: Vec<Option<Key>> = c.people.iter().map(|p| h.now(&c.game, &c.store, p.key, pending.get(&p.key).or_else(|| saved.get(&p.key)))).collect();
        // a chosen face can bring hair that no menu offers
        let new: HashSet<Key> = v.iter().flatten().filter(|k| !self.styles.contains_key(k)).copied().collect(); if !new.is_empty() { self.styles = styles(c, self.styles.keys().copied().chain(new)); } v
    }
    /// The entries in the order of their lists.
    pub(super) fn sort(&self, v: &mut [(Home, usize)]) {
        v.sort_by_cached_key(|(h, n)| match h { Home::Adds(a) if a == SKYRIM => (0, 0, String::new()), Home::Choice => (0, 1, String::new()), Home::Place(p) => if self.holds.contains(p) { (1, 0, p.trim_start_matches("The ").to_lowercase()) } else { (1, usize::MAX - n, p.to_lowercase()) }, Home::Adds(a) => (2, 0, a.to_lowercase()), Home::Faces(a) => (3, 0, a.to_lowercase()), Home::Hair(None) => (4, 0, String::new()), Home::Hair(Some(k)) => (4, 1 + self.styles.get(k).map_or(usize::MAX - 1, |s| s.rank), String::new()) });
    }
    /// An entry in words. `alone`: without the headings of its list.
    pub(super) fn name(&self, h: &Home, alone: bool) -> String {
        match h { Home::Adds(h) if h == SKYRIM => GAME.into(), Home::Adds(h) => plain(h), Home::Faces(h) if alone => format!("New faces from {}", plain(h)), Home::Faces(h) => plain(h), Home::Place(p) => p.clone(), Home::Choice => "People with a choice of faces".into(), Home::Hair(None) => "No hair".into(),
            Home::Hair(Some(k)) => { let n = self.styles.get(k).map_or("Without a name", |s| s.name.as_str()); if alone { format!("Hair: {n}") } else { n.into() } } }
    }
    fn rows(&self, homes: &[(Home, usize)]) -> Vec<Row> {
        let mut v = vec![]; let Some(page) = self.page else {
            v.push(Row::Pick(None, OFF.into(), None)); let big = |v: &mut Vec<Row>, game: bool| for (h, n) in homes.iter().filter(|(h, _)| Page::of(h).is_none() && (*h != Home::Choice) == game) { v.push(Row::Pick(Some(h.clone()), self.name(h, false), Some(*n))); }; big(&mut v, true);
            for p in [Page::Mods, Page::Places, Page::Hair] { if homes.iter().any(|(h, _)| Page::of(h) == Some(p)) { v.push(Row::Open(p)); } } big(&mut v, false); return v; };
        let mut head = String::new(); for (h, n) in homes.iter().filter(|(h, _)| Page::of(h) == Some(page)) {
            let t = match h { Home::Place(p) => if self.holds.contains(p) { "Holds" } else { "Towns" }, Home::Adds(_) => "Mods that add people", Home::Faces(_) => "Mods that change faces", Home::Hair(Some(k)) => self.styles.get(k).map_or("", |s| s.from.as_str()), _ => "" };
            if t != head { head = t.into(); v.push(Row::Head(head.clone())); } v.push(Row::Pick(Some(h.clone()), self.name(h, false), Some(*n))); } v
    }
    fn go(&mut self, to: Option<Page>, keys: bool) { self.focus = keys.then_some(self.page); self.page = to; self.search.clear(); self.scroll = FRAMES; }
}
/// The lines of a small arrow, as on the buttons that go to the next person.
fn point(ui: &Ui, c: Pos2, right: bool, col: Color32) { let s = if right { 1.0 } else { -1.0 }; ui.painter().line(vec![c + vec2(-2.2 * s, -4.5), c + vec2(2.2 * s, 0.0), c + vec2(-2.2 * s, 4.5)], Stroke::new(1.6, col)); }
/// A row that looks like the entries of the other dropdowns. Gives back the color of its text.
fn row(ui: &Ui, rect: Rect, id: Id, on: bool, say: &str) -> (Response, Color32) {
    let r = ui.interact(rect, id, Sense::click()); let v = ui.style().interact_selectable(&r, on); if on || r.hovered() || r.has_focus() { ui.painter().rect_filled(rect, v.corner_radius, v.weak_bg_fill); } r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, say)); (r, v.text_color())
}
/// An entry that is there once, whatever else is in the list.
fn id_of(h: &Option<Home>) -> u64 { use std::hash::{DefaultHasher, Hash, Hasher}; let mut s = DefaultHasher::new(); h.hash(&mut s); s.finish() }
/// Text that ends before `w`. True when something was cut off.
fn text(ui: &Ui, left: Pos2, t: &str, font: FontId, col: Color32, w: f32) -> bool { let mut j = text::LayoutJob::simple_singleline(t.into(), font, col); j.wrap = text::TextWrapping::truncate_at_width(w); let g = ui.painter().layout_job(j); let cut = g.elided; ui.painter().galley(left - vec2(0.0, g.size().y / 2.0), g, col); cut }

impl App {
    /// Turn the filter off.
    pub(super) fn unfilter(&mut self) { self.home = None; self.dirty = true; }
    pub(super) fn filter(&mut self, ui: &mut Ui) {
        let popup = Id::unique("filter"); let was = Popup::is_id_open(ui.ctx(), popup); let mut close = false; let mut next: Option<Option<Page>> = None; let mut keys = false; let mut pick: Option<Option<Home>> = None;
        if was { let typing = self.menu.page.is_some() && !self.menu.search.is_empty(); let (esc, left) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key_::Escape), !typing && self.menu.page.is_some() && i.key_pressed(Key_::ArrowLeft))); if esc && self.menu.page.is_none() { close = true; } else if esc || left { next = Some(None); keys = true; } }
        let title = self.home.as_ref().map_or(OFF.into(), |h| self.menu.name(h, true)); let bottom = ui.ctx().content_rect().bottom(); let (m, cur, homes) = (&mut self.menu, &self.home, &self.homes);
        // the button looks like the other dropdowns; their own popup keeps the height of what was in it first
        let down = Atom::paint(Vec2::splat(ui.spacing().icon_width), |ui, a| { let r = Rect::from_center_size(a.rect.center(), a.rect.size() * vec2(0.7, 0.45)); ui.painter().add(Shape::rotated_triangle(r, 0.0, ui.visuals().text_color())); }).atom_grow(true).atom_align(Align2::RIGHT_CENTER);
        let b = ui.push_id("home", |ui| ui.add(Button::new((title.as_str(), down)).truncate().min_size(vec2(ui.available_width(), 0.0)))).inner; b.widget_info(|| { let mut i = WidgetInfo::new(Role::ComboBox); i.current_text_value = Some(title.clone()); i });
        let out = Popup::menu(&b).id(popup).align_alternatives(&[]).width(b.rect.width()).style(style::StyleModifier::default()).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(ui.available_width()); ui.spacing_mut().scroll.kinetic.rubber_band = false; /* a list that got longer would spring back from where it is sent */
            if !std::mem::replace(&mut m.open, true) { m.page = cur.as_ref().and_then(Page::of); m.search.clear(); m.scroll = FRAMES; m.focus = None; }
            let w = ui.available_width(); ui.set_max_height((bottom - ui.cursor().top() - 14.0).max(ROW * 4.0)); let mut rows = m.rows(homes); let count = |v: &[Row]| v.iter().filter(|r| !matches!(r, Row::Head(_))).count(); let mut only = None;
            if let Some(p) = m.page {
                let (rect, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover()); let (r, col) = row(ui, rect, popup.with("back"), false, "Back"); point(ui, pos2(rect.left() + 16.0, rect.center().y), false, col); text(ui, pos2(rect.left() + 30.0, rect.center().y), p.title(), bold(14.0), col, w - 160.0); let r = if cur.is_some() { let (_, hit) = grouping::word(ui, popup.with("off"), rect.right_center() - vec2(12.0, 0.0), "Remove the filter", 12.0, ""); if hit { pick = Some(None); } r } else { r }; if r.clicked() { next = Some(None); keys = !ui.input(|i| i.pointer.any_click()); }
                if count(&rows) > SHORT { let r = ui.add(TextEdit::singleline(&mut m.search).id(popup.with("search")).hint_text(p.hint()).desired_width(f32::INFINITY).margin(vec2(10.0, 7.0)).event_filter(EventFilter { horizontal_arrows: true, vertical_arrows: false, ..Default::default() }));
                    if m.scroll == FRAMES && !ui.is_sizing_pass() || r.lost_focus() && ui.input(|i| i.key_pressed(Key_::Enter)) { r.request_focus(); m.focus = None; } if r.changed() { m.scroll = FRAMES; }
                    rows = matching(rows, &m.search); if count(&rows) == 1 && !m.search.trim().is_empty() && ui.input(|i| i.key_pressed(Key_::Enter)) && (r.has_focus() || r.lost_focus()) { only = rows.iter().find_map(|r| if let Row::Pick(h, ..) = r { Some(h.clone()) } else { None }); } }
            }
            if let Some(h) = only { pick = Some(h); return; }
            if rows.is_empty() { ui.horizontal(|ui| { ui.add_space(12.0); ui.label(RichText::new("Nothing matches that search.").color(MUTED)); }); return; }
            let (top, high) = tops(&rows); let room = ui.available_height().clamp(ROW * 2.0, 460.0); let on = |r: &Row| match r { Row::Pick(h, ..) => h == cur, Row::Open(p) => cur.as_ref().and_then(Page::of) == Some(*p), Row::Head(_) => false };
            let mut area = ScrollArea::vertical().id_salt(("homes", m.page.map(Page::title))).max_height(room).auto_shrink([false, true]); if m.scroll > 0 { area = area.vertical_scroll_offset(rows.iter().position(on).filter(|_| m.search.is_empty()).map_or(0.0, |i| (top[i] - (room - ROW) / 2.0).max(0.0))); if !ui.is_sizing_pass() { m.scroll -= 1; ui.ctx().request_repaint(); } }
            let focus = if ui.is_sizing_pass() { None } else { m.focus.take() }.map(|f| rows.iter().position(|r| matches!((r, f), (Row::Open(p), Some(q)) if *p == q)).or_else(|| rows.iter().position(on)).unwrap_or(usize::from(matches!(rows[0], Row::Head(_)))));
            area.show_viewport(ui, |ui, seen| { let (all, _) = ui.allocate_exact_size(vec2(w, high), Sense::hover());
                for (i, r) in rows.iter().enumerate() { let far = ROW * 3.0; if (top[i] > seen.bottom() + far || top[i] + ROW < seen.top() - far) && focus != Some(i) { continue; } // a little more than is seen, for the arrow keys
                    let rect = Rect::from_min_size(all.min + vec2(0.0, top[i]), vec2(w, r.high())); let y = rect.center().y; let left = pos2(rect.left() + 12.0, y);
                    let q = match r { Row::Head(t) => { text(ui, left + vec2(0.0, 2.0), t, FontId::proportional(12.0), MUTED, w - 24.0); continue; }
                        Row::Pick(h, t, n) => { let (mut q, col) = row(ui, rect, popup.with(("row", id_of(h))), on(r), t); let quiet = if on(r) || q.hovered() { col } else { MUTED }; let of = ui.painter().text(pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, n.map(|n| n.to_string()).unwrap_or_default(), FontId::proportional(14.0), quiet); let cut = text(ui, left, t, FontId::proportional(14.0), if *n == Some(0) { quiet } else { col }, of.left() - 10.0 - left.x); if cut { q = q.on_hover_text(t); } if q.clicked() { pick = Some(h.clone()); } q }
                        Row::Open(p) => { let (q, col) = row(ui, rect, popup.with(("open", p.title())), on(r), p.title()); text(ui, left, p.title(), FontId::proportional(14.0), col, w - 50.0); point(ui, pos2(rect.right() - 14.0, y), true, col);
                            let right = q.has_focus() && ui.input(|i| i.key_pressed(Key_::ArrowRight)); if q.clicked() || right { next = Some(Some(*p)); keys = right || !ui.input(|i| i.pointer.any_click()); } q } };
                    if focus == Some(i) { q.request_focus(); } if q.gained_focus() { ui.scroll_to_rect_animation(rect, None, style::ScrollAnimation::none()); } }
            });
        }); if out.is_none() { self.menu.open = false; }
        if let Some(p) = next { self.menu.go(p, keys); ui.ctx().request_repaint(); } if let Some(h) = pick { if h != self.home { self.home = h; self.dirty = true; } close = true; } if close { Popup::close_id(ui.ctx(), popup); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn named(v: &[(&str, &str, &str, u8)]) -> Vec<(String, String)> { name_all(v.iter().enumerate().map(|(i, x)| Named { key: Key { plugin: 0, id: i as u32 + 1 }, from: x.0.into(), name: x.1.into(), edid: x.2.into(), sex: x.3 }).collect()).into_iter().map(|x| (x.from, x.name)).collect() }
    fn only(v: Vec<(String, String)>) -> Vec<String> { v.into_iter().map(|x| x.1).collect() }
    #[test] fn men_and_women() { assert_eq!(only(named(&[(GAME, "Nord 01", "HairMaleNord01", 2), (GAME, "Nord 01", "HairFemaleNord01", 4), (GAME, "Nord 02", "HairFemaleNord02", 4)])), ["Nord 01 (men)", "Nord 01 (women)", "Nord 02"]); }
    #[test] fn numbers_only() { assert_eq!(only(named(&[(GAME, "Style 07", "HairArgonianMale07", 2), (GAME, "Style 07", "HairKhajiitMale07", 2), (GAME, "Style 07", "HairKhajiitFemale07", 4)])), ["Argonian 07", "Khajiit 07 (men)", "Khajiit 07 (women)"]); }
    #[test] fn same_name_twice() { assert_eq!(only(named(&[("A", "Braid", "AFemaleLongBraid", 4), ("A", "Braid", "AFemaleShortBraid", 4)])), ["ALong Braid", "AShort Braid"]); assert_eq!(only(named(&[("A", "Braid", "xBraid", 4), ("A", "Braid", "x_Braid", 4)])), ["X Braid (1)", "X Braid (2)"]); }
    #[test] fn file_names_never_show() { assert_eq!(only(named(&[(GAME, "Dremora 01", "HairMaleDremora01", 2), (GAME, "Dremora 01", "MaleDremoraHair01", 2), (GAME, "Dremora 01", "HairFemaleDremora01", 4), (GAME, "Nord 13", "ccBGSSSE025_StaadaHair01", 4), (GAME, "Nord 13", "HairFemaleNord13", 4), ("KS", "Selena", "0Selena", 4), ("KS", "Selena", "0Selena_Elf", 4)])), ["Dremora 01 (men 1)", "Dremora 01 (men 2)", "Dremora 01 (women)", "Nord 13", "Staada 01", "Selena", "Selena Elf"]); }
    #[test] fn sorting_zeros() { for (a, b) in [("000Kassandra", "Kassandra"), ("00_Marston", "Marston"), ("HairArgonian00", "Style 00"), ("0Fairytale2", "Fairytale 2"), ("007", "Style 007")] { assert_eq!(in_words(a), b); } }
    #[test] fn order_and_words_left_off() {
        let v: Vec<(&str, &str, &str, u8)> = ["KS Ten 10", "KS Ten 9", "KS Air", "KS Bee", "KS Cat", "KS Dog"].iter().map(|n| ("KS", *n, "", 4)).chain([("Base game", "Nord", "", 4), ("Apachii", "Zz", "", 4)]).collect(); let v = named(&v);
        assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Base game", "Apachii", "KS", "KS", "KS", "KS", "KS", "KS"]); assert_eq!(only(v)[2..], ["Air", "Bee", "Cat", "Dog", "Ten 9", "Ten 10"]);
    }
    #[test] fn nobody_vanishes() { assert_eq!(only(named(&[("A", "", "", 0), ("A", "", "", 0)])), ["Without a name (1)", "Without a name (2)"]); }
    fn rows() -> Vec<Row> { let p = |id: u32, n: &str| Row::Pick(Some(Home::Hair(Some(Key { plugin: 0, id }))), n.into(), Some(1)); vec![Row::Pick(Some(Home::Hair(None)), "No hair".into(), Some(3)), Row::Head("Base game".into()), p(1, "Nord 01"), p(2, "Elf 01"), Row::Head("KS Hairdos".into()), p(3, "Air"), p(4, "Nordic")] }
    fn words(v: Vec<Row>) -> Vec<String> { v.into_iter().map(|r| match r { Row::Head(t) => format!("# {t}"), Row::Pick(_, t, _) => t, Row::Open(p) => p.title().into() }).collect() }
    #[test] fn searching() {
        let f = |q: &str| words(matching(rows(), q)); assert_eq!(f(" ").len(), 7); assert_eq!(f("nord"), ["# Base game", "Nord 01", "# KS Hairdos", "Nordic"]); assert_eq!(f("KS air"), ["# KS Hairdos", "Air"]); assert_eq!(f("hairdos"), ["# KS Hairdos", "Air", "Nordic"]); assert_eq!(f("no hair")[0], "No hair"); assert!(f("zzz").is_empty());
    }
    #[test] fn lists_and_big_entries() {
        let mut m = Menu { holds: HashSet::from(["The Rift".to_string()]), ..Default::default() }; let mut h: Vec<(Home, usize)> = vec![(Home::Hair(None), 2), (Home::Faces("B.esp".into()), 5), (Home::Adds("A.esp".into()), 1), (Home::Place("Riften".into()), 9), (Home::Place("The Rift".into()), 20), (Home::Choice, 3), (Home::Adds(SKYRIM.into()), 80)];
        m.sort(&mut h); assert_eq!(words(m.rows(&h)), ["No filter", "Base game", "Mods", "Locations", "Hairstyles", "People with a choice of faces"]);
        for (p, v) in [(Page::Mods, vec!["# Mods that add people", "A", "# Mods that change faces", "B"]), (Page::Places, vec!["# Holds", "The Rift", "# Towns", "Riften"]), (Page::Hair, vec!["No hair"])] { m.page = Some(p); assert_eq!(words(m.rows(&h)), v); }
    }
    #[test] fn heights() { let (t, h) = tops(&rows()); assert_eq!(t[..3], [0.0, 38.0, 66.0]); assert_eq!(h, 5.0 * 38.0 + 2.0 * 28.0 - 8.0); }
}
