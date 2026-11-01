//! A notes page's own shapes (a footer placeholder with text, an added text box) survive open and
//! save, and a notes page whose body is empty but whose footer has text is not dropped.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::text::TextBody;
use deckcraft_model::{LayoutType, defaults};

const FOOTER: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="40" name="Footer Placeholder 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="ftr" sz="quarter" idx="4"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Confidential</a:t></a:r></a:p></p:txBody></p:sp>"#;
const TEXT_BOX: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="41" name="TextBox 9"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="457200" y="8229600"/><a:ext cx="2743200" cy="369332"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Ask Sam</a:t></a:r></a:p></p:txBody></p:sp>"#;

fn deck(notes: &str) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    slide.notes = TextBody::from_text(notes);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn read_all(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).expect("entry");
            let mut d = vec![];
            e.read_to_end(&mut d).expect("read");
            (e.name().to_string(), d)
        })
        .collect()
}

fn pack(list: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (n, d) in list {
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// Insert `xml` into the first notes slide's shape tree; with `clear_body`, empty the body's text.
fn patch_notes(bytes: &[u8], xml: &str, clear_body: bool) -> Vec<u8> {
    let mut list = read_all(bytes);
    let (_, d) = list.iter_mut().find(|(n, _)| n.starts_with("ppt/notesSlides/notesSlide") && n.ends_with(".xml")).expect("a notes slide");
    let mut s = String::from_utf8(d.clone()).unwrap();
    if clear_body {
        s = s.replace(">placeholder notes<", "><");
    }
    s = s.replacen("</p:spTree>", &format!("{xml}</p:spTree>"), 1);
    *d = s.into_bytes();
    pack(&list)
}

fn notes_text(bytes: &[u8]) -> String {
    read_all(bytes)
        .into_iter()
        .filter(|(n, _)| n.starts_with("ppt/notesSlides/notesSlide") && n.ends_with(".xml"))
        .map(|(_, d)| String::from_utf8_lossy(&d).into_owned())
        .collect()
}

fn round_trip(bytes: &[u8]) -> Vec<u8> {
    let p = deckcraft_pptx::import(bytes).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let p = deckcraft_pptx::import(&once).expect("reimport");
    deckcraft_pptx::export(&p).expect("export again")
}

#[test]
fn footer_text_keeps_a_notes_page_with_an_empty_body() {
    let out = round_trip(&patch_notes(&deck("placeholder notes"), FOOTER, true));
    let xml = notes_text(&out);
    assert!(xml.contains("Confidential") && xml.contains("type=\"ftr\""), "{xml}");
}

#[test]
fn added_text_box_survives_next_to_the_body() {
    let out = round_trip(&patch_notes(&deck("Speaker notes here"), TEXT_BOX, false));
    let xml = notes_text(&out);
    assert!(xml.contains("Ask Sam") && xml.contains("Speaker notes here"), "{xml}");
}

#[test]
fn plain_notes_are_written_as_before() {
    let a = deck("Speaker notes here");
    let b = round_trip(&a);
    assert_eq!(notes_text(&a), notes_text(&b));
}
