//! `.odp` charts keep their styling: series and slice colours, the value axis' scale, bar gap and
//! overlap, and value data labels are written on Save As `.odp` (ODF 1.3 Part 3 §11, §17.22
//! `style:chart-properties`, §17.21 `style:graphic-properties`) and read back on open.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, LabelParts, Series};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};
use deckcraft_pptx::import_odp;
use deckcraft_pptx::odp_write::export_odp;

fn solid(r: u8, g: u8, b: u8) -> Fill {
    Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b)))
}

fn deck(c: Chart) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape {
        id,
        name: "Chart".into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)),
        kind: ShapeKind::Chart(Box::new(c)),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    p
}

fn column() -> Chart {
    Chart {
        kind: ChartType::Column,
        categories: vec!["North".into(), "South".into(), "East".into()],
        series: vec![
            Series { name: "2025".into(), values: vec![Some(1.5), Some(2.0), Some(3.25)], ..Default::default() },
            Series { name: "2026".into(), values: vec![Some(4.0), Some(5.0), Some(6.0)], ..Default::default() },
        ],
        legend: Some("r".into()),
        ..Default::default()
    }
}

fn pie() -> Chart {
    Chart {
        kind: ChartType::Pie,
        categories: vec!["A".into(), "B".into(), "C".into()],
        series: vec![Series { name: "Share".into(), values: vec![Some(5.0), Some(3.0), Some(2.0)], ..Default::default() }],
        ..Default::default()
    }
}

fn object_content(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name("Object 1/content.xml").expect("chart object written");
    let mut s = String::new();
    f.read_to_string(&mut s).expect("utf8");
    s
}

/// Save As `.odp`, then open it again: the chart content XML and the reopened chart.
fn round_trip(c: Chart) -> (String, Chart) {
    let bytes = export_odp(&deck(c)).expect("export");
    let xml = object_content(&bytes);
    let p = import_odp(&bytes).expect("reopen");
    let chart = p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some((**c).clone()),
            _ => None,
        })
        .expect("chart reopens as a chart");
    (xml, chart)
}

#[test]
fn series_fill_colours_are_written_and_reopen() {
    let mut c = column();
    c.series[0].fill = Some(solid(0x12, 0x34, 0x56));
    c.series[1].fill = Some(solid(0xC0, 0x50, 0x4D));
    let (xml, back) = round_trip(c);
    assert!(xml.contains("draw:fill-color=\"#123456\""), "{xml}");
    assert!(xml.contains("draw:fill-color=\"#c0504d\"") || xml.contains("draw:fill-color=\"#C0504D\""), "{xml}");
    assert_eq!(back.series[0].fill, Some(solid(0x12, 0x34, 0x56)));
    assert_eq!(back.series[1].fill, Some(solid(0xC0, 0x50, 0x4D)));
}

#[test]
fn pie_slice_colours_are_written_as_data_points_and_reopen() {
    let mut c = pie();
    c.series[0].point_fills = vec![(0, solid(0xFF, 0, 0)), (2, solid(0, 0, 0xFF))];
    let (xml, back) = round_trip(c);
    assert!(xml.contains("<chart:data-point"), "{xml}");
    let pf = &back.series[0].point_fills;
    assert!(pf.contains(&(0, solid(0xFF, 0, 0))), "{pf:?}");
    assert!(pf.contains(&(2, solid(0, 0, 0xFF))), "{pf:?}");
    assert!(!pf.iter().any(|(i, _)| *i == 1), "slice 1 has no colour of its own: {pf:?}");
}

#[test]
fn fixed_value_axis_scale_is_written_and_reopens() {
    let mut c = column();
    c.y_min = Some(0.0);
    c.y_max = Some(10.0);
    c.y_major = Some(2.5);
    let (xml, back) = round_trip(c);
    assert!(xml.contains("chart:minimum=\"0\""), "{xml}");
    assert!(xml.contains("chart:maximum=\"10\""), "{xml}");
    assert!(xml.contains("chart:interval-major=\"2.5\""), "{xml}");
    assert_eq!((back.y_min, back.y_max, back.y_major), (Some(0.0), Some(10.0), Some(2.5)));
}

#[test]
fn automatic_value_axis_stays_automatic() {
    let (xml, back) = round_trip(column());
    assert!(!xml.contains("chart:interval-major="), "{xml}");
    assert_eq!((back.y_min, back.y_max, back.y_major), (None, None, None));
}

#[test]
fn bar_gap_width_and_overlap_are_written_and_reopen() {
    let mut c = column();
    c.gap_width = 0.8;
    c.overlap = 1.0;
    let (xml, back) = round_trip(c);
    assert!(xml.contains("chart:gap-width=\"80\""), "{xml}");
    assert!(xml.contains("chart:overlap=\"100\""), "{xml}");
    assert!((back.gap_width - 0.8).abs() < 1e-9, "{}", back.gap_width);
    assert!((back.overlap - 1.0).abs() < 1e-9, "{}", back.overlap);
}

#[test]
fn value_data_labels_are_written_and_reopen() {
    let mut c = column();
    c.series[0].data_labels = Some(true);
    c.series[0].label_parts = Some(LabelParts { value: true, ..Default::default() });
    let (xml, back) = round_trip(c);
    assert!(xml.contains("chart:data-label-number=\"value\""), "{xml}");
    assert_eq!(back.series[0].data_labels, Some(true));
    assert!(back.series[0].label_parts.as_ref().is_some_and(|l| l.value), "{:?}", back.series[0].label_parts);
    assert_ne!(back.series[1].data_labels, Some(true), "series 2 has no labels");
}

#[test]
fn pie_percentage_labels_reopen_as_percent() {
    let mut c = pie();
    c.series[0].data_labels = Some(true);
    c.series[0].label_parts = Some(LabelParts { percent: true, ..Default::default() });
    let (xml, back) = round_trip(c);
    assert!(xml.contains("chart:data-label-number=\"percentage\""), "{xml}");
    assert!(back.series[0].label_parts.as_ref().is_some_and(|l| l.percent && !l.value), "{:?}", back.series[0].label_parts);
}
