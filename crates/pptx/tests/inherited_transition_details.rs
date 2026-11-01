//! Synthetic transition inheritance and XML preservation checks.
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{Presentation, anim::Transition};

fn round_trip(p: &Presentation) -> Presentation {
    deckcraft_pptx::import(&deckcraft_pptx::export(p).unwrap()).unwrap()
}

#[test]
fn inherited_unknown_effect_duration_and_explicit_none_survive_saves() {
    let mut p = Presentation::default();
    let layout_id = p.slides[0].layout;
    let m = Arc::make_mut(&mut p.masters[0]);
    m.transition = Some(Transition { kind: "wipe".into(), option: "r".into(), duration_ms: 750, ..Default::default() });
    let l = m.layouts.iter_mut().find(|l| l.id == layout_id).unwrap();
    l.transition = Some(Transition {
        kind: "futureEffect".into(),
        duration_ms: 2345,
        advance_after_ms: Some(4321),
        raw: Some(
            r#"<p:transition xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:futureEffect dir="l"/></p:transition>"#.into(),
        ),
        ..Default::default()
    });
    let p = round_trip(&round_trip(&p));
    assert!(p.slides[0].transition.is_none());
    let t = p.effective_transition(0).unwrap();
    assert_eq!(t.kind, "futureEffect");
    assert_eq!(t.duration_ms, 2345);
    assert_eq!(t.advance_after_ms, Some(4321));
    assert!(t.raw.as_ref().unwrap().contains("dir=\"l\""));
    assert_eq!(p.masters[0].transition.as_ref().unwrap().option, "r");
    let mut p = p;
    Arc::make_mut(&mut p.slides[0]).transition = Some(Transition::default());
    assert_eq!(round_trip(&round_trip(&p)).effective_transition(0).unwrap().kind, "none");
}

#[test]
fn empty_slide_transition_overrides_layout_and_master_xml_is_ordered() {
    let mut p = Presentation::default();
    let m = Arc::make_mut(&mut p.masters[0]);
    m.transition = Some(Transition { kind: "wipe".into(), ..Default::default() });
    for l in &mut m.layouts {
        l.transition = Some(Transition { kind: "fade".into(), ..Default::default() });
    }
    let bytes = deckcraft_pptx::export(&p).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if entry.name() == "ppt/slides/slide1.xml" {
            let xml = String::from_utf8(data).unwrap();
            data = xml.replace("</p:sld>", "<p:transition/></p:sld>").into_bytes();
        } else if entry.name() == "ppt/slideMasters/slideMaster1.xml" {
            let xml = String::from_utf8_lossy(&data);
            let transition = xml.find("<p:transition").unwrap();
            assert!(xml.find("</p:sldLayoutIdLst>").unwrap() < transition);
            assert!(transition < xml.find("<p:txStyles>").unwrap());
        } else if entry.name().starts_with("ppt/slideLayouts/") && entry.name().ends_with(".xml") {
            let xml = String::from_utf8_lossy(&data);
            assert!(xml.find("</p:clrMapOvr>").unwrap() < xml.find("<p:transition").unwrap());
        }
        out.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    let p = deckcraft_pptx::import(&out.finish().unwrap().into_inner()).unwrap();
    assert_eq!(p.effective_transition(0).unwrap().kind, "none");
    assert_eq!(round_trip(&p).effective_transition(0).unwrap().kind, "none");
}
