//! One line of text drawn in a given face: font previews (the Home font list shows each family in
//! its own typeface).

use deckcraft_color::Rgba;
use deckcraft_fonts::{FontDb, FontFace};
use kurbo::Affine;
use vello_cpu::{RenderContext, Resources};

use crate::geometry::color;
use crate::raster::Image;

/// Largest preview side in pixels: a line of text never needs more, and hostile sizes stay cheap.
const MAX_SIDE: u16 = 4096;

/// What a cut name ends with.
const ELLIPSIS: &str = "…";

/// Renders `text` in `face` at `size` points, black on white, in a `w` × `h` point box with
/// `margin` points of padding, at `scale` pixels per point. The text is vertically centred; when
/// it is wider than `w - 2 * margin` it is cut and ends with "…". Hostile sizes are clamped, so
/// any input yields an image of at least 1 × 1 pixels.
pub fn render_text_line(face: &FontFace, text: &str, size: f32, w: f32, h: f32, margin: f32, scale: f32) -> Image {
    let fin = |v: f32, d: f64| if v.is_finite() && v >= 0.0 { f64::from(v) } else { d };
    let size = fin(size, 12.0).clamp(1.0, 1000.0);
    let w = fin(w, 1.0).min(f64::from(MAX_SIDE));
    let h = fin(h, 1.0).min(256.0);
    let margin = fin(margin, 0.0).min(1000.0);
    let scale = if scale.is_finite() && scale > 0.0 { f64::from(scale).clamp(0.1, 16.0) } else { 1.0 };
    let side = |v: f64, max: f64| (v * scale).ceil().clamp(1.0, max) as u16;
    let (pw, ph) = (side(w, f64::from(MAX_SIDE)), side(h, 256.0));

    let mut ctx = RenderContext::new_with(pw, ph, vello_cpu::RenderSettings { num_threads: 0, ..Default::default() });
    ctx.set_transform(Affine::IDENTITY);
    ctx.set_paint(color(Rgba::WHITE, 1.0));
    ctx.fill_rect(&kurbo::Rect::new(0.0, 0.0, f64::from(pw), f64::from(ph)));
    ctx.set_paint(color(Rgba::BLACK, 1.0));

    let upem = if face.upem.is_finite() && face.upem > 0.0 { face.upem } else { 1000.0 };
    let k = size / upem;
    let ascent = if face.ascent.is_finite() { face.ascent.clamp(0.0, upem * 4.0) } else { upem * 0.8 };
    let descent = if face.descent.is_finite() { face.descent.clamp(0.0, upem * 4.0) } else { upem * 0.2 };
    let baseline = ((h - (ascent + descent) * k) / 2.0).max(margin.min(h / 2.0)) + ascent * k;
    let text = truncate_to_fit(face, text, k, (w - 2.0 * margin).max(0.0));

    let view = Affine::scale(scale);
    let db = FontDb::global();
    let mut x = margin;
    for g in deckcraft_fonts::shape(face, &text, &[], |c| c) {
        let o = db.outline(face, g.gid);
        ctx.set_transform(view * Affine::translate((x + f64::from(g.x_offset) * k, baseline - f64::from(g.y_offset) * k)) * Affine::scale(k));
        ctx.fill_path(&o);
        x += f64::from(g.x_advance) * k;
        if x > w {
            break;
        }
    }

    ctx.flush();
    let mut pixels = vec![0u8; usize::from(pw) * usize::from(ph) * 4];
    let mut res = Resources::new();
    if let Some(pm) = vello_cpu::PixmapMut::new(pw, ph, &mut pixels) {
        ctx.render(pm, &mut res);
    }
    Image { width: u32::from(pw), height: u32::from(ph), pixels }
}

fn advance_of(face: &FontFace, text: &str, k: f64) -> f64 {
    deckcraft_fonts::shape(face, text, &[], |c| c).iter().map(|g| f64::from(g.x_advance) * k).sum()
}

/// `text` if it fits in `max_w` points, else its longest prefix that fits with "…" after it.
fn truncate_to_fit(face: &FontFace, text: &str, k: f64, max_w: f64) -> String {
    if advance_of(face, text, k) <= max_w {
        return text.to_string();
    }
    let room = max_w - advance_of(face, ELLIPSIS, k);
    if room <= 0.0 {
        return ELLIPSIS.to_string();
    }
    let mut best = "";
    for (idx, _) in text.char_indices().skip(1) {
        let Some(prefix) = text.get(..idx) else { continue };
        if advance_of(face, prefix, k) > room {
            break;
        }
        best = prefix;
    }
    format!("{}{ELLIPSIS}", best.trim_end())
}
