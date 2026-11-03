//! Area series fill opaque in their series colour, and a stacked (or 100% stacked) area chart's
//! vertical legend lists the last (top) series first, as PowerPoint draws them (its PDF of a 2-D area
//! deck: fills exactly 4F81BD / C0504D; legend `Series 2, Series 1` for stacked, `Series 1, Series 2`
//! for standard).

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const CHART_W: f64 = 480.0;
const BLUE: Rgba = Rgba { r: 0x4F, g: 0x81, b: 0xBD, a: 255 };
const RED: Rgba = Rgba { r: 0xC0, g: 0x50, b: 0x4D, a: 255 };

fn series(name: &str, v: Option<f64>, c: Rgba) -> Series {
    Series { name: name.into(), values: vec![v, v], fill: Some(Fill::solid(ColorRef::rgb(c))), ..Default::default() }
}

fn chart(kind: ChartType, values: bool) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
    c.categories = vec!["A".into(), "B".into()];
    let v = values.then_some(1.0);
    c.series = vec![series("Series 1", v, BLUE), series("Series 2", v, RED)];
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is(p: [u8; 4], c: Rgba) -> bool {
    p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
}

/// Top-most y of colour `c` in the right-hand legend column.
fn first_y(img: &Image, c: Rgba) -> u32 {
    let x0 = (CHART_W * 0.7 * SCALE) as u32;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    (0..img.height).find(|&y| (x0..w).any(|x| is(img.pixel(x, y), c))).expect("legend key drawn")
}

fn count(img: &Image, c: Rgba) -> usize {
    let w = ((CHART_W * 0.7 * SCALE) as u32).min(img.width);
    (0..img.height).map(|y| (0..w).filter(|&x| is(img.pixel(x, y), c)).count()).sum()
}

#[test]
fn area_fills_are_opaque() {
    for kind in [ChartType::Area, ChartType::StackedArea, ChartType::PercentArea] {
        let img = render(chart(kind, true));
        // Series 2 is drawn last (on top) and covers a large solid patch of the plot in exactly its colour.
        assert!(count(&img, RED) > 5000, "{kind:?}: no plot pixels exactly in the series colour (alpha blended?)");
    }
}

#[test]
fn stacked_area_legend_lists_the_top_series_first() {
    for kind in [ChartType::StackedArea, ChartType::PercentArea] {
        let img = render(chart(kind, false));
        assert!(first_y(&img, RED) < first_y(&img, BLUE), "{kind:?}: PowerPoint lists Series 2 above Series 1");
    }
}

#[test]
fn standard_area_and_column_legends_keep_series_order() {
    for kind in [ChartType::Area, ChartType::Column, ChartType::StackedColumn] {
        let img = render(chart(kind, false));
        assert!(first_y(&img, BLUE) < first_y(&img, RED), "{kind:?}: Series 1 listed first");
    }
}
