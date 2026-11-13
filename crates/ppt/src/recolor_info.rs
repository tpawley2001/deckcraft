//! RecolorInfoAtom (0x0FE7): a picture's or OLE preview's recolouring, from PowerPoint's Recolor Picture
//! dialog, applied to metafile pictures on import.
//!
//! Layout (read from PowerPoint 97-2003 files): a 12-byte header (flags, colour entry count, fill entry
//! count, 6 unused bytes), then 44-byte entries, colour entries first. Each entry: u16 flags (bit 0 = this
//! entry recolours), the `to` colour as three u16 whose high bytes are r, g, b, 4 unknown bytes, the
//! `from` colour in the same encoding, 26 unused bytes. Colour entries apply to every pen, brush and text
//! colour of the metafile, fill entries to brush colours only.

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

fn entry(b: &[u8]) -> Option<RecolorEntry> {
    Some(RecolorEntry { apply: u16_at(b, 0)? & 1 != 0, to: wide_rgb(b, 2)?, from: wide_rgb(b, 12)? })
}

impl RecolorInfo {
    /// Parse the atom body (without its record header); None when it is too short.
    pub(crate) fn parse(body: &[u8]) -> Option<RecolorInfo> {
        let n_colors = usize::from(u16_at(body, 2)?);
        let n_fills = usize::from(u16_at(body, 4)?);
        let need = n_colors.checked_add(n_fills)?.checked_mul(ENTRY)?.checked_add(HEADER)?;
        let entries = body.get(HEADER..need)?;
        let mut all = entries.as_chunks::<ENTRY>().0.iter().map(|c| entry(c));
        let colors = all.by_ref().take(n_colors).collect::<Option<Vec<_>>>()?;
        let fills = all.collect::<Option<Vec<_>>>()?;
        Some(RecolorInfo { colors, fills })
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

/// `wmf` with its pen, brush and text colours recoloured; None when nothing changed.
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
            0x0209 => Some((params, false)),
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

/// `emf` with its pen, brush and text colours recoloured; None when nothing changed.
pub(crate) fn recolor_emf(emf: &[u8], info: &RecolorInfo) -> Option<Vec<u8>> {
    let mut at = 0usize;
    let mut out = emf.to_vec();
    let mut changed = false;
    while let (Some(kind), Some(size)) = (u32_at(emf, at), at.checked_add(4).and_then(|p| u32_at(emf, p))) {
        let len = usize::try_from(size).ok()?;
        if len < 8 || len % 4 != 0 {
            break;
        }
        // Offsets of the colour from the record start: EMR_SETTEXTCOLOR, EMR_CREATEPEN (ihPen, LogPen
        // style and width), EMR_CREATEBRUSHINDIRECT (ihBrush, LogBrush style), EMR_EXTCREATEPEN (ihPen,
        // bitmap offsets and sizes, LogPenEx style, width and brush style).
        let target = match kind {
            24 => Some((8, false)),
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
