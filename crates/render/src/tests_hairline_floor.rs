//! Hairline outlines on a vector canvas (PDF export): a line thinner than half a point keeps its
//! own width on the page, floored at 0.14 pt (PowerPoint's thinnest line, which its PDF export
//! writes for `a:ln w="0"`), instead of being widened to 0.5 pt. Pixel canvases keep their
//! half-pixel floor.

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};

/// A vector canvas (no pixel context) that records, for every stroked path, the stroke width on
/// the page: the width under the current transform.
#[derive(Default)]
struct PageStrokes {
    t: Affine,
    width: f64,
    widths: Vec<f64>,
}

impl Canvas for PageStrokes {
    fn set_transform(&mut self, t: Affine) {
        self.t = t;
    }
    fn set_paint_to(&mut self, _p: Paint) {}
    fn set_stroke(&mut self, s: kurbo::Stroke) {
        self.width = s.width;
    }
    fn set_fill_rule(&mut self, _r: canvas::FillRule) {}
    fn fill_path(&mut self, _p: &BezPath) {}
    fn stroke_path(&mut self, _p: &BezPath) {
        self.widths.push(self.width * self.t.determinant().abs().sqrt());
    }
    fn push_layer(&mut self, _clip: Option<&BezPath>, _opacity: Option<f32>) {}
    fn pop_layer(&mut self) {}
    fn draw_image(&mut self, _img: &CanvasImage, _alpha: f64) {}
}

fn black_line(emu: i64) -> Option<Line> {
    Some(Line { fill: Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0, 0, 0)) }), width: Some(emu as f64 / 12700.0), ..Default::default() })
}

fn rect(id: u32, xfrm: Xfrm, emu: i64) -> Shape {
    Shape { id: ShapeId(id), xfrm: Some(xfrm), fill: Some(Fill::None), line: black_line(emu), ..Default::default() }
}

fn deck_with(shape: Shape) -> Presentation {
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

/// The page widths of every stroke drawn for slide 0 on a vector canvas in points.
fn page_widths(p: &Presentation) -> Vec<f64> {
    let mut c = PageStrokes::default();
    draw_slide(&mut c, p, 0, &RenderOpts { scale: 1.0, ..Default::default() }, Affine::IDENTITY);
    c.widths
}

fn assert_one_stroke(p: &Presentation, want: f64, what: &str) {
    let w = page_widths(p);
    assert_eq!(w.len(), 1, "{what}: strokes {w:?}");
    assert!((w[0] - want).abs() < 0.005, "{what}: stroked {} pt on the page, PowerPoint writes {want}", w[0]);
}

#[test]
fn thin_outlines_keep_their_width_down_to_the_hairline_floor() {
    for (emu, want) in [(0, 0.14), (7, 0.14), (1778, 0.14), (3175, 0.25), (5080, 0.4), (6350, 0.5), (9525, 0.75)] {
        let p = deck_with(rect(2, Xfrm::new(100.0, 100.0, 300.0, 200.0), emu));
        assert_one_stroke(&p, want, &format!("a:ln w=\"{emu}\""));
    }
}

#[test]
fn hairline_floor_is_measured_on_the_page_inside_a_scaled_group() {
    // The group shows its children at half size: a zero-width line still strokes 0.14 pt on the
    // page, not 0.07.
    let child = rect(3, Xfrm::new(0.0, 0.0, 600.0, 400.0), 0);
    let group = Shape {
        id: ShapeId(4),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        kind: ShapeKind::Group { children: vec![child], child: Xfrm::new(0.0, 0.0, 600.0, 400.0) },
        ..Default::default()
    };
    assert_one_stroke(&deck_with(group), 0.14, "w=0 in a half-size group");
}

#[test]
fn no_line_strokes_nothing() {
    let mut sh = rect(5, Xfrm::new(100.0, 100.0, 300.0, 200.0), 0);
    sh.line = Some(Line { fill: Some(Fill::None), ..Default::default() });
    assert!(page_widths(&deck_with(sh)).is_empty());
}

#[test]
fn zero_width_outline_stays_visible_in_pixels() {
    let p = deck_with(rect(6, Xfrm::new(100.0, 100.0, 300.0, 200.0), 0));
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let w = img.width as usize;
    // Down the left edge at x = 100, half way between top and bottom.
    let dark = (98..=102).filter_map(|x| img.pixels.get((200 * w + x) * 4)).map(|v| 255 - *v as u32).max().unwrap_or(0);
    // Half a pixel across a pixel boundary: about a quarter coverage in each of two pixels.
    assert!(dark >= 50, "the hairline shows on screen (darkest {dark})");
}
