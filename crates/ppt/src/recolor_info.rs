//! RecolorInfoAtom (0x0FE7): a picture's or OLE preview's recolouring, from PowerPoint's Recolor Picture
//! dialog, applied to metafile pictures on import.
//!
//! Layout ([MS-PPT] RecolorInfoAtom / RecolorEntry): a 12-byte header (flags, colour entry count, fill
//! entry count, 6 unused bytes), then 44-byte entries, colour entries first. Each entry: u16 flags (bit 0
//! = this entry recolours), `toColor` as three u16 whose high bytes are r, g, b, the u8 `toIndex` (below
//! 8: the destination is that entry of the containing sheet's colour scheme and `toColor` is ignored), an
//! unused byte (often junk), then the variant: u16 type and the `from` colour in the same encoding as
//! `toColor`. Colour entries apply to every pen, brush, text and background colour of the metafile, fill
//! entries to brush colours only.

/// One recolour entry: when `apply`, every colour equal to `from` becomes `to` (RGB).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RecolorEntry {
    pub apply: bool,
    pub from: [u8; 3],
    pub to: [u8; 3],
}

/// The parsed atom: colour entries (all metafile colours) and fill entries (brush colours only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RecolorInfo {
    pub colors: Vec<RecolorEntry>,
    pub fills: Vec<RecolorEntry>,
}

const HEADER: usize = 12;
const ENTRY: usize = 44;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    let s = b.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([*s.first()?, *s.get(1)?]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?]))
}

/// Three 16-bit channels at `at`, each 8-bit value in the high byte.
fn wide_rgb(b: &[u8], at: usize) -> Option<[u8; 3]> {
    let c = |i: usize| u16_at(b, at.checked_add(i * 2)?).map(|v| v.to_be_bytes()[0]);
    Some([c(0)?, c(1)?, c(2)?])
}

/// One entry as stored: its `toColor` entry plus the `toIndex` colour-scheme destination, when below 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StoredEntry {
    pub entry: RecolorEntry,
    pub to_index: Option<u8>,
}

impl StoredEntry {
    /// The entry with its destination taken from `scheme` when `to_index` names a scheme colour.
    fn resolve(&self, scheme: &[[u8; 3]; 8]) -> RecolorEntry {
        let to = self.to_index.and_then(|i| scheme.get(usize::from(i)).copied()).unwrap_or(self.entry.to);
        RecolorEntry { to, ..self.entry }
    }
}

/// The atom as stored, before scheme destinations are resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RecolorAtom {
    pub colors: Vec<StoredEntry>,
    pub fills: Vec<StoredEntry>,
}

fn entry(b: &[u8]) -> Option<StoredEntry> {
    // toIndex is the single byte at 8; byte 9 is unused and real files leave junk there.
    let index = *b.get(8)?;
    Some(StoredEntry {
        entry: RecolorEntry { apply: u16_at(b, 0)? & 1 != 0, to: wide_rgb(b, 2)?, from: wide_rgb(b, 12)? },
        to_index: (index < 8).then_some(index),
    })
}

impl RecolorAtom {
    /// Parse the atom body (without its record header); None when it is too short.
    pub(crate) fn parse(body: &[u8]) -> Option<RecolorAtom> {
        let n_colors = usize::from(u16_at(body, 2)?);
        let n_fills = usize::from(u16_at(body, 4)?);
        let need = n_colors.checked_add(n_fills)?.checked_mul(ENTRY)?.checked_add(HEADER)?;
        let entries = body.get(HEADER..need)?;
        let mut all = entries.as_chunks::<ENTRY>().0.iter().map(|c| entry(c));
        let colors = all.by_ref().take(n_colors).collect::<Option<Vec<_>>>()?;
        let fills = all.collect::<Option<Vec<_>>>()?;
        Some(RecolorAtom { colors, fills })
    }

    /// The recolouring with every scheme destination taken from `scheme` (the containing slide's,
    /// master's, notes page's or handout's eight scheme colours, in RGB).
    pub(crate) fn resolve(&self, scheme: &[[u8; 3]; 8]) -> RecolorInfo {
        let r = |v: &[StoredEntry]| v.iter().map(|e| e.resolve(scheme)).collect();
        RecolorInfo { colors: r(&self.colors), fills: r(&self.fills) }
    }
}

impl RecolorInfo {
    /// Parse the atom body (without its record header) taking every destination from `toColor`, as if
    /// no entry named a scheme colour; None when it is too short.
    #[cfg(test)]
    pub(crate) fn parse(body: &[u8]) -> Option<RecolorInfo> {
        let a = RecolorAtom::parse(body)?;
        let plain = |v: &[StoredEntry]| v.iter().map(|e| e.entry).collect();
        Some(RecolorInfo { colors: plain(&a.colors), fills: plain(&a.fills) })
    }

    /// The new colour for `rgb`; `brush` also consults the fill entries.
    fn map(&self, rgb: [u8; 3], brush: bool) -> Option<[u8; 3]> {
        let fills = if brush { self.fills.as_slice() } else { &[] };
        self.colors.iter().chain(fills).find(|e| e.apply && e.from == rgb).map(|e| e.to)
    }
}

/// Recolour the COLORREF ([MS-WMF] 2.2.2.8: r, g, b, reserved) at `at`; true when it changed.
/// A palette-index COLORREF (reserved byte 0x01) names no RGB and is left alone.
fn recolor_ref(out: &mut [u8], at: usize, info: &RecolorInfo, brush: bool) -> bool {
    let Some(end) = at.checked_add(4) else { return false };
    let Some(c) = out.get_mut(at..end) else { return false };
    let (Some(&r), Some(&g), Some(&b), Some(&kind)) = (c.first(), c.get(1), c.get(2), c.get(3)) else { return false };
    if kind == 1 {
        return false;
    }
    match info.map([r, g, b], brush) {
        Some(to) if to != [r, g, b] => {
            for (dst, src) in c.iter_mut().zip(to) {
                *dst = src;
            }
            true
        }
        _ => false,
    }
}

/// `wmf` with its pen, brush, text and background colours recoloured; None when nothing changed.
pub(crate) fn recolor_wmf(wmf: &[u8], info: &RecolorInfo) -> Option<Vec<u8>> {
    let mut at: usize = if u32_at(wmf, 0)? == 0x9AC6_CDD7 { 22 } else { 0 };
    // META_HEADER: HeaderSize (in 16-bit words) at offset 2.
    let header_words = usize::from(u16_at(wmf, at.checked_add(2)?)?).max(9);
    at = at.checked_add(header_words.checked_mul(2)?)?;
    let mut out = wmf.to_vec();
    let mut changed = false;
    while let (Some(words), Some(func)) = (u32_at(wmf, at), at.checked_add(4).and_then(|p| u16_at(wmf, p))) {
        let len = usize::try_from(words).ok()?.checked_mul(2)?;
        if len < 6 || func == 0 {
            break;
        }
        let params = at.checked_add(6)?;
        let target = match func {
            // META_SETBKCOLOR, META_SETTEXTCOLOR: the COLORREF is the first parameter.
            0x0201 | 0x0209 => Some((params, false)),
            0x02FA => Some((params.checked_add(6)?, false)),
            0x02FC => Some((params.checked_add(2)?, true)),
            _ => None,
        };
        let end = at.checked_add(len)?;
        if let Some((pos, brush)) = target
            && pos.checked_add(4).is_some_and(|p| p <= end)
        {
            changed |= recolor_ref(&mut out, pos, info, brush);
        }
        at = end;
    }
    changed.then_some(out)
}

/// `emf` with its pen, brush, text and background colours recoloured; None when nothing changed.
pub(crate) fn recolor_emf(emf: &[u8], info: &RecolorInfo) -> Option<Vec<u8>> {
    let mut at = 0usize;
    let mut out = emf.to_vec();
    let mut changed = false;
    while let (Some(kind), Some(size)) = (u32_at(emf, at), at.checked_add(4).and_then(|p| u32_at(emf, p))) {
        let len = usize::try_from(size).ok()?;
        if len < 8 || len % 4 != 0 {
            break;
        }
        // Offsets of the colour from the record start: EMR_SETTEXTCOLOR and EMR_SETBKCOLOR, EMR_CREATEPEN (ihPen, LogPen
        // style and width), EMR_CREATEBRUSHINDIRECT (ihBrush, LogBrush style), EMR_EXTCREATEPEN (ihPen,
        // bitmap offsets and sizes, LogPenEx style, width and brush style).
        let target = match kind {
            24 | 25 => Some((8, false)),
            38 => Some((24, false)),
            39 => Some((16, true)),
            95 => Some((40, false)),
            _ => None,
        };
        let end = at.checked_add(len)?;
        if let Some((off, brush)) = target
            && let Some(pos) = at.checked_add(off)
            && pos.checked_add(4).is_some_and(|p| p <= end)
        {
            changed |= recolor_ref(&mut out, pos, info, brush);
        }
        if kind == 14 {
            break;
        }
        at = end;
    }
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn body(index: u8, junk: u8) -> Vec<u8> {
        let mut e = vec![1, 0, 0, 0xFF, 0, 0x33, 0, 0x00, index, junk, 0, 0];
        e.extend([0u8; 6]);
        e.resize(ENTRY, 0);
        let mut b = vec![1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        b.extend(e);
        b
    }

    #[test]
    fn to_index_is_the_byte_at_8_and_byte_9_is_ignored() {
        for junk in [0x00, 0x01, 0x50, 0x75] {
            let a = RecolorAtom::parse(&body(3, junk)).unwrap();
            assert_eq!(a.colors[0].to_index, Some(3), "junk {junk:#x}");
            assert_eq!(a.colors[0].entry.to, [0xFF, 0x33, 0x00]);
        }
        assert_eq!(RecolorAtom::parse(&body(0, 0x50)).unwrap().colors[0].to_index, Some(0));
        assert_eq!(RecolorAtom::parse(&body(8, 0x01)).unwrap().colors[0].to_index, None);
        assert_eq!(RecolorAtom::parse(&body(0xFF, 0)).unwrap().colors[0].to_index, None);
    }

    #[test]
    fn resolve_takes_scheme_entries_below_8_and_to_color_otherwise() {
        let mut scheme = [[0u8; 3]; 8];
        scheme[0] = [0xFF, 0xFF, 0xFF];
        scheme[3] = [0x1F, 0x49, 0x7D];
        let to = |i| RecolorAtom::parse(&body(i, 0x75)).unwrap().resolve(&scheme).colors[0].to;
        assert_eq!(to(0), [0xFF, 0xFF, 0xFF]);
        assert_eq!(to(3), [0x1F, 0x49, 0x7D]);
        assert_eq!(to(8), [0xFF, 0x33, 0x00]);
    }

    #[test]
    fn set_bk_color_is_recoloured_in_wmf_and_emf() {
        let info = RecolorInfo { colors: vec![RecolorEntry { apply: true, from: [0, 0, 0], to: [255, 51, 0] }], fills: vec![] };
        // META_HEADER (9 words), META_SETBKCOLOR black, META_EOF.
        let mut wmf = vec![1, 0, 9, 0, 0, 3, 17, 0, 0, 0, 1, 0, 5, 0, 0, 0, 0, 0];
        wmf.extend([5, 0, 0, 0, 0x01, 0x02, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0]);
        let got = recolor_wmf(&wmf, &info).unwrap();
        assert_eq!(got[24..28], [255, 51, 0, 0]);
        // EMR_HEADER (minimal), EMR_SETBKCOLOR black (palette-relative), EMR_EOF.
        let mut emf = vec![1, 0, 0, 0, 8, 0, 0, 0];
        emf.extend([25, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 2]);
        emf.extend([14, 0, 0, 0, 8, 0, 0, 0]);
        let got = recolor_emf(&emf, &info).unwrap();
        assert_eq!(got[16..20], [255, 51, 0, 2]);
    }

    #[test]
    fn palette_index_colorref_is_left_alone() {
        let info = RecolorInfo { colors: vec![RecolorEntry { apply: true, from: [0, 0, 0], to: [255, 51, 0] }], fills: vec![] };
        let emf = [vec![25, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 1], vec![14, 0, 0, 0, 8, 0, 0, 0]].concat();
        assert_eq!(recolor_emf(&emf, &info), None);
    }
}
