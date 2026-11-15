//! Metafile pictures on a vector canvas (PDF export). PowerPoint's PDF export draws a WMF as a form
//! at the picture's natural size (placeable bounding box / Inch) scaled to the frame; inside it a
//! cosmetic (zero-width) pen strokes max(0.14 pt, one MM_TEXT logical unit) at that natural size, so
//! the hairline scales with the picture (measured on PowerPoint-made PDFs: anisotropic pictures
//! 0.14 pt at logical units of 0.0146 and 0.125 pt; MM_TEXT 0.14 pt at 0.0155-0.121 pt units and
//! 0.242 pt at 0.25 pt units). Without a placeable header the natural size is unknown and the pen
//! stays a 0.24 pt hairline on the page. A thin logical pen keeps its own placed width.

use super::{Affine, BezPath, Canvas, CanvasImage, Paint, Rect, canvas};

#[derive(Default)]
struct Strokes {
    widths: Vec<f64>,
    current: f64,
}

impl Canvas for Strokes {
    fn set_transform(&mut self, _t: Affine) {}
    fn set_paint_to(&mut self, _p: Paint) {}
    fn set_stroke(&mut self, s: kurbo::Stroke) {
        self.current = s.width;
    }
    fn set_fill_rule(&mut self, _r: canvas::FillRule) {}
    fn fill_path(&mut self, _p: &BezPath) {}
    fn stroke_path(&mut self, _p: &BezPath) {
        self.widths.push(self.current);
    }
    fn push_layer(&mut self, _clip: Option<&BezPath>, _opacity: Option<f32>) {}
    fn pop_layer(&mut self) {}
    fn draw_image(&mut self, _img: &CanvasImage, _alpha: f64) {}
}

fn rec(func: u16, params: &[i16]) -> Vec<u8> {
    let mut v = ((3 + params.len()) as u32).to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    for p in params {
        v.extend(p.to_le_bytes());
    }
    v
}

/// A WMF of `w` x `h` logical units that selects a solid black pen `pen_width` logical units wide
/// and draws one horizontal line. `inch`: Some(units per inch) writes the placeable header with
/// bounding box (0, 0, w, h); None writes a plain WMF with SetWindowOrg/SetWindowExt. `anisotropic`
/// adds SetMapMode(MM_ANISOTROPIC) + the window org/ext before drawing.
fn line_wmf(pen_width: i16, w: i16, h: i16, inch: Option<u16>, anisotropic: bool) -> Vec<u8> {
    let mut recs = Vec::new();
    if anisotropic {
        recs.push(rec(0x0103, &[8]));
    }
    if anisotropic || inch.is_none() {
        recs.push(rec(0x020B, &[0, 0]));
        recs.push(rec(0x020C, &[h, w]));
    }
    // CREATEPENINDIRECT (PS_SOLID, width point (w, 0), COLORREF black), SELECTOBJECT 0,
    // MOVETO (y, x), LINETO (y, x), EOF.
    recs.extend([
        rec(0x02FA, &[0, pen_width, 0, 0, 0]),
        rec(0x012D, &[0]),
        rec(0x0214, &[h / 2, w / 28]),
        rec(0x0213, &[h / 2, w - w / 28]),
        rec(0, &[]),
    ]);
    let body = recs.concat();
    let mut f = Vec::new();
    if let Some(inch) = inch {
        f.extend(0x9AC6_CDD7u32.to_le_bytes());
        f.extend(0u16.to_le_bytes());
        for v in [0i16, 0, w, h] {
            f.extend(v.to_le_bytes());
        }
        f.extend(inch.to_le_bytes());
        f.extend(0u32.to_le_bytes());
        let check = f.chunks(2).fold(0u16, |a, c| a ^ u16::from_le_bytes([c[0], c[1]]));
        f.extend(check.to_le_bytes());
    }
    let total = (18 + body.len()) / 2;
    for v in [1u16, 9, 0x300] {
        f.extend(v.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(8u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f
}

/// Stroke widths (canvas units) when `wmf` is drawn into a 200 x 100 frame under `m`.
fn stroke_widths(wmf: &[u8], m: Affine) -> Vec<f64> {
    let mut c = Strokes::default();
    assert!(crate::metafile::draw(&mut c, wmf, Rect::new(0.0, 0.0, 200.0, 100.0), m), "the picture draws");
    assert!(!c.widths.is_empty(), "the line is stroked");
    c.widths
}

fn assert_all(widths: Vec<f64>, want: f64, what: &str) {
    for w in widths {
        assert!((w - want).abs() < 1e-3, "{what}: stroke width {w:.4}, want {want:.4}");
    }
}

// Natural size of the placeable pictures below: 144 x 72 pt; the 200 x 100 frame scales it by 200/144.
const FRAME_SCALE: f64 = 200.0 / 144.0;

#[test]
fn cosmetic_pen_fine_units_is_0_14_pt_at_natural_size() {
    // 1440 units per inch: one logical unit is 0.05 pt < 0.14 pt.
    let wmf = line_wmf(0, 2880, 1440, Some(1440), false);
    assert_all(stroke_widths(&wmf, Affine::IDENTITY), 0.14 * FRAME_SCALE, "MM_TEXT, 0.05 pt units");
}

#[test]
fn cosmetic_pen_coarse_mm_text_units_is_one_logical_unit() {
    // 288 units per inch: one logical unit is 0.25 pt (6ce7934514: PowerPoint 0.242 pt).
    let wmf = line_wmf(0, 576, 288, Some(288), false);
    assert_all(stroke_widths(&wmf, Affine::IDENTITY), 0.25 * FRAME_SCALE, "MM_TEXT, 0.25 pt units");
}

#[test]
fn cosmetic_pen_anisotropic_is_0_14_pt_whatever_the_units() {
    // Same coarse 0.25 pt units, but MM_ANISOTROPIC: PowerPoint keeps 0.14 pt (5b59bdceaf, 782e1e36ee).
    let wmf = line_wmf(0, 576, 288, Some(288), true);
    assert_all(stroke_widths(&wmf, Affine::IDENTITY), 0.14 * FRAME_SCALE, "MM_ANISOTROPIC, 0.25 pt units");
}

#[test]
fn cosmetic_pen_scales_with_the_picture_not_the_page() {
    // A smaller frame thins the hairline (782e1e36ee: 433 pt picture in a 211 pt frame -> 0.068 pt);
    // the canvas transform applies on top like any other width.
    let wmf = line_wmf(0, 2880, 1440, Some(1440), false);
    assert_all(stroke_widths(&wmf, Affine::scale(2.0)), 0.14 * FRAME_SCALE, "canvas units under a 2x transform");
}

#[test]
fn cosmetic_pen_without_placeable_header_stays_a_page_hairline() {
    // No natural size: unchanged 0.24 pt on the page.
    let wmf = line_wmf(0, 2880, 1440, None, false);
    assert_all(stroke_widths(&wmf, Affine::IDENTITY), 0.24, "plain WMF, identity");
    assert_all(stroke_widths(&wmf, Affine::scale(2.0)), 0.12, "plain WMF, 2x canvas (0.24 pt on the page)");
}

#[test]
fn thin_logical_pen_keeps_its_own_width() {
    // 8 logical units of 200/2880 pt each.
    let wmf = line_wmf(8, 2880, 1440, Some(1440), false);
    assert_all(stroke_widths(&wmf, Affine::IDENTITY), 8.0 * 200.0 / 2880.0, "8-unit pen");
}
