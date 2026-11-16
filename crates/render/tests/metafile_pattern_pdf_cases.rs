//! Metafile pattern-brush fills on a vector canvas (PDF export): an EMF DIB pattern brush used by
//! PATCOPY blits (dotted table gridlines in OLE previews) is a two-colour tile paint the PDF
//! writes as a tiling pattern, not the tile's average colour (MS-EMF 2.3.1.3, 2.3.7.4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_model::style::PictureFill;
use deckcraft_model::{Presentation, Rgba, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::canvas::FillRule;
use deckcraft_render::{Canvas, CanvasImage, Fallback, Paint, RenderOpts, draw_slide, pattern_is_fg};
use kurbo::{Affine, BezPath, Rect, Shape as _};

/// Each fill: canvas transform, paint, path bounds (path units).
#[derive(Default)]
struct Fills {
    t: Affine,
    paint: Option<Paint>,
    fills: Vec<(Affine, Paint, Rect)>,
}

impl Canvas for Fills {
    fn set_transform(&mut self, t: Affine) {
        self.t = t;
    }
    fn set_paint_to(&mut self, p: Paint) {
        self.paint = Some(p);
    }
    fn set_stroke(&mut self, _s: kurbo::Stroke) {}
    fn set_fill_rule(&mut self, _r: FillRule) {}
    fn fill_path(&mut self, p: &BezPath) {
        if let Some(paint) = self.paint.clone() {
            self.fills.push((self.t, paint, p.bounding_box()));
        }
    }
    fn stroke_path(&mut self, _p: &BezPath) {}
    fn push_layer(&mut self, _clip: Option<&BezPath>, _opacity: Option<f32>) {}
    fn pop_layer(&mut self) {}
    fn draw_image(&mut self, _img: &CanvasImage, _alpha: f64) {}
    fn fallback(&self) -> Option<Fallback> {
        Some(Fallback { scale: 1.0, clip: Rect::new(-1e5, -1e5, 1e5, 1e5) })
    }
}

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// An EMF record padded to four bytes.
fn rec(typ: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = payload.to_vec();
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let mut v = u32s(&[typ, (8 + p.len()) as u32]);
    v.extend(p);
    v
}

/// An EMF of 200 x 100 device pixels over a 50 x 25 mm frame, with `records` and an EOF.
fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let body = records.concat();
    let eof = rec(14, &u32s(&[0, 0, 0]));
    let total = 88 + body.len() + eof.len();
    let mut h = u32s(&[1, 88]);
    h.extend(u32s(&[0, 0, 199, 99])); // bounds
    h.extend(u32s(&[0, 0, 5000, 2500])); // frame, 0.01 mm
    h.extend(u32s(&[0x464D_4520, 0x0001_0000, total as u32, (records.len() + 1) as u32]));
    h.extend(1u16.to_le_bytes()); // handles
    h.extend(0u16.to_le_bytes());
    h.extend(u32s(&[0, 0, 0])); // description, palette entries
    h.extend(u32s(&[200, 100, 50, 25])); // device px, device mm
    assert_eq!(h.len(), 88);
    h.extend(body);
    h.extend(eof);
    h
}

/// EMR_CREATEDIBPATTERNBRUSHPT (handle 1, DIB_RGB_COLORS) with the DIB `info` (header + colour
/// table) and `bits`.
fn pattern_brush(info: &[u8], bits: &[u8]) -> Vec<u8> {
    let off_bmi = 32u32;
    let off_bits = off_bmi + info.len() as u32;
    let mut p = u32s(&[1, 0, off_bmi, info.len() as u32, off_bits, bits.len() as u32]);
    p.extend(info);
    p.extend(bits);
    rec(94, &p)
}

fn info_header(bpp: u16, size_image: u32) -> Vec<u8> {
    let mut v = u32s(&[40, 8, 8]);
    v.extend(1u16.to_le_bytes());
    v.extend(bpp.to_le_bytes());
    v.extend(u32s(&[0, size_image, 0, 0, 0, 0]));
    v
}

/// An 8 x 8 1 bpp brush, palette [black, white], each row `rows[i]` (padded to four bytes).
fn mono_brush(rows: [u8; 8]) -> Vec<u8> {
    let mut info = info_header(1, 32);
    info.extend(u32s(&[0x0000_0000, 0x00FF_FFFF]));
    let bits: Vec<u8> = rows.iter().flat_map(|r| [*r, 0, 0, 0]).collect();
    pattern_brush(&info, &bits)
}

/// An 8 x 8 24 bpp brush of three colours (red, green, blue in vertical stripes).
fn three_colour_brush() -> Vec<u8> {
    let info = info_header(24, 8 * 24);
    let bits: Vec<u8> = (0..8)
        .flat_map(|_| {
            (0..8).flat_map(|x| match x % 3 {
                0 => [0u8, 0, 255],
                1 => [0, 255, 0],
                _ => [255, 0, 0],
            })
        })
        .collect();
    pattern_brush(&info, &bits)
}

/// EMR_STRETCHBLT with PATCOPY and no source bitmap over (x, y, w, h) device pixels.
fn patcopy(x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
    let mut p = u32s(&[0, 0, 199, 99]);
    p.extend([x, y, w, h].iter().flat_map(|v| v.to_le_bytes()));
    p.extend(u32s(&[0x00F0_0021, 0, 0]));
    p.extend([1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0].iter().flat_map(|v| v.to_le_bytes()));
    p.extend(u32s(&[0, 0, 0, 0, 0, 0, 0, 0]));
    rec(77, &p)
}

/// Page scale: the 200 x 100 pt picture maps one device pixel to one point; the view doubles it.
const VIEW: f64 = 2.0;
const CELL_PT: f64 = 1.0 * VIEW;

/// The fills a slide holding the EMF made of `brush` and two blits draws, with the blit rects
/// (page points) they cover.
fn fills(brush: Vec<u8>) -> Vec<(Affine, Paint, Rect)> {
    let file = emf(&[brush, rec(37, &u32s(&[1])), patcopy(10, 20, 100, 1), patcopy(150, 0, 1, 100)]);
    let mut p = Presentation::default();
    let media = p.add_media("table.emf", "image/x-emf", file).unwrap();
    let sh = Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(0.0, 0.0, 200.0, 100.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let mut c = Fills::default();
    draw_slide(&mut c, &p, 0, &RenderOpts::default(), Affine::scale(VIEW));
    // The blits: anything filled inside the picture that is not the slide background.
    c.fills
        .into_iter()
        .filter(|(t, _, r)| {
            let b = t.transform_rect_bbox(*r);
            b.width() < 300.0 * VIEW && b.height() < 150.0 * VIEW && (b.width() <= 2.0 * VIEW + 1e-6 || b.height() <= 2.0 * VIEW + 1e-6)
        })
        .collect()
}

fn page_rect(t: Affine, r: Rect) -> Rect {
    t.transform_rect_bbox(r)
}

fn is_grey(c: &Rgba) -> bool {
    [c.r, c.g, c.b].iter().all(|v| v.abs_diff(128) <= 2) || [c.r, c.g, c.b].iter().all(|v| v.abs_diff(127) <= 2)
}

const CHECKER: [u8; 8] = [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55];

#[test]
fn checker_brush_blits_fill_with_a_two_colour_tile() {
    let f = fills(mono_brush(CHECKER));
    assert_eq!(f.len(), 2, "both blits fill: {f:?}");
    let rects: Vec<Rect> = f.iter().map(|(t, _, r)| page_rect(*t, *r)).collect();
    assert!(rects.iter().any(|r| (r.width() - 100.0 * VIEW).abs() < 0.5 && (r.height() - VIEW).abs() < 0.5), "{rects:?}");
    assert!(rects.iter().any(|r| (r.height() - 100.0 * VIEW).abs() < 0.5 && (r.width() - VIEW).abs() < 0.5), "{rects:?}");
    for (_, paint, _) in &f {
        match paint {
            Paint::Tile { fg, bg, .. } => assert_ne!(fg, bg, "both colours show"),
            Paint::Solid(c) => {
                assert!(!is_grey(c), "no average-grey fill: {c:?}");
                panic!("a solid fill instead of a tile: {c:?}");
            }
            other => panic!("unexpected paint {other:?}"),
        }
    }
}

#[test]
fn checker_tile_bits_reproduce_the_checker() {
    let f = fills(mono_brush(CHECKER));
    let Some((_, Paint::Tile { bits, fg, bg, .. }, _)) = f.first() else { panic!("a tile fill: {f:?}") };
    let black = Rgba::rgba(0, 0, 0, 255);
    let white = Rgba::rgba(255, 255, 255, 255);
    assert!((*fg, *bg) == (black, white) || (*fg, *bg) == (white, black), "fg {fg:?} bg {bg:?}");
    // The brush's top row starts with a black cell or a white one depending on the DIB's row order;
    // either way the tile is a checker whose fg cells are exactly one parity.
    let parity = usize::from(!pattern_is_fg(bits, 0, 0));
    for y in 0..8 {
        for x in 0..8 {
            assert_eq!(pattern_is_fg(bits, x, y), (x + y) % 2 == parity, "cell ({x}, {y}) of {bits:?}");
        }
    }
    // The dark colour is the foreground, so a fg cell is black.
    assert_eq!(*fg, black);
}

#[test]
fn tile_period_is_eight_metafile_pixels_on_the_page() {
    let f = fills(mono_brush(CHECKER));
    assert!(!f.is_empty());
    for (t, paint, _) in &f {
        let Paint::Tile { transform, .. } = paint else { panic!("a tile fill: {paint:?}") };
        let page = *t * *transform;
        let [a, b, c, d, _, _] = page.as_coeffs();
        let (sx, sy) = (a.hypot(b), c.hypot(d));
        assert!((8.0 * sx - 8.0 * CELL_PT).abs() < 0.01, "x period {} pt", 8.0 * sx);
        assert!((8.0 * sy - 8.0 * CELL_PT).abs() < 0.01, "y period {} pt", 8.0 * sy);
    }
}

#[test]
fn solid_black_brush_fills_solid() {
    let f = fills(mono_brush([0; 8]));
    assert_eq!(f.len(), 2, "{f:?}");
    for (_, paint, _) in &f {
        assert_eq!(*paint, Paint::Solid(Rgba::rgba(0, 0, 0, 255)), "no pattern for one colour");
    }
}

#[test]
fn three_colour_brush_keeps_the_average_colour() {
    let f = fills(three_colour_brush());
    assert_eq!(f.len(), 2, "{f:?}");
    for (_, paint, _) in &f {
        let Paint::Solid(c) = paint else { panic!("average colour, not a tile: {paint:?}") };
        // Three red, three green, two blue columns.
        let want = Rgba::rgba(96, 96, 64, 255);
        assert!(c.r.abs_diff(want.r) <= 2 && c.g.abs_diff(want.g) <= 2 && c.b.abs_diff(want.b) <= 2, "{c:?}");
    }
}
