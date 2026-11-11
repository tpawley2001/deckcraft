//! Vector PDF export writes preset pattern fills (`a:pattFill`) as PDF tiling patterns
//! (ISO 32000-1 §8.7.3, `/PatternType 1`), as PowerPoint's Export to PDF does: one 8 x 8 cell
//! tile, 6 pt square on the page (0.75 pt per cell), anchored at the shape's top-left corner. They
//! used to be rasterised into an image per filled area.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Fill, PatternFill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::object::{Array, Dict, Name, Number, Stream};

/// One tile: 8 cells of 0.75 pt.
const TILE_PT: f64 = 6.0;
const SHAPE_X: f64 = 36.0;
const SHAPE_Y: f64 = 144.0;

fn pattern(preset: &str) -> Fill {
    Fill::Pattern(PatternFill {
        preset: preset.into(),
        fg: ColorRef::rgb(Rgba::rgb(0x2C, 0xB7, 0x31)),
        bg: ColorRef::rgb(Rgba::rgb(0xFF, 0xFF, 0xFF)),
    })
}

fn deck_with(shape: Shape) -> Presentation {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

fn rect_deck(fill: Fill) -> Presentation {
    deck_with(Shape { id: ShapeId(910), xfrm: Some(Xfrm::new(SHAPE_X, SHAPE_Y, 300.0, 200.0)), fill: Some(fill), ..Default::default() })
}

fn chart_deck() -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.series[0].fill = Some(Fill::Pattern(PatternFill {
        preset: "dkDnDiag".into(),
        fg: ColorRef::rgb(Rgba::rgb(255, 0, 0)),
        bg: ColorRef::rgb(Rgba::rgb(255, 255, 0)),
    }));
    deck_with(Shape {
        id: ShapeId(911),
        xfrm: Some(Xfrm::new(100.0, 100.0, 500.0, 300.0)),
        kind: ShapeKind::Chart(Box::new(c)),
        ..Default::default()
    })
}

fn pdf(p: &Presentation) -> Vec<u8> {
    export(p, &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export")
}

fn nums(a: &Array<'_>) -> Vec<f64> {
    a.iter::<Number>().map(|n| n.as_f64()).collect()
}

/// What the first page uses: its height, every tiling pattern's (XStep, YStep, Matrix) found in
/// the page's resources (and in its form XObjects', recursively), and how many image XObjects.
struct PageUse {
    height: f64,
    tilings: Vec<(f64, f64, Vec<f64>)>,
    images: usize,
}

fn walk(res: &Dict<'_>, out: &mut PageUse, depth: usize) {
    if depth > 8 {
        return;
    }
    if let Some(pats) = res.get::<Dict<'_>>(b"Pattern") {
        for key in pats.keys() {
            let Some(s) = pats.get::<Stream<'_>>(key) else { continue };
            let d = s.dict();
            if d.get::<Number>(b"PatternType").map(|n| n.as_f64() as i64) != Some(1) {
                continue;
            }
            let xs = d.get::<Number>(b"XStep").map_or(0.0, |n| n.as_f64());
            let ys = d.get::<Number>(b"YStep").map_or(0.0, |n| n.as_f64());
            let m = d.get::<Array<'_>>(b"Matrix").map_or_else(|| vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |a| nums(&a));
            out.tilings.push((xs, ys, m));
        }
    }
    if let Some(xobjects) = res.get::<Dict<'_>>(b"XObject") {
        for key in xobjects.keys() {
            let Some(s) = xobjects.get::<Stream<'_>>(key) else { continue };
            let d = s.dict();
            match d.get::<Name<'_>>(b"Subtype").map(|n| n.as_ref().to_vec()) {
                Some(n) if n == b"Image" => out.images += 1,
                Some(n) if n == b"Form" => {
                    if let Some(r) = d.get::<Dict<'_>>(b"Resources") {
                        walk(&r, out, depth + 1);
                    }
                }
                _ => {}
            }
        }
    }
}

fn page_use(bytes: &[u8]) -> PageUse {
    let doc = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &doc.pages()[0];
    let mb = page.raw().get::<Array<'_>>(b"MediaBox").map(|a| nums(&a)).expect("MediaBox");
    let mut out = PageUse { height: mb[3] - mb[1], tilings: Vec::new(), images: 0 };
    let res = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    walk(&res, &mut out, 0);
    out
}

/// `v` modulo `m`, folded to the distance from the nearest multiple.
fn off_grid(v: f64, m: f64) -> f64 {
    let r = v.rem_euclid(m);
    r.min(m - r)
}

#[test]
fn shape_pattern_fill_is_a_tiling_pattern() {
    let u = page_use(&pdf(&rect_deck(pattern("dkVert"))));
    assert!(!u.tilings.is_empty(), "a /PatternType 1 tiling pattern for the pattern fill");
    assert_eq!(u.images, 0, "no rasterised image for the pattern fill");
}

#[test]
fn pattern_tile_is_six_points_anchored_at_the_shape() {
    let u = page_use(&pdf(&rect_deck(pattern("divot"))));
    assert!(!u.tilings.is_empty(), "a tiling pattern");
    for (xs, ys, m) in &u.tilings {
        let (sx, sy) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
        assert!((xs * sx - TILE_PT).abs() < 0.01, "tile width on the page {} pt, want {TILE_PT} (XStep {xs}, Matrix {m:?})", xs * sx);
        assert!((ys * sy - TILE_PT).abs() < 0.01, "tile height on the page {} pt, want {TILE_PT} (YStep {ys}, Matrix {m:?})", ys * sy);
        // Translation on the shape's top-left corner, modulo one tile (PDF y from the bottom).
        let top = u.height - SHAPE_Y;
        assert!(off_grid(m[4] - SHAPE_X, TILE_PT) < 0.01, "tile x origin {} not on the shape's left edge {SHAPE_X} mod {TILE_PT}", m[4]);
        assert!(off_grid(m[5] - top, TILE_PT) < 0.01, "tile y origin {} not on the shape's top edge {top} mod {TILE_PT}", m[5]);
    }
}

#[test]
fn chart_pattern_fill_is_a_tiling_pattern() {
    let u = page_use(&pdf(&chart_deck()));
    assert!(!u.tilings.is_empty(), "a tiling pattern for the patterned chart series");
    assert_eq!(u.images, 0, "no rasterised image for the chart's pattern fill");
}

/// Control: a solid fill needs neither (passes before and after).
#[test]
fn solid_fill_has_no_pattern() {
    let u = page_use(&pdf(&rect_deck(Fill::solid(ColorRef::rgb(Rgba::rgb(0x2C, 0xB7, 0x31))))));
    assert!(u.tilings.is_empty());
    assert_eq!(u.images, 0);
}
