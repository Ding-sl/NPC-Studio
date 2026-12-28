//! Hair colors in words: which of a race's many colors get a common name, what the others are called, and in which order they are shown.
use crate::esp::Key;

#[derive(Clone, Debug, PartialEq)]
pub struct Shade { pub key: Key, /// as drawn on its square, 0 to 1
    pub seen: [f32; 3], pub name: String }
#[derive(Clone, Debug, Default)]
pub struct Plan { /// the common ones, each under its plain name
    pub front: Vec<Shade>, /// all others
    pub more: Vec<Shade> }
/// A color of the race's list: its record, its value and the name the record gives it.
pub type Entry = (Key, [f32; 3], String);

/// How a hair color looks on hair. The game doubles the color of the record, then the hair texture darkens it a little.
pub fn seen(c: [f32; 3]) -> [f32; 3] { c.map(|x| (x * 2.0).clamp(0.0, 1.0).powf(0.85)) }
/// OKLab: distances in it match how different two colors look.
pub fn lab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|x| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_993 * b).cbrt(); let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt(); let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}
/// Lightness, strength and hue in degrees.
fn lch(c: [f32; 3]) -> (f32, f32, f32) { let [l, a, b] = lab(c); (l, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0)) }

/// Name, the look it stands for (lightness, strength, hue) and how far a color may be from it and still carry the name.
const NAMES: [(&str, (f32, f32, f32), f32); 12] = [
    ("Black", (0.31, 0.004, 240.0), 0.09), ("Dark brown", (0.365, 0.027, 58.0), 0.07), ("Brown", (0.465, 0.034, 60.0), 0.07), ("Light brown", (0.575, 0.036, 65.0), 0.07),
    ("Auburn", (0.43, 0.054, 33.0), 0.08), ("Red", (0.42, 0.10, 25.0), 0.16), ("Ginger", (0.52, 0.08, 45.0), 0.09),
    ("Dark blond", (0.665, 0.053, 82.0), 0.08), ("Blond", (0.74, 0.056, 87.0), 0.08), ("Platinum", (0.82, 0.026, 86.0), 0.08), ("Gray", (0.65, 0.004, 260.0), 0.10), ("White", (0.96, 0.006, 260.0), 0.08)];
/// For feathers and the like, when a race has hardly any natural colors.
const BRIGHT: [(&str, (f32, f32, f32), f32); 4] = [("Orange", (0.75, 0.15, 60.0), 0.14), ("Yellow", (0.95, 0.19, 107.0), 0.14), ("Green", (0.65, 0.115, 135.0), 0.15), ("Blue", (0.55, 0.12, 257.0), 0.14)];
/// Up to this many colors need no More.
const FEW: usize = 12;
/// A record that already has the name wins over one that looks the same.
const OWN: f32 = 0.012;
/// Hair colors are all muted: a little more or less color counts double, or a pale blond would pass for gray.
const HUE: f32 = 2.0;

/// Sort a race's colors into common ones and the rest. `extra` are colors only this person has; they never take a common name.
pub fn plan(list: &[Entry], extra: &[Entry]) -> Plan {
    let mut all: Vec<&Entry> = vec![]; for e in list { if !all.iter().any(|x| x.0 == e.0) { all.push(e); } }
    let names: Vec<Option<String>> = all.iter().map(|e| own(&e.2)).collect(); let common = |n: &str| NAMES.iter().chain(&BRIGHT).any(|x| x.0.eq_ignore_ascii_case(n));
    let mut front: Vec<(&str, usize)> = vec![];
    // first by look alone, though never against the record's own name; then a name still free may go to a record that carries it and looks a bit different
    for (set, own_only) in [(&NAMES[..], false), (&NAMES[..], true), (&BRIGHT[..], false)] {
        if set.len() == BRIGHT.len() && front.len() >= 6 { break; } let mut near: Vec<(f32, usize, usize)> = vec![];
        for (n, (name, (l, c, h), max)) in set.iter().enumerate() { if front.iter().any(|f| f.0 == *name) { continue; } let (s, k) = h.to_radians().sin_cos(); let t = [*l, c * k, c * s];
            for (i, e) in all.iter().enumerate() { if front.iter().any(|f| f.1 == i) { continue; } let mine = names[i].as_ref().is_some_and(|o| o.eq_ignore_ascii_case(name)); if !mine && (own_only || names[i].as_ref().is_some_and(|o| common(o) || against(name, o))) { continue; }
                let v = lab(seen(e.1)); let d = (0..3).map(|j| ((v[j] - t[j]) * if j == 0 { 1.0 } else { HUE }).powi(2)).sum::<f32>().sqrt(); if d <= max * if own_only { 1.7 } else { 1.0 } { near.push((if mine { d - OWN } else { d }, n, i)); } } }
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(all[a.2].0.cmp(&all[b.2].0)));
        for (_, n, i) in near { if !front.iter().any(|f| f.0 == set[n].0 || f.1 == i) { front.push((set[n].0, i)); } }
    }
    front.sort_by_key(|f| NAMES.iter().chain(&BRIGHT).position(|n| n.0 == f.0));
    let mut front: Vec<Shade> = front.into_iter().map(|(n, i)| Shade { key: all[i].0, seen: seen(all[i].1), name: n.into() }).collect();
    let mut rest: Vec<&Entry> = all.iter().filter(|e| !front.iter().any(|f| f.key == e.0)).copied().collect(); for e in extra { if !all.iter().chain(&rest).any(|x| x.0 == e.0) { rest.push(e); } }
    rest.sort_by(|a, b| place(a.1).partial_cmp(&place(b.1)).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    let mut used: Vec<(String, f32)> = front.iter().map(|f| (f.name.to_lowercase(), lch(f.seen).0)).collect();
    let mut more: Vec<Shade> = rest.into_iter().map(|e| { let base = own(&e.2).unwrap_or_else(|| describe(e.1)); let l = lch(seen(e.1)).0; let mut name = base.clone(); let mut n = 1;
        if let Some(u) = used.iter().find(|u| u.0 == base.to_lowercase()) { name = format!("{base}, {}", if l < u.1 { "darker" } else { "lighter" }); } let again = name.clone(); while used.iter().any(|u| u.0 == name.to_lowercase()) { n += 1; name = format!("{again} {n}"); } used.push((name.to_lowercase(), l)); Shade { key: e.0, seen: seen(e.1), name } }).collect();
    if all.len() <= FEW { front.append(&mut more); } Plan { front, more }
}
/// "Light blond" must not be shown as Dark blond, whatever it looks like.
fn against(name: &str, own: &str) -> bool { let o = own.to_lowercase(); let pale = ["light ", "pale ", "bright "].iter().any(|w| o.starts_with(w)); name.starts_with("Dark ") && pale || name.starts_with("Light ") && o.starts_with("dark ") && !o.contains("blond") }
/// Grays, browns, blonds and natural reds; everything else is a bright color.
fn natural(c: f32, h: f32) -> bool { c < 0.036 || (15.0..122.0).contains(&h) && c < 0.058 || (50.0..100.0).contains(&h) && c < 0.10 }
/// Order behind More: browns and blonds from dark to light, black to white, then bright colors around the color wheel, each family from dark to light.
fn place(c: [f32; 3]) -> (u8, u8, f32) { let (l, s, h) = lch(seen(c)); if natural(s, h) { (0, (s < 0.014 || (122.0..330.0).contains(&h)) as u8, l) } else { (1, family(h).0, l) } }
fn family(h: f32) -> (u8, &'static str) { match h { h if h < 12.0 => (7, "pink"), h if h < 40.0 => (0, "red"), h if h < 78.0 => (1, "orange"), h if h < 114.0 => (2, "yellow"), h if h < 165.0 => (3, "green"), h if h < 212.0 => (4, "teal"), h if h < 272.0 => (5, "blue"), h if h < 322.0 => (6, "purple"), _ => (7, "pink") } }
/// The record's own name in plain spelling, unless it is empty or only an internal id.
pub fn own(n: &str) -> Option<String> {
    let n = n.trim(); let c: Vec<char> = n.chars().collect(); if c.len() < 3 || c.iter().any(|x| x.is_ascii_digit() || matches!(x, '_' | '$' | '[')) || c.windows(2).any(|w| w[0].is_lowercase() && w[1].is_uppercase()) { return None; }
    let s = n.split_whitespace().map(|w| if w.len() > 1 && w.chars().all(|x| x.is_uppercase()) { w.to_string() } else { match w.to_lowercase().as_str() { "grey" => "gray".into(), "blonde" => "blond".into(), "fuschia" => "fuchsia".into(), w => w.to_string() } }).collect::<Vec<_>>().join(" ");
    let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// A name made from the look alone, such as "Dark green".
pub fn describe(c: [f32; 3]) -> String {
    let (l, s, h) = lch(seen(c)); let pick = |v: &[(f32, &str)]| v.iter().find(|x| l < x.0).unwrap_or(&v[v.len() - 1]).1.to_string();
    if s < 0.016 || natural(s, h) && !(12.0..122.0).contains(&h) { return pick(&[(0.42, "Black"), (0.56, "Dark gray"), (0.75, "Gray"), (0.92, "Light gray"), (2.0, "White")]); }
    if natural(s, h) { return if h < 42.0 { pick(&[(0.30, "Black"), (0.45, "Dark reddish brown"), (0.62, "Reddish brown"), (2.0, "Pale reddish blond")]) } else { pick(&[(0.30, "Black"), (0.42, "Dark brown"), (0.53, "Brown"), (0.60, "Light brown"), (0.68, "Dark blond"), (0.82, "Blond"), (2.0, "Pale blond")]) }; }
    let f = family(h).1; if f == "orange" && l < 0.62 { return pick(&[(0.45, "Dark brown"), (2.0, "Brown")]); }
    let s = match l { l if l < 0.45 => format!("dark {f}"), l if l > 0.70 && f != "yellow" => format!("light {f}"), _ => f.into() }; s[..1].to_uppercase() + &s[1..]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(id: u32, c: [u8; 3], n: &str) -> Entry { (Key { plugin: 0, id }, c.map(|v| v as f32 / 255.0), n.into()) }
    /// The colors Skyrim itself gives its people
    fn skyrim() -> Vec<Entry> { [([56, 59, 44], "Dark Blond"), ([67, 61, 46], "Light Blond"), ([57, 55, 40], "Honey Blond"), ([81, 77, 57], "Bright Blond"), ([66, 53, 45], "Chestnut"), ([48, 35, 33], "Auburn"), ([47, 41, 36], "Medium Brown"), ([39, 38, 35], "Dark Brown"), ([26, 28, 28], "Black"), ([20, 20, 24], "Blue Black"), ([43, 49, 51], "Steel Grey"), ([70, 75, 85], "Grey"), ([90, 95, 105], "Bright Grey"), ([92, 88, 80], "Platinum Blond"), ([16, 18, 18], "Black")].iter().enumerate().map(|(i, (c, n))| e(i as u32 + 1, *c, n)).collect() }
    #[test] fn common_names_sit_on_the_right_colors() {
        let v = skyrim(); let p = plan(&v, &[]); let at = |n: &str| p.front.iter().find(|s| s.name == n).map(|s| s.key.id);
        assert_eq!(at("Black"), Some(15)); assert_eq!(at("Dark brown"), Some(8)); assert_eq!(at("Brown"), Some(7)); assert_eq!(at("Light brown"), Some(5)); assert_eq!(at("Dark blond"), Some(1)); assert_eq!(at("Auburn"), Some(6)); assert_eq!(at("Blond"), Some(4)); assert_eq!(at("Platinum"), Some(14)); assert_eq!(at("Gray"), Some(12));
        for n in ["Red", "Ginger", "White"] { assert_eq!(at(n), None, "nothing here is {n}"); }
    }
    #[test] fn every_color_is_there_exactly_once_and_names_differ() {
        let mut v = skyrim(); v.push(v[3].clone()); let p = plan(&v, &[e(99, [10, 30, 7], ""), v[2].clone()]); let mut k: Vec<u32> = p.front.iter().chain(&p.more).map(|s| s.key.id).collect(); k.sort(); assert_eq!(k, (1..=15).chain([99]).collect::<Vec<_>>());
        let mut n: Vec<String> = p.front.iter().chain(&p.more).map(|s| s.name.to_lowercase()).collect(); let all = n.len(); n.sort(); n.dedup(); assert_eq!(n.len(), all); assert_eq!(p.more.last().unwrap().name, "Dark green");
    }
    #[test] fn few_or_strange_colors() {
        let p = plan(&[], &[]); assert!(p.front.is_empty() && p.more.is_empty());
        let p = plan(&[e(1, [34, 89, 86], ""), e(2, [49, 40, 105], "HairColor99"), e(3, [16, 16, 16], "")], &[]); assert_eq!(p.front.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Black", "Light teal", "Purple"]); assert!(p.more.is_empty());
        // a color only this person has never takes a common name away
        let p = plan(&[e(1, [16, 18, 18], "")], &[e(2, [16, 17, 17], "Raven")]); assert_eq!((p.front[0].key.id, p.front[1].name.as_str()), (1, "Raven"));
    }
    #[test] fn natural_first_then_the_color_wheel() {
        let p = plan(&[e(1, [102, 39, 85], ""), e(2, [36, 61, 23], ""), e(3, [21, 36, 14], ""), e(4, [27, 43, 71], ""), e(5, [90, 95, 105], ""), e(6, [43, 49, 51], "")], &[]); assert_eq!(p.front.iter().map(|s| s.key.id).collect::<Vec<_>>(), [2, 4, 6, 5, 3, 1]);
    }
    #[test] fn own_names() { assert_eq!(own("Pale Ash Blonde").as_deref(), Some("Pale ash blond")); assert_eq!(own("dark yellow").as_deref(), Some("Dark yellow")); assert_eq!(own("Steel Grey").as_deref(), Some("Steel gray")); for n in ["", " ", "FeatherColorOrange", "HairColor05", "x_y"] { assert_eq!(own(n), None); } }
}
