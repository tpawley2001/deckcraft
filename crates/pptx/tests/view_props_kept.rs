//! View settings in `ppt/viewProps.xml` (ECMA-376 §19.2.2) survive import and export.

use std::io::{Cursor, Read, Write};

use deckcraft_model::defaults;

const VIEW: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:viewPr xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" lastView="sldSorterView" showComments="0"><p:normalViewPr showOutlineIcons="0"><p:restoredLeft sz="20123" autoAdjust="0"/><p:restoredTop sz="91234" autoAdjust="0"/></p:normalViewPr><p:slideViewPr><p:cSldViewPr snapToGrid="0" showGuides="1"><p:cViewPr varScale="1"><p:scale><a:sx n="70" d="100"/><a:sy n="70" d="100"/></p:scale><p:origin x="-516" y="-102"/></p:cViewPr><p:guideLst><p:guide orient="horz" pos="2160"/><p:guide pos="2880"/></p:guideLst></p:cSldViewPr></p:slideViewPr><p:outlineViewPr><p:cViewPr><p:scale><a:sx n="33" d="100"/><a:sy n="33" d="100"/></p:scale><p:origin x="0" y="0"/></p:cViewPr></p:outlineViewPr><p:notesTextViewPr><p:cViewPr><p:scale><a:sx n="125" d="100"/><a:sy n="125" d="100"/></p:scale><p:origin x="0" y="0"/></p:cViewPr></p:notesTextViewPr><p:sorterViewPr><p:cViewPr><p:scale><a:sx n="66" d="100"/><a:sy n="66" d="100"/></p:scale><p:origin x="0" y="0"/></p:cViewPr></p:sorterViewPr><p:notesViewPr><p:cSldViewPr><p:cViewPr varScale="1"><p:scale><a:sx n="55" d="100"/><a:sy n="55" d="100"/></p:scale><p:origin x="-1530" y="-90"/></p:cViewPr><p:guideLst/></p:cSldViewPr></p:notesViewPr><p:gridSpacing cx="36868100" cy="36868100"/></p:viewPr>"#;

fn rewrite(bytes: &[u8], part: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if name == part {
            d = f(&String::from_utf8(d).unwrap()).into_bytes();
        }
        out.start_file(&name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect("part").read_to_string(&mut s).expect("read");
    s
}

fn plain() -> Vec<u8> {
    deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export")
}

fn saved_with_view() -> String {
    let bytes = rewrite(&plain(), "ppt/viewProps.xml", |_| VIEW.to_string());
    let p = deckcraft_pptx::import(&bytes).expect("import");
    part(&deckcraft_pptx::export(&p).expect("export"), "ppt/viewProps.xml")
}

/// Index of `needle` in `xml`, panicking with the XML when absent.
fn at(xml: &str, needle: &str) -> usize {
    xml.find(needle).unwrap_or_else(|| panic!("missing {needle}: {xml}"))
}

#[test]
fn root_attributes_are_kept() {
    let xml = saved_with_view();
    assert!(xml.contains(r#"lastView="sldSorterView""#), "{xml}");
    assert!(xml.contains(r#"showComments="0""#), "{xml}");
}

#[test]
fn every_view_and_grid_spacing_is_kept_in_schema_order() {
    let xml = saved_with_view();
    let order = [
        at(&xml, r#"<p:restoredLeft sz="20123""#),
        at(&xml, r#"<a:sx n="70" d="100"/>"#),
        at(&xml, r#"<p:outlineViewPr><p:cViewPr><p:scale><a:sx n="33" d="100"/>"#),
        at(&xml, r#"<p:notesTextViewPr><p:cViewPr><p:scale><a:sx n="125" d="100"/>"#),
        at(&xml, r#"<p:sorterViewPr><p:cViewPr><p:scale><a:sx n="66" d="100"/>"#),
        at(&xml, r#"<a:sx n="55" d="100"/>"#),
        at(&xml, r#"<p:gridSpacing cx="36868100" cy="36868100"/>"#),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "out of schema order: {xml}");
    assert!(xml.contains(r#"<p:restoredTop sz="91234""#), "{xml}");
    assert!(xml.contains(r#"<p:origin x="-516" y="-102"/>"#), "{xml}");
    assert!(xml.contains(r#"varScale="1""#), "{xml}");
    assert_eq!(xml.matches("<p:gridSpacing").count(), 1, "{xml}");
}

#[test]
fn slide_view_flags_and_guides_are_kept() {
    let xml = saved_with_view();
    let c = at(&xml, "<p:cSldViewPr");
    let tag = &xml[c..c + xml[c..].find('>').unwrap()];
    assert!(tag.contains(r#"snapToGrid="0""#) && tag.contains(r#"showGuides="1""#), "{tag}");
    assert!(xml.contains(r#"<p:guide orient="horz" pos="2160"/>"#) && xml.contains(r#"<p:guide pos="2880"/>"#), "{xml}");
}

#[test]
fn unknown_last_view_is_dropped() {
    let bytes = rewrite(&plain(), "ppt/viewProps.xml", |_| VIEW.replace("sldSorterView", "bogusView"));
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let xml = part(&deckcraft_pptx::export(&p).expect("export"), "ppt/viewProps.xml");
    assert!(!xml.contains("bogusView"), "{xml}");
}

#[test]
fn new_deck_view_props_are_unchanged() {
    let xml = part(&plain(), "ppt/viewProps.xml");
    assert!(xml.contains(r#"<p:restoredLeft sz="15620"/>"#), "{xml}");
    assert!(xml.contains(r#"<p:gridSpacing cx="76200" cy="76200"/>"#), "{xml}");
    assert!(!xml.contains("lastView"), "{xml}");
}
