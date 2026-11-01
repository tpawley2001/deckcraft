//! A chart made in DeckCraft keeps its look through a save and a reopen: its gridlines, axis
//! lines and text colour are written explicitly, so neither DeckCraft nor PowerPoint falls back
//! to the implicit defaults of charts without formatting of their own.
use std::sync::Arc;

use deckcraft_color::{ColorTransform, Rgba};
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{ColorRef, Line, SchemeSlot, Shape, ShapeKind, defaults};

fn round_trip(c: Chart) -> Chart {
    let mut p = defaults::new_presentation(None);
    let slide = Arc::make_mut(p.slides.first_mut().expect("slide"));
    slide.shapes.clear();
    slide.shapes.push(Shape { kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    let p = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    p.slides
        .iter()
        .flat_map(|s| &s.shapes)
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref().clone()),
            _ => None,
        })
        .expect("chart")
}

#[test]
fn new_chart_keeps_its_modern_look_after_a_save() {
    let mut c = Chart { kind: ChartType::Column, gridlines: true, minor_gridlines: true, ..Chart::default() };
    c.categories = vec!["A".into(), "B".into()];
    c.series = Chart::sample(ChartType::Column).series;
    assert!(!c.implicit_format && c.gridline_line.is_none() && c.text_color.is_none());
    let back = round_trip(c);
    assert!(back.implicit_format, "an imported chart");
    let solid = |hex: u32| Some(Line::solid(ColorRef::rgb(Rgba::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)), 0.75));
    assert_eq!(back.gridline_line, solid(0xD9D9D9));
    assert_eq!(back.minor_gridline_line, solid(0xF2F2F2));
    assert_eq!(back.cat_axis_line, solid(0xBFBFBF));
    assert_eq!(back.val_axis_line, Some(Line::none()));
    let grey = ColorRef::scheme(SchemeSlot::Tx1).with(ColorTransform::LumMod(65000)).with(ColorTransform::LumOff(35000));
    assert_eq!(back.text_color, Some(grey));
    // A second save writes the same lines again.
    let again = round_trip(Chart { raw: None, ..back.clone() });
    assert_eq!(
        (again.gridline_line, again.cat_axis_line, again.val_axis_line, again.text_color),
        (back.gridline_line, back.cat_axis_line, back.val_axis_line, back.text_color)
    );
}

#[test]
fn imported_chart_without_formatting_stays_without_it() {
    let c = Chart { implicit_format: true, ..Chart::sample(ChartType::Column) };
    let back = round_trip(c);
    assert_eq!((back.gridline_line, back.cat_axis_line, back.val_axis_line, back.text_color), (None, None, None, None));
}
