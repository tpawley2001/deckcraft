//! Synthetic chart theme overrides retain their colours and exact part bytes through edits.
use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_color::{Rgba, SchemeSlot};
use deckcraft_model::chart::{Chart, ChartThemeOverride, ChartType};
use deckcraft_model::{Shape, ShapeKind, defaults};

const RAW: &[u8] = br#"<?xml version="1.0"?>
<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
 <a:clrScheme name="Original"><a:accent1><a:srgbClr val="00B050"/></a:accent1></a:clrScheme>
 <a:fontScheme name="Original"><a:majorFont><a:latin typeface="Liberation Serif"/></a:majorFont><a:minorFont><a:latin typeface="Liberation Sans"/></a:minorFont></a:fontScheme>
 <a:fmtScheme name="Original"/>
</a:themeOverride>"#;

fn charts(p: &deckcraft_model::Presentation) -> Vec<&Chart> {
    p.slides
        .iter()
        .flat_map(|s| &s.shapes)
        .filter_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn override_colours_and_original_bytes_survive_edits_and_multiple_charts() {
    let mut p = defaults::new_presentation(None);
    let slide = Arc::make_mut(p.slides.first_mut().expect("slide"));
    slide.shapes.clear();
    for _ in 0..2 {
        let mut c = Chart::sample(ChartType::Column);
        c.theme_override = Some(ChartThemeOverride { colors: None, raw: RAW.to_vec() });
        slide.shapes.push(Shape { kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    }
    let mut p = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    assert_eq!(charts(&p).len(), 2);
    for c in charts(&p) {
        let theme = c.theme_override.as_ref().expect("override");
        assert_eq!(theme.colors.as_ref().expect("colours").get(SchemeSlot::Accent1), Rgba::rgb(0, 176, 80));
        assert_eq!(theme.raw, RAW);
    }
    for slide in &mut p.slides {
        for shape in &mut Arc::make_mut(slide).shapes {
            if let ShapeKind::Chart(c) = &mut shape.kind {
                c.title = Some("Edited chart".into());
            }
        }
    }
    let bytes = deckcraft_pptx::export(&p).expect("edited export");
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        if entry.name().starts_with("ppt/theme/themeOverride") {
            names.push(entry.name().to_string());
            let mut data = Vec::new();
            entry.read_to_end(&mut data).expect("read");
            assert_eq!(data, RAW);
        }
    }
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1]);
    let reopened = deckcraft_pptx::import(&bytes).expect("reopen");
    for c in charts(&reopened) {
        assert_eq!(c.title.as_deref(), Some("Edited chart"));
        assert_eq!(c.theme_override.as_ref().expect("override").raw, RAW);
    }
}
