//! How our mod stands in Vortex: what its list and the game's folder say right now about the faces that were saved. Looked at every two seconds, so nothing here reads more than names, times and the short lists.
use crate::{links, norm, save::{os, Store}, spot::Standing, vortex::{plain_name, Method}};
use std::{collections::{BTreeMap, BTreeSet}, path::Path, time::SystemTime};

/// The person a face or skin file belongs to: the folder with the name of their plugin, and their number.
fn person(f: &str) -> Option<String> { let f = f.strip_prefix("meshes\\actors\\character\\facegendata\\facegeom\\").and_then(|f| f.strip_suffix(".nif")).or(f.strip_prefix("textures\\actors\\character\\facegendata\\facetint\\").and_then(|f| f.strip_suffix(".dds")))?; Some(f.into()) }
/// Is the plugin switched on in the list the game reads?
fn switched_on(lists: &Path, plugin: &str) -> bool { let b = std::fs::read(lists.join("plugins.txt")).unwrap_or_default(); crate::text(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).lines().filter_map(|l| l.trim().strip_prefix('*')).any(|p| p.eq_ignore_ascii_case(plugin)) }
/// `people`: the face and skin file of everyone in our mod, as `facegen_paths` gives them. `lists`: the folder with plugins.txt.
pub fn standing(st: &Store, data: &Path, lists: &Path, people: &[(String, String)]) -> Standing {
    let gone: BTreeSet<String> = people.iter().zip(st.gone(people)).filter(|x| x.1).filter_map(|x| person(&x.0.0)).collect(); let mut s = Standing { lost: gone.len(), plugin_on: switched_on(lists, &st.plugin), ..Default::default() };
    let Some(l) = links::now(data) else { return Standing { off: true, waiting: people.len(), plugin_on: false, ..s } };
    let us = st.dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default(); let ours = |source: &str| source.to_lowercase() == us; let mine: Vec<&String> = l.files.iter().filter(|f| ours(&f.1.source)).map(|f| f.0).collect();
    if mine.is_empty() { return Standing { off: true, waiting: people.len(), plugin_on: false, ..s }; }
    // is our file, by whatever name, what the game has?
    let in_place = |f: &str| { let p = st.dir.join(os(f)); if l.method == Method::Move { let q = st.real(&p); q != p && q.is_file() } else { st.in_game(&p).is_some() } };
    let at = std::fs::metadata(data.join(crate::vortex::LIST)).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH); let mut waiting: BTreeSet<String> = Default::default(); let mut beaten: BTreeMap<String, BTreeSet<String>> = Default::default();
    for (m, t) in people { let Some(who) = person(m) else { continue }; for f in [m, t] {
        let p = st.dir.join(os(f)); let q = st.real(&p); let Ok(d) = std::fs::metadata(&q) else { continue }; // gone from our mod: that is `lost`
        match l.files.get(f) { Some(x) if ours(&x.source) => if !in_place(f) { waiting.insert(who.clone()); },
            // another mod's file is there. Either it won, or Vortex has not seen ours yet
            Some(x) if d.created().or_else(|_| d.modified()).is_ok_and(|c| c <= at) => { beaten.entry(plain_name(&x.source)).or_default().insert(who.clone()); } _ => { waiting.insert(who.clone()); } } } }
    // taken out here, still in Vortex's list: until it deploys, the game has our file, or none at all where another mod's should be
    for f in &mine { if let Some(who) = person(f) { if !gone.contains(&who) && !st.real(&st.dir.join(os(f))).is_file() { waiting.insert(who); } } }
    s.waiting = waiting.len(); if !mine.contains(&&norm(&st.plugin)) || !in_place(&st.plugin) { s.waiting = people.len().max(1); }
    s.beaten = beaten.into_iter().map(|(m, w)| (m, w.len())).collect(); s.beaten.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0))); s
}
