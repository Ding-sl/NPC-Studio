//! DDS textures: header parsing for the GPU path and a CPU decoder for face tints.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fmt { Bc1, Bc2, Bc3, Bc4, Bc5, Bc6(bool), Bc7, Rgba, Bgra, Bgrx, Bgr, L8, /// bytes for a pixel, and which bits are red, green, blue and alpha
    Bits(u8, [u32; 4]), /// four 16 bit numbers, whole or fractions, or four floats
    Wide, Half, Float }
pub struct Dds<'a> { pub w: usize, pub h: usize, pub mips: usize, pub fmt: Fmt, pub cube: bool, pub data: &'a [u8] }
pub struct Image { pub w: usize, pub h: usize, pub px: Vec<u8> }

impl Fmt {
    pub fn block(self) -> usize { match self { Fmt::Bc1 | Fmt::Bc4 => 8, Fmt::Bc2 | Fmt::Bc3 | Fmt::Bc5 | Fmt::Bc6(_) | Fmt::Bc7 => 16, _ => 0 } }
    pub fn size(self, w: usize, h: usize) -> usize {
        match self { Fmt::L8 => w * h, Fmt::Bgr => w * h * 3, Fmt::Rgba | Fmt::Bgra | Fmt::Bgrx => w * h * 4, Fmt::Bits(n, _) => w * h * n as usize, Fmt::Wide | Fmt::Half => w * h * 8, Fmt::Float => w * h * 16, _ => w.div_ceil(4) * h.div_ceil(4) * self.block() }
    }
}
pub fn parse(d: &[u8]) -> Option<Dds<'_>> {
    if d.get(..4)? != b"DDS " { return None; }
    let u = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let (h, w, mips) = (u(12)? as usize, u(16)? as usize, (u(28)? as usize).max(1));
    if w == 0 || h == 0 || w > 16384 || h > 16384 { return None; }
    let (pf, cc, bits, rm) = (u(80)?, d.get(84..88)?, u(88)?, u(92)?);
    let mips = mips.min(w.max(h).max(1).ilog2() as usize + 1); let (gm, bm, am) = (u(96)?, u(100)?, u(104)?);
    let mut off = 128;
    let mut cube = u(112)? & 0x200 != 0;
    let fmt = if pf & 4 != 0 {
        match cc {
            b"DXT1" => Fmt::Bc1, b"DXT2" | b"DXT3" => Fmt::Bc2, b"DXT4" | b"DXT5" => Fmt::Bc3, b"ATI1" | b"BC4U" => Fmt::Bc4, b"ATI2" | b"BC5U" => Fmt::Bc5,
            b"DX10" => { off = 148; cube |= u(136)? & 4 != 0; match u(128)? {
                70..=72 => Fmt::Bc1, 73..=75 => Fmt::Bc2, 76..=78 => Fmt::Bc3, 79 | 80 => Fmt::Bc4, 82 | 83 => Fmt::Bc5, 95 => Fmt::Bc6(false), 96 => Fmt::Bc6(true), 97..=99 => Fmt::Bc7,
                27..=29 => Fmt::Rgba, 87 | 90 | 91 => Fmt::Bgra, 88 | 92 | 93 => Fmt::Bgrx, 61 | 65 => Fmt::L8,
                2 => Fmt::Float, 10 => Fmt::Half, 11 => Fmt::Wide, 24 => Fmt::Bits(4, [0x3ff, 0xffc00, 0x3ff0_0000, 0xc000_0000]), 49 => Fmt::Bits(2, [0xff, 0xff00, 0, 0]), 56 => Fmt::Bits(2, [0xffff, 0xffff, 0xffff, 0]),
                85 => Fmt::Bits(2, [0xf800, 0x7e0, 0x1f, 0]), 86 => Fmt::Bits(2, [0x7c00, 0x3e0, 0x1f, 0x8000]), 115 => Fmt::Bits(2, [0xf00, 0xf0, 0xf, 0xf000]), 191 => Fmt::Bits(2, [0xf000, 0xf00, 0xf0, 0xf]), _ => return None } }
            [36, 0, 0, 0] => Fmt::Wide, [113, 0, 0, 0] => Fmt::Half, [116, 0, 0, 0] => Fmt::Float,
            _ => return None,
        }
    } else if bits == 32 && ![0, 0xff, 0xff_0000].contains(&rm) { Fmt::Bits(4, [rm, gm, bm, am]) } else if bits == 32 { if rm == 0xff { Fmt::Rgba } else if am == 0 { Fmt::Bgrx } else { Fmt::Bgra } }
    else if bits == 16 { if pf & 0x2_0000 != 0 || (rm != 0 && gm == 0 && bm == 0) { Fmt::Bits(2, [rm, rm, rm, am]) } else { Fmt::Bits(2, [rm, gm, bm, am]) } }
    else if bits == 24 && rm == 0xff { Fmt::Bits(3, [rm, gm, bm, 0]) } else if bits == 24 { Fmt::Bgr } else if bits == 8 { Fmt::L8 } else { return None };
    Some(Dds { w, h, mips, fmt, cube, data: d.get(off..)? })
}
impl Dds<'_> {
    /// How many of the smaller copies are really in the file.
    pub fn held(&self) -> usize { let (mut w, mut h, mut at) = (self.w, self.h, 0); for i in 0..self.mips { at += self.fmt.size(w, h); if at > self.data.len() { return i; } w = (w / 2).max(1); h = (h / 2).max(1); } self.mips }
    pub fn decode(&self) -> Option<Image> {
        // the picture itself, or a smaller copy of one so big that it would only fill the memory
        let (mut w, mut h, mut at) = (self.w, self.h, 0); for _ in 1..self.mips { if w.max(h) <= 4096 { break; } let n = self.fmt.size(w, h); if self.data.len() < at + n + self.fmt.size((w / 2).max(1), (h / 2).max(1)) { break; } at += n; w = (w / 2).max(1); h = (h / 2).max(1); }
        let src = self.data.get(at..at + self.fmt.size(w, h))?;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let mut px = vec![255u8; w * h * 4];
        match self.fmt {
            Fmt::Rgba => px.copy_from_slice(src),
            Fmt::Bgra | Fmt::Bgrx => for (o, s) in px.chunks_exact_mut(4).zip(src.chunks_exact(4)) { o.copy_from_slice(&[s[2], s[1], s[0], if self.fmt == Fmt::Bgra { s[3] } else { 255 }]); },
            Fmt::Bgr => for (o, s) in px.chunks_exact_mut(4).zip(src.chunks_exact(3)) { o[..3].copy_from_slice(&[s[2], s[1], s[0]]); },
            Fmt::L8 => for (o, s) in px.chunks_exact_mut(4).zip(src) { o[..3].fill(*s); },
            Fmt::Bits(n, m) => { let part = |v: u32, m: u32| ((((v & m) >> m.trailing_zeros()) as u64 * 255 + (m >> m.trailing_zeros()) as u64 / 2) / (m >> m.trailing_zeros()) as u64) as u8;
                for (o, s) in px.chunks_exact_mut(4).zip(src.chunks_exact(n as usize)) { let v = s.iter().rev().fold(0u32, |v, b| v << 8 | *b as u32); for k in 0..4 { o[k] = if m[k] != 0 { part(v, m[k]) } else if k == 3 { 255 } else { 0 }; } } }
            Fmt::Wide => for (o, s) in px.iter_mut().zip(src.chunks_exact(2)) { *o = s[1]; },
            Fmt::Half => for (o, s) in px.iter_mut().zip(src.chunks_exact(2)) { *o = byte(half::f16::from_le_bytes([s[0], s[1]]).to_f32()); },
            Fmt::Float => for (o, s) in px.iter_mut().zip(src.chunks_exact(4)) { *o = byte(f32::from_le_bytes([s[0], s[1], s[2], s[3]])); },
            f => {
                let bs = f.block();
                let mut tmp = [0u8; 64];
                for (i, b) in src.chunks_exact(bs).enumerate() {
                    let (bx, by) = (i % w.div_ceil(4) * 4, i / w.div_ceil(4) * 4);
                    match f {
                        Fmt::Bc1 => bcdec_rs::bc1(b, &mut tmp, 16),
                        Fmt::Bc2 => bcdec_rs::bc2(b, &mut tmp, 16),
                        Fmt::Bc3 => bcdec_rs::bc3(b, &mut tmp, 16),
                        Fmt::Bc7 => bcdec_rs::bc7(b, &mut tmp, 16),
                        Fmt::Bc6(signed) => { let mut t = [0f32; 48]; bcdec_rs::bc6h_float(b, &mut t, 12, signed); for k in 0..16 { tmp[k * 4..k * 4 + 4].copy_from_slice(&[byte(t[k * 3]), byte(t[k * 3 + 1]), byte(t[k * 3 + 2]), 255]); } }
                        Fmt::Bc4 => { let mut t = [0u8; 16]; bcdec_rs::bc4(b, &mut t, 4, false); for k in 0..16 { tmp[k * 4..k * 4 + 4].copy_from_slice(&[t[k], t[k], t[k], 255]); } }
                        _ => { let mut t = [0u8; 32]; bcdec_rs::bc5(b, &mut t, 8, false); for k in 0..16 { tmp[k * 4..k * 4 + 4].copy_from_slice(&[t[k * 2], t[k * 2 + 1], 255, 255]); } }
                    }
                    for y in 0..4.min(h - by) { let n = 4.min(w - bx) * 4; let o = ((by + y) * w + bx) * 4; px[o..o + n].copy_from_slice(&tmp[y * 16..y * 16 + n]); }
                }
            }
        }
        Some(Image { w, h, px })
    }
}
#[cfg(test)]
#[test]
fn rare_formats() {
    let file = |pf: u32, cc: &[u8; 4], bits: u32, m: [u32; 4], dx: Option<u32>, w: u32, h: u32, body: &[u8]| { let mut o = vec![0u8; 128]; o[..4].copy_from_slice(b"DDS "); for (at, v) in [(12, h), (16, w), (28, 99), (80, pf), (88, bits), (92, m[0]), (96, m[1]), (100, m[2]), (104, m[3])] { o[at..at + 4].copy_from_slice(&v.to_le_bytes()); } o[84..88].copy_from_slice(cc); if let Some(f) = dx { for v in [f, 3, 0, 1, 0] { o.extend(v.to_le_bytes()); } } o.extend(body); o };
    let first = |f: Vec<u8>| parse(&f).and_then(|d| d.decode()).map(|i| [i.px[0], i.px[1], i.px[2], i.px[3]]); let none = [0; 4];
    assert_eq!(first(file(0x40, b"\0\0\0\0", 16, [0xf800, 0x7e0, 0x1f, 0], None, 1, 1, &0xf81fu16.to_le_bytes())), Some([255, 0, 255, 255])); assert_eq!(first(file(0x41, b"\0\0\0\0", 16, [0x7c00, 0x3e0, 0x1f, 0x8000], None, 1, 1, &0x03e0u16.to_le_bytes())), Some([0, 255, 0, 0]));
    assert_eq!(first(file(0x20001, b"\0\0\0\0", 16, [0xff, 0, 0, 0xff00], None, 1, 1, &[7, 9])), Some([7, 7, 7, 9])); assert_eq!(first(file(0x40, b"\0\0\0\0", 24, [0xff, 0xff00, 0xff0000, 0], None, 1, 1, &[1, 2, 3])), Some([1, 2, 3, 255])); assert_eq!(first(file(0x40, b"\0\0\0\0", 24, [0xff0000, 0xff00, 0xff, 0], None, 1, 1, &[1, 2, 3])), Some([3, 2, 1, 255]));
    for (f, n) in [(85, 2), (86, 2), (115, 2), (191, 2), (49, 2), (56, 2), (24, 4), (10, 8), (11, 8), (2, 16), (95, 16), (96, 16), (65, 1), (61, 1), (28, 4)] { assert!(first(file(4, b"DX10", 0, none, Some(f), 1, 1, &vec![255; n])).is_some(), "{f}"); assert!(first(file(4, b"DX10", 0, none, Some(f), 1, 1, &vec![255; n - 1])).is_none(), "{f} cut off"); }
    assert_eq!(first(file(4, &[113, 0, 0, 0], 0, none, None, 1, 1, &[0, 0x3c, 0, 0, 0, 0x38, 0, 0x7e])), Some([255, 0, 128, 0])); // one, zero, a half, not a number
    let i = file(4, b"DXT1", 0, none, None, 5, 3, &[0xff; 16]); let d = parse(&i).unwrap(); assert_eq!((d.mips, d.held(), d.decode().map(|i| i.px.len())), (3, 1, Some(60))); // not a multiple of four, and a mip count that can't be
}
