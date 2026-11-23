//! Dotted cosmetic pens in a shrunk placeable WMF keep a minimum page width on vector canvases.

use super::{Affine, BezPath, Canvas, CanvasImage, Paint, Rect, canvas};

#[derive(Default)]
struct Strokes {
    done: Vec<kurbo::Stroke>,
    current: Option<kurbo::Stroke>,
}

impl Canvas for Strokes {
    fn set_transform(&mut self, _t: Affine) {}
    fn set_paint_to(&mut self, _p: Paint) {}
    fn set_stroke(&mut self, s: kurbo::Stroke) {
        self.current = Some(s);
    }
    fn set_fill_rule(&mut self, _r: canvas::FillRule) {}
    fn fill_path(&mut self, _p: &BezPath) {}
    fn stroke_path(&mut self, _p: &BezPath) {
        if let Some(s) = &self.current {
            self.done.push(s.clone());
        }
    }
    fn push_layer(&mut self, _clip: Option<&BezPath>, _opacity: Option<f32>) {}
    fn pop_layer(&mut self) {}
    fn draw_image(&mut self, _img: &CanvasImage, _alpha: f64) {}
}

fn record(function: u16, params: &[u16]) -> Vec<u8> {
    let mut v = ((3 + params.len()) as u32).to_le_bytes().to_vec();
    v.extend(function.to_le_bytes());
    for p in params {
        v.extend(p.to_le_bytes());
    }
    v
}

fn wmf(style: u16) -> Vec<u8> {
    let records = [
        record(0x020c, &[1440, 1440]),        // SETWINDOWEXT (y, x)
        record(0x02fa, &[style, 0, 0, 0, 0]), // CREATEPENINDIRECT
        record(0x012d, &[0]),
        record(0x0214, &[720, 0]),    // MOVETO
        record(0x0213, &[720, 1440]), // LINETO
        record(0, &[]),
    ]
    .concat();
    let mut out = Vec::new();
    out.extend(0x9ac6cdd7u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    for x in [0i16, 0, 1440, 1440] {
        out.extend(x.to_le_bytes());
    }
    out.extend(1440u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(9u16.to_le_bytes());
    out.extend(0x0300u16.to_le_bytes());
    out.extend(((records.len() / 2 + 9) as u32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(records);
    out
}

fn strokes(style: u16, dest: Rect, transform: Affine) -> Vec<kurbo::Stroke> {
    let mut c = Strokes::default();
    let bytes = wmf(style);
    assert!(deckcraft_metafile::parse(&bytes).is_ok(), "WMF fixture parses: {:?}", deckcraft_metafile::parse(&bytes).err());
    let drawn = crate::metafile::draw(&mut c, &bytes, dest, transform);
    assert!(drawn, "the picture draws");
    c.done
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1e-9, "{actual} != {expected}");
}

#[test]
fn dotted_cosmetic_pen_in_shrunk_placeable_wmf_keeps_minimum_page_width() {
    let small = Rect::new(0.0, 0.0, 7.2, 7.2);
    for (transform, expected) in [(Affine::IDENTITY, 0.14), (Affine::scale(2.0), 0.07)] {
        let s = strokes(2, small, transform);
        assert_eq!(s.len(), 1);
        close(s[0].width, expected);
        assert_eq!(s[0].dash_pattern.len(), 2);
        close(s[0].dash_pattern[0], expected);
        close(s[0].dash_pattern[1], expected);
    }

    let solid = strokes(0, small, Affine::IDENTITY);
    assert_eq!(solid.len(), 1);
    assert!(solid[0].width < 0.14);
    assert!(solid[0].dash_pattern.is_empty());

    let large = strokes(2, Rect::new(0.0, 0.0, 720.0, 720.0), Affine::IDENTITY);
    assert_eq!(large.len(), 1);
    let width = large[0].width;
    assert!(width > 0.14);
    assert_eq!(large[0].dash_pattern.len(), 2);
    close(large[0].dash_pattern[0], width);
    close(large[0].dash_pattern[1], width);
}
