//! PowerPoint accepts a placeholder (`p:ph`) only in the non-visual properties of shapes, pictures
//! and graphic frames, not of connectors (`p:nvCxnSpPr`) or groups (`p:nvGrpSpPr`), and ignores
//! `isPhoto` on a group (ECMA-376 Part 1 §19.3.1.33 allows both; [MS-OI29500] 2.1.1126 is
//! PowerPoint's stricter rule). Saving must leave them out there, so PowerPoint opens the file
//! without a repair prompt; everywhere else they are written as before.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_model::{LayoutType, PhType, Placeholder, Shape, ShapeId, ShapeKind, Xfrm, defaults};

fn ph(kind: PhType, idx: u32) -> Option<Placeholder> {
    Some(Placeholder { kind, idx, ..Default::default() })
}

/// A slide with a group (itself marked as a placeholder and a photo, holding a body placeholder
/// shape), a connector marked as a placeholder, and a plain shape marked as a photo.
fn deck() -> (Vec<u8>, usize) {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let child = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Child Body".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)),
        ph: ph(PhType::Body, 7),
        ..Default::default()
    };
    let group = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Group PH".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)),
        kind: ShapeKind::Group { children: vec![child], child: Xfrm::new(100.0, 100.0, 200.0, 100.0) },
        ph: ph(PhType::Obj, 5),
        is_photo: Some(true),
        ..Default::default()
    };
    let connector = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Connector PH".into(),
        xfrm: Some(Xfrm::new(50.0, 300.0, 300.0, 0.0)),
        kind: ShapeKind::Connector { start: None, end: None },
        ph: ph(PhType::Body, 9),
        ..Default::default()
    };
    let photo = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Photo Box".into(),
        xfrm: Some(Xfrm::new(400.0, 100.0, 100.0, 100.0)),
        is_photo: Some(true),
        ..Default::default()
    };
    slide.shapes.extend([group, connector, photo]);
    let count = slide.shapes.len();
    p.slides.push(Arc::new(slide));
    (deckcraft_pptx::export(&p).expect("export"), count)
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect(name).read_to_string(&mut s).expect("read");
    s
}

/// The text from the first `open` to the first `close` after it.
fn between<'a>(xml: &'a str, open: &str, close: &str) -> &'a str {
    let i = xml.find(open).unwrap_or_else(|| panic!("{open} missing in {xml}"));
    let j = xml[i..].find(close).unwrap_or_else(|| panic!("{close} missing after {open}"));
    &xml[i..i + j]
}

#[test]
fn group_nvpr_has_no_placeholder_or_photo_flag() {
    let (bytes, _) = deck();
    let xml = part(&bytes, "ppt/slides/slide1.xml");
    let grp = between(&xml, "<p:grpSp>", "</p:grpSp>");
    let own = between(grp, "<p:nvGrpSpPr>", "</p:nvGrpSpPr>");
    assert!(own.contains("Group PH"), "{own}");
    assert!(!own.contains("<p:ph"), "a group's nvPr must not carry p:ph: {own}");
    assert!(!own.contains("isPhoto"), "a group's nvPr must not carry isPhoto: {own}");
}

#[test]
fn placeholder_inside_a_group_keeps_its_ph() {
    let (bytes, _) = deck();
    let xml = part(&bytes, "ppt/slides/slide1.xml");
    let grp = between(&xml, "<p:grpSp>", "</p:grpSp>");
    let child = between(grp, "<p:nvSpPr>", "</p:nvSpPr>");
    assert!(child.contains("Child Body"), "{child}");
    assert!(child.contains("<p:ph") && child.contains(r#"idx="7""#), "the child placeholder keeps p:ph: {child}");
}

#[test]
fn connector_nvpr_has_no_placeholder() {
    let (bytes, _) = deck();
    let xml = part(&bytes, "ppt/slides/slide1.xml");
    let nv = between(&xml, "<p:nvCxnSpPr>", "</p:nvCxnSpPr>");
    assert!(nv.contains("Connector PH"), "{nv}");
    assert!(!nv.contains("<p:ph"), "a connector's nvPr must not carry p:ph: {nv}");
}

#[test]
fn shape_keeps_photo_flag_and_file_reimports() {
    let (bytes, count) = deck();
    let xml = part(&bytes, "ppt/slides/slide1.xml");
    let photo = xml.split("<p:nvSpPr>").find(|s| s.contains("Photo Box")).expect("photo shape");
    let nv = &photo[..photo.find("</p:nvSpPr>").expect("close")];
    assert!(nv.contains(r#"isPhoto="1""#), "a shape's isPhoto is still written: {nv}");
    let back = deckcraft_pptx::import(&bytes).expect("reimport");
    assert_eq!(back.slides[0].shapes.len(), count);
}
