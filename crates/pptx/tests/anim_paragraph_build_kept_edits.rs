//! A by-paragraph build's kept behaviours (one list, aimed at each paragraph by the writer) apply
//! only while the build animates the paragraphs it was read with.

use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{Animation, KeptBehaviours, TextBuild};
use deckcraft_model::{LayoutType, Shape, ShapeId, TextBody, defaults};

fn export(text: &str) -> String {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape {
        id,
        name: "Box".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        text: Some(TextBody::from_text(text)),
        ..Default::default()
    });
    let mut a = Animation {
        shape: id,
        effect: "fade".into(),
        preset_id: Some(23),
        preset_subtype: Some(272),
        text_build: TextBuild::ByParagraph,
        ..Default::default()
    };
    let xml = r##"<p:childTnLst xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:anim calcmode="lin" valueType="num"><p:cBhvr><p:cTn id="9" dur="500" fill="hold"/><p:tgtEl><p:spTgt spid="2"><p:txEl><p:pRg st="0" end="0"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>ppt_w</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"><p:val><p:strVal val="2/3*#ppt_w"/></p:val></p:tav><p:tav tm="100000"><p:val><p:strVal val="#ppt_w"/></p:val></p:tav></p:tavLst></p:anim></p:childTnLst>"##;
    a.kept = Some(KeptBehaviours { xml: xml.into(), read: Box::new(a.behaviour_settings()), paragraphs: vec![0, 1] });
    slide.animations.push(a);
    p.slides.push(Arc::new(slide));
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let mut s = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("ppt/slides/slide1.xml").expect("slide"), &mut s).expect("read");
    s
}

#[test]
fn kept_build_behaviours_follow_each_paragraph() {
    let xml = export("One\nTwo");
    assert_eq!(xml.matches("2/3*#ppt_w").count(), 2, "{xml}");
    assert!(xml.contains(r#"<p:pRg st="1" end="1"/>"#), "{xml}");
}

#[test]
fn kept_build_behaviours_drop_when_the_paragraphs_change() {
    let xml = export("One\nTwo\nThree");
    assert!(!xml.contains("2/3*#ppt_w"), "kept behaviours written for other paragraphs: {xml}");
    assert!(xml.contains(r#"<p:pRg st="2" end="2"/>"#), "{xml}");
}
