//! Header & footer flags (`p:hf`, ECMA-376 Part 1 §19.3.1.25) on the slide master, a layout and the
//! notes master are written back exactly as read, at their schema position.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::text::TextBody;
use deckcraft_model::{LayoutType, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    // Notes make the writer emit a notes master.
    slide.notes = TextBody::from_text("Speaker notes");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn rewrite(bytes: &[u8], f: impl Fn(&str, &str) -> Option<String>) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if name.ends_with(".xml")
            && let Some(s) = f(&name, &String::from_utf8(d.clone()).unwrap())
        {
            d = s.into_bytes();
        }
        out.start_file(&name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect(name).read_to_string(&mut s).expect("read");
    s
}

const MASTER_HF: &str = r#"<p:hf hdr="0" dt="0"/>"#;
const LAYOUT_HF: &str = r#"<p:hf sldNum="0" hdr="0" ftr="0" dt="0"/>"#;
const NOTES_HF: &str = r#"<p:hf hdr="0"/>"#;

/// Insert `hf` before the first of `before` found in `xml`.
fn insert_before(xml: &str, hf: &str, before: &[&str]) -> String {
    let at = before.iter().find_map(|b| xml.find(b)).unwrap_or_else(|| panic!("none of {before:?} in {xml}"));
    format!("{}{hf}{}", &xml[..at], &xml[at..])
}

fn with_flags() -> Vec<u8> {
    rewrite(&deck(), |name, xml| match name {
        "ppt/slideMasters/slideMaster1.xml" => Some(insert_before(xml, MASTER_HF, &["<p:txStyles>"])),
        "ppt/slideLayouts/slideLayout1.xml" => Some(insert_before(xml, LAYOUT_HF, &["<p:extLst>", "</p:sldLayout>"])),
        "ppt/notesMasters/notesMaster1.xml" => Some(insert_before(xml, NOTES_HF, &["<p:notesStyle>", "<p:notesStyle ", "</p:notesMaster>"])),
        _ => None,
    })
}

/// The `p:hf` element in `xml`, if any.
fn hf(xml: &str) -> Option<&str> {
    let a = xml.find("<p:hf")?;
    Some(&xml[a..a + xml[a..].find("/>")? + 2])
}

fn saved() -> Vec<u8> {
    let p = deckcraft_pptx::import(&with_flags()).expect("import");
    deckcraft_pptx::export(&p).expect("export")
}

#[test]
fn input_has_the_flags() {
    let src = with_flags();
    assert_eq!(hf(&part(&src, "ppt/slideMasters/slideMaster1.xml")), Some(MASTER_HF));
    assert_eq!(hf(&part(&src, "ppt/slideLayouts/slideLayout1.xml")), Some(LAYOUT_HF));
    assert_eq!(hf(&part(&src, "ppt/notesMasters/notesMaster1.xml")), Some(NOTES_HF));
}

#[test]
fn master_flags_kept_before_text_styles() {
    let xml = part(&saved(), "ppt/slideMasters/slideMaster1.xml");
    assert_eq!(hf(&xml), Some(MASTER_HF), "{xml}");
    assert!(xml.find("<p:hf").unwrap() < xml.find("<p:txStyles").expect("txStyles"), "hf must precede txStyles: {xml}");
}

#[test]
fn layout_flags_kept() {
    let out = saved();
    // Layout order may change on save: find the layout that carries the flags by its name.
    let src_layout = part(&with_flags(), "ppt/slideLayouts/slideLayout1.xml");
    let name_at = src_layout.find("<p:cSld name=\"").expect("layout name") + 14;
    let name = &src_layout[name_at..name_at + src_layout[name_at..].find('"').unwrap()];
    let mut zip = zip::ZipArchive::new(Cursor::new(out.clone())).expect("zip");
    let layouts: Vec<String> = (0..zip.len())
        .filter_map(|i| {
            let n = zip.by_index(i).ok()?.name().to_string();
            (n.starts_with("ppt/slideLayouts/slideLayout") && n.ends_with(".xml")).then_some(n)
        })
        .collect();
    let xml = layouts.iter().map(|n| part(&out, n)).find(|x| x.contains(&format!("<p:cSld name=\"{name}\""))).expect("layout kept");
    assert_eq!(hf(&xml), Some(LAYOUT_HF), "{xml}");
    if let Some(ext) = xml.find("<p:extLst>") {
        assert!(xml.find("<p:hf").unwrap() < ext, "hf must precede extLst: {xml}");
    }
    // Only that layout carries flags.
    let with_hf = layouts.iter().filter(|n| hf(&part(&out, n)).is_some()).count();
    assert_eq!(with_hf, 1);
}

#[test]
fn notes_master_flags_kept_before_notes_style() {
    let xml = part(&saved(), "ppt/notesMasters/notesMaster1.xml");
    assert_eq!(hf(&xml), Some(NOTES_HF), "{xml}");
    if let Some(style) = xml.find("<p:notesStyle") {
        assert!(xml.find("<p:hf").unwrap() < style, "hf must precede notesStyle: {xml}");
    }
}

#[test]
fn decks_without_flags_write_none() {
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&deck()).expect("import")).expect("export");
    assert_eq!(hf(&part(&out, "ppt/slideMasters/slideMaster1.xml")), None);
    assert_eq!(hf(&part(&out, "ppt/notesMasters/notesMaster1.xml")), None);
}
