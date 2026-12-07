//! Password-protected presentations. PowerPoint wraps an encrypted `.pptx` in a Compound File
//! Binary (CFB/OLE2) container holding `EncryptionInfo` and `EncryptedPackage` streams
//! (ECMA-376 / [MS-OFFCRYPTO]) instead of a zip. The container's directory is read by the shared
//! `craft-cfb` crate, which bounds every chain and falls back to a UTF-16 name search when a
//! damaged file's directory cannot be followed.

use craft_cfb::{DIFSECT, ENDOFCHAIN as END_OF_CHAIN, FATSECT, FREESECT, MAXREGSECT as MAX_REG_SECT, SIGNATURE};

/// DIFAT sectors followed at most.
const MAX_DIFAT_SECTORS: usize = 1024;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    let s = b.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([*s.first()?, *s.get(1)?]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?]))
}

/// Stream names that mark an encrypted (password-protected) OOXML package.
const ENCRYPTED_STREAMS: [&str; 2] = ["EncryptedPackage", "EncryptionInfo"];

/// Directory entries read at most: 1024 directory sectors of 512 bytes, as before the move to
/// `craft-cfb`, so a hostile directory chain stays cheap.
const MAX_DIR_ENTRIES: usize = 4096;

fn limits() -> craft_cfb::Limits {
    craft_cfb::Limits { max_dir_entries: MAX_DIR_ENTRIES, ..craft_cfb::Limits::default() }
}

/// Whether `bytes` is a compound file holding an encryption stream.
pub(crate) fn is_encrypted(bytes: &[u8]) -> bool {
    let limits = limits();
    ENCRYPTED_STREAMS.iter().any(|name| craft_cfb::has_entry_named(bytes, name, &limits))
}

/// Directory entry type of a stream object ([MS-CFB] 2.6.1).
const STREAM_OBJECT: u8 = 2;
/// "No entry" in the directory tree (NOSTREAM).
const NO_STREAM: u32 = 0xFFFF_FFFF;
/// Streams larger than this are refused (the format allows more, a presentation never needs it).
const MAX_STREAM: u64 = 1 << 30;

/// One directory entry ([MS-CFB] 2.6).
struct DirEntry {
    name: String,
    kind: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: u64,
}

/// A parsed compound file: the FAT, the mini FAT and the directory, all bounds-checked.
/// Implemented from Microsoft's public [MS-CFB] specification; the streams it holds are the
/// encryption descriptors MS-OFFCRYPTO reads.
pub(crate) struct Compound<'a> {
    bytes: &'a [u8],
    sector_size: usize,
    mini_sector_size: usize,
    mini_cutoff: u64,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    entries: Vec<DirEntry>,
}

impl<'a> Compound<'a> {
    /// Parses the header, FAT, mini FAT and directory. Errors on anything that can't be followed.
    pub(crate) fn open(b: &'a [u8]) -> Result<Compound<'a>, String> {
        let bad = |m: &str| format!("damaged compound file: {m}");
        if !b.starts_with(&SIGNATURE) {
            return Err(bad("missing signature"));
        }
        let major = u16_at(b, 26).ok_or_else(|| bad("truncated header"))?;
        let shift = u16_at(b, 30).ok_or_else(|| bad("truncated header"))?;
        if shift != 9 && shift != 12 {
            return Err(bad("unsupported sector size"));
        }
        let mini_shift = u16_at(b, 32).ok_or_else(|| bad("truncated header"))?;
        if mini_shift != 6 {
            return Err(bad("unsupported mini sector size"));
        }
        let sector_size = 1usize << shift;
        let per = sector_size / 4;
        // Sectors that physically exist after the header sector: every chain is bounded by it.
        let sectors = (b.len() / sector_size).saturating_sub(1);
        let sector = |id: u32| -> Option<&[u8]> {
            let start = (id as usize).checked_add(1)?.checked_mul(sector_size)?;
            b.get(start..start.checked_add(sector_size)?)
        };
        // DIFAT: 109 FAT sector ids in the header, then chained DIFAT sectors.
        let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32_at(b, 76 + i * 4)).filter(|&s| s < MAX_REG_SECT).collect();
        let mut next = u32_at(b, 68).ok_or_else(|| bad("truncated header"))?;
        let mut hops = 0usize;
        while next < MAX_REG_SECT {
            hops += 1;
            if hops > sectors.min(MAX_DIFAT_SECTORS * 64) {
                return Err(bad("DIFAT chain loops"));
            }
            let s = sector(next).ok_or_else(|| bad("DIFAT sector out of range"))?;
            fat_sectors.extend((0..per - 1).filter_map(|i| u32_at(s, i * 4)).filter(|&x| x < MAX_REG_SECT));
            next = u32_at(s, (per - 1) * 4).ok_or_else(|| bad("truncated DIFAT sector"))?;
        }
        if fat_sectors.len() > sectors {
            return Err(bad("more FAT sectors than the file holds"));
        }
        let mut fat = Vec::with_capacity(fat_sectors.len().saturating_mul(per));
        for id in fat_sectors {
            let s = sector(id).ok_or_else(|| bad("FAT sector out of range"))?;
            fat.extend((0..per).filter_map(|i| u32_at(s, i * 4)));
        }
        let mut cf = Compound { bytes: b, sector_size, mini_sector_size: 64, mini_cutoff: 4096, fat, mini_fat: vec![], entries: vec![] };
        if let Some(c) = u32_at(b, 56) {
            cf.mini_cutoff = u64::from(c);
        }
        // Directory.
        let dir_start = u32_at(b, 48).ok_or_else(|| bad("truncated header"))?;
        let dir = cf.read_chain(dir_start, u64::MAX)?;
        for e in dir.as_chunks::<128>().0 {
            let len = usize::from(u16_at(e, 64).unwrap_or(0)).min(64);
            let units: Vec<u16> = (0..len.saturating_sub(2) / 2).filter_map(|i| u16_at(e, i * 2)).collect();
            let mut size = u32_at(e, 120).map(u64::from).unwrap_or(0);
            if major >= 4 {
                size |= u64::from(u32_at(e, 124).unwrap_or(0)) << 32;
            }
            cf.entries.push(DirEntry {
                name: String::from_utf16_lossy(&units),
                kind: e.get(66).copied().unwrap_or(0),
                left: u32_at(e, 68).unwrap_or(NO_STREAM),
                right: u32_at(e, 72).unwrap_or(NO_STREAM),
                child: u32_at(e, 76).unwrap_or(NO_STREAM),
                start: u32_at(e, 116).unwrap_or(END_OF_CHAIN),
                size,
            });
        }
        if cf.entries.first().is_none_or(|r| r.kind != 5) {
            return Err(bad("missing root entry"));
        }
        // Mini FAT.
        let mini_start = u32_at(b, 60).ok_or_else(|| bad("truncated header"))?;
        if mini_start < MAX_REG_SECT {
            let raw = cf.read_chain(mini_start, u64::MAX)?;
            cf.mini_fat = (0..raw.len() / 4).filter_map(|i| u32_at(&raw, i * 4)).collect();
        }
        Ok(cf)
    }

    /// Follows a FAT chain from `start`, reading at most `limit` bytes. A chain longer than the
    /// FAT (so a cycle) or pointing outside the file is an error. The file may end inside the
    /// chain's last sector (some writers don't pad it, and PowerPoint opens those files): that
    /// sector reads short, and the caller checks the stream's declared size against what was read.
    fn read_chain(&self, start: u32, limit: u64) -> Result<Vec<u8>, String> {
        let limit = usize::try_from(limit.min(MAX_STREAM)).unwrap_or(usize::MAX);
        let mut out = Vec::new();
        let mut id = start;
        let mut seen = vec![false; self.fat.len()];
        let mut cut = false;
        while id != END_OF_CHAIN && out.len() < limit {
            if cut {
                return Err("damaged compound file: sector out of range (the file may be truncated)".into());
            }
            if id >= MAX_REG_SECT {
                return Err("damaged compound file: broken sector chain".into());
            }
            match seen.get_mut(id as usize) {
                Some(v) if !*v => *v = true,
                Some(_) => return Err("damaged compound file: sector chain loops".into()),
                None => return Err("damaged compound file: sector missing from the FAT".into()),
            }
            let start = (id as usize).checked_add(1).and_then(|i| i.checked_mul(self.sector_size));
            let s = start
                .and_then(|s| self.bytes.get(s..s.checked_add(self.sector_size)?.min(self.bytes.len())))
                .ok_or("damaged compound file: sector out of range (the file may be truncated)")?;
            cut = s.len() < self.sector_size;
            out.extend_from_slice(s);
            id = *self.fat.get(id as usize).ok_or("damaged compound file: sector missing from the FAT")?;
        }
        Ok(out)
    }

    /// Follows a mini FAT chain inside the mini stream container. Like `read_chain`, the
    /// container may end inside the chain's last mini sector.
    fn read_mini_chain(&self, container: &[u8], start: u32, limit: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut id = start;
        let mut seen = vec![false; self.mini_fat.len()];
        let mut cut = false;
        while id != END_OF_CHAIN && out.len() < limit {
            if cut {
                return Err("damaged compound file: mini sector out of range".into());
            }
            if id >= MAX_REG_SECT {
                return Err("damaged compound file: broken mini sector chain".into());
            }
            match seen.get_mut(id as usize) {
                Some(v) if !*v => *v = true,
                Some(_) => return Err("damaged compound file: mini sector chain loops".into()),
                None => return Err("damaged compound file: mini sector missing from the mini FAT".into()),
            }
            let at = (id as usize).checked_mul(self.mini_sector_size);
            let s = at
                .and_then(|a| container.get(a..a.checked_add(self.mini_sector_size)?.min(container.len())))
                .ok_or("damaged compound file: mini sector out of range")?;
            cut = s.len() < self.mini_sector_size;
            out.extend_from_slice(s);
            id = *self.mini_fat.get(id as usize).ok_or("damaged compound file: mini sector missing from the mini FAT")?;
        }
        Ok(out)
    }

    /// The directory entry of the stream called `name` (case-insensitive) directly under the
    /// root storage.
    fn root_entry(&self, name: &str) -> Result<Option<&DirEntry>, String> {
        let Some(root) = self.entries.first() else { return Ok(None) };
        // Walk the root's children (a red-black tree through left/right siblings), bounded.
        let mut stack = vec![root.child];
        let mut seen = 0usize;
        while let Some(i) = stack.pop() {
            if i == NO_STREAM {
                continue;
            }
            seen += 1;
            if seen > self.entries.len() {
                return Err("damaged compound file: directory tree loops".into());
            }
            let Some(e) = self.entries.get(i as usize) else { continue };
            if e.kind == STREAM_OBJECT && e.name.eq_ignore_ascii_case(name) {
                return Ok(Some(e));
            }
            stack.push(e.left);
            stack.push(e.right);
        }
        Ok(None)
    }

    /// The contents of the stream called `name` (case-insensitive), refused when larger than `cap`.
    /// A stream is untrusted input: its declared size is a number from the file.
    pub(crate) fn root_stream_capped(&self, name: &str, cap: u64) -> Result<Option<Vec<u8>>, String> {
        let Some(root) = self.entries.first() else { return Ok(None) };
        let Some(e) = self.root_entry(name)? else { return Ok(None) };
        let cap = cap.min(MAX_STREAM);
        if e.size > cap {
            return Err(format!("the {name} stream is larger than the {cap}-byte limit"));
        }
        let size = usize::try_from(e.size).map_err(|_| "stream too large".to_string())?;
        let mut data = if e.size < self.mini_cutoff {
            let container = self.read_chain(root.start, root.size)?;
            self.read_mini_chain(&container, e.start, size)?
        } else {
            self.read_chain(e.start, e.size)?
        };
        if data.len() < size {
            return Err("damaged compound file: a stream is shorter than its declared size (the file may be truncated)".into());
        }
        data.truncate(size);
        Ok(Some(data))
    }
}

// -------------------------------------------------------------------------------------------------
// Writing ([MS-CFB] version 3: 512-byte sectors, 64-byte mini sectors, 4096-byte mini stream cutoff).

const W_SECTOR: usize = 512;
const W_MINI: usize = 64;
const W_CUTOFF: usize = 4096;
/// Sector ids per FAT sector.
const W_PER: usize = W_SECTOR / 4;
/// FAT sector ids the header holds; the rest go in DIFAT sectors of 127 ids and a next pointer.
const HEADER_DIFAT: usize = 109;
const ROOT_OBJECT: u8 = 5;
const STORAGE_OBJECT: u8 = 1;
const RED: u8 = 0;
const BLACK: u8 = 1;

struct WNode<'a> {
    name: String,
    kind: u8,
    data: &'a [u8],
    children: Vec<usize>,
    left: u32,
    right: u32,
    color: u8,
    start: u32,
}

fn sectors_for(bytes: usize, size: usize) -> usize {
    bytes.div_ceil(size)
}

/// `count` contiguous sectors from `start`, chained in `fat`.
fn chain(fat: &mut [u32], start: usize, count: usize) {
    for i in 0..count {
        let next = if i + 1 == count { END_OF_CHAIN } else { (start + i + 1) as u32 };
        if let Some(slot) = fat.get_mut(start + i) {
            *slot = next;
        }
    }
}

/// Link `sorted` (children in sibling order) as a balanced binary search tree coloured as a valid
/// red-black tree (§2.6.4): every node black except the deepest level of a tree that is not full.
/// Returns the subtree's root.
fn link_siblings(nodes: &mut [WNode<'_>], sorted: &[usize], depth: u32, red_depth: Option<u32>) -> u32 {
    if sorted.is_empty() {
        return NO_STREAM;
    }
    let mid = sorted.len() / 2;
    let left = link_siblings(nodes, sorted.get(..mid).unwrap_or(&[]), depth + 1, red_depth);
    let right = link_siblings(nodes, sorted.get(mid + 1..).unwrap_or(&[]), depth + 1, red_depth);
    let Some(&id) = sorted.get(mid) else { return NO_STREAM };
    if let Some(n) = nodes.get_mut(id) {
        n.left = left;
        n.right = right;
        n.color = if red_depth == Some(depth) { RED } else { BLACK };
    }
    id as u32
}

/// The root, storages and streams for `streams`' paths, each node listing its children.
fn entry_tree<'a>(streams: &[(&str, &'a [u8])]) -> Result<Vec<WNode<'a>>, String> {
    let mut nodes = vec![WNode {
        name: "Root Entry".into(),
        kind: ROOT_OBJECT,
        data: &[],
        children: vec![],
        left: NO_STREAM,
        right: NO_STREAM,
        color: BLACK,
        start: END_OF_CHAIN,
    }];
    for (path, data) in streams {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let mut cur = 0usize;
        for (k, part) in parts.iter().enumerate() {
            craft_cfb::validate_name(part).map_err(|e| e.to_string())?;
            let last = k + 1 == parts.len();
            let existing = nodes
                .get(cur)
                .and_then(|n| n.children.iter().copied().find(|&c| nodes.get(c).is_some_and(|x| craft_cfb::compare_names(&x.name, part).is_eq())));
            cur = match existing {
                Some(c) if !last && nodes.get(c).is_some_and(|x| x.kind == STORAGE_OBJECT) => c,
                Some(_) => return Err(format!("duplicate compound file entry {path:?}")),
                None => {
                    let id = nodes.len();
                    let kind = if last { STREAM_OBJECT } else { STORAGE_OBJECT };
                    let data: &[u8] = if last { data } else { &[] };
                    nodes.push(WNode {
                        name: (*part).into(),
                        kind,
                        data,
                        children: vec![],
                        left: NO_STREAM,
                        right: NO_STREAM,
                        color: BLACK,
                        start: END_OF_CHAIN,
                    });
                    if let Some(parent) = nodes.get_mut(cur) {
                        parent.children.push(id);
                    }
                    id
                }
            };
        }
    }
    Ok(nodes)
}

/// Replace each node's child list by the root of its children's sibling tree (§2.6.4).
fn link_all_siblings(nodes: &mut [WNode<'_>]) {
    for parent in 0..nodes.len() {
        let mut kids = nodes.get(parent).map(|n| n.children.clone()).unwrap_or_default();
        kids.sort_by(|&a, &b| match (nodes.get(a), nodes.get(b)) {
            (Some(x), Some(y)) => craft_cfb::compare_names(&x.name, &y.name),
            _ => std::cmp::Ordering::Equal,
        });
        let n = kids.len();
        let max_depth = if n == 0 { 0 } else { usize::BITS - 1 - n.leading_zeros() };
        let full = n.checked_add(1).is_some_and(usize::is_power_of_two);
        let red_depth = (!full && max_depth > 0).then_some(max_depth);
        let top = link_siblings(nodes, &kids, 0, red_depth);
        if let Some(p) = nodes.get_mut(parent) {
            p.children = vec![top as usize];
        }
    }
}

/// A compound file holding `streams`: `(path, contents)` pairs, the path `/`-separated below the
/// root (storages on the way are created). Layout: header, FAT, DIFAT, directory, mini FAT, mini
/// stream, then the streams of 4096 bytes or more in the order given, each contiguous.
pub(crate) fn write_compound(streams: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut nodes = entry_tree(streams)?;

    // Mini stream: every stream under the cutoff, in 64-byte mini sectors.
    let mut mini_fat: Vec<u32> = Vec::new();
    for n in nodes.iter_mut().filter(|n| n.kind == STREAM_OBJECT && n.data.len() < W_CUTOFF) {
        let count = sectors_for(n.data.len(), W_MINI);
        if count > 0 {
            n.start = mini_fat.len() as u32;
            let start = mini_fat.len();
            mini_fat.resize(start + count, 0);
            chain(&mut mini_fat, start, count);
        }
    }
    let mini_bytes = mini_fat.len() * W_MINI;

    let n_dir = sectors_for(nodes.len() * 128, W_SECTOR);
    let n_minifat = sectors_for(mini_fat.len() * 4, W_SECTOR);
    let n_ministream = sectors_for(mini_bytes, W_SECTOR);
    let big: Vec<usize> = (0..nodes.len()).filter(|&i| nodes.get(i).is_some_and(|n| n.kind == STREAM_OBJECT && n.data.len() >= W_CUTOFF)).collect();
    let n_big: usize = big.iter().filter_map(|&i| nodes.get(i)).map(|n| sectors_for(n.data.len(), W_SECTOR)).sum();
    let rest = n_dir + n_minifat + n_ministream + n_big;

    // The FAT covers itself and the DIFAT: grow both until they agree.
    let (mut n_fat, mut n_difat) = (0usize, 0usize);
    loop {
        let fat = sectors_for(n_fat + n_difat + rest, W_PER);
        let difat = sectors_for(fat.saturating_sub(HEADER_DIFAT), W_PER - 1);
        if (fat, difat) == (n_fat, n_difat) {
            break;
        }
        (n_fat, n_difat) = (fat, difat);
    }
    let total = n_fat + n_difat + rest;
    if total >= MAX_REG_SECT as usize {
        return Err("too large for a compound file".into());
    }

    let difat_start = n_fat;
    let dir_start = difat_start + n_difat;
    let minifat_start = dir_start + n_dir;
    let ministream_start = minifat_start + n_minifat;
    let mut next = ministream_start + n_ministream;

    let mut fat = vec![FREESECT; n_fat * W_PER];
    for slot in fat.iter_mut().take(n_fat) {
        *slot = FATSECT;
    }
    for slot in fat.iter_mut().skip(difat_start).take(n_difat) {
        *slot = DIFSECT;
    }
    chain(&mut fat, dir_start, n_dir);
    chain(&mut fat, minifat_start, n_minifat);
    chain(&mut fat, ministream_start, n_ministream);
    for &i in &big {
        let Some(n) = nodes.get_mut(i) else { continue };
        let count = sectors_for(n.data.len(), W_SECTOR);
        n.start = next as u32;
        chain(&mut fat, next, count);
        next += count;
    }
    if let Some(root) = nodes.first_mut()
        && n_ministream > 0
    {
        root.start = ministream_start as u32;
    }

    link_all_siblings(&mut nodes);

    // Header (§2.2).
    let mut out = Vec::with_capacity((total + 1) * W_SECTOR);
    out.extend_from_slice(&SIGNATURE);
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(&0x003Eu16.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&0xFFFEu16.to_le_bytes());
    out.extend_from_slice(&9u16.to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&[0; 6]);
    out.extend_from_slice(&0u32.to_le_bytes()); // directory sectors: 0 in version 3
    out.extend_from_slice(&(n_fat as u32).to_le_bytes());
    out.extend_from_slice(&(dir_start as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(W_CUTOFF as u32).to_le_bytes());
    out.extend_from_slice(&(if n_minifat > 0 { minifat_start as u32 } else { END_OF_CHAIN }).to_le_bytes());
    out.extend_from_slice(&(n_minifat as u32).to_le_bytes());
    out.extend_from_slice(&(if n_difat > 0 { difat_start as u32 } else { END_OF_CHAIN }).to_le_bytes());
    out.extend_from_slice(&(n_difat as u32).to_le_bytes());
    for i in 0..HEADER_DIFAT {
        out.extend_from_slice(&(if i < n_fat { i as u32 } else { FREESECT }).to_le_bytes());
    }

    // FAT, then DIFAT sectors (127 FAT sector ids and the next DIFAT sector each).
    for v in &fat {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut extra = (HEADER_DIFAT..n_fat).map(|i| i as u32);
    for d in 0..n_difat {
        for _ in 0..W_PER - 1 {
            out.extend_from_slice(&extra.next().unwrap_or(FREESECT).to_le_bytes());
        }
        let next = if d + 1 == n_difat { END_OF_CHAIN } else { (difat_start + d + 1) as u32 };
        out.extend_from_slice(&next.to_le_bytes());
    }

    write_directory(&mut out, &nodes, n_dir, mini_bytes);

    // Mini FAT, mini stream, then the large streams.
    for v in &mini_fat {
        out.extend_from_slice(&v.to_le_bytes());
    }
    pad_to(&mut out, W_SECTOR, FREESECT);
    for n in nodes.iter().filter(|n| n.kind == STREAM_OBJECT && n.data.len() < W_CUTOFF) {
        out.extend_from_slice(n.data);
        pad_to(&mut out, W_MINI, 0);
    }
    pad_to(&mut out, W_SECTOR, 0);
    for &i in &big {
        if let Some(n) = nodes.get(i) {
            out.extend_from_slice(n.data);
            pad_to(&mut out, W_SECTOR, 0);
        }
    }
    Ok(out)
}

/// The directory entries (§2.6), padded to `n_dir` sectors with unused entries.
fn write_directory(out: &mut Vec<u8>, nodes: &[WNode<'_>], n_dir: usize, mini_bytes: usize) {
    for n in nodes {
        let units: Vec<u16> = n.name.encode_utf16().collect();
        let mut name = [0u8; 64];
        for (slot, u) in name.as_chunks_mut::<2>().0.iter_mut().zip(&units) {
            slot.copy_from_slice(&u.to_le_bytes());
        }
        out.extend_from_slice(&name);
        out.extend_from_slice(&(((units.len() + 1) * 2) as u16).to_le_bytes());
        out.push(n.kind);
        out.push(n.color);
        out.extend_from_slice(&n.left.to_le_bytes());
        out.extend_from_slice(&n.right.to_le_bytes());
        out.extend_from_slice(&n.children.first().map_or(NO_STREAM, |&c| c as u32).to_le_bytes());
        out.extend_from_slice(&[0; 16 + 4 + 8 + 8]); // class id, state bits, creation and modified times
        out.extend_from_slice(&n.start.to_le_bytes());
        let size = match n.kind {
            ROOT_OBJECT => mini_bytes as u64,
            STREAM_OBJECT => n.data.len() as u64,
            _ => 0,
        };
        out.extend_from_slice(&size.to_le_bytes());
    }
    for _ in nodes.len()..n_dir * W_SECTOR / 128 {
        out.extend_from_slice(&[0; 64 + 4]);
        out.extend_from_slice(&[0xFF; 12]);
        out.extend_from_slice(&[0; 48]);
    }
}

/// Pad `out` to a multiple of `size` with `fill` (a little-endian u32 pattern, or zero bytes).
fn pad_to(out: &mut Vec<u8>, size: usize, fill: u32) {
    let bytes = fill.to_le_bytes();
    let mut k = 0usize;
    while !out.len().is_multiple_of(size) {
        out.push(bytes.get(k % 4).copied().unwrap_or(0));
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// A minimal valid compound file (512-byte sectors: FAT at sector 0, directory at sector 1)
    /// whose directory holds a root entry plus the given stream names.
    fn build(streams: &[&str]) -> Vec<u8> {
        let mut b = vec![0u8; 512 * 3];
        b[..8].copy_from_slice(&SIGNATURE);
        b[24..26].copy_from_slice(&0x3Eu16.to_le_bytes()); // minor version
        b[26..28].copy_from_slice(&3u16.to_le_bytes()); // major version
        b[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes()); // byte order
        b[30..32].copy_from_slice(&9u16.to_le_bytes()); // sector shift
        b[32..34].copy_from_slice(&6u16.to_le_bytes()); // mini sector shift
        b[44..48].copy_from_slice(&1u32.to_le_bytes()); // FAT sectors
        b[48..52].copy_from_slice(&1u32.to_le_bytes()); // first directory sector
        b[56..60].copy_from_slice(&4096u32.to_le_bytes()); // mini stream cutoff
        b[60..64].copy_from_slice(&END_OF_CHAIN.to_le_bytes()); // no mini FAT
        b[68..72].copy_from_slice(&END_OF_CHAIN.to_le_bytes()); // no DIFAT sectors
        for i in 0..109 {
            b[76 + i * 4..80 + i * 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        }
        b[76..80].copy_from_slice(&0u32.to_le_bytes()); // FAT lives in sector 0
        // FAT (sector 0, at byte 512): sector 0 is a FAT sector, sector 1 ends its chain.
        for i in 0..128 {
            b[512 + i * 4..516 + i * 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        }
        b[512..516].copy_from_slice(&0xFFFF_FFFDu32.to_le_bytes());
        b[516..520].copy_from_slice(&END_OF_CHAIN.to_le_bytes());
        // Directory (sector 1, at byte 1024).
        for (k, name) in std::iter::once("Root Entry").chain(streams.iter().copied()).take(4).enumerate() {
            let e = 1024 + k * 128;
            let units: Vec<u16> = name.encode_utf16().take(31).collect();
            for (i, u) in units.iter().enumerate() {
                b[e + i * 2..e + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
            }
            b[e + 64..e + 66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
            b[e + 66] = if k == 0 { 5 } else { 2 };
        }
        b
    }

    #[test]
    fn reads_directory_names() {
        let b = build(&["EncryptionInfo", "EncryptedPackage"]);
        assert_eq!(craft_cfb::directory_names(&b, &limits()), Some(vec!["Root Entry".into(), "EncryptionInfo".into(), "EncryptedPackage".into()]));
        assert!(is_encrypted(&b));
        // A PowerPoint 97-2003 .ppt is a compound file too, without the encryption streams.
        assert!(!is_encrypted(&build(&["PowerPoint Document", "Current User"])));
        assert!(!is_encrypted(b"PK\x03\x04"));
    }

    #[test]
    fn hostile_headers_never_panic() {
        let mut b = build(&["PowerPoint Document"]);
        for at in [30usize, 48, 68, 76, 512, 516, 1024 + 64] {
            for v in [0u32, 1, 7, 0xFFFF_FFFA, 0xFFFF_FFFF, 0x7FFF_FFFF] {
                let mut c = b.clone();
                c[at..at + 4].copy_from_slice(&v.to_le_bytes());
                let _ = is_encrypted(&c);
                for cut in [0usize, 8, 100, 600, 1100] {
                    let _ = is_encrypted(&c[..cut.min(c.len())]);
                }
            }
        }
        // A directory chain that loops back on itself stops at the bound.
        b[516..520].copy_from_slice(&1u32.to_le_bytes());
        assert!(!is_encrypted(&b));
    }

    /// The agile reader: an encrypted fixture's two streams read back through the local reader.
    #[test]
    fn an_encrypted_fixture_reads_through_the_compound_reader() {
        let bytes = include_bytes!("../tests/fixtures/agile-aes256-sha512.pptx");
        let cf = Compound::open(bytes).expect("the fixture is a compound file");
        let info = cf.root_stream_capped("EncryptionInfo", MAX_STREAM).expect("stream reads").expect("EncryptionInfo is present");
        assert!(!info.is_empty());
        let package = cf.root_stream_capped("EncryptedPackage", bytes.len() as u64).expect("stream reads").expect("EncryptedPackage is present");
        assert!(!package.is_empty());
        assert!(cf.root_stream_capped("Nope", MAX_STREAM).expect("an absent stream is not an error").is_none());
        // Detection and the reader agree about the same file.
        assert!(is_encrypted(bytes));
    }

    /// A truncated container is refused, never panicked on: the file came from outside.
    #[test]
    fn a_truncated_container_is_an_error() {
        let bytes = include_bytes!("../tests/fixtures/agile-aes256-sha512.pptx");
        assert!(Compound::open(&bytes[..1000]).is_err());
        assert!(Compound::open(b"PK\x03\x04").is_err());
        assert!(Compound::open(&[]).is_err());
    }

    /// #346: opening a password-protected presentation says so instead of failing as an unknown
    /// file; since #435 the same call also names the deck for the password dialog.
    #[test]
    fn a_password_protected_presentation_is_named_as_such() {
        let locked = build(&["EncryptionInfo", "EncryptedPackage"]);
        let err = deckcraft_engine::cmd::file::open_presentation("Locked.pptx", &locked).unwrap_err().to_string();
        assert!(err.contains("Locked.pptx: this file is password-protected"), "{err}");
        let ppt = build(&["PowerPoint Document", "Current User"]);
        let err = deckcraft_engine::cmd::file::open_presentation("Old.ppt", &ppt).unwrap_err().to_string();
        assert!(!err.contains("password"), "{err}");
        assert!(err.contains("legacy binary PowerPoint"), "{err}");
    }

    /// The writer's files read back through both readers, nested storages and the mini stream
    /// included, and a stream large enough to need more than one FAT sector.
    #[test]
    fn a_written_compound_file_reads_back() {
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let small = b"small stream".to_vec();
        let file = write_compound(&[("\u{6}Store/Inner/Leaf", &small[..]), ("Big", &big[..]), ("Small", &small[..])]).expect("writes");
        let cf = Compound::open(&file).expect("our reader opens it");
        assert_eq!(cf.root_stream_capped("Big", MAX_STREAM).expect("reads"), Some(big.clone()));
        assert_eq!(cf.root_stream_capped("Small", MAX_STREAM).expect("reads"), Some(small.clone()));
        let other = craft_cfb::CompoundFile::open(&file).expect("craft-cfb opens it");
        assert_eq!(other.read_path("\u{6}Store/Inner/Leaf").expect("nested stream"), small);
        assert_eq!(other.read_path("Big").expect("big stream"), big);
        assert!(write_compound(&[("A", &small[..]), ("a", &small[..])]).is_err(), "names compare case-insensitively");
    }
}
