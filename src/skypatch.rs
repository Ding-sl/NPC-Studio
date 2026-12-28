//! SkyPatcher (an SKSE plugin) can give a person another person's look when the game runs. Reads its npc inis, only to tell the user about it.
//! Only lines that name people directly are used: `filterByNpcs=Skyrim.esm|B9982:copyVisualStyle=JenassaDF.esp|832`. Lines with other filters are left alone.
use crate::{esp::{Db, Key, NONE}, vfs::Vfs};
use std::collections::HashMap;

/// `Plugin.esp|832` -> plugin and record number without its load order part.
fn id(s: &str) -> Option<(String, u32)> { let (p, i) = s.trim().split_once('|')?; let i = i.trim(); let i = i.strip_prefix("0x").or(i.strip_prefix("0X")).unwrap_or(i); let n = u32::from_str_radix(i, 16).ok()? & 0xff_ffff; (n != 0 && !p.trim().is_empty()).then(|| (p.trim().to_ascii_lowercase(), n)) }
type Id = (String, u32);
/// One line -> the people it names and whose look they get.
pub fn line(l: &str) -> Option<(Vec<Id>, Id)> {
    let (mut who, mut from) = (vec![], None);
    for part in l.trim().trim_start_matches('\u{feff}').split(':') {
        let Some((k, v)) = part.split_once('=') else { continue }; let k = k.trim().to_ascii_lowercase();
        if k == "filterbynpcs" { who.extend(v.split(',').filter_map(id)); } else if k.starts_with("filterby") { return None; } else if k == "copyvisualstyle" { from = id(v); } else if k.starts_with([';', '#', '/']) { return None; }
    }
    from.filter(|_| !who.is_empty()).map(|f| (who, f))
}
/// Person -> whose look they get in game. Files are taken in name order and the last line wins, which is a guess.
pub fn load(vfs: &Vfs, db: &Db) -> HashMap<Key, Key> {
    let key = |(p, n): &Id| db.plugin_index(p).map(|i| Key { plugin: i, id: if db.plugins[i as usize].light { n & 0xfff } else { *n } }).filter(|k| db.recs.get(k).is_some_and(|r| &r.0 == b"NPC_")).unwrap_or(NONE);
    let mut out = HashMap::new();
    for f in vfs.list("skse\\plugins\\skypatcher\\npc").iter().filter(|f| f.ends_with(".ini")) {
        let Some(b) = vfs.read(f) else { continue };
        for (who, from) in crate::text(&b).lines().filter_map(line) { let from = key(&from); if from == NONE { continue; } for k in who.iter().map(key).filter(|k| *k != NONE && *k != from) { out.insert(k, from); } }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn i(p: &str, n: u32) -> Id { (p.into(), n) }
    #[test] fn direct() { assert_eq!(line("filterByNpcs=Skyrim.esm|B9982:copyVisualStyle=JenassaDF.esp|832\r"), Some((vec![i("skyrim.esm", 0xB9982)], i("jenassadf.esp", 0x832)))); }
    #[test] fn several_and_spaces() { assert_eq!(line("\u{feff} FilterByNPCs = A.esp|0x01000801 , B.esp|802 : weight=50 : copyVisualStyle = C.esl|FE000803 "), Some((vec![i("a.esp", 0x801), i("b.esp", 0x802)], i("c.esl", 0x803)))); }
    #[test] fn not_ours() { for l in ["", "::=", ";filterByNpcs=A.esp|1:copyVisualStyle=B.esp|2", "filterByNpcs=A.esp|1:skin=B.esp|2", "filterByNpcs=A.esp|zz:copyVisualStyle=B.esp|2", "filterByNpcs=|1:copyVisualStyle=B.esp|2", "filterByNpcs=A.esp|1:copyVisualStyle=B.esp", "copyVisualStyle=B.esp|2", "filterByRaces=A.esp|1:copyVisualStyle=B.esp|2", "filterByNpcs=A.esp|1:filterByFactions=A.esp|3:copyVisualStyle=B.esp|2"] { assert_eq!(line(l), None, "{l}"); } }
}
