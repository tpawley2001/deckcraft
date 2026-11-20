//! Cosmetic (zero-width) pens in an MM_TEXT placeable WMF that also sets a window extent. The window
//! spans the picture's natural size, so one logical unit is natural size / window extent, and that is
//! the width PowerPoint's PDF export strokes (measured on reference box: natural 600 x 850 pt, window
//! 2400 x 3400 -> 0.242 pt). Other mapping modes keep the 0.14 pt hairline.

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

/// A placeable WMF with bounding box (0, 0, 144, 72) at 72 units per inch (natural size 144 x 72 pt).
/// `pre` records come first (map mode, window org/ext); then a cosmetic black pen draws one
/// horizontal line across the middle of window `(ww, wh)`.
fn wmf(pre: Vec<Vec<u8>>, ww: i16, wh: i16) -> Vec<u8> {
    let mut recs = pre;
    recs.extend([
        rec(0x02FA, &[0, 0, 0, 0, 0]),
        rec(0x012D, &[0]),
        rec(0x0214, &[wh / 2, ww / 28]),
        rec(0x0213, &[wh / 2, ww - ww / 28]),
        rec(0, &[]),
    ]);
    let body = recs.concat();
    let mut f = Vec::new();
    f.extend(0x9AC6_CDD7u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    for v in [0i16, 0, 144, 72] {
        f.extend(v.to_le_bytes());
    }
    f.extend(72u16.to_le_bytes());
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

fn org() -> Vec<u8> {
    rec(0x020B, &[0, 0])
}

fn ext(w: i16, h: i16) -> Vec<u8> {
    rec(0x020C, &[h, w])
}

fn map_mode(m: i16) -> Vec<u8> {
    rec(0x0103, &[m])
}

// Natural size 144 x 72 pt drawn into a 200 x 100 frame.
const FRAME_SCALE: f64 = 200.0 / 144.0;

fn assert_width(file: &[u8], want_pt: f64, what: &str) {
    let mut c = Strokes::default();
    assert!(crate::metafile::draw(&mut c, file, Rect::new(0.0, 0.0, 200.0, 100.0), Affine::IDENTITY), "{what}: the picture draws");
    assert!(!c.widths.is_empty(), "{what}: the line is stroked");
    let want = want_pt * FRAME_SCALE;
    for w in c.widths {
        assert!((w - want).abs() < 1e-3, "{what}: stroke width {w:.4}, want {want:.4}");
    }
}

#[test]
fn mm_text_window_four_times_the_bounds_is_a_quarter_point() {
    assert_width(&wmf(vec![org(), ext(576, 288)], 576, 288), 0.25, "MM_TEXT, window 576 x 288");
}

#[test]
fn mm_text_window_equal_to_the_bounds_is_one_point() {
    assert_width(&wmf(vec![org(), ext(144, 72)], 144, 72), 1.0, "MM_TEXT, window 144 x 72");
}

#[test]
fn mm_text_fine_window_keeps_the_0_14_floor() {
    assert_width(&wmf(vec![org(), ext(2880, 1440)], 2880, 1440), 0.14, "MM_TEXT, window 2880 x 1440");
}

#[test]
fn mm_text_last_window_extent_wins() {
    assert_width(&wmf(vec![org(), ext(144, 72), ext(576, 288)], 576, 288), 0.25, "two window extents");
}

#[test]
fn anisotropic_after_the_window_extent_stays_0_14() {
    assert_width(&wmf(vec![org(), ext(576, 288), map_mode(8)], 576, 288), 0.14, "MM_ANISOTROPIC after SetWindowExt");
}
