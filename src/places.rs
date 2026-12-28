//! Where people live, going by the town and hold factions in their records.
use crate::{esp::*, save::Store, scene::base_loc};

/// TownDragonBridgeFaction -> Dragon Bridge
fn words(s: &str) -> String { let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && c.is_uppercase() && !o.ends_with(' ') { o.push(' '); } o.push(c); } o.replace(" Of ", " of ").replace("Snow Shod", "Snow-Shod").replace("Half Moon", "Half-Moon").replace("Left Hand", "Left-Hand") }
const HOLDS: [(&str, &str); 9] = [("Haafingar", "Haafingar"), ("Whiterun", "Whiterun Hold"), ("Rift", "The Rift"), ("Eastmarch", "Eastmarch"), ("Reach", "The Reach"), ("Pale", "The Pale"), ("Winterhold", "Winterhold (hold)"), ("Falkreath", "Falkreath Hold"), ("Hjaalmarch", "Hjaalmarch")];
/// (place, is a whole hold) from the name of a faction.
pub fn of_faction(e: &str) -> Option<(String, bool)> {
    let low = e.to_ascii_lowercase(); if let Some(h) = low.strip_prefix("crimefaction") { return HOLDS.iter().find(|x| x.0.eq_ignore_ascii_case(h)).map(|x| (x.1.to_string(), true)); }
    let t = e.get(4..e.len().checked_sub(7)?)?; (low.starts_with("town") && low.ends_with("faction") && !t.is_empty() && !low.contains("prisoner") && !low.contains("crime")).then(|| (words(t), false))
}
/// Towns and the hold a person belongs to. Travelers who are at home everywhere are in no town.
pub fn of_person(db: &Db, st: &Store, names: &std::collections::HashMap<Key, (String, bool)>, k: Key) -> Vec<(String, bool)> {
    let Some(l) = base_loc(db, st, k) else { return vec![] }; let d = db.data(l); let mut v: Vec<(String, bool)> = subs(&d).iter().filter(|s| (&s.0 == b"SNAM" || &s.0 == b"CRIF") && s.1.len() >= 4).filter_map(|s| names.get(&db.resolve(l.plugin, u32le(s.1))).cloned()).collect(); v.sort(); v.dedup();
    for hold in [false, true] { if v.iter().filter(|x| x.1 == hold).count() > 2 { v.retain(|x| x.1 != hold); } } v
}
pub fn names(db: &Db) -> std::collections::HashMap<Key, (String, bool)> { db.all(b"FACT").into_iter().filter_map(|k| of_faction(&db.edid(k)).map(|p| (k, p))).collect() }
#[cfg(test)]
#[test]
fn faction_names() { let n = |e| of_faction(e).map(|x| x.0); assert_eq!(n("TownDragonBridgeFaction").as_deref(), Some("Dragon Bridge")); assert_eq!(n("CrimeFactionRift").as_deref(), Some("The Rift")); for e in ["TownFaction", "Town", "WhiterunGuard", "TownCidhnaMinePrisonerFaction", "CrimeFactionOrcs"] { assert_eq!(n(e), None, "{e}"); } }
