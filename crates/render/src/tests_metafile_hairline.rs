//! Metafile pictures on a vector canvas (PDF export): a cosmetic (zero-width) pen strokes about
//! 0.24 pt on the page, as PowerPoint's PDF export draws it, and a thin logical pen keeps its own
//! placed width instead of being widened to a 0.75 pt floor.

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

/// A placeable WMF, 2880 x 1440 logical units at 1440 units per inch, that selects a solid black
/// pen `pen_width` logical units wide and draws one horizontal line.
fn line_wmf(pen_width: i16) -> Vec<u8> {
    fn rec(func: u16, params: &[i16]) -> Vec<u8> {
        let mut v = ((3 + params.len()) as u32).to_le_bytes().to_vec();
        v.extend(func.to_le_bytes());
        for p in params {
            v.extend(p.to_le_bytes());
        }
        v
    }
    // CREATEPENINDIRECT (PS_SOLID, width point (w, 0), COLORREF black), SELECTOBJECT 0,
    // MOVETO (y, x), LINETO (y, x), EOF.
    let body = [rec(0x02FA, &[0, pen_width, 0, 0, 0]), rec(0x012D, &[0]), rec(0x0214, &[720, 100]), rec(0x0213, &[720, 2780]), rec(0, &[])].concat();
    let mut f = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    f.extend(0u16.to_le_bytes());
    for v in [0i16, 0, 2880, 1440] {
        f.extend(v.to_le_bytes());
    }
    f.extend(1440u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    let check = f.chunks(2).fold(0u16, |a, c| a ^ u16::from_le_bytes([c[0], c[1]]));
    f.extend(check.to_le_bytes());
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

fn stroke_widths(pen_width: i16, m: Affine) -> Vec<f64> {
    let mut c = Strokes::default();
    assert!(crate::metafile::draw(&mut c, &line_wmf(pen_width), Rect::new(0.0, 0.0, 200.0, 100.0), m), "the picture draws");
    assert!(!c.widths.is_empty(), "the line is stroked");
    c.widths
}

#[test]
fn cosmetic_pen_strokes_a_quarter_point_hairline() {
    for w in stroke_widths(0, Affine::IDENTITY) {
        assert!((w - 0.24).abs() < 1e-6, "cosmetic pen width {w}, PowerPoint draws 0.24 pt");
    }
}

#[test]
fn cosmetic_pen_hairline_is_measured_on_the_page() {
    // The canvas is scaled 2x, so 0.12 canvas units are 0.24 pt on the page.
    for w in stroke_widths(0, Affine::scale(2.0)) {
        assert!((w - 0.12).abs() < 1e-6, "cosmetic pen width {w} canvas units, want 0.12 (0.24 pt on the page)");
    }
}

#[test]
fn thin_logical_pen_keeps_its_own_width() {
    // 8 logical units of 200/2880 pt each.
    let want = 8.0 * 200.0 / 2880.0;
    for w in stroke_widths(8, Affine::IDENTITY) {
        assert!((w - want).abs() < 1e-3, "pen width {w}, want {want:.4} (no 0.75 pt floor)");
    }
}
