//! Insert ▸ Zoom saves PowerPoint's own zoom objects ([MS-PPTX] slide and section zoom), with
//! the linked picture as the fallback, and reads them back as zooms.

use std::io::{Cursor, Read};

use deckcraft_engine::Session;
use deckcraft_model::ZoomKind;
use serde_json::json;

fn slide_xml(bytes: &[u8], n: usize) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).expect("slide").read_to_string(&mut s).expect("read");
    s
}

fn session() -> Session {
    let mut s = Session::with_new();
    for t in ["Intro", "Plan", "Budget"] {
        s.execute("slide.new", &json!({"title": t})).expect("slide.new");
    }
    s.execute("slide.go", &json!({"index": 0})).expect("slide.go");
    s
}

#[test]
fn slide_zoom_saves_as_a_powerpoint_slide_zoom() {
    let mut s = session();
    s.execute("insert.zoom", &json!({"kind": "slide", "slides": [2], "returnToZoom": true})).expect("insert.zoom");
    let doc = s.doc().expect("doc").doc.clone();
    let bytes = deckcraft_pptx::export(&doc).expect("export");
    let xml = slide_xml(&bytes, 1);
    assert!(xml.contains("Requires=\"pslz\""), "{xml}");
    assert!(xml.contains("sldId=\"258\""), "the third slide's id: {xml}");
    assert!(xml.contains("returnToParent=\"1\"") && xml.contains("transitionDur=\"1000\""), "{xml}");
    assert!(xml.contains("<mc:Fallback><p:pic>"), "{xml}");

    let back = deckcraft_pptx::import(&bytes).expect("import");
    let z = back.slides[0].shapes.iter().find(|sh| sh.zoom.is_some()).expect("still a zoom");
    let zoom = z.zoom.as_ref().expect("zoom");
    assert_eq!(zoom.kind, ZoomKind::Slide);
    assert_eq!(zoom.target, back.slides[2].id);
    assert!(z.click.as_ref().is_some_and(|l| l.zoom_return.is_some()));
}

#[test]
fn section_zoom_saves_as_a_powerpoint_section_zoom() {
    let mut s = session();
    s.execute("section.add", &json!({"name": "Start", "at": 0})).expect("section");
    s.execute("section.add", &json!({"name": "Money", "at": 2})).expect("section");
    s.execute("slide.go", &json!({"index": 0})).expect("slide.go");
    s.execute("insert.zoom", &json!({"kind": "section", "sections": [1]})).expect("insert.zoom");
    let doc = s.doc().expect("doc").doc.clone();
    let bytes = deckcraft_pptx::export(&doc).expect("export");
    let xml = slide_xml(&bytes, 1);
    assert!(xml.contains("Requires=\"psez\"") && xml.contains("sectionId=\"{"), "{xml}");

    let back = deckcraft_pptx::import(&bytes).expect("import");
    let z = back.slides[0].shapes.iter().find(|sh| sh.zoom.is_some()).expect("still a zoom");
    assert_eq!(z.zoom.as_ref().map(|z| z.kind), Some(ZoomKind::Section));
    let last = back.sections.get(1).and_then(|sec| sec.slides.last().copied());
    assert_eq!(z.click.as_ref().and_then(|l| l.zoom_return), last, "Return to Zoom after the section's last slide");
}
