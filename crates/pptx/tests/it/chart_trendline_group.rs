//! PowerPoint accepts `c:trendline` only under a standard line or area group, a clustered bar group,
//! or a scatter, bubble or stock group ([MS-OI29500] note on ECMA-376 Part 1 §21.2.2.211); a series
//! whose chart type no longer allows one keeps it in the model but does not save it.

use std::io::{Cursor, Read};

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, Trendline, TrendlineType};
use deckcraft_model::{Shape, ShapeKind, defaults};

/// The saved chart part of a `kind` chart whose first series has a linear trendline.
fn saved_chart(kind: ChartType) -> String {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    let mut c = Chart::sample(kind);
    c.series[0].trendlines = vec![Trendline { kind: TrendlineType::Linear, ..Default::default() }];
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
    xml
}

#[test]
fn allowed_groups_keep_the_trendline() {
    for kind in [ChartType::Column, ChartType::Line, ChartType::Area, ChartType::Scatter] {
        let xml = saved_chart(kind);
        assert!(xml.contains("<c:trendline>"), "{kind:?}: trendline should be saved");
    }
}

#[test]
fn stacked_groups_never_save_a_trendline() {
    for kind in [ChartType::StackedColumn, ChartType::PercentBar, ChartType::StackedLine, ChartType::StackedArea] {
        let xml = saved_chart(kind);
        assert!(!xml.contains("<c:trendline"), "{kind:?}: PowerPoint repairs a trendline here");
    }
}
