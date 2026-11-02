use std::sync::Arc;

use deckcraft_model::{CustomGeometrySource, CustomPath, Geom, LayoutType, Shape, defaults, geometry_fingerprint};

#[test]
fn native_geometry_metadata_round_trip_and_old_model_default() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap();
    let mut slide = defaults::new_slide(&mut p, layout).unwrap();
    let geom = Geom::custom(vec![CustomPath { w: 100.0, h: 100.0, d: "M 0 0 L 100 100".into(), ..Default::default() }]);
    let source = CustomGeometrySource {
        xml: r#"<a:custGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:avLst><a:gd name="adj" fmla="val 25000"/></a:avLst></a:custGeom>"#.into(),
        fingerprint: geometry_fingerprint(&geom).unwrap(),
    };
    slide.shapes.push(Shape { geom, custom_geometry_source: Some(source.clone()), ..Default::default() });
    p.slides.push(Arc::new(slide));
    let saved = deckcraft_format::save(&p).unwrap();
    let loaded = deckcraft_format::load(&saved).unwrap();
    let shape = &loaded.slides[0].shapes[0];
    assert_eq!(shape.custom_geometry_source.as_ref(), Some(&source));
    assert_eq!(geometry_fingerprint(&shape.geom), Some(source.fingerprint));
    let old: Shape = serde_json::from_str("{}").unwrap();
    assert!(old.custom_geometry_source.is_none());
}
