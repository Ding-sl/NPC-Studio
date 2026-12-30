//! The skin of the body. A face only matches a body that wears the textures its author made it for, and those are named by a skin armor that lists the races it is for.
use crate::{esp::*, face::*, rooted, text};

/// The body (slot 32), the hands (33) and the feet (37).
const SLOTS: [u32; 3] = [4, 8, 0x80];
/// What a skin puts on these three for someone of a race: the textures, and the mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bare { pub tex: [Option<[String; 2]>; 3], pub mesh: [String; 3] }

/// How `skin` looks on this race. None: it is not made for them, and they would have no body with it.
pub fn bare(db: &Db, skin: Key, of: Key, female: bool) -> Option<Bare> {
    let (t, l) = db.winner(skin)?; if &t != b"ARMO" { return None; } let d = db.data(l); let mut o = Bare::default();
    for (_, b) in subs(&d).into_iter().filter(|(t, b)| t == b"MODL" && b.len() == 4) {
        let Some((t, l)) = db.winner(db.resolve(l.plugin, u32le(b))) else { continue }; if &t != b"ARMA" { continue; }
        let d = db.data(l); let (mut slots, mut fits, mut model, mut tex) = (0, false, [String::new(), String::new()], [NONE; 2]);
        for (t, b) in subs(&d) { match &t { b"BOD2" | b"BODT" => slots = u32le(b), b"RNAM" => fits |= db.resolve(l.plugin, u32le(b)) == of, b"MODL" if b.len() == 4 => fits |= db.resolve(l.plugin, u32le(b)) == of, b"MOD2" => model[0] = rooted("meshes", &text(b)), b"MOD3" => model[1] = rooted("meshes", &text(b)), b"NAM0" => tex[0] = db.resolve(l.plugin, u32le(b)), b"NAM1" => tex[1] = db.resolve(l.plugin, u32le(b)), _ => {} } }
        if !fits { continue; } let i = (female && !model[1].is_empty()) as usize; let m = std::mem::take(&mut model[i]).to_ascii_lowercase(); let x = texset(db, tex[i]).map(|x| [x[0].to_ascii_lowercase(), x[1].to_ascii_lowercase()]).unwrap_or_else(|| [m.clone(), String::new()]);
        for (k, s) in SLOTS.iter().enumerate() { if slots & s != 0 && o.tex[k].is_none() { o.tex[k] = Some(x.clone()); o.mesh[k] = m.clone(); } }
    }
    o.tex[0].is_some().then_some(o)
}
/// The skin that gives `to` (race, and what they wear themselves) the body of someone of race `of` who wears `skin`; NONE is what a race wears by itself. Err: nothing here has these textures for this race.
pub fn matching(db: &Db, skin: Key, of: Key, to: Key, own: Key, female: bool) -> Result<Key, ()> {
    let usual = |r: Key| race(db, r).map(|r| r.skin).unwrap_or(NONE); let on = |k: Key, r: Key| bare(db, if k.is_some() { k } else { usual(r) }, r, female);
    if of == to { return Ok(skin); } let Some(want) = on(skin, of) else { return Err(()) }; // the color has to be the same, and the finer relief if there is a choice
    let off = |b: &Bare, i: usize| (0..3).filter(|k| b.tex[*k].as_ref().map(|t| &t[i]) != want.tex[*k].as_ref().map(|t| &t[i])).count(); let good = |k: Key| on(k, to).filter(|b| off(b, 0) == 0);
    if let Some(k) = [NONE, own, skin].into_iter().find(|k| good(*k).is_some_and(|b| off(&b, 1) == 0)) { return Ok(k); }
    // the same mod often has the same skin for others of this race
    db.all(b"ARMO").into_iter().filter_map(|k| good(k).map(|b| (off(&b, 1), (0..3).filter(|i| b.mesh[*i] != want.mesh[*i]).count(), k != own, k.plugin != skin.plugin, k))).min().map(|x| x.4).ok_or(())
}
/// Does someone of this race look the same with `skin` as with nothing but their race's own?
pub fn usual(db: &Db, skin: Key, r: Key, female: bool) -> bool { !skin.is_some() || race(db, r).is_some_and(|x| bare(db, x.skin, r, female).is_some_and(|a| bare(db, skin, r, female).is_some_and(|b| a.tex == b.tex))) }
