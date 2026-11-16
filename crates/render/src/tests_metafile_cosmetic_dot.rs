//! A cosmetic PS_DOT pen in an EMF strokes on a vector canvas (PDF export) as dashes `[w w]` at
//! phase 0, `w` the stroke's own width, with butt ends; a solid cosmetic pen keeps an undashed stroke.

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

fn u(vals: &[u32]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn erec(typ: u32, payload: &[u8]) -> Vec<u8> {
    let mut v = typ.to_le_bytes().to_vec();
    v.extend(((8 + payload.len()) as u32).to_le_bytes());
    v.extend(payload);
    v
}

/// An EMF (bounds 0..100, frame 0..2000 hundredths of a mm) whose EMR_CREATEPEN has `style`, width
/// 0, black, and draws one horizontal line.
fn line_emf(style: u32) -> Vec<u8> {
    let body = [
        erec(38, &u(&[1, style, 0, 0, 0])),
        erec(37, &u(&[1])),
        erec(27, &u(&[10, 50])),
        erec(54, &u(&[90, 50])),
    ]
    .concat();
    let eof = erec(14, &[0; 12]);
    let mut h = vec![0u8; 88];
    h[0..4].copy_from_slice(&1u32.to_le_bytes());
    h[4..8].copy_from_slice(&88u32.to_le_bytes());
    h[8..24].copy_from_slice(&u(&[0, 0, 100, 100]));
    h[24..40].copy_from_slice(&u(&[0, 0, 2000, 2000]));
    h[40..44].copy_from_slice(&0x464D_4520u32.to_le_bytes());
    h[44..48].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    h[48..52].copy_from_slice(&((88 + body.len() + eof.len()) as u32).to_le_bytes());
    h[52..56].copy_from_slice(&6u32.to_le_bytes());
    h[56..58].copy_from_slice(&1u16.to_le_bytes());
    h[72..88].copy_from_slice(&u(&[1000, 1000, 200, 200]));
    h.extend(body);
    h.extend(eof);
    h
}

fn strokes(style: u32) -> Vec<kurbo::Stroke> {
    let mut c = Strokes::default();
    let drawn = crate::metafile::draw(&mut c, &line_emf(style), Rect::new(0.0, 0.0, 100.0, 100.0), Affine::IDENTITY);
    assert!(drawn, "the picture draws");
    c.done
}

#[test]
fn cosmetic_dot_pen_strokes_width_dashes_with_butt_ends() {
    for style in [2, 8] {
        let s = strokes(style);
        assert_eq!(s.len(), 1, "one stroke for style {style}");
        let w = s[0].width;
        assert!(w > 0.0, "a visible hairline");
        assert_eq!(s[0].dash_pattern.as_slice(), &[w, w], "on = off = the width, style {style}");
        assert_eq!(s[0].dash_offset, 0.0);
        assert_eq!(s[0].start_cap, kurbo::Cap::Butt);
        assert_eq!(s[0].end_cap, kurbo::Cap::Butt);
    }
}

#[test]
fn solid_cosmetic_pen_is_not_dashed() {
    let s = strokes(0);
    assert_eq!(s.len(), 1);
    assert!(s[0].dash_pattern.is_empty(), "a solid pen is not dashed");
    assert_eq!(s[0].start_cap, kurbo::Cap::Round);
}
