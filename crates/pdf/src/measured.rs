//! Stand-in faces with the advances the layout gave them.
//!
//! Text in a missing family that has PowerPoint's measured widths (Broadway, Stencil…) is laid out
//! with those widths and drawn with a stand-in face. Embedded as it is, the stand-in's own advances
//! (the PDF's `/W` widths) differ from the laid-out ones by a tenth of an em or more per glyph,
//! and the text positioning makes up the difference with gaps that PDF readers take for word
//! breaks ("Tex t"). [`stand_in`] returns a copy of the font file whose advances are the measured
//! widths and whose outlines sit where the layout centres them in those widths, so the embedded
//! widths match the layout and every glyph draws exactly where it did.

use std::collections::HashMap;

use deckcraft_fonts::{FontFace, MeasuredWidths};

use crate::instance::{table_checksum, u16_at, u32_at};

/// Most glyphs a rewritten `hmtx` covers (the format's own limit).
const MAX_GLYPHS: usize = u16::MAX as usize;

/// The advance, in font units at the face's location, each mapped glyph takes in text laid out
/// with `m`. A glyph two characters with different widths map to is left out (kept as it is).
pub(crate) fn advances(face: &FontFace, m: &MeasuredWidths) -> HashMap<u32, f64> {
    let mut out: HashMap<u32, Option<f64>> = HashMap::new();
    for (ch, gid) in face.chars() {
        if gid == 0 {
            continue;
        }
        let want = m.advance(ch, face.advance(gid));
        if !(want.is_finite() && want >= 0.0) {
            out.insert(gid, None);
            continue;
        }
        out.entry(gid)
            .and_modify(|w| {
                if w.is_some_and(|w| (w - want).abs() > 0.5) {
                    *w = None;
                }
            })
            .or_insert(Some(want));
    }
    out.into_iter().filter_map(|(g, w)| Some((g, w?))).collect()
}

/// What the variant changed for a glyph, in font units: its outline moved right by `shift`, and
/// it advances by `advance`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metric {
    pub shift: i32,
    pub advance: u16,
}

/// The changed glyphs of a stand-in variant.
pub(crate) type Metrics = HashMap<u32, Metric>;

/// The directory entry (its offset in `data`) of table `tag`.
fn dir_entry(data: &[u8], tag: &[u8; 4]) -> Option<usize> {
    let num_tables = usize::from(u16_at(data, 4)?);
    (0..num_tables).map(|i| 12 + i * 16).find(|&at| data.get(at..at + 4) == Some(tag.as_slice()))
}

/// The bytes of the table the directory entry at `dir` points at.
fn table_at(data: &[u8], dir: usize) -> Option<&[u8]> {
    let off = usize::try_from(u32_at(data, dir + 8)?).ok()?;
    let len = usize::try_from(u32_at(data, dir + 12)?).ok()?;
    data.get(off..off.checked_add(len)?)
}

fn i16_at(data: &[u8], at: usize) -> Option<i16> {
    u16_at(data, at).map(|v| v as i16)
}

fn push_i16(out: &mut Vec<u8>, v: i32) -> Option<()> {
    out.extend_from_slice(&i16::try_from(v).ok()?.to_be_bytes());
    Some(())
}

/// A simple glyph (`numberOfContours` ≥ 0) with every point moved right by `dx`. Points are stored
/// as deltas from the previous one, so only the first point's x changes; flags are written one per
/// point (without repeats) so that point's encoding can change size.
fn shift_simple(g: &[u8], dx: i32) -> Option<Vec<u8>> {
    let contours = usize::try_from(i16_at(g, 0)?).ok()?;
    let ends = 10;
    let points = match contours.checked_sub(1) {
        Some(last) => usize::from(u16_at(g, ends + last * 2)?).checked_add(1)?,
        None => 0,
    };
    let ilen_at = ends + contours * 2;
    let flags_at = ilen_at.checked_add(2)?.checked_add(usize::from(u16_at(g, ilen_at)?))?;
    let mut flags = Vec::with_capacity(points);
    let mut p = flags_at;
    while flags.len() < points {
        let f = *g.get(p)?;
        p += 1;
        let repeat = if f & 8 != 0 {
            p += 1;
            usize::from(*g.get(p - 1)?)
        } else {
            0
        };
        for _ in 0..=repeat {
            flags.push(f & !8);
        }
    }
    if flags.len() != points {
        return None;
    }
    let mut xs = Vec::with_capacity(points);
    for f in &flags {
        let len = if f & 2 != 0 {
            1
        } else if f & 16 != 0 {
            0
        } else {
            2
        };
        xs.push(g.get(p..p.checked_add(len)?)?);
        p += len;
    }
    let ys = g.get(p..)?;
    let mut out = Vec::with_capacity(g.len() + points + 2);
    out.extend_from_slice(g.get(0..2)?);
    push_i16(&mut out, i32::from(i16_at(g, 2)?) + dx)?;
    out.extend_from_slice(g.get(4..6)?);
    push_i16(&mut out, i32::from(i16_at(g, 6)?) + dx)?;
    out.extend_from_slice(g.get(8..flags_at)?);
    let (Some(&f0), Some(&x0)) = (flags.first(), xs.first()) else {
        // No points: only the (empty) box moves.
        out.extend_from_slice(g.get(flags_at..)?);
        return Some(out);
    };
    let old = if f0 & 2 != 0 {
        let v = i32::from(*x0.first()?);
        if f0 & 16 != 0 { v } else { -v }
    } else if f0 & 16 != 0 {
        0
    } else {
        i32::from(i16_at(x0, 0)?)
    };
    let new = old + dx;
    let base = f0 & !(2 | 16);
    let (f0, x0): (u8, Vec<u8>) = match new.unsigned_abs() {
        0 => (base | 16, vec![]),
        a @ 1..=255 => (base | 2 | if new > 0 { 16 } else { 0 }, vec![u8::try_from(a).ok()?]),
        _ => (base, i16::try_from(new).ok()?.to_be_bytes().to_vec()),
    };
    out.push(f0);
    out.extend(flags.iter().skip(1));
    out.extend_from_slice(&x0);
    for x in xs.iter().skip(1) {
        out.extend_from_slice(x);
    }
    out.extend_from_slice(ys);
    Some(out)
}

/// A composite glyph moved right by `dx` whose components are moved by `shift(component)`: each
/// component's offset makes up the difference, through the component's own transform. None for a
/// component placed by matching points or with a scaled offset when anything would move.
fn shift_composite(g: &[u8], dx: i32, shift: &dyn Fn(u32) -> i32) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(g.len() + 16);
    out.extend_from_slice(g.get(0..2)?);
    push_i16(&mut out, i32::from(i16_at(g, 2)?) + dx)?;
    out.extend_from_slice(g.get(4..6)?);
    push_i16(&mut out, i32::from(i16_at(g, 6)?) + dx)?;
    out.extend_from_slice(g.get(8..10)?);
    let mut p = 10;
    loop {
        let flags = u16_at(g, p)?;
        let component = u16_at(g, p + 2)?;
        p += 4;
        let words = flags & 1 != 0;
        let xy = flags & 2 != 0;
        let (a1, a2) = if words {
            p += 4;
            (i32::from(i16_at(g, p - 4)?), i32::from(i16_at(g, p - 2)?))
        } else {
            p += 2;
            let (b1, b2) = (*g.get(p - 2)?, *g.get(p - 1)?);
            if xy { (i32::from(b1 as i8), i32::from(b2 as i8)) } else { (i32::from(b1), i32::from(b2)) }
        };
        let tlen = if flags & 8 != 0 {
            2
        } else if flags & 0x40 != 0 {
            4
        } else if flags & 0x80 != 0 {
            8
        } else {
            0
        };
        let transform = g.get(p..p.checked_add(tlen)?)?;
        p += tlen;
        let f2 = |at: usize| i16_at(transform, at).map(|v| f64::from(v) / 16384.0);
        // Where the component's own shift (dc, 0) lands after its transform.
        let (xx, yx) = match tlen {
            2 | 4 => (f2(0)?, 0.0),
            8 => (f2(0)?, f2(2)?),
            _ => (1.0, 0.0),
        };
        let dc = f64::from(shift(u32::from(component)));
        let (mx, my) = ((f64::from(dx) - xx * dc).round() as i32, (-yx * dc).round() as i32);
        let moves = mx != 0 || my != 0;
        if moves && (!xy || (flags & 0x800 != 0 && tlen > 0)) {
            return None;
        }
        out.extend_from_slice(&(flags | 1).to_be_bytes());
        out.extend_from_slice(&component.to_be_bytes());
        if xy {
            push_i16(&mut out, a1 + mx)?;
            push_i16(&mut out, a2 + my)?;
        } else {
            out.extend_from_slice(&u16::try_from(a1).ok()?.to_be_bytes());
            out.extend_from_slice(&u16::try_from(a2).ok()?.to_be_bytes());
        }
        out.extend_from_slice(transform);
        if flags & 0x20 == 0 {
            break;
        }
    }
    // Instructions after the last component, as they are.
    out.extend_from_slice(g.get(p..)?);
    Some(out)
}

/// `glyf` and a long-format `loca` with glyph `g`'s outline moved right by `shift(g)` font units.
fn shifted_glyf(glyf: &[u8], loca: &[u8], long: bool, glyphs: usize, shift: &dyn Fn(u32) -> i32) -> Option<(Vec<u8>, Vec<u8>)> {
    let at =
        |g: usize| -> Option<usize> { if long { usize::try_from(u32_at(loca, g * 4)?).ok() } else { Some(usize::from(u16_at(loca, g * 2)?) * 2) } };
    let mut new_glyf = Vec::new();
    new_glyf.try_reserve(glyf.len().checked_add(glyf.len() / 4)?).ok()?;
    let mut new_loca = Vec::new();
    new_loca.try_reserve_exact(glyphs.checked_add(1)?.checked_mul(4)?).ok()?;
    for g in 0..glyphs {
        new_loca.extend_from_slice(&u32::try_from(new_glyf.len()).ok()?.to_be_bytes());
        let (a, b) = (at(g)?, at(g + 1)?);
        let data = glyf.get(a..b.max(a))?;
        let gid = u32::try_from(g).ok()?;
        let dx = shift(gid);
        let composite = i16_at(data, 0).is_some_and(|n| n < 0);
        let moved = if data.is_empty() {
            None
        } else if composite {
            Some(shift_composite(data, dx, shift)?)
        } else if dx != 0 {
            Some(shift_simple(data, dx)?)
        } else {
            None
        };
        new_glyf.extend_from_slice(moved.as_deref().unwrap_or(data));
        new_glyf.resize(new_glyf.len().next_multiple_of(4), 0);
    }
    new_loca.extend_from_slice(&u32::try_from(new_glyf.len()).ok()?.to_be_bytes());
    Some((new_glyf, new_loca))
}

/// A copy of the single-font file `data` in which each glyph in `metrics` has its outline moved
/// right by its `shift` and advances by its `advance` (font units). `glyf`, `loca`, `head`, `hhea`
/// and `hmtx` are rewritten (every glyph gets its own horizontal metric), appended to the file,
/// and the table directory points at them. None for a collection, a font without TrueType
/// outlines, or tables that don't read.
pub(crate) fn with_metrics(data: &[u8], index: u32, metrics: &Metrics) -> Option<Vec<u8>> {
    if index != 0 || data.get(0..4)? == b"ttcf" {
        return None;
    }
    let dirs = [b"head", b"hhea", b"hmtx", b"maxp", b"glyf", b"loca"].map(|t| dir_entry(data, t));
    let [Some(head_dir), Some(hhea_dir), Some(hmtx_dir), Some(maxp_dir), Some(glyf_dir), Some(loca_dir)] = dirs else { return None };
    let (head, hhea, hmtx) = (table_at(data, head_dir)?, table_at(data, hhea_dir)?, table_at(data, hmtx_dir)?);
    let (maxp, glyf, loca) = (table_at(data, maxp_dir)?, table_at(data, glyf_dir)?, table_at(data, loca_dir)?);
    let glyphs = usize::from(u16_at(maxp, 4)?).min(MAX_GLYPHS);
    let long_metrics = usize::from(u16_at(hhea, 34)?);
    if long_metrics == 0 || long_metrics > glyphs || hhea.len() < 36 || head.len() < 54 {
        return None;
    }
    let last = u16_at(hmtx, (long_metrics - 1) * 4)?;
    let shift = |g: u32| metrics.get(&g).map_or(0, |m| m.shift);
    let (new_glyf, new_loca) = shifted_glyf(glyf, loca, i16_at(head, 50)? != 0, glyphs, &shift)?;
    let mut new_hmtx = Vec::new();
    new_hmtx.try_reserve_exact(glyphs.checked_mul(4)?).ok()?;
    let mut widest = 0u16;
    for g in 0..glyphs {
        let (adv, lsb) = if g < long_metrics {
            (u16_at(hmtx, g * 4)?, i16_at(hmtx, g * 4 + 2)?)
        } else {
            // Short metrics take the last long advance; a truncated table keeps a zero bearing.
            (last, i16_at(hmtx, long_metrics * 4 + (g - long_metrics) * 2).unwrap_or(0))
        };
        let (adv, lsb) = match u32::try_from(g).ok().and_then(|g| metrics.get(&g)) {
            Some(m) => (m.advance, i16::try_from(i32::from(lsb) + m.shift).ok()?),
            None => (adv, lsb),
        };
        widest = widest.max(adv);
        new_hmtx.extend_from_slice(&adv.to_be_bytes());
        new_hmtx.extend_from_slice(&lsb.to_be_bytes());
    }
    let mut new_hhea = hhea.to_vec();
    new_hhea.get_mut(10..12)?.copy_from_slice(&widest.to_be_bytes());
    new_hhea.get_mut(34..36)?.copy_from_slice(&u16::try_from(glyphs).ok()?.to_be_bytes());
    let mut new_head = head.to_vec();
    new_head.get_mut(50..52)?.copy_from_slice(&1u16.to_be_bytes());
    let tables = [(head_dir, new_head), (hhea_dir, new_hhea), (hmtx_dir, new_hmtx), (glyf_dir, new_glyf), (loca_dir, new_loca)];
    let extra = tables.iter().try_fold(0usize, |n, (_, t)| n.checked_add(t.len())?.checked_add(4))?;
    let mut out = Vec::new();
    out.try_reserve_exact(data.len().checked_add(extra)?.checked_add(4)?).ok()?;
    out.extend_from_slice(data);
    for (dir, bytes) in &tables {
        out.resize(out.len().next_multiple_of(4), 0);
        let at = u32::try_from(out.len()).ok()?;
        let len = u32::try_from(bytes.len()).ok()?;
        out.extend_from_slice(bytes);
        for (pos, value) in [(dir + 4, table_checksum(bytes)), (dir + 8, at), (dir + 12, len)] {
            out.get_mut(pos..pos + 4)?.copy_from_slice(&value.to_be_bytes());
        }
    }
    out.resize(out.len().next_multiple_of(4), 0);
    Some(out)
}

/// A copy of `face`'s font file (`data`, `index`: the face's own or a renamed instance of it) in
/// which each mapped glyph advances by the width text laid out with `m` gives it, with its
/// outline moved right by half the difference: the layout centres the stand-in's glyph in that
/// width, so the glyph draws where it did while its origin is where the layout's cell starts.
/// The changes are additive, so a variable font's instance moves by the same amounts.
pub(crate) fn stand_in(face: &FontFace, data: &[u8], index: u32, m: &MeasuredWidths) -> Option<(Vec<u8>, Metrics)> {
    let hmtx = table_at(data, dir_entry(data, b"hmtx")?)?;
    let hhea = table_at(data, dir_entry(data, b"hhea")?)?;
    let long_metrics = usize::from(u16_at(hhea, 34)?).checked_sub(1)?;
    let stored = |g: usize| u16_at(hmtx, g.min(long_metrics) * 4);
    let mut metrics = Metrics::new();
    for (g, want) in advances(face, m) {
        let delta = want - face.advance(g);
        let Some(adv) = stored(usize::try_from(g).ok()?) else { continue };
        let advance = (f64::from(adv) + delta).round();
        if !(delta.is_finite() && (0.0..=f64::from(u16::MAX)).contains(&advance)) {
            continue;
        }
        metrics.insert(g, Metric { shift: (delta / 2.0).round() as i32, advance: advance as u16 });
    }
    Some((with_metrics(data, index, &metrics)?, metrics))
}

/// Each glyph's pen position (x, in the run's points) and advance (em) when `run` is drawn with a
/// font whose changed glyphs are `metrics`: a moved glyph's origin sits its shift to the left of
/// where it draws.
pub(crate) fn pen(run: &deckcraft_text::GlyphRun, metrics: Option<&Metrics>) -> Vec<(f64, f64)> {
    let upem = run.face.upem.max(1.0);
    let metric = |g: u32| metrics.and_then(|m| m.get(&g));
    let origin = |g: &(u32, f64, f64)| g.1 - metric(g.0).map_or(0.0, |m| f64::from(m.shift)) * run.size / upem;
    run.glyphs
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            let x = origin(g);
            let adv = match run.glyphs.get(gi + 1) {
                Some(n) => (origin(n) - x) / run.size,
                None => metric(g.0).map_or_else(|| run.face.advance(g.0), |m| f64::from(m.advance)) / upem,
            };
            (x, adv)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simple glyph's points (absolute) and its box, decoded as the `glyf` format describes.
    fn points(g: &[u8]) -> (Vec<(i32, i32)>, [i32; 4]) {
        let n = |at| i32::from(i16_at(g, at).unwrap_or(0));
        let contours = usize::try_from(n(0)).unwrap_or(0);
        let count = usize::from(u16_at(g, 10 + (contours - 1) * 2).unwrap_or(0)) + 1;
        let mut p = 12 + contours * 2 + usize::from(u16_at(g, 10 + contours * 2).unwrap_or(0));
        let mut flags = vec![];
        while flags.len() < count {
            let f = g[p];
            p += 1;
            let r = if f & 8 != 0 {
                p += 1;
                g[p - 1]
            } else {
                0
            };
            flags.extend(std::iter::repeat_n(f, usize::from(r) + 1));
        }
        let mut read = |short: u8, same: u8, f: u8| -> i32 {
            if f & short != 0 {
                p += 1;
                let v = i32::from(g[p - 1]);
                if f & same != 0 { v } else { -v }
            } else if f & same != 0 {
                0
            } else {
                p += 2;
                i32::from(i16_at(g, p - 2).unwrap_or(0))
            }
        };
        let xs: Vec<i32> = flags.iter().map(|f| read(2, 16, *f)).collect();
        let ys: Vec<i32> = flags.iter().map(|f| read(4, 32, *f)).collect();
        let (mut x, mut y) = (0, 0);
        let pts = xs.iter().zip(&ys).map(|(dx, dy)| {
            x += dx;
            y += dy;
            (x, y)
        });
        (pts.collect(), [n(2), n(4), n(6), n(8)])
    }

    /// One contour of three points: the first x a word, then repeated short flags.
    fn triangle() -> Vec<u8> {
        let mut g = vec![];
        for v in [1i16, 300, 0, 900, 700, 2] {
            g.extend_from_slice(&v.to_be_bytes());
        }
        g.extend_from_slice(&0u16.to_be_bytes()); // no instructions
        // Point 0: x word, y same (0). Points 1–2: x short positive, y short positive, repeated once.
        g.extend_from_slice(&[0x20 | 0x01, 0x02 | 0x04 | 0x10 | 0x20 | 0x01 | 0x08, 1]);
        g.extend_from_slice(&300i16.to_be_bytes());
        g.extend_from_slice(&[200, 100, 200, 100]);
        g
    }

    #[test]
    fn a_simple_glyph_moves_every_point() {
        let g = triangle();
        let (before, bbox) = points(&g);
        assert_eq!(before, vec![(300, 0), (500, 200), (600, 300)]);
        for dx in [-400, -300, -45, 0, 12, 600] {
            let moved = shift_simple(&g, dx).unwrap_or_default();
            let (after, b) = points(&moved);
            assert_eq!(after, before.iter().map(|(x, y)| (x + dx, *y)).collect::<Vec<_>>(), "dx {dx}");
            assert_eq!(b, [bbox[0] + dx, bbox[1], bbox[2] + dx, bbox[3]]);
        }
    }

    #[test]
    fn a_composite_offsets_make_up_for_its_components() {
        // Two components: glyph 3 at (10, 20) as bytes, glyph 4 at (−300, 5) as words, scaled ×2.
        let mut g = vec![];
        for v in [-1i16, 0, 0, 500, 700] {
            g.extend_from_slice(&v.to_be_bytes());
        }
        g.extend_from_slice(&(0x02u16 | 0x20).to_be_bytes());
        g.extend_from_slice(&3u16.to_be_bytes());
        g.extend_from_slice(&[10, 20]);
        g.extend_from_slice(&(0x01u16 | 0x02 | 0x08).to_be_bytes());
        g.extend_from_slice(&4u16.to_be_bytes());
        for v in [-300i16, 5, 0x7FFF] {
            g.extend_from_slice(&v.to_be_bytes());
        }
        let shift = |c: u32| match c {
            3 => 40,
            4 => 10,
            _ => 0,
        };
        let out = shift_composite(&g, 25, &shift).unwrap_or_default();
        assert_eq!(i16_at(&out, 2), Some(25), "the box moves with the glyph");
        assert_eq!(i16_at(&out, 6), Some(525));
        // First component: words now, offset 10 + 25 − 40.
        assert_eq!(u16_at(&out, 10), Some(0x02 | 0x20 | 0x01));
        assert_eq!((i16_at(&out, 14), i16_at(&out, 16)), (Some(-5), Some(20)));
        // Second: its shift doubles through the ×2 scale: −300 + 25 − 20.
        assert_eq!((i16_at(&out, 22), i16_at(&out, 24)), (Some(-295), Some(5)));
        assert_eq!(out.len(), g.len() + 2);
        // Point-matched placement can't follow a move.
        let mut matched = g.clone();
        matched[11] &= !0x02;
        assert!(shift_composite(&matched, 25, &shift).is_none());
    }

    #[test]
    fn damaged_glyphs_and_fonts_are_refused_without_panicking() {
        let g = triangle();
        for len in 0..g.len() {
            let _ = shift_simple(&g[..len], 30);
            let _ = shift_composite(&g[..len], 30, &|_| 5);
        }
        assert!(with_metrics(&[], 0, &Metrics::new()).is_none());
        assert!(with_metrics(b"ttcf\0\0\0\0", 0, &Metrics::new()).is_none());
        assert!(with_metrics(&[0, 1, 0, 0, 0xFF, 0xFF], 0, &Metrics::new()).is_none());
    }
}
