//! `c:dLblPos` is written only where PowerPoint allows it for the chart group being saved
//! (Microsoft [MS-OI29500] 2.1.1456 a): a position the group doesn't accept is left out so the
//! group's automatic position applies, instead of saving a chart part PowerPoint offers to repair.

use std::io::{Cursor, Read};

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, LabelPos, PointLabel};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

/// The saved chart part of a deck holding `Chart::sample(kind)` whose first series has data labels
/// at `ser_pos`, and point 1 labelled at `pt_pos`.
fn saved(kind: ChartType, ser_pos: LabelPos, pt_pos: LabelPos) -> String {
    let mut c = Chart::sample(kind);
    c.raw = None;
    let s = &mut c.series[0];
    s.data_labels = Some(true);
    s.label_pos = Some(ser_pos);
    s.point_labels = vec![(1, PointLabel { pos: Some(pt_pos), ..Default::default() })];
    let mut p: Presentation = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut sl = defaults::new_slide(&mut p, layout).expect("slide");
    sl.shapes.push(Shape { xfrm: Some(Xfrm::new(40.0, 40.0, 600.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    p.slides = vec![std::sync::Arc::new(sl)];
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let name = (0..z.len())
        .map(|i| z.by_index(i).expect("entry").name().to_string())
        .find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
        .expect("chart part");
    let mut xml = String::new();
    z.by_name(&name).expect("part").read_to_string(&mut xml).expect("read");
    xml
}

/// The `c:dLblPos` values in the first series, in document order (point labels first, then the series').
fn positions(xml: &str) -> Vec<String> {
    let ser = &xml[xml.find("<c:ser>").expect("ser")..xml.find("</c:ser>").expect("/ser")];
    ser.match_indices("<c:dLblPos val=\"")
        .map(|(i, m)| {
            let rest = &ser[i + m.len()..];
            rest[..rest.find('"').expect("quote")].to_string()
        })
        .collect()
}

#[test]
fn allowed_positions_are_kept() {
    let cases: &[(ChartType, LabelPos, LabelPos, &[&str])] = &[
        (ChartType::Pie, LabelPos::OutEnd, LabelPos::BestFit, &["bestFit", "outEnd"]),
        (ChartType::Column, LabelPos::OutEnd, LabelPos::InBase, &["inBase", "outEnd"]),
        (ChartType::StackedColumn, LabelPos::InEnd, LabelPos::Center, &["ctr", "inEnd"]),
        (ChartType::Line, LabelPos::Right, LabelPos::Top, &["t", "r"]),
        (ChartType::Scatter, LabelPos::Left, LabelPos::Bottom, &["b", "l"]),
    ];
    for (kind, ser, pt, want) in cases {
        let xml = saved(*kind, *ser, *pt);
        assert_eq!(positions(&xml), *want, "{kind:?}: {xml}");
    }
}

#[test]
fn positions_the_group_rejects_are_left_out() {
    let cases: &[(ChartType, LabelPos, LabelPos, &[&str])] = &[
        // Stacked bars have no outside end; percent stacking likewise.
        (ChartType::StackedColumn, LabelPos::OutEnd, LabelPos::OutEnd, &[]),
        (ChartType::PercentBar, LabelPos::OutEnd, LabelPos::InBase, &["inBase"]),
        // Pies take bestFit/outEnd/inEnd/ctr only.
        (ChartType::Pie, LabelPos::Top, LabelPos::InBase, &[]),
        // Line-like groups take l/r/b/t/ctr only.
        (ChartType::Line, LabelPos::OutEnd, LabelPos::Center, &["ctr"]),
        // Clustered bars have no l/r/t/b/bestFit.
        (ChartType::Column, LabelPos::Top, LabelPos::BestFit, &[]),
    ];
    for (kind, ser, pt, want) in cases {
        let xml = saved(*kind, *ser, *pt);
        assert_eq!(positions(&xml), *want, "{kind:?}: {xml}");
    }
}

#[test]
fn groups_without_positions_write_none() {
    for kind in [ChartType::Doughnut, ChartType::Area, ChartType::StackedArea, ChartType::Radar] {
        let xml = saved(kind, LabelPos::Center, LabelPos::OutEnd);
        assert_eq!(positions(&xml), Vec::<String>::new(), "{kind:?}: {xml}");
        // The point label itself (its index) is still saved.
        assert!(xml.contains("<c:dLbl><c:idx val=\"1\"/>"), "{kind:?}: {xml}");
    }
}
