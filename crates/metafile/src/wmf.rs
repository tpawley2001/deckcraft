//! WMF reader (MS-WMF). A file is an optional 22-byte placeable header, a 9-word standard header, then
//! records of (size in 16-bit words, function, parameters). Parameters are read at byte 6 of each record.

use std::sync::Arc;

use crate::bytes::Bytes;
use crate::canvas::{BS_HATCHED, Brush, Canvas, LogFont, Obj, Pen, palette_entries};
use crate::dib;
use crate::geom::{self, ArcKind, P};
use crate::text::{ETO_CLIPPED, ETO_OPAQUE, Font, MAX_CHARS, decode_bytes};
use crate::{Error, Frame, MAX_PATH_OPS};

const PLACEABLE_KEY: u32 = 0x9AC6_CDD7;
const DEFAULT_INCH: f64 = 1440.0;
/// A placeable WMF plays into a target sized in points; brushes are laid out in 96-dpi pixels.
const PT_PER_PX: f64 = 72.0 / 96.0;
/// [MS-WMF] 2.1.1.16 MapMode: the mode a player selects before it plays a plain WMF.
const MM_ANISOTROPIC: u32 = 8;
/// [MS-WMF] 2.1.1.16 MapMode: MM_TEXT, one logical unit per device unit.
const MM_TEXT: u16 = 1;
/// Narrowest cosmetic pen at a placeable WMF's natural size, in points (PowerPoint's PDF export).
const COSMETIC_PEN_MIN_PT: f64 = 0.14;

pub(crate) fn is_wmf(b: Bytes) -> bool {
    if b.u32(0) == Some(PLACEABLE_KEY) {
        return true;
    }
    matches!(b.u16(0), Some(1 | 2)) && b.u16(2) == Some(9) && matches!(b.u16(4), Some(0x100 | 0x300))
}

/// Reads all records. Returns the drawing state and the picture frame, or an error when no record
/// could be read at all.
pub(crate) fn parse(input: Bytes) -> Result<(Canvas, Option<Frame>), Error> {
    let placeable = input.u32(0) == Some(PLACEABLE_KEY);
    // Placeable bounds: logical corners (left, top, right, bottom) and their size in points.
    let (hdr, bounds) = if placeable {
        let [l, t, r, b] = [6, 8, 10, 12].map(|o| input.i16(o).map(f64::from));
        let (Some(l), Some(t), Some(r), Some(b)) = (l, t, r, b) else { return Err(Error::BadHeader) };
        let inch = input.u16(14).filter(|v| *v > 0).map_or(DEFAULT_INCH, f64::from);
        let (w, h) = (r - l, b - t);
        let bounds = (w > 0.0 && h > 0.0).then_some(([l, t, r, b], (w * 72.0 / inch, h * 72.0 / inch)));
        (22, bounds)
    } else {
        (0, None)
    };
    let hsize = input.u16(hdr + 2).ok_or(Error::BadHeader)? as usize;
    if hsize < 9 {
        return Err(Error::BadHeader);
    }
    let mut pos = hdr.checked_add(hsize.checked_mul(2).ok_or(Error::BadHeader)?).ok_or(Error::BadHeader)?;
    // Played into a target like Word does: the placeable bounds are the first window, the target (the
    // picture size) the viewport. A plain WMF's target is its first window.
    let mut cv = Canvas::new();
    if let Some((c, size)) = bounds {
        cv.play_into(Some([c[0], c[1], c[2] - c[0], c[3] - c[1]]), size);
        // The player's viewport is the natural size in whole 96-dpi pixels, so viewport scales
        // truncate to whole pixels (measured on PowerPoint). Unscaled drawing keeps the exact size.
        cv.viewport_px = Some(PT_PER_PX);
        cv.set_clip_surface([0.0, 0.0, size.0, size.1]);
        cv.pattern_px = PT_PER_PX;
    } else {
        // A player selects MM_ANISOTROPIC before it plays a plain WMF, so a file that never sets a map
        // mode maps its signed window onto the target: a negative extent mirrors that axis
        // ([MS-WMF] 2.1.1.16). META_SETMAPMODE still replaces it.
        cv.set_map_mode(MM_ANISOTROPIC);
    }
    let mut player_viewport = bounds.is_some();
    // The mapping a plain WMF's drawing was played in. Many writers wrap the whole file in SaveDC ...
    // RestoreDC, and that final restore pops the state saved before the window was set, so the frame
    // comes from the mapping as it was before each RestoreDC, not from the state after the last record.
    let mut frame_map = cv.map;
    // The mapping in effect at the last drawing record: mapping records after the drawing do not
    // move the frame. `frame_map` above stays the frame of a file that never draws.
    let mut draw_map = None;
    // The latched player viewport is the frame; a nested picture that scales the viewport later
    // does not change it.
    let mut latched_ve = None;
    // The window origin when a viewport scale latched the player viewport before any drawing: the
    // nested picture's own window origin, set after it, does not shift it (measured on PowerPoint).
    let mut nested_from = None;
    // Whether a SaveDC played after that scale. A file that then sets its window origin again, in
    // that later saved state and before drawing, places the nested picture itself: the normal
    // mapping applies and the nested origin shifts the drawing (measured on PowerPoint, Office
    // 97-2003 logos whose nested window is exactly the drawing's bounds).
    let mut saved_after_scale = false;
    // Whether the file asked for an intersect clip. META_INTERSECTCLIPRECT draws nothing and clips
    // nothing, but a file that sends one before its viewport scale still places its picture the way
    // a clipped file does.
    let mut clip_requested = false;
    let mut parsed = 0usize;
    while !cv.full() {
        let (Some(words), Some(func)) = (input.u32(pos), pos.checked_add(4).and_then(|o| input.u16(o))) else { break };
        let Some(len) = (words as usize).checked_mul(2).filter(|l| *l >= 6) else { break };
        let Some(rec) = input.slice(pos, len) else { break };
        if func == 0 {
            break;
        }
        // The player viewport is the window in effect when the first drawing record plays, so
        // placeholder extents and the state records between them do not count.
        let drawing = draws(func);
        if drawing && !player_viewport && latch_player_viewport(&mut cv) {
            player_viewport = true;
            frame_map = cv.map;
            latched_ve = Some(cv.map.viewport_ext());
        }
        // ScaleViewportExt and OffsetViewportOrg act on the viewport the player set up, so a file that
        // uses them before drawing plays into the window it set before them ([MS-WMF] 2.3.5.15,
        // 2.3.5.17), not into the nested window that follows.
        if matches!(func, 0x0412 | 0x0211) && !player_viewport && latch_player_viewport(&mut cv) {
            player_viewport = true;
            frame_map = cv.map;
            latched_ve = Some(cv.map.viewport_ext());
            // A file that clipped before the scale has already fixed where its picture sits on the
            // player viewport, and its later window plays through the normal mapping: the origin
            // shifts the drawing (measured on PowerPoint, a .ppt master blend).
            if func == 0x0412 && !cv.has_clip() && !clip_requested {
                nested_from = Some(cv.map.window_org());
            }
        }
        if nested_from.is_some() {
            match func {
                0x001E => saved_after_scale = true,
                0x020B if saved_after_scale => nested_from = None,
                _ => {}
            }
        }
        if drawing && let Some(from) = nested_from.take() {
            cv.keep_window_origin(from);
        }
        clip_requested |= func == 0x0416;
        record(&mut cv, func, Bytes(rec));
        if drawing {
            draw_map = Some((cv.map, cv.viewport_set));
        } else if func != 0x0127 {
            frame_map = cv.map;
        }
        parsed += 1;
        let Some(next) = pos.checked_add(len) else { break };
        pos = next;
    }
    if parsed == 0 {
        return Err(Error::NoRecords);
    }
    // A file that only sets up its mapping plays into its last window.
    if !player_viewport && latch_player_viewport(&mut cv) {
        player_viewport = true;
        frame_map = cv.map;
        latched_ve = Some(cv.map.viewport_ext());
    }
    // Whether the file set its own viewport, as of the last drawing record.
    let mut viewport_set = cv.viewport_set;
    if let Some((m, v)) = draw_map {
        frame_map = m;
        viewport_set = v;
    }
    let frame = match bounds {
        // Played into its target: the frame is the target.
        Some((_, size)) if !viewport_set && frame_map.uses_extents() => Some(Frame { rect: [0.0, 0.0, size.0, size.1], size: Some(size) }),
        // The file set its own viewport, so the drawing is in its device units and the logical bounds
        // go through the final mapping.
        Some((c, size)) => {
            let (a, b) = (frame_map.device((c[0], c[1])), frame_map.device((c[2], c[3])));
            let rect = [a.0.min(b.0), a.1.min(b.1), (b.0 - a.0).abs(), (b.1 - a.1).abs()];
            (rect[2] > 0.0 && rect[3] > 0.0).then_some(Frame { rect, size: Some(size) })
        }
        None if player_viewport && !viewport_set && frame_map.uses_extents() => {
            let ve = latched_ve.unwrap_or(frame_map.viewport_ext());
            Some(Frame { rect: [0.0, 0.0, ve.0, ve.1], size: None })
        }
        None if cv.window_set => Some(Frame { rect: frame_map.window_rect(), size: None }),
        None => None,
    };
    Ok((cv, frame))
}

/// Whether a record puts marks on the page: the drawing records of [MS-WMF] 2.3.3 and the bitmap
/// records of [MS-WMF] 2.3.1. State, object, clipping and mapping records (2.3.4, 2.3.5) do not.
fn draws(func: u16) -> bool {
    matches!(
        func,
        // Lines, shapes and arcs.
        0x0213 | 0x0325 | 0x0324 | 0x0538 | 0x041B | 0x061C | 0x0418 | 0x0817 | 0x081A | 0x0830
        // Text.
        | 0x0521 | 0x0A32
        // Fills, regions and pixels.
        | 0x0419 | 0x0548 | 0x0228 | 0x0429 | 0x012A | 0x012B | 0x041F | 0x061D
        // Bitmaps.
        | 0x0922 | 0x0B23 | 0x0940 | 0x0B41 | 0x0D33 | 0x0F43
    )
}

/// Plays a plain WMF into its current window when the file set a window but no viewport of its own.
/// Returns whether the viewport is now latched.
fn latch_player_viewport(cv: &mut Canvas) -> bool {
    if !cv.window_set || cv.viewport_set {
        return false;
    }
    let we = cv.map.window_ext();
    let before = cv.map.viewport_ext();
    cv.play_into(None, (we.0.abs(), we.1.abs()));
    cv.rescale_clips(before, cv.map.viewport_ext());
    cv.play_saved_into_viewport();
    true
}

fn record(cv: &mut Canvas, func: u16, r: Bytes) {
    if cv.full() {
        return;
    }
    let _ = match func {
        0x0103 => r.u16(6).map(|m| cv.set_map_mode(u32::from(m))),
        0x0106 => r.u16(6).map(|m| cv.set_polyfill(u32::from(m))),
        0x0104 => r.u16(6).map(|m| cv.set_rop2(u32::from(m))),
        // Y is stored before X in these records.
        0x020B => xy16(r, 6).map(|p| cv.set_window_org(p)),
        0x020C => xy16(r, 6).map(|p| cv.set_window_ext(p)),
        0x020D => xy16(r, 6).map(|p| cv.set_viewport_org(p)),
        0x020E => xy16(r, 6).map(|p| cv.set_viewport_ext(p)),
        // Scale records: yDenom, yNum, xDenom, xNum. Offset records: yOffset, xOffset.
        0x0412 => scale16(r).map(|(n, d)| cv.scale_viewport_ext(n, d)),
        0x0410 => scale16(r).map(|(n, d)| cv.scale_window_ext(n, d)),
        0x020F => xy16(r, 6).map(|p| cv.offset_window_org(p)),
        0x0211 => xy16(r, 6).map(|p| cv.offset_viewport_org(p)),
        0x001E => {
            cv.save_dc();
            Some(())
        }
        0x0127 => r.i16(6).map(|n| cv.restore_dc(i32::from(n))),
        0x0214 => xy16(r, 6).map(|p| cv.move_to(p)),
        0x0213 => xy16(r, 6).map(|p| cv.line_to(p)),
        0x0325 => counted_points(r).map(|pts| cv.poly(&pts, false, false, true)),
        0x0324 => counted_points(r).map(|pts| cv.poly(&pts, true, true, true)),
        0x0538 => polypolygon(r).map(|ops| cv.shape(&ops, true, true)),
        0x041B => rect16(r, 6).map(exclusive).map(|[l, t, rr, b]| cv.shape(&geom::rect(l, t, rr, b), true, true)),
        0x061C => {
            let [ew, eh] = [r.i16(8), r.i16(6)];
            let (Some(ew), Some(eh)) = (ew, eh) else { return };
            rect16(r, 10).map(|[l, t, rr, b]| {
                cv.shape(&geom::round_rect(l, t, rr, b, f64::from(ew), f64::from(eh)), true, true);
            })
        }
        0x0415 => rect16(r, 6).map(|rect| cv.exclude_clip_rect(rect)),
        // PowerPoint does not apply META_INTERSECTCLIPRECT; measured on real decks
        0x0416 => rect16(r, 6).map(|_| ()),
        0x0418 => rect16(r, 6).map(exclusive).map(|[l, t, rr, b]| cv.shape(&geom::ellipse(l, t, rr, b), true, true)),
        0x0817 | 0x081A | 0x0830 => arc16(r).map(|(bounds, s, e)| {
            let kind = match func {
                0x0817 => ArcKind::Arc,
                0x081A => ArcKind::Pie,
                _ => ArcKind::Chord,
            };
            let [l, t, rr, b] = bounds;
            cv.shape(&geom::arc_shape(l, t, rr, b, s, e, kind), kind != ArcKind::Arc, true);
        }),
        0x02FA => create_pen(cv, r),
        0x02FC => create_brush(cv, r),
        0x02FB => {
            let f = font(r).unwrap_or_default();
            cv.add_object(None, Obj::Font(Arc::new(f)));
            Some(())
        }
        0x0142 => {
            // A pattern the reader cannot decode still takes its handle slot.
            let b = dib_pattern_brush(r).map_or(Obj::Other, Obj::Brush);
            cv.add_object(None, b);
            Some(())
        }
        // CREATEPALETTE: Start, NumberOfEntries, then the entries ([MS-WMF] 2.3.4.3).
        0x00F7 => {
            let n = usize::from(r.u16(8).unwrap_or(0));
            cv.add_object(None, Obj::Palette(Arc::new(palette_entries(r, 10, n))));
            Some(())
        }
        0x0234 => r.u16(6).map(|h| cv.select_palette(u32::from(h))),
        // Old-style pattern brushes and regions take a handle slot too, so later SELECTOBJECT
        // handles count them; selecting one draws nothing.
        0x01F9 => {
            cv.add_object(None, Obj::Other);
            Some(())
        }
        0x06FF => {
            cv.add_object(None, Obj::Region(region_spans(r)));
            Some(())
        }
        0x012B => r.u16(6).map(|h| cv.paint_region(wmf_handle(h), None)),
        0x0228 => match (r.u16(6), r.u16(8)) {
            (Some(region), Some(brush)) => {
                cv.paint_region(wmf_handle(region), Some(wmf_handle(brush)));
                Some(())
            }
            _ => None,
        },
        0x0209 => r.u32(6).map(|c| cv.set_text_color(c)),
        0x0201 => r.u32(6).map(|c| cv.set_bk_color(c)),
        0x0102 => r.u16(6).map(|m| cv.set_bk_mode(u32::from(m))),
        0x012E => r.u16(6).map(|a| cv.set_text_align(u32::from(a))),
        0x0A32 => ext_text_out(cv, r),
        0x0521 => text_out(cv, r),
        // PATBLT: rop(4), height, width, y, x.
        0x061D => r.u32(6).map(|rop| cv.fill_rop([i16s(r, 16), i16s(r, 14), i16s(r, 12), i16s(r, 10)], rop)),
        0x012D => r.u16(6).map(|h| cv.select(wmf_handle(h))),
        0x01F0 => r.u16(6).map(|h| cv.delete_object(u32::from(h))),
        // STRETCHDIB: rop(4) usage(2) srcH srcW ySrc xSrc destH destW yDest xDest, then the DIB.
        0x0F43 => {
            let rop = r.u32(6).unwrap_or(0);
            dib_blit(cv, r, 28, rop, [i16s(r, 26), i16s(r, 24), i16s(r, 22), i16s(r, 20)], [i16s(r, 18), i16s(r, 16), i16s(r, 14), i16s(r, 12)])
        }
        0x0B41 => dib_stretchblt(cv, r),
        0x0940 => dib_bitblt(cv, r),
        _ => Some(()),
    };
}

/// Reads the scan spans in a META_CREATEREGION object. RegionSize is unreliable in real WMFs, so
/// the scan/count pairs and the record's available bytes bound the walk.
fn region_spans(r: Bytes) -> Vec<[f64; 4]> {
    let Some(scan_count) = r.u16(16).map(usize::from) else { return Vec::new() };
    let mut at = 28usize;
    let mut spans = Vec::new();
    for _ in 0..scan_count {
        let (Some(count), Some(top), Some(bottom)) = (r.u16(at), r.i16(at + 2), r.i16(at + 4)) else { break };
        let count = usize::from(count);
        if count % 2 != 0 {
            break;
        }
        at += 6;
        let pair_bytes = match count.checked_mul(2) {
            Some(n) => n,
            None => break,
        };
        let complete_pairs = r.slice(at, pair_bytes).is_some();
        for _ in 0..count / 2 {
            let (Some(left), Some(right)) = (r.i16(at), r.i16(at + 2)) else { break };
            spans.push([f64::from(left), f64::from(top), f64::from(right), f64::from(bottom)]);
            at += 4;
        }
        if !complete_pairs {
            break;
        }
        at = match at.checked_add(2) {
            Some(next) => next,
            None => break,
        };
        if r.u16(at - 2) != Some(count as u16) {
            break;
        }
    }
    spans
}

/// A 16-bit WMF handle as a canvas object index: stock objects are `0x8000 | index`, which the
/// canvas reads with the 32-bit stock flag.
fn wmf_handle(h: u16) -> u32 {
    let h = u32::from(h);
    if h & 0x8000 != 0 { (h & 0x7FFF) | 0x8000_0000 } else { h }
}

/// An i16 field as f64; 0 past the end.
fn i16s(r: Bytes, off: usize) -> f64 {
    r.i16(off).map_or(0.0, f64::from)
}

/// CREATEPENINDIRECT: style, width (x, y), colour. Only the width's x component is used.
fn create_pen(cv: &mut Canvas, r: Bytes) -> Option<()> {
    let style = r.u16(6)?;
    let width = r.i16(8)?;
    let color = r.u32(12)?;
    cv.add_object(None, Obj::Pen(Pen { style: u32::from(style), width: f64::from(width), color: cv.color(color) }));
    Some(())
}

/// CREATEBRUSHINDIRECT: style, colour, hatch.
fn create_brush(cv: &mut Canvas, r: Bytes) -> Option<()> {
    let style = u32::from(r.u16(6)?);
    let color = r.u32(8)?;
    let mut b = Brush::new(style, cv.color(color));
    if style == BS_HATCHED {
        b.hatch = u32::from(r.u16(12).unwrap_or(0));
    }
    cv.add_object(None, Obj::Brush(b));
    Some(())
}

/// DIBCREATEPATTERNBRUSH: style, colour usage, then a DIB (MS-WMF 2.3.4.8). The DIB's own palette
/// gives the colours; with DIB_PAL_COLORS (indices into a palette the reader does not keep) a
/// monochrome DIB takes the text and background colours.
fn dib_pattern_brush(r: Bytes) -> Option<Brush> {
    let usage = r.u16(8)?;
    let dib = r.tail(10)?;
    let n = dib::info_len(dib)?;
    let img = dib::decode(Bytes(dib.slice(0, n)?), dib.tail(n)?, false)?;
    Brush::pattern(img, usage == 1)
}

/// Font object (MS-WMF 2.2.1.2): height, width, escapement, orientation, weight (i16 each), italic,
/// underline, strike-out and charset bytes, three precision/quality bytes, pitch and family, then the
/// face name (up to 32 bytes, NUL-terminated, in the font's character set).
fn font(r: Bytes) -> Option<LogFont> {
    let height = r.i16(6)?;
    let width = r.i16(8).unwrap_or(0);
    let escapement = r.i16(10).unwrap_or(0);
    let weight = r.i16(14).unwrap_or(0);
    let byte = |o: usize| r.0.get(o).copied().unwrap_or(0);
    let charset = byte(19);
    let name = r.0.get(24..).unwrap_or(&[]);
    let name = name.get(..32).unwrap_or(name);
    let name = name.split(|b| *b == 0).next().unwrap_or(&[]);
    // Face names are plain ASCII in practice; other bytes go through the Western code page.
    let (family, _) = decode_bytes(name, 0, &[]);
    Some(LogFont {
        font: Font {
            family: family.trim().to_string(),
            height: f32::from(height),
            width: f32::from(width),
            weight: weight.clamp(0, 1000) as u16,
            italic: byte(16) != 0,
            underline: byte(17) != 0,
            strike: byte(18) != 0,
            charset,
        },
        escapement: f64::from(escapement),
    })
}

/// The charset of the selected font, for decoding 8-bit text.
fn charset(cv: &Canvas) -> u8 {
    cv.font_charset()
}

/// EXTTEXTOUT (MS-WMF 2.3.3.5): y, x, string length, options, the rectangle (left, top, right,
/// bottom) when ETO_OPAQUE or ETO_CLIPPED is set, the string padded to a word, then an optional dx
/// array of i16 advances.
fn ext_text_out(cv: &mut Canvas, r: Bytes) -> Option<()> {
    let (y, x) = (r.i16(6)?, r.i16(8)?);
    let n = usize::from(r.u16(10)?).min(MAX_CHARS);
    let opts = u32::from(r.u16(12)?);
    let has_rect = opts & (ETO_OPAQUE | ETO_CLIPPED) != 0;
    let rect = if has_rect { Some([i16s(r, 14), i16s(r, 16), i16s(r, 18), i16s(r, 20)]) } else { None };
    let at = if has_rect { 22 } else { 14 };
    // A string running past the record is cut to what the record holds.
    let avail = r.0.len().saturating_sub(at);
    let n = n.min(avail);
    let bytes = r.slice(at, n)?;
    let dx_at = at + n.next_multiple_of(2);
    let dx: Vec<f32> = if r.0.len() >= dx_at + 2 * n { (0..n).filter_map(|i| r.i16(dx_at + 2 * i)).map(f32::from).collect() } else { Vec::new() };
    let (text, dx) = decode_bytes(bytes, charset(cv), &dx);
    cv.text((f64::from(x), f64::from(y)), text, dx, opts, rect);
    Some(())
}

/// TEXTOUT (MS-WMF 2.3.3.20): string length, the string padded to a word, then y and x.
fn text_out(cv: &mut Canvas, r: Bytes) -> Option<()> {
    let n = usize::from(r.u16(6)?).min(MAX_CHARS);
    let bytes = r.slice(8, n)?;
    let at = 8 + n.next_multiple_of(2);
    let (y, x) = (r.i16(at)?, r.i16(at + 2)?);
    let (text, _) = decode_bytes(bytes, charset(cv), &[]);
    cv.text((f64::from(x), f64::from(y)), text, Vec::new(), 0, None);
    Some(())
}

/// (x, y) from a Y-then-X pair stored at `off`.
fn xy16(r: Bytes, off: usize) -> Option<P> {
    Some((f64::from(r.i16(off + 2)?), f64::from(r.i16(off)?)))
}

/// The (xNum, yNum) and (xDenom, yDenom) of a scale record, stored as yDenom, yNum, xDenom, xNum.
fn scale16(r: Bytes) -> Option<(P, P)> {
    let (yd, yn, xd, xn) = (r.i16(6)?, r.i16(8)?, r.i16(10)?, r.i16(12)?);
    Some(((f64::from(xn), f64::from(yn)), (f64::from(xd), f64::from(yd))))
}

/// Rectangle stored as bottom, right, top, left (the order MS-WMF uses for RECTANGLE and ELLIPSE).
fn rect16(r: Bytes, off: usize) -> Option<[f64; 4]> {
    let (b, rr, t, l) = (r.i16(off)?, r.i16(off + 2)?, r.i16(off + 4)?, r.i16(off + 6)?);
    Some([f64::from(l), f64::from(t), f64::from(rr), f64::from(b)])
}

/// The figure a RECTANGLE or ELLIPSE covers in GDI compatible mode: the bounds normalised, then the right and
/// bottom edges left out ([MS-WMF] 2.3.3.17, 2.3.3.3; the GDI `Rectangle` and `Ellipse` exclude them). An axis
/// narrower than two units keeps its extent so tiny figures never collapse.
fn exclusive([l, t, r, b]: [f64; 4]) -> [f64; 4] {
    let (l, r) = (l.min(r), l.max(r));
    let (t, b) = (t.min(b), t.max(b));
    let r = if r - l >= 2.0 { r - 1.0 } else { r };
    let b = if b - t >= 2.0 { b - 1.0 } else { b };
    [l, t, r, b]
}

/// ARC, PIE and CHORD: end Y, end X, start Y, start X, then the bounding rectangle (bottom, right, top, left).
fn arc16(r: Bytes) -> Option<([f64; 4], P, P)> {
    let end = xy16(r, 6)?;
    let start = xy16(r, 10)?;
    let bounds = rect16(r, 14)?;
    Some((bounds, start, end))
}

/// A count of 16-bit points, then the points (POLYLINE, POLYGON).
fn counted_points(r: Bytes) -> Option<Vec<P>> {
    let n = r.u16(6)? as usize;
    r.tail(8)?.points(0, n, false)
}

/// POLYPOLYGON: polygon count, one 16-bit point count per polygon, then all points.
fn polypolygon(r: Bytes) -> Option<Vec<geom::Op>> {
    let n = r.u16(6)? as usize;
    let mut counts = Vec::with_capacity(n);
    for i in 0..n {
        counts.push(r.u16(i.checked_mul(2)?.checked_add(8)?)? as usize);
    }
    let total = counts.iter().try_fold(0usize, |a, c| a.checked_add(*c))?;
    if total > MAX_PATH_OPS {
        return None;
    }
    let pts = r.tail(n.checked_mul(2)?.checked_add(8)?)?.points(0, total, false)?;
    Some(geom::subpaths(&pts, &counts, true))
}

/// Whether a DIBBITBLT or DIBSTRETCHBLT record carries a bitmap: without one it is exactly
/// `(function >> 8) + 3` words long (MS-WMF 2.3.1.2, 2.3.1.3).
fn has_bitmap(func: u16, r: Bytes) -> bool {
    r.0.len() / 2 > usize::from(func >> 8) + 3
}

/// META_DIBBITBLT: rop(4), ySrc, xSrc, then height, width, yDest, xDest and the DIB at 22. The
/// bitmap-less form has a reserved word before the height, so its fields sit 2 bytes later; it, or
/// a source-less raster operation, fills the destination.
fn dib_bitblt(cv: &mut Canvas, r: Bytes) -> Option<()> {
    let rop = r.u32(6)?;
    if !has_bitmap(0x0940, r) {
        cv.fill_rop([i16s(r, 22), i16s(r, 20), i16s(r, 18), i16s(r, 16)], rop);
        return Some(());
    }
    let dst = [i16s(r, 20), i16s(r, 18), i16s(r, 16), i16s(r, 14)];
    if Canvas::sourceless(rop) {
        cv.fill_rop(dst, rop);
        return Some(());
    }
    let src = [i16s(r, 12), i16s(r, 10), dst[2], dst[3]];
    dib_blit(cv, r, 22, rop, dst, src)
}

/// META_DIBSTRETCHBLT: rop(4), srcH, srcW, ySrc, xSrc, then destH, destW, yDest, xDest and the DIB at
/// 26. The bitmap-less form has a reserved word after xSrc, so the destination sits 2 bytes later;
/// it, or a source-less raster operation, fills the destination.
fn dib_stretchblt(cv: &mut Canvas, r: Bytes) -> Option<()> {
    let rop = r.u32(6)?;
    if !has_bitmap(0x0B41, r) {
        cv.fill_rop([i16s(r, 26), i16s(r, 24), i16s(r, 22), i16s(r, 20)], rop);
        return Some(());
    }
    let dst = [i16s(r, 24), i16s(r, 22), i16s(r, 20), i16s(r, 18)];
    if Canvas::sourceless(rop) {
        cv.fill_rop(dst, rop);
        return Some(());
    }
    let src = [i16s(r, 16), i16s(r, 14), i16s(r, 12), i16s(r, 10)];
    dib_blit(cv, r, 26, rop, dst, src)
}

/// A DIB at `at`, stretched from source rectangle `src` into `dst` (both in logical units, pixels for `src`).
/// The raster operation `rop` decides how the pixels combine (see [`dib::prepare`]).
fn dib_blit(cv: &mut Canvas, r: Bytes, at: usize, rop: u32, dst: [f64; 4], src: [f64; 4]) -> Option<()> {
    let dib = r.tail(at)?;
    let n = dib::info_len(dib)?;
    let info = dib.slice(0, n)?;
    let bits = dib.tail(n)?;
    let mut img = dib::decode(Bytes(info), bits, false)?;
    dib::prepare(&mut img, dib::Blend::Rop(rop));
    let (img, dst) = dib::clip_blit(&img, src.map(|v| v as i64), dst)?;
    cv.bitmap(dst, img);
    Some(())
}

/// A placeable WMF's natural size in points and the width, in points at that size, that a cosmetic
/// (zero-width) pen strokes: one logical unit in MM_TEXT, at least 0.14 pt; 0.14 pt when the file
/// selects any other mapping mode (measured on PowerPoint's PDF export).
/// `None` for a plain WMF (no natural size) or an EMF.
pub(crate) fn cosmetic_pen(input: Bytes) -> Option<((f64, f64), f64)> {
    if input.u32(0) != Some(PLACEABLE_KEY) {
        return None;
    }
    let [l, t, r, b] = [6, 8, 10, 12].map(|o| input.i16(o).map(f64::from));
    let (l, t, r, b) = (l?, t?, r?, b?);
    let inch = input.u16(14).filter(|v| *v > 0).map_or(DEFAULT_INCH, f64::from);
    let (w, h) = ((r - l) * 72.0 / inch, (b - t) * 72.0 / inch);
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    // Read map modes and window extents from records after the placeable and standard headers.
    let hsize = usize::from(input.u16(24)?);
    let mut pos = 22usize.checked_add(hsize.checked_mul(2)?)?;
    let mut mm_text = true;
    let mut window_ext = None;
    while let (Some(words), Some(func)) = (input.u32(pos), pos.checked_add(4).and_then(|o| input.u16(o))) {
        if func == 0 {
            break;
        }
        if func == 0x0103 && pos.checked_add(6).and_then(|o| input.u16(o)).is_some_and(|m| m != MM_TEXT) {
            mm_text = false;
        }
        if func == 0x020C {
            let ext_y = pos.checked_add(6).and_then(|o| input.i16(o)).map(i32::from);
            let ext_x = pos.checked_add(8).and_then(|o| input.i16(o)).map(i32::from);
            if let (Some(ext_y), Some(ext_x)) = (ext_y, ext_x)
                && ext_x != 0
                && ext_y != 0
            {
                window_ext = Some((ext_x.unsigned_abs() as f64, ext_y.unsigned_abs() as f64));
            }
        }
        let Some(len) = (words as usize).checked_mul(2).filter(|l| *l >= 6) else { break };
        let Some(next) = pos.checked_add(len) else { break };
        pos = next;
    }
    let unit = if mm_text { window_ext.map_or(72.0 / inch, |(ext_x, ext_y)| ((w / ext_x) * (h / ext_y)).sqrt()) } else { 0.0 };
    Some(((w, h), unit.max(COSMETIC_PEN_MIN_PT)))
}
