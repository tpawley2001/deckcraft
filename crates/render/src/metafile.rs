//! Windows Metafile and Enhanced Metafile pictures (`image/x-wmf`, `image/x-emf`): parsed by
//! `deckcraft-metafile` and drawn as vectors into a bitmap of the size the slide needs, so they go
//! through the same crop, tile and recolour path as any other picture.
//!
//! Text items name the font the file asks for; they are drawn with the face slide text would use
//! for that family (`FontDb::document_face`, so a missing font falls back the same way), symbol
//! fonts mapped as bullets map them, and the file's own advances (the dx array) placing each
//! character.
//!
//! Vector canvases (PDF export) replay the same items through [`draw`] instead: paths stay paths,
//! a bitmap the file carries is placed at its own pixel size, and text becomes real text.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_fonts::{FontDb, FontFace};
use deckcraft_metafile::{HAlign, Item, PlacedItem, Text, Tile, VAlign};
use deckcraft_text::GlyphRun;
use kurbo::{Affine, BezPath, Circle, Rect, Shape as _};
use skrifa::MetadataProvider as _;
use vello_cpu::{Pixmap, RenderContext, Resources, peniko};

use crate::canvas::{Canvas, CanvasImage, Paint};

/// Longest side of a metafile drawn without a target size (export, thumbnails of the picture).
pub const DEFAULT_SIDE: u32 = 1024;
/// Largest side drawn.
const MAX_SIDE: u32 = 8192;
/// Pattern cells smaller than this (output pixels) are drawn as the tile's average colour: a
/// sub-pixel pattern would only alias.
const MIN_CELL_PX: f64 = 1.5;
/// Size of text whose font gives no height (LOGFONT height 0), in text units.
const DEFAULT_EM: f64 = 12.0;
/// A cosmetic (zero-width) pen on a vector canvas when the metafile has no natural size (a plain
/// WMF, an EMF), in points on the page: one pixel at 300 dpi (72 / 300). A placeable WMF's cosmetic
/// pens scale with the picture instead ([`deckcraft_metafile::wmf_cosmetic_pen`]). The raster path
/// draws them one output pixel wide.
const HAIRLINE: f64 = 72.0 / 300.0;
/// Narrowest dotted cosmetic pen on a vector canvas, in points on the page (PowerPoint's PDF export).
const DOT_MIN: f64 = 0.14;

/// Is `bytes` a WMF or EMF file?
pub fn is_metafile(bytes: &[u8]) -> bool {
    deckcraft_metafile::is_metafile(bytes)
}

/// Draw the metafile `bytes` into straight RGBA with its longer side `side` px (transparent where
/// it draws nothing). `None` when it doesn't parse or has no size.
pub fn rasterize(bytes: &[u8], side: u32) -> Option<image::RgbaImage> {
    let mut pic = deckcraft_metafile::parse(bytes).ok()?;
    if !pic.has_size() {
        return None;
    }
    let side = side.clamp(16, MAX_SIDE) as f64;
    let (pw, ph) = (pic.width as f64, pic.height as f64);
    let k = side / pw.max(ph);
    let w = (pw * k).round().clamp(1.0, MAX_SIDE as f64) as u16;
    let h = (ph * k).round().clamp(1.0, MAX_SIDE as f64) as u16;
    let pixmaps: Vec<Option<Arc<Pixmap>>> = pic.take_all_pixels().into_iter().map(|p| p.and_then(|(w, h, px)| premul(w, h, &px))).collect();
    let items = pic.flat();
    // Pattern tiles shared by several fills are converted once.
    let mut tiles: HashMap<*const Tile, (Option<Arc<Pixmap>>, peniko::Color)> = HashMap::new();
    let mut ctx = RenderContext::new_with(w, h, vello_cpu::RenderSettings { num_threads: 0, ..Default::default() });
    let r = Rect::new(0.0, 0.0, w as f64, h as f64);
    ctx.push_clip_layer(&r.to_path(0.1));
    for it in pic.place(r, [0.0; 4]) {
        match it {
            PlacedItem::Path { path, fill, stroke, even_odd, region, dotted } => clipped(&mut ctx, region.as_deref(), |ctx| {
                if let Some(f) = fill {
                    ctx.set_paint(rgba(f));
                    ctx.set_fill_rule(if even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                    ctx.fill_path(&path);
                }
                // GDI pens: round caps and joins; a cosmetic (zero-width) pen is one pixel.
                if let Some((s, sw)) = stroke {
                    ctx.set_paint(rgba(s));
                    ctx.set_stroke(pen_stroke(sw.max(1.0), dotted));
                    ctx.stroke_path(&path);
                }
            }),
            PlacedItem::Bitmap { index, rect, region } => clipped(&mut ctx, region.as_deref(), |ctx| {
                let Some(Some(pm)) = pixmaps.get(index) else { return };
                let (bw, bh) = (pm.width().max(1) as f64, pm.height().max(1) as f64);
                ctx.set_paint(vello_cpu::Image {
                    image: vello_cpu::ImageSource::Pixmap(pm.clone()),
                    sampler: peniko::ImageSampler::default().with_quality(peniko::ImageQuality::Medium),
                });
                ctx.set_paint_transform(Affine::translate((rect.x0, rect.y0)) * Affine::scale_non_uniform(rect.width() / bw, rect.height() / bh));
                ctx.fill_rect(&rect);
                ctx.reset_paint_transform();
            }),
            PlacedItem::Pattern { index, path, even_odd, tile, region } => clipped(&mut ctx, region.as_deref(), |ctx| {
                let Some(Item::Pattern { tile: t, .. }) = items.get(index) else { return };
                let key = Arc::as_ptr(t);
                let (pm, avg) = tiles.entry(key).or_insert_with(|| (premul(t.width, t.height, &t.rgba), average(&t.rgba))).clone();
                ctx.set_fill_rule(if even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                let cell = tile.determinant().abs().sqrt();
                match pm {
                    Some(pm) if cell >= MIN_CELL_PX => {
                        ctx.set_paint(vello_cpu::Image {
                            image: vello_cpu::ImageSource::Pixmap(pm),
                            sampler: peniko::ImageSampler {
                                x_extend: peniko::Extend::Repeat,
                                y_extend: peniko::Extend::Repeat,
                                quality: peniko::ImageQuality::Low,
                                alpha: 1.0,
                            },
                        });
                        ctx.set_paint_transform(tile);
                        ctx.fill_path(&path);
                        ctx.reset_paint_transform();
                    }
                    _ => {
                        ctx.set_paint(avg);
                        ctx.fill_path(&path);
                    }
                }
            }),
            PlacedItem::Text { index, transform, clip, region } => clipped(&mut ctx, region.as_deref(), |ctx| {
                let Some(Item::Text(t)) = items.get(index) else { return };
                if let Some(c) = clip {
                    ctx.push_clip_layer(&c.to_path(0.1));
                }
                draw_text(ctx, t, transform, None);
                if clip.is_some() {
                    ctx.pop_layer();
                }
            }),
            PlacedItem::Clip { path, even_odd } => {
                ctx.set_fill_rule(if even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                ctx.push_clip_layer(&path);
                ctx.set_fill_rule(peniko::Fill::NonZero);
            }
            PlacedItem::Unclip => ctx.pop_layer(),
        }
    }
    ctx.set_fill_rule(peniko::Fill::NonZero);
    ctx.pop_layer();
    ctx.flush();
    let mut px = vec![0u8; w as usize * h as usize * 4];
    if let Some(pm) = vello_cpu::PixmapMut::new(w, h, &mut px) {
        ctx.render(pm, &mut Resources::new());
    }
    // Premultiplied to straight.
    for p in px.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        if a != 0 && a != 255 {
            for c in p.iter_mut().take(3) {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    image::RgbaImage::from_raw(w as u32, h as u32, px)
}

/// Draws `draw` inside the device-context clip. No region is the default clip.
fn clipped(ctx: &mut RenderContext, region: Option<&BezPath>, draw: impl FnOnce(&mut RenderContext)) {
    if let Some(region) = region {
        ctx.push_clip_layer(region);
        draw(ctx);
        ctx.pop_layer();
    } else {
        draw(ctx);
    }
}

/// One glyph placed in text space (x along the baseline from the string's start, font units at
/// `scale` text units each).
#[derive(Clone)]
struct Glyph {
    face: Arc<FontFace>,
    gid: u32,
    /// Geometry drawn instead of a glyph, in text units from the glyph's pen position: a symbol
    /// font's disc, or an MT Extra embellishment or brace piece ([`mt_extra_shape`]).
    disc: Option<BezPath>,
    /// The disc stands in for this shaped glyph (`gid`), which keeps its advance and goes to a
    /// vector canvas only as invisible text.
    behind: bool,
    x: f64,
    y: f64,
}

/// Only a substituted Webdings filled circle needs measured geometry instead of a glyph and its
/// cell.
fn webdings_disc(family: &str, original: char, drawn: char, em: f64, cell: f64) -> Option<Circle> {
    if family.to_ascii_lowercase().starts_with("webdings") && matches!(original, 'n' | '\u{f06e}') && drawn == '\u{25cf}' {
        Some(Circle::new((cell / 2.0, -0.30 * em), em / 2.0))
    } else {
        None
    }
}

/// A Wingdings round dot (code 0x6C) drawn with a stand-in '●' (Wingdings not installed): the disc
/// Wingdings draws, 0.574 em across, its centre 0.372 em right of the pen and 0.369 em above the
/// baseline (measured from PowerPoint's PDF export). Wingdings 2 and 3 have other shapes there.
fn wingdings_dot(family: &str, original: char, drawn: char, em: f64) -> Option<Circle> {
    (family.trim().eq_ignore_ascii_case("wingdings") && matches!(original, 'l' | '\u{f06c}') && drawn == '\u{25cf}')
        .then(|| Circle::new((0.372 * em, -0.369 * em), 0.287 * em))
}

/// Advance of an MT Extra embellishment or brace piece the file gives no advance for, in ems.
const MT_EXTRA_CELL: f64 = 0.5;

/// MT Extra's embellishments (combining marks Equation Editor sets with their own TextOut at the
/// base letter's x) and horizontal brace pieces, drawn as geometry where MT Extra is not installed:
/// `code` (or U+F000 + code) in a cell `cell` wide, `em` the font size, text units with y down from
/// the baseline at the pen. Marks are centred in the cell above the x-height, as MT Extra draws
/// them high in its em box; brace pieces and extenders span the cell so adjacent pieces join.
/// `None` for the other codes. Glyph metrics are approximations (no MT Extra outlines to measure).
fn mt_extra_shape(code: char, em: f64, cell: f64) -> Option<BezPath> {
    use kurbo::{Cap, Join, Point, Stroke, StrokeOpts};
    let code = match code as u32 {
        c @ 0..=0xFF => c,
        c @ 0xF000..=0xF0FF => c - 0xF000,
        _ => return None,
    };
    if !(em.is_finite() && em > 0.0 && cell.is_finite() && cell > 0.0) {
        return None;
    }
    let (c, w) = (cell / 2.0, cell);
    let p = |x: f64, y: f64| Point::new(x, y);
    // Marks: centre line 0.62 em above the baseline (Times' x-height is about 0.45 em).
    let y = -0.62 * em;
    let thin = 0.045 * em;
    let stroke = |path: &BezPath, width: f64, cap: Cap| {
        kurbo::stroke(path, &Stroke::new(width).with_caps(cap).with_join(Join::Round), &StrokeOpts::default(), 0.01 * em)
    };
    // An arrow: shaft from `x0` to `x1` with a head (full or the upper barb) at either end; the
    // shaft stops where a head begins so the filled parts do not overlap.
    let arrow = |left: Option<bool>, right: Option<bool>, x0: f64, x1: f64| -> BezPath {
        let (len, half) = (0.14 * em, 0.075 * em);
        let mut out = BezPath::new();
        let (mut s0, mut s1) = (x0, x1);
        for (head, tip, dir) in [(left, x0, 1.0), (right, x1, -1.0)] {
            let Some(full) = head else { continue };
            let back = tip + dir * len;
            out.move_to(p(tip, y));
            out.line_to(p(back, y - half));
            out.line_to(p(back, if full { y + half } else { y + thin / 2.0 }));
            out.close_path();
            if dir > 0.0 { s0 = back } else { s1 = back }
        }
        if s1 > s0 {
            out.extend(Rect::new(s0, y - thin / 2.0, s1, y + thin / 2.0).to_path(0.1));
        }
        out
    };
    let (a0, a1) = (c - 0.25 * em, c + 0.25 * em);
    let mark = |pts: &[(f64, f64)]| -> BezPath {
        let mut path = BezPath::new();
        for (i, (x, yy)) in pts.iter().enumerate() {
            if i == 0 { path.move_to(p(*x, *yy)) } else { path.line_to(p(*x, *yy)) }
        }
        stroke(&path, 0.05 * em, Cap::Round)
    };
    // Brace pieces: the bar 0.3 em above the baseline; ends and cusp reach 0.15 em from it, the
    // ends away from the cusp (down for the over brace, up for the under brace).
    let (bar, reach) = (-0.3 * em, 0.15 * em);
    let piece = |end: f64, part: u8| -> BezPath {
        let mut path = BezPath::new();
        let r = reach.min(w / 2.0);
        match part {
            0 => {
                path.move_to(p(0.0, bar + end));
                path.quad_to(p(0.0, bar), p(r, bar));
                path.line_to(p(w, bar));
            }
            1 => {
                path.move_to(p(0.0, bar));
                path.quad_to(p(c, bar), p(c, bar - end));
                path.quad_to(p(c, bar), p(w, bar));
            }
            2 => {
                path.move_to(p(0.0, bar));
                path.line_to(p(w - r, bar));
                path.quad_to(p(w, bar), p(w, bar + end));
            }
            _ => {
                path.move_to(p(0.0, bar));
                path.line_to(p(w, bar));
            }
        }
        stroke(&path, 0.05 * em, Cap::Butt)
    };
    Some(match code {
        0x23 => mark(&[(c - 0.08 * em, -0.76 * em), (c + 0.06 * em, -0.58 * em)]),
        0x24 => mark(&[(c - 0.2 * em, -0.56 * em), (c, -0.74 * em), (c + 0.2 * em, -0.56 * em)]),
        0x25 => {
            let mut path = BezPath::new();
            path.move_to(p(c - 0.22 * em, -0.6 * em));
            path.curve_to(p(c - 0.1 * em, -0.76 * em), p(c + 0.1 * em, -0.52 * em), p(c + 0.22 * em, -0.68 * em));
            stroke(&path, 0.05 * em, Cap::Round)
        }
        0x26 => kurbo::Circle::new(p(c, y), 0.055 * em).to_path(0.01 * em),
        0x72 => arrow(None, Some(true), a0, a1),
        0x73 => arrow(Some(true), None, a0, a1),
        0x74 => arrow(Some(true), Some(true), a0, a1),
        0x75 => arrow(None, None, 0.0, w),
        0x76 => arrow(None, Some(false), a0, a1),
        0x77 => arrow(Some(false), None, a0, a1),
        0x31 => piece(-reach, 0),
        0x32 => piece(-reach, 1),
        0x33 => piece(-reach, 2),
        0x34 => piece(0.0, 3),
        0x36 => piece(reach, 0),
        0x37 => piece(reach, 1),
        0x38 => piece(reach, 2),
        _ => return None,
    })
}

/// Apply LOGFONT width to glyphs while replacement discs keep their one-em cells.
fn scale_text_width(shaped: &mut [(Glyph, usize)], width: f64, scale: f64, em: f64) -> f64 {
    let mut disc_adjustment = 0.0;
    for (g, _) in shaped {
        g.x = g.x * scale + disc_adjustment;
        if g.disc.is_some() && !g.behind {
            disc_adjustment += em * (1.0 - scale);
        }
    }
    width * scale + disc_adjustment
}

/// Fill replacement geometry with the same output-size limits as font outlines.
fn draw_disc(ctx: &mut dyn Canvas, disc: &BezPath, at: Affine) {
    let p = at * disc.clone();
    let sc = scale_of(at);
    if sc.is_finite() && sc <= 1e5 && p.bounding_box().width() <= 1e6 && p.bounding_box().height() <= 1e6 {
        ctx.fill_path(&p);
    }
}

/// Draws a text item; `m` maps its text space to the output. With `glyph_at` (the canvas
/// transform of the output, vector canvases only) runs of glyphs are offered to the canvas as text
/// first; what it does not take is drawn as outlines.
fn draw_text(ctx: &mut dyn Canvas, t: &Text, m: Affine, glyph_at: Option<Affine>) {
    let db = FontDb::global();
    let font = &t.font;
    let family = if font.family.trim().is_empty() { "Arial" } else { font.family.trim() };
    let (bold, italic) = (font.weight >= 600, font.italic);
    let style = match (bold, italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (false, false) => "Regular",
    };
    let face = db.document_face(family, style);
    let upem = face.upem.max(1.0);
    let (asc, desc) = win_metrics(&face);
    // LOGFONT height: negative is the em, positive the cell (ascent plus descent).
    let h = f64::from(font.height);
    let em = if h < 0.0 {
        -h
    } else if h > 0.0 {
        h * upem / (asc + desc).max(1.0)
    } else {
        DEFAULT_EM
    };
    let k = em / upem;
    if !k.is_finite() || k <= 0.0 {
        return;
    }
    // Characters as drawn: symbol fonts (Wingdings…) map like bullets; each character takes the
    // face that has it.
    let chars: Vec<char> = t.text.chars().map(|c| deckcraft_text::symbol_char(&face, family, c).unwrap_or(c)).collect();
    let use_dx = !t.dx.is_empty() && t.dx.len() == chars.len();
    // MT Extra not installed: its embellishments and brace pieces are drawn as geometry.
    let mt_extra = deckcraft_text::is_mt_extra_font(family) && !deckcraft_text::is_mt_extra_font(&face.family);
    // Replacement geometry and the advance it takes.
    let discs: Vec<Option<(BezPath, f64)>> = t
        .text
        .chars()
        .zip(&chars)
        .enumerate()
        .map(|(i, (original, drawn))| {
            let dx = if use_dx { t.dx.get(i).map(|d| f64::from(*d)) } else { None };
            if mt_extra {
                let cell = dx.filter(|d| *d > 0.0).unwrap_or(em * MT_EXTRA_CELL);
                return mt_extra_shape(original, em, cell).map(|p| (p, dx.unwrap_or(cell)));
            }
            let cell = dx.unwrap_or(em);
            webdings_disc(family, original, *drawn, em, cell).map(|c| (c.to_path(0.1), em))
        })
        .collect();
    let dots: Vec<Option<BezPath>> =
        t.text.chars().zip(&chars).map(|(original, drawn)| wingdings_dot(family, original, *drawn, em).map(|c| c.to_path(0.1))).collect();
    // Symbol is a serif design: when it is not installed, its Greek letters (drawn as Unicode
    // Greek) take the serif face the app uses for Times New Roman before the stand-in or fallback.
    let stand_in = is_symbol_family(family) && !face.family.to_ascii_lowercase().contains("symbol");
    let serif = stand_in.then(|| db.document_face("Times New Roman", style));
    let faces: Vec<Arc<FontFace>> = chars
        .iter()
        .map(|c| {
            if let Some(s) = serif.as_ref().filter(|s| is_greek(*c) && s.covers(*c)) {
                s.clone()
            } else if c.is_whitespace() || c.is_control() || face.covers(*c) {
                face.clone()
            } else {
                db.cascade(&[*c], std::slice::from_ref(&face), style)
            }
        })
        .collect();
    // Shape runs of one face; record each glyph's pen position and its character.
    let mut shaped: Vec<(Glyph, usize)> = Vec::with_capacity(chars.len());
    let mut char_pen: Vec<f64> = vec![0.0; chars.len() + 1];
    let mut pen = 0.0;
    let mut i = 0;
    while i < chars.len() {
        let Some(f) = faces.get(i).cloned() else { break };
        if let Some((disc, advance)) = discs.get(i).cloned().flatten() {
            shaped.push((Glyph { face: f, gid: 0, disc: Some(disc), behind: false, x: pen, y: 0.0 }, i));
            pen += advance;
            if let Some(p) = char_pen.get_mut(i + 1) {
                *p = pen;
            }
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while faces.get(j).is_some_and(|g| g.id() == f.id()) && discs.get(j).is_some_and(Option::is_none) {
            j += 1;
        }
        let run: String = chars.get(i..j).unwrap_or(&[]).iter().collect();
        // Byte offset in the run → character index in the string.
        let byte_char: Vec<usize> = run.char_indices().map(|(b, _)| b).collect();
        let ku = f.upem.max(1.0);
        for g in deckcraft_fonts::shape(&f, &run, &[], |c| c) {
            let ci = i + byte_char.partition_point(|b| *b < g.cluster).min(j - i - 1);
            let s = em / ku;
            let dot = dots.get(ci).cloned().flatten();
            shaped.push((
                Glyph {
                    face: f.clone(),
                    gid: g.gid,
                    behind: dot.is_some(),
                    disc: dot,
                    x: pen + f64::from(g.x_offset) * s,
                    y: -f64::from(g.y_offset) * s,
                },
                ci,
            ));
            pen += f64::from(g.x_advance) * s;
            if let Some(p) = char_pen.get_mut(ci + 1) {
                *p = pen;
            }
        }
        i = j;
    }
    // Character start pens: a character's start is the previous one's end.
    for ci in 1..char_pen.len() {
        let prev = char_pen.get(ci - 1).copied().unwrap_or(0.0);
        if let Some(p) = char_pen.get_mut(ci)
            && *p < prev
        {
            *p = prev;
        }
    }
    // The file's advances place each character; glyphs keep their offset within their character.
    let mut width = pen;
    // Glyphs keep the font's own aspect under a non-uniform mapping (GDI compatible mode).
    let aspect = if t.glyph_x_scale.is_finite() && t.glyph_x_scale > 0.0 { t.glyph_x_scale.clamp(0.05, 20.0) } else { 1.0 };
    let mut x_scale = aspect;
    if use_dx {
        let mut starts = Vec::with_capacity(chars.len() + 1);
        let mut x = 0.0;
        for d in &t.dx {
            starts.push(x);
            x += f64::from(*d);
        }
        width = x;
        for (g, ci) in &mut shaped {
            let (start, pen_start) = (starts.get(*ci).copied().unwrap_or(0.0), char_pen.get(*ci).copied().unwrap_or(0.0));
            g.x = start + (g.x - pen_start) * aspect;
        }
    } else if font.width > 0.0 {
        // A LOGFONT width narrows or widens the font against its average character width.
        let avg = legacy_substitute_avg_char_width(family, &face).unwrap_or_else(|| avg_char_width(&face)) * k;
        if avg > 0.0 {
            x_scale = (f64::from(font.width) / avg * aspect).clamp(0.05, 20.0);
        }
        if x_scale != 1.0 {
            width = scale_text_width(&mut shaped, width, x_scale, em);
        }
    } else if x_scale != 1.0 {
        width = scale_text_width(&mut shaped, width, x_scale, em);
    }
    let x0 = match t.h_align {
        HAlign::Left => 0.0,
        HAlign::Center => -width / 2.0,
        HAlign::Right => -width,
    };
    let (a, d) = (asc * k, desc * k);
    let base = match t.v_align {
        VAlign::Baseline => 0.0,
        VAlign::Top => a,
        VAlign::Bottom => -d,
    };
    let at = m * Affine::translate((x0, base));
    ctx.set_fill_rule(peniko::Fill::NonZero);
    if let Some(bg) = t.background
        && width > 0.0
    {
        ctx.set_paint(rgba(bg));
        ctx.fill_path(&(at * Rect::new(0.0, -a, width, d).to_path(0.1)));
    }
    let color = rgba(t.color);
    ctx.set_paint(color);
    let as_text = match glyph_at {
        Some(cm) if x_scale == aspect => {
            // Text space squeezed by the aspect along the baseline draws the glyphs at their own
            // proportions; positions are expressed in it.
            let unsqueezed: Vec<(Glyph, usize)>;
            let (glyphs, text_at) = if aspect == 1.0 {
                (&shaped, at)
            } else {
                unsqueezed = shaped.iter().map(|(g, ci)| (Glyph { x: g.x / aspect, ..g.clone() }, *ci)).collect();
                (&unsqueezed, at * Affine::scale_non_uniform(aspect, 1.0))
            };
            let done = offer_text(ctx, glyphs, t, em, (bold, italic), text_at, cm);
            ctx.set_paint(color);
            ctx.set_fill_rule(peniko::Fill::NonZero);
            done
        }
        _ => vec![false; shaped.len()],
    };
    draw_outlines(ctx, &shaped, &as_text, em, (bold, italic), at, x_scale);
    // Underline and strike-out: the font's own positions and thickness.
    let metrics = face.skrifa().map(|f| f.metrics(skrifa::instance::Size::unscaled(), face.location()));
    let deco = |on: bool, d: Option<skrifa::metrics::Decoration>, fallback: (f64, f64)| -> Option<Rect> {
        if !on || width <= 0.0 {
            return None;
        }
        let (off, th) = d.map_or(fallback, |d| (f64::from(d.offset) * k, f64::from(d.thickness) * k));
        let th = if th > 0.0 { th } else { em / 20.0 };
        // Offsets are y-up from the baseline; text space is y-down.
        Some(Rect::new(0.0, -off - th / 2.0, width, -off + th / 2.0))
    };
    let lines = [
        deco(font.underline, metrics.as_ref().and_then(|m| m.underline), (-em * 0.1, em / 20.0)),
        deco(font.strike, metrics.as_ref().and_then(|m| m.strikeout), (em * 0.26, em / 20.0)),
    ];
    for r in lines.into_iter().flatten() {
        ctx.fill_path(&(at * r.to_path(0.1)));
    }
}

/// Whether `family` is the Symbol font (its codes are drawn as Greek and math characters).
fn is_symbol_family(family: &str) -> bool {
    family.trim().eq_ignore_ascii_case("symbol")
}

/// Whether `c` is in the Greek and Coptic block.
fn is_greek(c: char) -> bool {
    ('\u{0370}'..='\u{03FF}').contains(&c)
}

/// Draw the `shaped` glyphs the canvas did not take as text (`as_text`) as filled outlines.
fn draw_outlines(ctx: &mut dyn Canvas, shaped: &[(Glyph, usize)], as_text: &[bool], em: f64, style: (bool, bool), at: Affine, x_scale: f64) {
    let db = FontDb::global();
    let (bold, italic) = style;
    for ((g, _), done) in shaped.iter().zip(as_text) {
        if *done {
            continue;
        }
        if let Some(disc) = &g.disc {
            draw_disc(ctx, disc, at * Affine::translate((g.x, g.y)));
            continue;
        }
        let path = db.outline(&g.face, g.gid);
        if path.elements().is_empty() {
            continue;
        }
        let s = em / g.face.upem.max(1.0);
        let skew = if italic && !g.face.italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        let gm = at * Affine::translate((g.x, g.y)) * Affine::scale_non_uniform(x_scale, 1.0) * skew * Affine::scale(s);
        let sc = scale_of(gm);
        if !sc.is_finite() || sc > 1e5 {
            continue;
        }
        let p: BezPath = gm * path.as_ref().clone();
        if p.elements().len() > 10_000 || p.bounding_box().width() > 1e6 || p.bounding_box().height() > 1e6 {
            continue;
        }
        ctx.fill_path(&p);
        if bold && g.face.weight < 600.0 {
            ctx.set_stroke(kurbo::Stroke::new(em * 0.025 * scale_of(at)).with_join(kurbo::Join::Round));
            ctx.stroke_path(&p);
        }
    }
}

/// Offer runs of `shaped` glyphs (one face each, discs excluded) to the canvas as text, `at`
/// mapping text space to the output and `cm` the output to the canvas. Per glyph: whether the
/// canvas drew it.
fn offer_text(ctx: &mut dyn Canvas, shaped: &[(Glyph, usize)], t: &Text, em: f64, style: (bool, bool), at: Affine, cm: Affine) -> Vec<bool> {
    let mut as_text = vec![false; shaped.len()];
    // Characters for the text layer: Symbol's ASCII-identical codes and its minus sign as real
    // characters, its letters (drawn as Greek) as the private-use U+F000 + code PowerPoint's PDF
    // export writes, and Wingdings dots and arrows as the characters PowerPoint writes (one
    // character each; the glyphs drawn are unchanged).
    let symbol = is_symbol_family(&t.font.family);
    let originals: Vec<char> = t
        .text
        .chars()
        .map(|c| {
            let c = if symbol { deckcraft_text::symbol_run_text_char(c) } else { c };
            deckcraft_text::symbol_text_char(&t.font.family, c)
        })
        .collect();
    let layer: String = originals.iter().collect();
    let mut i = 0;
    while i < shaped.len() {
        let Some((g0, _)) = shaped.get(i) else { break };
        if g0.disc.is_some() && !g0.behind {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while shaped.get(j).is_some_and(|(g, _)| (g.disc.is_none() || g.behind) && g.behind == g0.behind && g.face.id() == g0.face.id()) {
            j += 1;
        }
        let part = shaped.get(i..j).unwrap_or(&[]);
        // Glyphs a disc stands in for go as invisible text under the disc (an `upright` run: the
        // canvas writes it unpainted and reports it not drawn, so the disc is drawn as a path).
        if let Some(run) = text_run(part, &originals, em, t.color, style.0, style.1, at).map(|mut r| {
            r.upright |= g0.behind;
            r
        }) && ctx.glyph_run(&run, &layer, cm * at, 1.0)
        {
            for done in as_text.iter_mut().skip(i).take(j - i) {
                *done = true;
            }
        }
        i = j;
    }
    as_text
}

/// Glyphs of one face (with their characters' indices in `chars`) as a run of text `em` text
/// units high, for a vector canvas. `None` when the glyphs would land outside sane sizes.
fn text_run(part: &[(Glyph, usize)], chars: &[char], em: f64, color: [u8; 4], bold: bool, italic: bool, at: Affine) -> Option<GlyphRun> {
    let (first, _) = part.first()?;
    let face = first.face.clone();
    let sc = scale_of(at * Affine::scale(em / face.upem.max(1.0)));
    if !sc.is_finite() || sc > 1e5 || !(em.is_finite() && em > 0.0) {
        return None;
    }
    let glyphs: Vec<(u32, f64, f64)> = part.iter().map(|(g, _)| (g.gid, g.x, g.y)).collect();
    if glyphs.iter().any(|g| !(g.1.is_finite() && g.2.is_finite())) {
        return None;
    }
    let cells: Vec<(usize, char)> = part.iter().map(|(_, ci)| (*ci, chars.get(*ci).copied().unwrap_or(' '))).collect();
    let lo = cells.iter().map(|c| c.0).min()?;
    let hi = cells.iter().map(|c| c.0).max()?.saturating_add(1);
    Some(GlyphRun {
        fake_bold: bold && face.weight < 600.0,
        fake_italic: italic && !face.italic,
        face,
        size: em,
        color: Rgba::rgba(color[0], color[1], color[2], color[3]),
        glyphs,
        cells,
        outline: None,
        outline_dash: Vec::new(),
        para: 0,
        chars: (lo, hi),
        link: false,
        alpha: 1.0,
        gradient: None,
        picture: None,
        effects: None,
        upright: false,
        label: None,
        measured: None,
        symbol_font: false,
    })
}

/// A GDI pen's stroke `width` wide: round caps and joins, or for a cosmetic dotted pen (PS_DOT /
/// PS_ALTERNATE) on/off dashes as long as the width with butt ends, so the dots stay apart.
pub(crate) fn pen_stroke(width: f64, dotted: bool) -> kurbo::Stroke {
    if dotted {
        kurbo::Stroke::new(width).with_caps(kurbo::Cap::Butt).with_join(kurbo::Join::Round).with_dashes(0.0, [width, width])
    } else {
        kurbo::Stroke::new(width).with_caps(kurbo::Cap::Round).with_join(kurbo::Join::Round)
    }
}

/// Draw the metafile `bytes` on a vector canvas, stretched over `dest` (shape units, mapped to the
/// canvas by `m`) and clipped to it: paths become paths, a bitmap in the file is drawn at its own
/// pixel size, text is drawn as text. `false` (nothing drawn) when it doesn't parse or has no size.
pub(crate) fn draw(ctx: &mut dyn Canvas, bytes: &[u8], dest: Rect, m: Affine) -> bool {
    let Ok(mut pic) = deckcraft_metafile::parse(bytes) else { return false };
    if !pic.has_size() || !dest.is_finite() || pic.fit(dest, [0.0; 4]).is_none() || !m.as_coeffs().iter().all(|v| v.is_finite()) {
        return false;
    }
    let pixmaps: Vec<Option<Arc<Pixmap>>> = pic.take_all_pixels().into_iter().map(|p| p.and_then(|(w, h, px)| premul(w, h, &px))).collect();
    let items = pic.flat();
    let mut averages: HashMap<*const Tile, peniko::Color> = HashMap::new();
    let mut two_colour: HashMap<*const Tile, Option<([u8; 8], Rgba, Rgba)>> = HashMap::new();
    // A cosmetic pen in a placeable WMF has a width at the picture's natural size and scales with
    // the picture into `dest`; without a natural size it is a hairline on the page, whatever the
    // picture's scale. A pen with a width keeps it (no wider floor than the cosmetic width itself).
    let hairline = match deckcraft_metafile::wmf_cosmetic_pen(bytes) {
        Some(((nw, nh), pen)) => {
            let s = ((dest.width() / nw).abs() * (dest.height() / nh).abs()).sqrt();
            let w = pen * s;
            if w.is_finite() { w } else { 0.0 }
        }
        None => {
            let k = scale_of(m);
            if k.is_finite() && k > 1e-12 { HAIRLINE / k } else { 0.0 }
        }
    };
    let dot_floor = {
        let k = scale_of(m);
        if k.is_finite() && k > 1e-12 { DOT_MIN / k } else { 0.0 }
    };
    ctx.set_transform(m);
    ctx.set_fill_rule(peniko::Fill::NonZero);
    ctx.push_clip_layer(&dest.to_path(0.1));
    for it in pic.place(dest, [0.0; 4]) {
        match it {
            PlacedItem::Path { path, fill, stroke, even_odd, region, dotted } => vector_clipped(ctx, m, region.as_deref(), |ctx| {
                if let Some(f) = fill {
                    ctx.set_paint(rgba(f));
                    ctx.set_fill_rule(if even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                    ctx.fill_path(&path);
                    ctx.set_fill_rule(peniko::Fill::NonZero);
                }
                if let Some((s, sw)) = stroke {
                    ctx.set_paint(rgba(s));
                    let width = sw.max(hairline);
                    ctx.set_stroke(pen_stroke(if dotted { width.max(dot_floor) } else { width }, dotted));
                    ctx.stroke_path(&path);
                }
            }),
            PlacedItem::Bitmap { index, rect, region } => vector_clipped(ctx, m, region.as_deref(), |ctx| {
                let Some(Some(pm)) = pixmaps.get(index) else { return };
                let (bw, bh) = (pm.width().max(1) as f64, pm.height().max(1) as f64);
                ctx.set_transform(m * Affine::translate((rect.x0, rect.y0)) * Affine::scale_non_uniform(rect.width() / bw, rect.height() / bh));
                ctx.draw_image(&CanvasImage { width: bw, height: bh, pixmap: Some(pm.clone()), encoded: None }, 1.0);
                ctx.set_transform(m);
            }),
            // An 8 × 8 two-colour tile (a GDI pattern brush such as a dotted gridline) is a
            // two-colour tile paint, which a vector canvas writes as a pattern of its own (a PDF
            // tiling pattern), its cells one metafile pixel as `tile` places them. Any other tile
            // is drawn as its average colour, as the raster path draws patterns too fine to show.
            PlacedItem::Pattern { index, path, even_odd, tile, region } => vector_clipped(ctx, m, region.as_deref(), |ctx| {
                let Some(Item::Pattern { tile: t, .. }) = items.get(index) else { return };
                let two = *two_colour.entry(Arc::as_ptr(t)).or_insert_with(|| two_colour_tile(t));
                let finite = tile.as_coeffs().iter().all(|v| v.is_finite());
                match two {
                    Some((_, fg, bg)) if fg == bg => ctx.set_paint(Paint::Solid(fg)),
                    Some((bits, fg, bg)) if finite => ctx.set_paint(Paint::Tile { bits, fg, bg, transform: tile }),
                    _ => {
                        let avg = *averages.entry(Arc::as_ptr(t)).or_insert_with(|| average(&t.rgba));
                        ctx.set_paint(avg);
                    }
                }
                ctx.set_fill_rule(if even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                ctx.fill_path(&path);
                ctx.set_fill_rule(peniko::Fill::NonZero);
                ctx.set_paint(Paint::Solid(Rgba::rgba(0, 0, 0, 255)));
            }),
            PlacedItem::Text { index, transform, clip, region } => vector_clipped(ctx, m, region.as_deref(), |ctx| {
                let Some(Item::Text(t)) = items.get(index) else { return };
                if let Some(c) = clip {
                    ctx.push_clip_layer(&c.to_path(0.1));
                }
                draw_text(ctx, t, transform, Some(m));
                ctx.set_transform(m);
                ctx.set_fill_rule(peniko::Fill::NonZero);
                if clip.is_some() {
                    ctx.pop_layer();
                }
            }),
            PlacedItem::Clip { path, even_odd } => {
                ctx.set_transform(m);
                ctx.set_fill_rule(if even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                ctx.push_clip_layer(&path);
                ctx.set_fill_rule(peniko::Fill::NonZero);
            }
            PlacedItem::Unclip => {
                ctx.set_transform(m);
                ctx.pop_layer();
            }
        }
    }
    ctx.set_transform(m);
    ctx.set_fill_rule(peniko::Fill::NonZero);
    ctx.pop_layer();
    true
}

/// [`clipped`] on a canvas whose transform is `m`; the region is a nonzero clip.
fn vector_clipped(ctx: &mut dyn Canvas, m: Affine, region: Option<&BezPath>, draw: impl FnOnce(&mut dyn Canvas)) {
    ctx.set_transform(m);
    ctx.set_fill_rule(peniko::Fill::NonZero);
    if let Some(region) = region {
        ctx.push_clip_layer(region);
        draw(ctx);
        ctx.set_transform(m);
        ctx.pop_layer();
    } else {
        draw(ctx);
    }
}

/// Mean scale of an affine transform's linear part.
fn scale_of(m: Affine) -> f64 {
    m.determinant().abs().sqrt()
}

/// The face's Windows ascent and descent (OS/2 `usWinAscent`/`usWinDescent`, as GDI measures the
/// cell), in font units; the typographic ones when the font has no OS/2 table.
fn win_metrics(face: &FontFace) -> (f64, f64) {
    use skrifa::raw::TableProvider as _;
    let os2 = face.skrifa().and_then(|f| f.os2().ok()).map(|o| (f64::from(o.us_win_ascent()), f64::from(o.us_win_descent())));
    match os2 {
        Some((a, d)) if a + d > 0.0 => (a, d),
        _ => (face.ascent.max(0.0), face.descent.max(0.0)),
    }
}

/// OS/2 `xAvgCharWidth` in font units (half an em without it).
fn avg_char_width(face: &FontFace) -> f64 {
    use skrifa::raw::TableProvider as _;
    face.skrifa().and_then(|f| f.os2().ok()).map(|o| f64::from(o.x_avg_char_width())).filter(|w| *w > 0.0).unwrap_or(face.upem * 0.5)
}

/// Legacy Windows average of lowercase Latin letters and space, used by LOGFONT widths for
/// metric-compatible substitutes of the classic core fonts.
fn legacy_avg_char_width(face: &FontFace) -> Option<f64> {
    let f = face.skrifa()?;
    let cmap = f.charmap();
    let metrics = f.glyph_metrics(skrifa::instance::Size::unscaled(), face.location());
    let weighted = [
        ('a', 64.0),
        ('b', 14.0),
        ('c', 27.0),
        ('d', 35.0),
        ('e', 100.0),
        ('f', 20.0),
        ('g', 14.0),
        ('h', 42.0),
        ('i', 63.0),
        ('j', 3.0),
        ('k', 6.0),
        ('l', 35.0),
        ('m', 20.0),
        ('n', 56.0),
        ('o', 56.0),
        ('p', 17.0),
        ('q', 4.0),
        ('r', 49.0),
        ('s', 56.0),
        ('t', 71.0),
        ('u', 31.0),
        ('v', 10.0),
        ('w', 18.0),
        ('x', 3.0),
        ('y', 18.0),
        ('z', 2.0),
        (' ', 166.0),
    ];
    let mut sum = 0.0;
    for (character, weight) in weighted {
        let glyph = cmap.map(character)?;
        if glyph.to_u32() == 0 {
            return None;
        }
        sum += f64::from(metrics.advance_width(glyph)?) * weight;
    }
    let average = sum / 1000.0;
    (average.is_finite() && average > 0.0).then_some(average)
}

/// Returns the legacy metric only when a classic LOGFONT face is drawn with a substitute.
fn legacy_substitute_avg_char_width(requested: &str, face: &FontFace) -> Option<f64> {
    let requested = requested.trim();
    let canonical = ["Arial", "Times New Roman", "Courier New"].into_iter().find(|name| requested.eq_ignore_ascii_case(name))?;
    if face.family.trim().eq_ignore_ascii_case(canonical) {
        return None;
    }
    legacy_avg_char_width(face)
}

fn rgba(c: [u8; 4]) -> peniko::Color {
    peniko::Color::from_rgba8(c[0], c[1], c[2], c[3])
}

/// A metafile brush tile as the bits and colours of a [`Paint::Tile`]: `Some` when it is 8 × 8 and
/// its pixels take at most two colours (alpha included). The darker colour is the foreground (its
/// cells set bits, as [`crate::pattern_is_fg`] reads them); a one-colour tile is all foreground,
/// with the same colour as background.
fn two_colour_tile(t: &Tile) -> Option<([u8; 8], Rgba, Rgba)> {
    if t.width != 8 || t.height != 8 || t.rgba.len() != 8 * 8 * 4 {
        return None;
    }
    let px = t.rgba.as_chunks::<4>().0;
    let first = *px.first()?;
    let second = px.iter().copied().find(|p| *p != first);
    if second.is_some_and(|s| px.iter().any(|p| *p != first && *p != s)) {
        return None;
    }
    let luma = |p: [u8; 4]| u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114;
    let (fg, bg) = match second {
        Some(s) if luma(s) < luma(first) => (s, first),
        Some(s) => (first, s),
        None => (first, first),
    };
    let mut bits = [0u8; 8];
    for (row, line) in bits.iter_mut().zip(px.chunks(8)) {
        for (x, p) in line.iter().enumerate() {
            if *p == fg {
                *row |= 0x80 >> x;
            }
        }
    }
    let col = |p: [u8; 4]| Rgba::rgba(p[0], p[1], p[2], p[3]);
    Some((bits, col(fg), col(bg)))
}

/// The average colour of straight RGBA pixels (alpha-weighted).
fn average(px: &[u8]) -> peniko::Color {
    let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for p in px.as_chunks::<4>().0 {
        let w = u64::from(p[3]);
        r += u64::from(p[0]) * w;
        g += u64::from(p[1]) * w;
        b += u64::from(p[2]) * w;
        a += w;
        n += 1;
    }
    if a == 0 || n == 0 {
        return peniko::Color::from_rgba8(0, 0, 0, 0);
    }
    peniko::Color::from_rgba8((r / a) as u8, (g / a) as u8, (b / a) as u8, (a / n) as u8)
}

/// Straight RGBA rows to a premultiplied pixmap.
fn premul(w: u32, h: u32, px: &[u8]) -> Option<Arc<Pixmap>> {
    if w == 0 || h == 0 || w > u16::MAX as u32 || h > u16::MAX as u32 || px.len() < w as usize * h as usize * 4 {
        return None;
    }
    let data = px
        .as_chunks::<4>()
        .0
        .iter()
        .take(w as usize * h as usize)
        .map(|p| {
            let a = p[3] as u16;
            let m = |c: u8| ((c as u16 * a + 127) / 255) as u8;
            vello_cpu::color::PremulRgba8 { r: m(p[0]), g: m(p[1]), b: m(p[2]), a: p[3] }
        })
        .collect();
    Some(Arc::new(Pixmap::from_parts(data, w as u16, h as u16)))
}
