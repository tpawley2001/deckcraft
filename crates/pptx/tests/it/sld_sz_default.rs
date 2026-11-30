//! A presentation part without `p:sldSz` (ECMA-376 Part 1 §19.2.1.39) opens at PowerPoint's
//! default slide size, 9144000 x 6858000 EMU (10 x 7.5 in, 720 x 540 pt, 4:3), and a resave
//! writes that size explicitly.

use std::io::{Cursor, Read, Write};

use deckcraft_model::defaults;

/// Re-zip `bytes` with `ppt/presentation.xml` passed through `edit`.
fn with_presentation_xml(bytes: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("read");
        if name == "ppt/presentation.xml" {
            data = edit(std::str::from_utf8(&data).expect("utf8")).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// Drop the `<p:sldSz …/>` element.
fn strip_sld_sz(xml: &str) -> String {
    let at = xml.find("<p:sldSz").unwrap_or_else(|| panic!("no p:sldSz written:\n{xml}"));
    let end = at + xml[at..].find("/>").expect("sldSz end") + 2;
    format!("{}{}", &xml[..at], &xml[end..])
}

fn presentation_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/presentation.xml").expect("presentation").read_to_string(&mut s).expect("read");
    s
}

#[test]
fn missing_sld_sz_opens_at_4_3() {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let bytes = with_presentation_xml(&bytes, strip_sld_sz);
    let p = deckcraft_pptx::import(&bytes).expect("import");
    assert!((p.slide_size.width - 720.0).abs() < 0.01, "width {} pt, want 720", p.slide_size.width);
    assert!((p.slide_size.height - 540.0).abs() < 0.01, "height {} pt, want 540", p.slide_size.height);
}

#[test]
fn missing_sld_sz_resaves_explicit_size() {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let bytes = with_presentation_xml(&bytes, strip_sld_sz);
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let xml = presentation_xml(&deckcraft_pptx::export(&p).expect("resave"));
    assert!(xml.contains("<p:sldSz cx=\"9144000\" cy=\"6858000\""), "resave must write the 4:3 size:\n{xml}");
}

#[test]
fn present_sld_sz_still_wins() {
    // 16:9 widescreen as written by a new deck: unchanged by the default.
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let p = deckcraft_pptx::import(&bytes).expect("import");
    assert!((p.slide_size.width - 960.0).abs() < 0.01 && (p.slide_size.height - 540.0).abs() < 0.01, "{:?}", p.slide_size);
}
