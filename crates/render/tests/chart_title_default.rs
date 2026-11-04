//! A chart title with no size or weight of its own is drawn bold at 1.2 times the whole chart's text
//! size (`c:chartSpace/c:txPr`), else at 18 pt, as PowerPoint draws it: on PowerPoint's PDF export a
//! bare title is Bold 21.6 pt in a chart whose text is 18 pt and Bold 18 pt in one with no sizes,
//! while a title that sets `sz="1862" b="0"` stays 18.62 pt regular.

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::ColorRef;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const RED: Rgba = Rgba { r: 0xE0, g: 0x10, b: 0x10, a: 255 };
/// The band the title is drawn in, in points from the top of the chart.
const BAND: f64 = 48.0;

fn chart(chart_size: Option<f64>, title_size: Option<f64>, bold: Option<bool>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = Some("Hamburg".into());
    c.legend = None;
    // Nothing but the title in the text colour: no axis labels.
    c.series = vec![];
    c.categories = vec![];
    c.y_hidden = true;
    c.text_color = Some(ColorRef::rgb(RED));
    c.chart_text_size = chart_size;
    c.title_size = title_size;
    c.title_bold = bold;
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 480.0, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// The title's ink in the top band: (rows spanned in points, inked pixel count).
fn title_ink(c: Chart) -> (f64, usize) {
    let img = render(c);
    let rows = ((BAND * SCALE) as u32).min(img.height);
    let red = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        p[0] > 0x80 && p[1] < 0x50 && p[2] < 0x50
    };
    let inked: Vec<u32> = (0..rows).flat_map(|y| (0..img.width).filter(move |x| red(*x, y)).map(move |_| y)).collect();
    assert!(!inked.is_empty(), "no title drawn");
    let (lo, hi) = (inked.iter().min().copied().unwrap_or(0), inked.iter().max().copied().unwrap_or(0));
    (f64::from(hi - lo + 1) / SCALE, inked.len())
}

fn close(a: (f64, usize), b: (f64, usize)) -> bool {
    (a.0 - b.0).abs() <= 0.5 && a.1.abs_diff(b.1) * 50 <= b.1
}

#[test]
fn bare_title_is_bold_at_1_2_times_the_chart_text_size() {
    let bare = title_ink(chart(Some(18.0), None, None));
    let explicit = title_ink(chart(Some(18.0), Some(21.6), Some(true)));
    assert!(close(bare, explicit), "bare title {bare:?}, Bold 21.6 pt {explicit:?}");
}

#[test]
fn bare_title_without_any_size_is_bold_18pt() {
    let bare = title_ink(chart(None, None, None));
    let explicit = title_ink(chart(None, Some(18.0), Some(true)));
    assert!(close(bare, explicit), "bare title {bare:?}, Bold 18 pt {explicit:?}");
    let bigger = title_ink(chart(None, Some(21.6), Some(true)));
    assert!(bigger.0 > bare.0 + 1.0, "18 pt {bare:?} vs 21.6 pt {bigger:?}");
}

#[test]
fn title_with_its_own_size_and_weight_keeps_them() {
    // sz="1862" b="0" in a chart whose text is 11.97 pt.
    let regular = title_ink(chart(Some(11.97), Some(18.62), Some(false)));
    let bold = title_ink(chart(Some(11.97), Some(18.62), Some(true)));
    assert!((regular.0 - bold.0).abs() <= 0.5, "same size: regular {regular:?}, bold {bold:?}");
    assert!(regular.1 * 115 < bold.1 * 100, "regular {regular:?} inks clearly less than bold {bold:?}");
    // A title that sets a size but no weight is bold.
    assert!(close(title_ink(chart(Some(11.97), Some(18.62), None)), bold));
}
