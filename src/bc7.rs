//! BC7 encoder, mode 6 only: one colour line per 4x4 block with 16 steps. Skin tints are smooth, so this is visually lossless.
const W: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
fn block(px: &[[f32; 3]; 16]) -> [u8; 16] {
    let mut lo = [255.0f32; 3]; let mut hi = [0.0f32; 3]; let mut mean = [0.0f32; 3];
    for p in px { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); mean[k] += p[k] / 16.0; } }
    // principal axis by power iteration
    let mut c = [[0.0f32; 3]; 3]; for p in px { for i in 0..3 { for j in 0..3 { c[i][j] += (p[i] - mean[i]) * (p[j] - mean[j]); } } }
    let mut ax = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]; if ax.iter().all(|v| *v < 0.01) { ax = [1.0; 3]; }
    for _ in 0..6 { let n = [0, 1, 2].map(|i| c[i][0] * ax[0] + c[i][1] * ax[1] + c[i][2] * ax[2]); let l = n.iter().map(|v| v * v).sum::<f32>().sqrt(); if l < 1e-6 { break; } ax = n.map(|v| v / l); }
    let l = ax.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6); let ax = ax.map(|v| v / l);
    let t: Vec<f32> = px.iter().map(|p| (0..3).map(|k| (p[k] - mean[k]) * ax[k]).sum()).collect(); let (a, b) = t.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
    let mut e = [[0, 1, 2].map(|k| mean[k] + ax[k] * a), [0, 1, 2].map(|k| mean[k] + ax[k] * b)]; let mut best: (f32, [u8; 16]) = (f32::MAX, [0; 16]);
    for _ in 0..3 {
        let mut idx = [0usize; 16];
        for pb in 0..4u32 {
            let p = [pb & 1, pb >> 1]; let q: Vec<[u32; 4]> = (0..2).map(|s| { let f = |v: f32| (((v.clamp(0.0, 255.0) - p[s] as f32) / 2.0).round().clamp(0.0, 127.0)) as u32; [f(e[s][0]), f(e[s][1]), f(e[s][2]), 127] }).collect();
            let ex = |s: usize, k: usize| q[s][k] << 1 | p[s]; let pal: Vec<[f32; 3]> = W.iter().map(|w| [0, 1, 2].map(|k| ((ex(0, k) * (64 - w) + ex(1, k) * w + 32) >> 6) as f32)).collect();
            let mut err = 0.0; let mut ix = [0usize; 16]; for (i, x) in px.iter().enumerate() { let (mut bd, mut bi) = (f32::MAX, 0); for (j, c) in pal.iter().enumerate() { let d = (0..3).map(|k| (c[k] - x[k]).powi(2)).sum::<f32>(); if d < bd { bd = d; bi = j; } } err += bd; ix[i] = bi; }
            if p == [0, 0] { err += 0.5; } // prefer full opacity
            if err < best.0 { let (mut q, mut p, mut i2) = (q.clone(), p, ix); if i2[0] > 7 { q.swap(0, 1); p.swap(0, 1); i2 = i2.map(|v| 15 - v); }
                let mut bits: u128 = 1 << 6; let mut o = 7; for k in 0..4 { for s in 0..2 { bits |= (q[s][k] as u128) << o; o += 7; } } for s in 0..2 { bits |= (p[s] as u128) << o; o += 1; } for (i, v) in i2.iter().enumerate() { bits |= (*v as u128) << o; o += if i == 0 { 3 } else { 4 }; }
                best = (err, bits.to_le_bytes()); }
            if pb == 3 { idx = ix; }
        }
        // refit the two ends to the chosen steps
        let (mut aa, mut ab, mut bb) = (0.0f32, 0.0, 0.0); let mut ra = [0.0f32; 3]; let mut rb = [0.0f32; 3]; for (i, x) in px.iter().enumerate() { let w = W[idx[i]] as f32 / 64.0; aa += (1.0 - w) * (1.0 - w); ab += w * (1.0 - w); bb += w * w; for k in 0..3 { ra[k] += (1.0 - w) * x[k]; rb[k] += w * x[k]; } }
        let det = aa * bb - ab * ab; if det.abs() < 1e-4 { break; } e = [[0, 1, 2].map(|k| (ra[k] * bb - rb[k] * ab) / det), [0, 1, 2].map(|k| (rb[k] * aa - ra[k] * ab) / det)];
    }
    best.1
}
/// RGBA8 square image -> DDS with a full mip chain.
pub fn dds(size: usize, px: &[u8]) -> Vec<u8> {
    use rayon::prelude::*;
    let mips = size.trailing_zeros() as usize + 1; let mut o = b"DDS ".to_vec(); let w = |o: &mut Vec<u8>, v: &[u32]| for x in v { o.extend(x.to_le_bytes()); };
    w(&mut o, &[124, 0xA1007, size as u32, size as u32, (size * size) as u32, 0, mips as u32]); w(&mut o, &[0; 11]); w(&mut o, &[32, 4]); o.extend(b"DX10"); w(&mut o, &[0; 5]); w(&mut o, &[0x401008, 0, 0, 0, 0]); w(&mut o, &[98, 3, 0, 1, 0]);
    let mut im: Vec<[f32; 3]> = px.chunks_exact(4).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect(); let mut n = size;
    for _ in 0..mips {
        let b = n.div_ceil(4); let out: Vec<[u8; 16]> = (0..b * b).into_par_iter().map(|i| { let (bx, by) = (i % b * 4, i / b * 4); let mut q = [[0.0; 3]; 16]; for y in 0..4 { for x in 0..4 { q[y * 4 + x] = im[(by + y).min(n - 1) * n + (bx + x).min(n - 1)]; } } block(&q) }).collect(); for x in out { o.extend(x); }
        if n > 1 { let h = n / 2; im = (0..h * h).map(|i| { let (x, y) = (i % h * 2, i / h * 2); [0, 1, 2].map(|k| (im[y * n + x][k] + im[y * n + x + 1][k] + im[(y + 1) * n + x][k] + im[(y + 1) * n + x + 1][k]) / 4.0) }).collect(); n = h; }
    }
    o
}
