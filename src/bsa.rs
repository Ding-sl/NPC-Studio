//! Bethesda archives, versions 104 (LE) and 105 (SE). Read only.
use crate::{norm, Rd};
use memmap2::Mmap;
use std::{collections::HashMap, fs::File, io::Read, path::{Path, PathBuf}};

pub struct Bsa { pub path: PathBuf, map: Mmap, ver: u32, flags: u32, pub files: HashMap<String, (u32, u32)> }

impl Bsa {
    pub fn open(path: &Path) -> Result<Bsa, String> {
        let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let map = unsafe { Mmap::map(&f) }.map_err(|e| format!("{}: {e}", path.display()))?;
        let (ver, flags, files) = Self::index(&map).ok_or_else(|| format!("{}: not a readable BSA", path.display()))?;
        Ok(Bsa { path: path.into(), map, ver, flags, files })
    }
    fn index(d: &[u8]) -> Option<(u32, u32, HashMap<String, (u32, u32)>)> {
        let mut r = Rd::new(d);
        if r.take(4)? != b"BSA\0" { return None; }
        let ver = r.u32()?;
        if ver != 104 && ver != 105 { return None; }
        let off = r.u32()? as usize;
        let flags = r.u32()?;
        let nd = r.u32()? as usize;
        let nf = r.u32()? as usize;
        if flags & 3 != 3 { return None; }
        r.p = off;
        let mut counts = Vec::with_capacity(nd.min(1 << 20));
        for _ in 0..nd {
            r.skip(8)?;
            counts.push(r.u32()? as usize);
            r.skip(if ver == 105 { 12 } else { 4 })?;
        }
        let mut ent: Vec<(usize, u32, u32)> = Vec::with_capacity(nf.min(1 << 22));
        let mut dirs = Vec::with_capacity(counts.len());
        for (i, c) in counts.iter().enumerate() {
            let l = r.u8()? as usize;
            dirs.push(norm(&crate::text(r.take(l)?)));
            for _ in 0..*c { r.skip(8)?; let s = r.u32()?; let o = r.u32()?; ent.push((i, s, o)); }
        }
        let mut files = HashMap::with_capacity(ent.len());
        for (di, s, o) in ent {
            let rest = d.get(r.p..)?;
            let n = rest.iter().position(|c| *c == 0)?;
            let name = crate::text(&rest[..n]).to_ascii_lowercase();
            r.p += n + 1;
            files.insert(if dirs[di].is_empty() { name } else { format!("{}\\{}", dirs[di], name) }, (s, o));
        }
        Some((ver, flags, files))
    }
    pub fn read(&self, key: &str) -> Option<Vec<u8>> {
        let (s, o) = *self.files.get(key)?;
        let comp = (self.flags & 4 != 0) != (s & 0x4000_0000 != 0);
        let mut b = self.map.get(o as usize..(o as usize).checked_add((s & 0x3fff_ffff) as usize)?)?;
        if self.flags & 0x100 != 0 { let l = *b.first()? as usize; b = b.get(1 + l..)?; }
        if !comp { return Some(b.to_vec()); }
        let n = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
        let mut out = Vec::with_capacity(n.min(1 << 26)); let most = (n as u64).clamp(1 << 24, 1 << 29); // the size is only a claim
        let body = &b[4..];
        if self.ver == 105 { lz4_flex::frame::FrameDecoder::new(body).take(most).read_to_end(&mut out).ok()?; }
        else { flate2::read::ZlibDecoder::new(body).take(most).read_to_end(&mut out).ok()?; }
        Some(out)
    }
}
