//! A cropped metafile picture on a vector canvas (the PDF export) shows only the part inside its
//! frame. A positive `a:srcRect` crop (ECMA-376 Part 1 §20.1.8.55) makes the whole picture larger
//! than the frame; the cut-away parts must not be drawn around it. Padding (negative crop) and no
//! crop draw as before.
#![allow(clippy::unwrap_used)]

use super::{Affine, BezPath, Canvas, CanvasImage, Fallback, Paint, Rect, RenderOpts, canvas, draw_slide};
use deckcraft_color::Rgba;
use deckcraft_model::style::{PictureFill, PictureMode};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use kurbo::Shape as _;

/// A vector canvas that records the clip layers pushed and, for every solid red fill, the
/// effective clip (all active clips intersected, device space) and every active clip.
#[derive(Default)]
struct Clips {
    t: Affine,
    paint: Option<Paint>,
    /// Active layers: the clip (device space) if any, and the opacity.
    stack: Vec<(Option<Rect>, Option<f32>)>,
    clip_layers: usize,
    opacity_layers: Vec<f32>,
    /// Red fills: device bounds, active clips.
    fills: Vec<(Rect, Vec<Rect>)>,
}

const RED: Rgba = Rgba::rgba(255, 0, 0, 255);

impl Clips {
    fn effective(clips: &[Rect]) -> Option<Rect> {
        clips.iter().copied().reduce(|a, b| a.intersect(b))
    }
}

impl Canvas for Clips {
    fn set_transform(&mut self, t: Affine) {
        self.t = t;
    }
    fn set_paint_to(&mut self, p: Paint) {
        self.paint = Some(p);
    }
    fn set_stroke(&mut self, _s: kurbo::Stroke) {}
    fn set_fill_rule(&mut self, _r: canvas::FillRule) {}
    fn fill_path(&mut self, p: &BezPath) {
        if self.paint == Some(Paint::Solid(RED)) {
            let clips = self.stack.iter().filter_map(|l| l.0).collect();
            self.fills.push((self.t.transform_rect_bbox(p.bounding_box()), clips));
        }
    }
    fn stroke_path(&mut self, _p: &BezPath) {}
    fn push_layer(&mut self, clip: Option<&BezPath>, opacity: Option<f32>) {
        let clip = clip.map(|c| self.t.transform_rect_bbox(c.bounding_box()));
        if clip.is_some() {
            self.clip_layers += 1;
        }
        if let Some(o) = opacity {
            self.opacity_layers.push(o);
        }
        self.stack.push((clip, opacity));
    }
    fn pop_layer(&mut self) {
        self.stack.pop();
    }
    fn draw_image(&mut self, _img: &CanvasImage, _alpha: f64) {}
    fn fallback(&self) -> Option<Fallback> {
        Some(Fallback { scale: 1.0, clip: Rect::new(-1e4, -1e4, 1e4, 1e4) })
    }
}

fn rec(func: u16, params: &[i16]) -> Vec<u8> {
    let mut v = ((3 + params.len()) as u32).to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    for p in params {
        v.extend(p.to_le_bytes());
    }
    v
}

/// A placeable WMF with bounding box (0, 0, 144, 72) at 72 units per inch (144 x 72 pt natural)
/// holding one red rectangle over the whole window.
fn red_page_wmf() -> Vec<u8> {
    let body = [
        rec(0x020B, &[0, 0]),
        rec(0x020C, &[72, 144]),
        rec(0x02FC, &[0, 0x00FF, 0, 0]),
        rec(0x012D, &[0]),
        rec(0x041B, &[72, 144, 0, 0]),
        rec(0, &[]),
    ]
    .concat();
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

const FRAME: Rect = Rect::new(0.0, 0.0, 100.0, 50.0);

fn draw(crop: [f64; 4], alpha: Option<f64>) -> Clips {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", red_page_wmf()).unwrap();
    let pf = PictureFill { media, crop, alpha, mode: PictureMode::Stretch { fill_rect: [0.0; 4] }, ..Default::default() };
    let mut c = Clips::default();
    crate::paint::picture(&mut c, &p, &pf, FRAME, Affine::IDENTITY, None);
    assert!(!c.fills.is_empty(), "crop {crop:?}: the metafile is drawn as vectors");
    assert!(c.stack.is_empty(), "crop {crop:?}: every layer is popped");
    c
}

fn same(a: Rect, b: Rect) -> bool {
    [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1].iter().all(|d| d.abs() < 1e-6)
}

fn inside(a: Rect, b: Rect) -> bool {
    a.x0 >= b.x0 - 1e-6 && a.y0 >= b.y0 - 1e-6 && a.x1 <= b.x1 + 1e-6 && a.y1 <= b.y1 + 1e-6
}

/// Clipped to the frame: some active clip is the frame, and the effective clip stays inside it.
fn assert_clipped_to_frame(c: &Clips, what: &str) {
    for (_, clips) in &c.fills {
        assert!(clips.iter().any(|r| same(*r, FRAME)), "{what}: a clip equals the frame, got {clips:?}");
        let eff = Clips::effective(clips).unwrap();
        assert!(inside(eff, FRAME), "{what}: effective clip {eff:?} inside the frame");
    }
}

#[test]
fn uncropped_metafile_adds_no_clip_layer() {
    let c = draw([0.0; 4], None);
    let mut direct = Clips::default();
    assert!(crate::metafile::draw(&mut direct, &red_page_wmf(), FRAME, Affine::IDENTITY));
    assert_eq!(c.clip_layers, direct.clip_layers, "no clip beyond the metafile's own");
}

#[test]
fn side_crop_clips_to_the_frame() {
    let c = draw([0.25, 0.0, 0.25, 0.0], None);
    assert_clipped_to_frame(&c, "crop l/r 25%");
    // The whole picture is wider than the frame: without the clip it would show around it.
    assert!(c.fills.iter().any(|(b, _)| b.width() > FRAME.width()), "the whole page is drawn under the clip");
}

#[test]
fn crop_on_every_side_clips_to_the_frame() {
    let c = draw([0.1, 0.2, 0.3, 0.4], None);
    assert_clipped_to_frame(&c, "crop 10/20/30/40%");
}

#[test]
fn padding_cuts_nothing() {
    let c = draw([-0.1; 4], None);
    let dest = crate::crop_dest(FRAME, [-0.1; 4]);
    assert!(inside(dest, FRAME), "padding shrinks the picture");
    for (_, clips) in &c.fills {
        let eff = Clips::effective(clips).unwrap();
        assert!(inside(dest, eff), "effective clip {eff:?} contains the padded picture {dest:?}");
    }
}

#[test]
fn faded_cropped_metafile_is_clipped_and_faded() {
    let c = draw([0.25, 0.0, 0.25, 0.0], Some(0.5));
    assert_clipped_to_frame(&c, "crop l/r 25%, alpha 0.5");
    assert!(c.opacity_layers.iter().any(|o| (o - 0.5).abs() < 1e-6), "alpha layer pushed: {:?}", c.opacity_layers);
}

fn slide_fills(kind: ShapeKind, p: &mut Presentation) -> Clips {
    let sh = Shape { id: ShapeId(700), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind, ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let mut c = Clips::default();
    draw_slide(&mut c, p, 0, &RenderOpts { scale: 1.0, ..Default::default() }, Affine::IDENTITY);
    assert!(!c.fills.is_empty(), "the metafile is drawn as vectors");
    c
}

fn assert_inside_shape(c: &Clips, what: &str) {
    let frame = Rect::new(100.0, 100.0, 500.0, 300.0);
    for (b, clips) in &c.fills {
        let eff = Clips::effective(clips).unwrap().intersect(*b);
        assert!(inside(eff, frame), "{what}: visible part {eff:?} inside the frame {frame:?}");
    }
}

#[test]
fn cropped_metafile_picture_on_a_slide_stays_in_its_frame() {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", red_page_wmf()).unwrap();
    let fill = PictureFill { media, crop: [0.4373, 0.13715, 0.31236, 0.4399], ..Default::default() };
    let c = slide_fills(ShapeKind::Picture { fill }, &mut p);
    assert_inside_shape(&c, "picture");
}

#[test]
fn cropped_metafile_object_preview_stays_in_its_frame() {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", red_page_wmf()).unwrap();
    let xml = "<p:graphicFrame><a:graphic><a:graphicData><p:oleObj r:id=\"rIdOle\"><p:embed/><p:pic>\
               <p:blipFill><a:blip r:embed=\"rIdPreview\"/><a:srcRect t=\"13715\" r=\"72884\" b=\"43990\"/>\
               <a:stretch><a:fillRect/></a:stretch></p:blipFill></p:pic></p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"
        .to_string();
    let kind = ShapeKind::Opaque { xml, preview: Some(media), label: "Word.Document.8".into(), parts: vec![], external: vec![] };
    let c = slide_fills(kind, &mut p);
    assert_inside_shape(&c, "object preview");
}
