//! SkyPatcher (an SKSE plugin) can give a person another person's look when the game runs. Reads its npc inis, only to tell the user about it.
//! Only lines that name people directly are used: `filterByNpcs=Skyrim.esm|B9982:copyVisualStyle=JenassaDF.esp|832`, or by editor ID: `filterByNpcs=HousecarlWhiterun:copyVisualStyle=A_HousecarlWhiterun`. Lines with other filters are left alone.
use crate::{esp::{Db, Key, NONE}, vfs::Vfs};
use std::collections::HashMap;

/// Plugin and record number, or an editor ID, both in small letters.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id { Num(String, u32), Name(String) }
/// `Plugin.esp|832` -> plugin and record number without its load order part. Without a `|` it is an editor ID, and `none` is nobody.
fn id(s: &str) -> Option<Id> { let s = s.trim(); let Some((p, i)) = s.split_once('|') else { return (!s.is_empty() && !s.eq_ignore_ascii_case("none")).then(|| Id::Name(s.to_ascii_lowercase())) }; let i = i.trim(); let i = i.strip_prefix("0x").or(i.strip_prefix("0X")).unwrap_or(i); let n = u32::from_str_radix(i, 16).ok()? & 0xff_ffff; (n != 0 && !p.trim().is_empty()).then(|| Id::Num(p.trim().to_ascii_lowercase(), n)) }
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
    let lines: Vec<_> = vfs.list("skse\\plugins\\skypatcher\\npc").iter().filter(|f| f.ends_with(".ini")).filter_map(|f| vfs.read(f)).flat_map(|b| crate::text(&b).lines().filter_map(line).collect::<Vec<_>>()).collect();
    // every record has to be read for this, so only when a line needs it. The game keeps every name a record had in any plugin, and the first of two records with the same one, whatever they are. Kinds of records that are not loaded here can't be seen
    let mut names = HashMap::new(); if lines.iter().any(|(who, from)| who.iter().chain([from]).any(|i| matches!(i, Id::Name(_)))) { let mut all: Vec<_> = db.recs.iter().flat_map(|(k, r)| r.1.iter().map(move |l| (*l, *k))).collect(); all.sort(); for (l, k) in all { names.entry(db.edid_at(l).to_ascii_lowercase()).or_insert(k); } }
    let key = |i: &Id| match i { Id::Name(n) => names.get(n).copied(), Id::Num(p, n) => db.plugin_index(p).map(|i| Key { plugin: i, id: if db.plugins[i as usize].light { n & 0xfff } else { *n } }) }.filter(|k| db.recs.get(k).is_some_and(|r| &r.0 == b"NPC_")).unwrap_or(NONE);
    let mut out = HashMap::new();
    for (who, from) in &lines { let from = key(from); if from == NONE { continue; } for k in who.iter().map(key).filter(|k| *k != NONE && *k != from) { out.insert(k, from); } }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn i(p: &str, n: u32) -> Id { Id::Num(p.into(), n) }
    fn e(n: &str) -> Id { Id::Name(n.into()) }
    #[test] fn direct() { assert_eq!(line("filterByNpcs=Skyrim.esm|B9982:copyVisualStyle=JenassaDF.esp|832\r"), Some((vec![i("skyrim.esm", 0xB9982)], i("jenassadf.esp", 0x832)))); }
    #[test] fn several_and_spaces() { assert_eq!(line("\u{feff} FilterByNPCs = A.esp|0x01000801 , B.esp|802 : weight=50 : copyVisualStyle = C.esl|FE000803 "), Some((vec![i("a.esp", 0x801), i("b.esp", 0x802)], i("c.esl", 0x803)))); }
    #[test] fn by_editor_id() {
        assert_eq!(line("filterByNpcs=HousecarlWhiterun:copyVisualStyle=A_HousecarlWhiterun\r"), Some((vec![e("housecarlwhiterun")], e("a_housecarlwhiterun"))));
        assert_eq!(line("filterByNpcs = Lydia , A.esp|801,Aela : copyVisualStyle = B.esp|802"), Some((vec![e("lydia"), i("a.esp", 0x801), e("aela")], i("b.esp", 0x802)))); assert_eq!(line("filterByNpcs=A.esp|1:copyVisualStyle=Her"), Some((vec![i("a.esp", 1)], e("her"))));
    }
    #[test] fn not_ours() { for l in ["", "::=", ";filterByNpcs=A.esp|1:copyVisualStyle=B.esp|2", "filterByNpcs=A.esp|1:skin=B.esp|2", "filterByNpcs=A.esp|zz:copyVisualStyle=B.esp|2", "filterByNpcs=|1:copyVisualStyle=B.esp|2", "filterByNpcs=A.esp|1:copyVisualStyle=", "filterByNpcs=A.esp|1:copyVisualStyle=None", "filterByNpcs= , none:copyVisualStyle=Her", "copyVisualStyle=B.esp|2", "filterByRaces=A.esp|1:copyVisualStyle=B.esp|2", "filterByNpcs=A.esp|1:filterByFactions=A.esp|3:copyVisualStyle=B.esp|2"] { assert_eq!(line(l), None, "{l}"); } }
    /// People are found by their editor ID too. When two have the same one, the first is taken, as the game does.
    #[test] fn editor_ids() {
        let sub = |t: &[u8; 4], b: &[u8]| { let mut v = t.to_vec(); v.extend((b.len() as u16).to_le_bytes()); v.extend(b); v }; let rec = |id: u32, e: &str| { let b = sub(b"EDID", format!("{e}\0").as_bytes()); let mut v = b"NPC_".to_vec(); v.extend((b.len() as u32).to_le_bytes()); v.extend([0; 4]); v.extend(id.to_le_bytes()); v.extend([0; 8]); v.extend(b); v };
        let plugin = |r: Vec<u8>| { let mut v = b"TES4".to_vec(); v.extend([0; 20]); v.extend(b"GRUP"); v.extend((r.len() as u32 + 24).to_le_bytes()); v.extend(b"NPC_"); v.extend([0; 12]); v.extend(r); v };
        let mut db = Db::empty(); for (n, r) in [("A.esp", [rec(1, "Lydia"), rec(2, "Jenassa"), rec(3, "Twin"), rec(4, "Aela"), rec(5, "Mjoll")].concat()), ("B.esp", [rec(1, "B_Lydia"), rec(2, "Twin")].concat())] { db.add(&Vfs::default(), n, Some(plugin(r))); }
        let d = std::env::temp_dir().join(format!("nps-looks-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let npc = d.join("skse/plugins/skypatcher/npc"); std::fs::create_dir_all(&npc).unwrap(); let k = |plugin, id| Key { plugin, id };
        let looks = |db: &Db, t: &str| { std::fs::write(npc.join("a.ini"), t).unwrap(); let mut v: Vec<_> = load(&Vfs::new(vec![d.clone(), d.clone()]), db).into_iter().collect(); v.sort(); v };
        assert_eq!(looks(&db, "filterByNpcs=LYDIA:copyVisualStyle=b_lydia\r\nfilterByNpcs=A.esp|2, Aela :copyVisualStyle=B_Lydia\r\nfilterByNpcs=Mjoll:copyVisualStyle=B.esp|1\r\n"), [1, 2, 4, 5].map(|i| (k(0, i), k(1, 1))));
        assert_eq!(looks(&db, "filterByNpcs=Nobody,Lydia:copyVisualStyle=Twin\nfilterByNpcs=Aela:copyVisualStyle=Nobody\nfilterByNpcs=Jenassa:copyVisualStyle=A.esp|2\nfilterByNpcs=Mjoll:copyVisualStyle=none"), [(k(0, 1), k(0, 3))]);
        // C.esp renames Aela and has somebody else with her old name: both names are hers
        let mast = sub(b"MAST", b"A.esp\0"); let mut c = plugin([rec(4, "C_Aela"), rec(0x0100_0005, "Aela")].concat()); c[4..8].copy_from_slice(&(mast.len() as u32).to_le_bytes()); c.splice(24..24, mast); db.add(&Vfs::default(), "C.esp", Some(c));
        assert_eq!(looks(&db, "filterByNpcs=Lydia:copyVisualStyle=Aela\nfilterByNpcs=Mjoll:copyVisualStyle=C_Aela"), [(k(0, 1), k(0, 4)), (k(0, 5), k(0, 4))]);
        // the game has one list of names for everything, so a faction that comes first hides the person
        let mut f = plugin(rec(1, "D_Twin")); for i in [32, 48] { f[i..i + 4].copy_from_slice(b"FACT"); } db.add(&Vfs::default(), "D.esp", Some(f)); db.add(&Vfs::default(), "E.esp", Some(plugin(rec(1, "D_Twin")))); assert_eq!(looks(&db, "filterByNpcs=Lydia:copyVisualStyle=D_Twin\nfilterByNpcs=D_Twin:copyVisualStyle=Lydia"), []); let _ = std::fs::remove_dir_all(&d);
    }
}
