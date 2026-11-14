//! A chart group with no `c:varyColors` element: PowerPoint draws bar, line and area series in one
//! colour each (measured on single-series `c:barChart` and `c:bar3DChart` decks: every bar accent 1),
//! not one colour per point. Pie-family groups keep varying by point.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// A one-series chart of group `group` (values 30, 50, 40) with `vary` spliced in before `c:ser`.
fn chart_xml(group: &str, vary: &str) -> String {
    let pts = |vals: &[&str]| vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect::<String>();
    let (pre, axes) = match group {
        "barChart" | "bar3DChart" => (r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#, true),
        "lineChart" | "areaChart" => (r#"<c:grouping val="standard"/>"#, true),
        _ => ("", false),
    };
    let ax_ids = if axes { r#"<c:axId val="1"/><c:axId val="2"/>"# } else { "" };
    let axes_xml = if axes {
        r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:{group}>{pre}{vary}<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:cat><c:strLit><c:ptCount val="3"/>{}</c:strLit></c:cat><c:val><c:numLit><c:ptCount val="3"/>{}</c:numLit></c:val></c:ser>{ax_ids}</c:{group}>{axes_xml}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        pts(&["A", "B", "C"]),
        pts(&["30", "50", "40"]),
    )
}

/// A deck whose one chart part is `xml` (a column chart is exported, its part replaced, re-imported).
fn import(xml: &str) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(40.0, 40.0, 600.0, 400.0)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column))),
        ..Default::default()
    });
    p.slides = vec![std::sync::Arc::new(s)];
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn vary(group: &str, el: &str) -> bool {
    let p = import(&chart_xml(group, el));
    let c = p.slides[0].shapes.iter().find_map(|s| if let ShapeKind::Chart(c) = &s.kind { Some(c.as_ref()) } else { None }).expect("chart");
    c.vary_colors
}

#[test]
fn a_missing_vary_colors_does_not_vary_bar_line_or_area_points() {
    for group in ["barChart", "bar3DChart", "lineChart", "areaChart"] {
        assert!(!vary(group, ""), "{group} with no c:varyColors");
    }
}

#[test]
fn an_explicit_vary_colors_is_kept() {
    for group in ["barChart", "lineChart"] {
        assert!(vary(group, r#"<c:varyColors val="1"/>"#), "{group} val=1");
        assert!(vary(group, "<c:varyColors/>"), "{group} without val is the schema default, true");
        assert!(!vary(group, r#"<c:varyColors val="0"/>"#), "{group} val=0");
    }
}

#[test]
fn a_missing_vary_colors_still_varies_pie_slices() {
    assert!(vary("pieChart", ""));
    assert!(vary("doughnutChart", ""));
}

/// The distinct saturated colours of the bars, quantised to 32 levels so anti-aliased edges merge.
fn bar_colours(p: &Presentation) -> usize {
    let img = render_slide(p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let mut seen: Vec<(u8, u8, u8, usize)> = vec![];
    for y in 0..img.height {
        for x in 0..img.width {
            let q = img.pixel(x, y);
            if q[0].max(q[1]).max(q[2]) - q[0].min(q[1]).min(q[2]) < 60 {
                continue;
            }
            let k = (q[0] / 32, q[1] / 32, q[2] / 32);
            match seen.iter_mut().find(|e| (e.0, e.1, e.2) == k) {
                Some(e) => e.3 += 1,
                None => seen.push((k.0, k.1, k.2, 1)),
            }
        }
    }
    // Only colours that cover a real area: a bar is over ten thousand pixels, while the
    // anti-aliased edges of tall bars can reach a thousand in one quantised colour.
    seen.iter().filter(|e| e.3 > 5000).count()
}

#[test]
fn a_single_series_bar_chart_with_no_vary_colors_draws_one_colour() {
    assert_eq!(bar_colours(&import(&chart_xml("barChart", ""))), 1);
    // Guard: an explicit varyColors val=1 paints each bar its own accent.
    assert_eq!(bar_colours(&import(&chart_xml("barChart", r#"<c:varyColors val="1"/>"#))), 3);
}
