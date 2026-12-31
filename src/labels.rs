//! Names beside a person in the big preview: which of their things can be seen from here, the point on each that its line goes to, and room for the names.
use crate::scene::Head;
use glam::{Mat4, Vec3};

/// The person is drawn this many points high, only to see what is in front.
const ROWS: usize = 400;
/// Fewer points than this are only the edge of something under other clothes.
const FEW: usize = 2;
/// A thing this far from the middle, for a person 1 wide, has its name on that side. Others go where fewer names are.
const ASIDE: f32 = 0.12;

/// `at`: a point of the thing that can be seen, in head space.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark { pub thing: usize, pub at: Vec3, pub left: bool }
pub struct Marks { /// from the top down
    pub all: Vec<Mark>, /// the points of the person farthest to the left and to the right
    pub ends: [Vec3; 2] }

/// Where a point is in the picture: 0, 0 is the top left and 1, 1 the bottom right. None: behind the eye.
pub fn on_picture(m: &Mat4, p: Vec3) -> Option<Vec3> { let c = *m * p.extend(1.0); (c.w > 1.0).then(|| Vec3::new((c.x / c.w + 1.0) / 2.0, (1.0 - c.y / c.w) / 2.0, c.z / c.w)) }

/// `tags`: which thing each of the last pieces of `h` belongs to; those before them are the head. `wide`: width of the picture for a height of 1. `clear`: the part of the width that names can cover on each side, where no line ends if it can be helped. None: nothing of the person is in the picture.
pub fn find(h: &Head, tags: &[usize], m: &Mat4, wide: f32, clear: f32) -> Option<Marks> {
    let cols = ((ROWS as f32 * wide) as usize).clamp(1, ROWS * 4); let size = Vec3::new(cols as f32, ROWS as f32, 1.0); let mut near = vec![(f32::MAX, None); cols * ROWS]; let first = h.pieces.len().saturating_sub(tags.len());
    for (i, p) in h.pieces.iter().enumerate() {
        let tag = i.checked_sub(first).map(|i| tags[i]); let v: Vec<Option<Vec3>> = p.shape.pos.iter().map(|q| on_picture(m, p.shape.view.map_or((*q).into(), |x| x.apply((*q).into()))).map(|q| q * size)).collect();
        for t in &p.shape.tris { let [Some(a), Some(b), Some(c)] = t.map(|i| v.get(i as usize).copied().flatten()) else { continue }; let (lo, hi) = (a.min(b).min(c), a.max(b).max(c)); let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x); if area == 0.0 || !area.is_finite() { continue; }
            let range = |lo: f32, hi: f32, n: usize| (lo - 0.5).ceil().max(0.0) as usize..((hi - 0.5).floor() + 1.0).clamp(0.0, n as f32) as usize;
            for y in range(lo.y, hi.y, ROWS) { for x in range(lo.x, hi.x, cols) { let (px, py) = (x as f32 + 0.5, y as f32 + 0.5); let v = ((px - a.x) * (c.y - a.y) - (py - a.y) * (c.x - a.x)) / area; let w = ((b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x)) / area; if v < 0.0 || w < 0.0 || v + w > 1.0 { continue; }
                let z = a.z + (b.z - a.z) * v + (c.z - a.z) * w; let n = &mut near[y * cols + x]; if z < n.0 { *n = (z, tag); } } } }
    }
    let back = m.inverse(); let mut seen: Vec<Vec<Vec3>> = vec![]; let mut ends: Option<[Vec3; 2]> = None;
    for (i, (z, tag)) in near.into_iter().enumerate().filter(|n| n.1.0 < f32::MAX) { let p = Vec3::new((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5, z); let e = ends.get_or_insert([p; 2]); if p.x < e[0].x { e[0] = p; } if p.x > e[1].x { e[1] = p; } if let Some(t) = tag { if seen.len() <= t { seen.resize(t + 1, vec![]); } seen[t].push(p); } }
    let ends = ends?; let (middle, width) = ((ends[0].x + ends[1].x) / 2.0, (ends[1].x - ends[0].x).max(1.0)); let world = |p: Vec3| { let p = p / size; back.project_point3(Vec3::new(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, p.z)) }; let mean = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len() as f32;
    let mut found: Vec<(usize, Vec3, &Vec<Vec3>)> = seen.iter().enumerate().filter(|s| s.1.len() >= FEW).map(|(t, v)| (t, mean(v), v)).collect(); found.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    // those to one side first, so that the others can even it out
    let side = |x: f32| { let d = (x - middle) / width; (d.abs() > ASIDE).then_some(d < 0.0) }; let mut count = [0; 2]; for f in &found { if let Some(l) = side(f.1.x) { count[l as usize] += 1; } }
    let mut all: Vec<(f32, Mark)> = found.into_iter().map(|(thing, c, v)| { let left = side(c.x).unwrap_or_else(|| { let l = count[1] < count[0]; count[l as usize] += 1; l });
        // of a pair, such as boots, the one on that side
        let half: Vec<Vec3> = v.iter().filter(|p| if left { p.x <= c.x } else { p.x >= c.x }).copied().collect(); let free = |v: &[Vec3]| -> Vec<Vec3> { v.iter().filter(|p| p.x > clear * size.x && p.x < (1.0 - clear) * size.x).copied().collect() }; let half = [free(&half), free(v), half].into_iter().find(|v| !v.is_empty()).unwrap_or_else(|| v.clone()); let c = mean(&half); let far = |p: &Vec3| (p.x - c.x).powi(2) + (p.y - c.y).powi(2);
        let at = half.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap(); (at.y, Mark { thing, at: world(at), left }) }).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0)); Some(Marks { all: all.into_iter().map(|m| m.1).collect(), ends: ends.map(world) })
}
/// The top of each name in a column. `v`: where its line ends and how high it is, from the top down. They stay in order and don't cover each other, even when there is too little room.
pub fn stack(v: &[(f32, f32)], top: f32, bottom: f32, gap: f32) -> Vec<f32> {
    let mut y: Vec<f32> = vec![]; let mut at = top; for (want, h) in v { let t = (want - h / 2.0).max(at); y.push(t); at = t + h + gap; }
    let mut low = bottom; for (t, (_, h)) in y.iter_mut().zip(v).rev() { *t = t.min(low - h); low = *t - gap; }
    let mut at = top; for (t, (_, h)) in y.iter_mut().zip(v) { *t = t.max(at); at = *t + h + gap; } y
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{face::{Npc, Race}, nif::Shape, render::Camera, scene};
    /// Squares that face the front: middle, half its size and how far forward.
    fn person(l: &[&[(f32, f32, f32, f32)]]) -> Head {
        let pieces = l.iter().map(|l| { let mut s = Shape::bare(); for (x, z, r, y) in *l { let n = s.pos.len() as u16; s.pos.extend([[x - r, *y, z - r], [x + r, *y, z - r], [x + r, *y, z + r], [x - r, *y, z + r]]); s.tris.extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]); } scene::piece(s, None, true) }).collect();
        Head { npc: Npc::default(), race: Race::default(), race_morph: String::new(), exported: true, pieces, skin: None, notes: vec![], morphable: false, weighable: false, match_rms: None, mesh: None, paint: None, skin_ok: true, slots: vec![], keep: vec![], fix: None }
    }
    fn look(yaw: f32) -> Mat4 { Camera { yaw, pitch: 0.0, dist: 300.0, pan: [0.0, -40.0] }.matrix(1.0).0 }
    const HEAD: &[(f32, f32, f32, f32)] = &[(0.0, 0.0, 8.0, 0.0)]; const ROBE: &[(f32, f32, f32, f32)] = &[(0.0, -45.0, 30.0, 0.0)]; const BOOTS: &[(f32, f32, f32, f32)] = &[(-12.0, -90.0, 6.0, 0.0), (12.0, -90.0, 6.0, 0.0)];
    fn things(m: &Marks) -> Vec<usize> { let mut v: Vec<usize> = m.all.iter().map(|m| m.thing).collect(); v.sort(); v }
    #[test] fn only_what_is_seen() {
        let cape: &[_] = &[(0.0, -45.0, 28.0, -5.0)]; let shirt: &[_] = &[(0.0, -40.0, 10.0, -1.0)]; let h = person(&[HEAD, ROBE, BOOTS, cape, shirt]); let tags = [1, 2, 3, 4];
        assert_eq!(things(&find(&h, &tags, &look(0.0), 1.0, 0.0).unwrap()), [1, 2]); assert_eq!(things(&find(&h, &tags, &look(std::f32::consts::PI), 1.0, 0.0).unwrap()), [1, 2, 3]);
        // away from the camera, and an empty picture
        let far = Camera { pan: [900.0, 0.0], ..Default::default() }.matrix(1.0).0; assert!(find(&h, &tags, &far, 1.0, 0.0).is_none()); assert!(find(&person(&[]), &[], &look(0.0), 1.0, 0.0).is_none());
    }
    /// The line ends on the thing itself, not between two boots, and names are shared out between the sides.
    #[test] fn on_the_thing() {
        let glove: &[_] = &[(-45.0, -40.0, 5.0, 0.0)]; let other: &[_] = &[(45.0, -40.0, 5.0, 0.0)]; let h = person(&[HEAD, ROBE, BOOTS, glove, other]); let m = look(0.0); let f = find(&h, &[1, 2, 3, 4], &m, 1.0, 0.0).unwrap(); let of = |t| *f.all.iter().find(|m| m.thing == t).unwrap();
        for (t, l) in [(1, ROBE), (2, BOOTS), (3, glove), (4, other)] { let p = of(t).at; assert!(p.y.abs() < 0.2 && l.iter().any(|q| (p.x - q.0).abs() <= q.2 + 0.1 && (p.z - q.1).abs() <= q.2 + 0.1), "{t} {p}"); }
        let x = |p: Vec3| on_picture(&m, p).unwrap().x; assert!(of(3).left != of(4).left && of(1).left != of(2).left); for k in &f.all { assert_eq!(k.left, x(k.at) < 0.5, "{k:?}"); } assert!((x(f.ends[0]) - x(f.ends[1])).abs() > 0.5 && x(f.ends[0]) < x(f.ends[1]));
        // close by, no line ends under the names at the sides, unless there is nothing of the thing in between
        let near = Camera { yaw: 0.0, pitch: 0.0, dist: 230.0, pan: [0.0, -40.0] }.matrix(1.0).0; let x = |f: &Marks, t| on_picture(&near, f.all.iter().find(|m| m.thing == t).unwrap().at).unwrap().x; let (a, b) = (find(&h, &[1, 2, 3, 4], &near, 1.0, 0.0).unwrap(), find(&h, &[1, 2, 3, 4], &near, 1.0, 0.45).unwrap()); assert!((x(&a, 1) - 0.5).abs() > 0.1 && (x(&b, 1) - 0.5).abs() < 0.05 && x(&a, 3) == x(&b, 3));
    }
    #[test] fn names_in_a_column() {
        assert_eq!(stack(&[(50.0, 20.0), (100.0, 20.0)], 0.0, 200.0, 5.0), [40.0, 90.0]); assert_eq!(stack(&[(50.0, 20.0), (52.0, 20.0)], 0.0, 200.0, 5.0), [40.0, 65.0]); assert_eq!(stack(&[(5.0, 20.0), (190.0, 20.0), (199.0, 20.0)], 10.0, 200.0, 5.0), [10.0, 155.0, 180.0]);
        assert_eq!(stack(&[(5.0, 20.0), (9.0, 20.0)], 0.0, 30.0, 5.0), [0.0, 25.0]); assert!(stack(&[], 0.0, 9.0, 5.0).is_empty());
    }
}
