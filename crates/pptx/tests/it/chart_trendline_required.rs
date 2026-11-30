//! PowerPoint requires `c:order` on a polynomial trendline and `c:period` on a moving-average one
//! ([MS-OI29500] notes on ECMA-376 Part 1 §21.2.2.129 and §21.2.2.135); a missing one is saved as 2,
//! the value the trendline is drawn with.

use std::io::{Cursor, Read};

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, Trendline, TrendlineType};
use deckcraft_model::{Shape, ShapeKind, defaults};

/// The saved `c:trendline` element of a line chart whose first series has `t`.
fn saved_trendline(t: Trendline) -> String {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    let mut c = Chart::sample(ChartType::Line);
    c.series[0].trendlines = vec![t];
    s.shapes.push(Shape { xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    p.slides = vec![std::sync::Arc::new(s)];
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let name = (0..z.len())
        .map(|i| z.by_index(i).expect("entry").name().to_string())
        .find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
        .expect("chart part");
    let mut xml = String::new();
    z.by_name(&name).expect("chart").read_to_string(&mut xml).expect("read");
    let start = xml.find("<c:trendline>").expect("a c:trendline is saved");
    let end = xml[start..].find("</c:trendline>").expect("closed") + start;
    xml[start..end].to_string()
}

fn tl(kind: TrendlineType, order: Option<u32>, period: Option<u32>) -> Trendline {
    Trendline { kind, order, period, ..Default::default() }
}

#[test]
fn poly_without_order_saves_order_2() {
    let t = saved_trendline(tl(TrendlineType::Poly, None, None));
    assert!(t.contains(r#"<c:order val="2"/>"#), "{t}");
}

#[test]
fn poly_with_order_keeps_it() {
    let t = saved_trendline(tl(TrendlineType::Poly, Some(4), None));
    assert!(t.contains(r#"<c:order val="4"/>"#), "{t}");
}

#[test]
fn moving_average_without_period_saves_period_2() {
    let t = saved_trendline(tl(TrendlineType::MovingAvg, None, None));
    assert!(t.contains(r#"<c:period val="2"/>"#), "{t}");
}

#[test]
fn moving_average_with_period_keeps_it() {
    let t = saved_trendline(tl(TrendlineType::MovingAvg, None, Some(3)));
    assert!(t.contains(r#"<c:period val="3"/>"#), "{t}");
}

#[test]
fn linear_never_saves_order_or_period() {
    let t = saved_trendline(tl(TrendlineType::Linear, Some(3), Some(3)));
    assert!(!t.contains("<c:order") && !t.contains("<c:period"), "{t}");
}
