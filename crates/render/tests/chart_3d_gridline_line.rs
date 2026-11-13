//! 3-D chart value gridlines follow the same rule as 2-D ones: the file's own
//! `c:majorGridlines/c:spPr/a:ln` when it has one, PowerPoint's 868686 on an imported chart with no
//! formatting of its own (measured from PowerPoint's PDF of a default 3-D clustered column chart),
//! and D9D9D9 on a chart made here.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

/// A 3-D column chart with value gridlines and no visible bars (the one value is empty).
fn chart(implicit: bool, line: Option<Line>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = true;
    c.categories = vec![String::new()];
    c.y_min = Some(0.0);
    c.y_max = Some(4.0);
    c.series = vec![Series { name: "Series 1".into(), values: vec![None], ..Default::default() }];
    c.view3d = Some(View3d::default());
    c.implicit_format = implicit;
    c.gridline_line = line;
    c
}

/// Rendered at scale 4 so a 0.75 pt line is 3 px wide and has fully covered pixels.
fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 4.0, ..Default::default() })
}

fn count(img: &Image, c: Rgba) -> usize {
    (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[0].abs_diff(c.r) <= 3 && p[1].abs_diff(c.g) <= 3 && p[2].abs_diff(c.b) <= 3
        })
        .count()
}

/// The same chart with its gridlines turned off: what the axes, walls and floor alone draw.
fn without_gridlines(implicit: bool) -> Chart {
    let mut c = chart(implicit, None);
    c.gridlines = false;
    c
}

#[test]
fn imported_chart_gridlines_are_868686() {
    let grey = Rgba::rgb(0x86, 0x86, 0x86);
    let with = count(&render(chart(true, None)), grey);
    let without = count(&render(without_gridlines(true)), grey);
    assert!(with > without + 2000, "868686 gridline pixels on an imported 3-D chart: {with} with gridlines, {without} without");
}

#[test]
fn the_files_own_gridline_colour_and_width_are_used() {
    let red = Rgba::rgb(0xC0, 0x20, 0x20);
    let line = Line { fill: Some(Fill::solid(ColorRef::rgb(red))), width: Some(2.0), ..Default::default() };
    let thin = count(&render(chart(true, Some(Line { width: Some(0.75), ..line.clone() }))), red);
    let thick = count(&render(chart(true, Some(line))), red);
    assert!(thin > 2000, "red gridline pixels: {thin}");
    assert!(thick as f64 > thin as f64 * 1.8, "a 2 pt line covers more than a 0.75 pt one: {thick} vs {thin}");
}

#[test]
fn no_fill_gridlines_are_not_drawn() {
    let line = Line { fill: Some(Fill::None), ..Default::default() };
    let light = Rgba::rgb(0xD9, 0xD9, 0xD9);
    let none = count(&render(chart(false, Some(line))), light);
    let default = count(&render(chart(false, None)), light);
    let off = count(&render(without_gridlines(false)), light);
    assert!(default > off + 2000, "a chart made here keeps D9D9D9 gridlines: {default} vs {off} without");
    assert!(none <= off + 100, "a:noFill hides the gridlines: {none} D9D9D9 px vs {off} with gridlines off");
}
