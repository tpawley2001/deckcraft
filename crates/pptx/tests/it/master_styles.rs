//! A slide master without `<p:txStyles>`, and a presentation without `<p:defaultTextStyle>`
//! (LibreOffice writes neither), stay without them after a save. Saving used to fill in our own
//! styles (sizes, bullets, kerning), so text changed on the next open.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::Session;
use zip::write::SimpleFileOptions;

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("utf8");
    s
}

/// The sample deck as .pptx, without its masters' `<p:txStyles>` and its `<p:defaultTextStyle>`.
fn deck_without_text_styles() -> Vec<u8> {
    let mut s = Session::new();
    deckcraft_engine::sample::open_sample(&mut s).expect("sample");
    let p = s.doc().expect("doc").doc.as_ref().clone();
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut src = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("read");
        let cut = |data: Vec<u8>, open: &str, close: &str| {
            let xml = String::from_utf8(data).expect("utf8");
            let (a, b) = (xml.find(open).expect("open"), xml.find(close).expect("close"));
            format!("{}{}", &xml[..a], &xml[b + close.len()..]).into_bytes()
        };
        if name.starts_with("ppt/slideMasters/slideMaster") && name.ends_with(".xml") {
            data = cut(data, "<p:txStyles>", "</p:txStyles>");
        }
        if name == "ppt/presentation.xml" {
            data = cut(data, "<p:defaultTextStyle>", "</p:defaultTextStyle>");
        }
        out.start_file(name, SimpleFileOptions::default()).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

#[test]
fn a_master_without_text_styles_is_saved_without_them() {
    let src = deck_without_text_styles();
    assert!(!part(&src, "ppt/slideMasters/slideMaster1.xml").contains("txStyles"));
    let p = deckcraft_pptx::import(&src).expect("import");
    let m = &p.masters[0];
    assert!(m.title_style.is_empty() && m.body_style.is_empty() && m.other_style.is_empty());

    let saved = deckcraft_pptx::export(&p).expect("export");
    let master = part(&saved, "ppt/slideMasters/slideMaster1.xml");
    assert!(!master.contains("txStyles"), "no text styles were invented: {}", &master[master.len().saturating_sub(600)..]);
    assert!(!part(&saved, "ppt/presentation.xml").contains("defaultTextStyle"), "no default text style was invented");
    let again = deckcraft_pptx::import(&saved).expect("reimport");
    let m2 = &again.masters[0];
    assert!(m2.title_style.is_empty() && m2.body_style.is_empty() && m2.other_style.is_empty());
    assert!(again.default_text_style.is_empty());
}

#[test]
fn a_master_with_text_styles_keeps_them() {
    let mut s = Session::new();
    deckcraft_engine::sample::open_sample(&mut s).expect("sample");
    let p = s.doc().expect("doc").doc.as_ref().clone();
    assert!(!p.masters[0].title_style.is_empty(), "the sample's master has its own styles");
    let saved = deckcraft_pptx::export(&p).expect("export");
    let master = part(&saved, "ppt/slideMasters/slideMaster1.xml");
    for tag in ["<p:txStyles>", "<p:titleStyle>", "<p:bodyStyle>", "<p:otherStyle>"] {
        assert!(master.contains(tag), "{tag}");
    }
    assert!(part(&saved, "ppt/presentation.xml").contains("<p:defaultTextStyle>"));
    let again = deckcraft_pptx::import(&saved).expect("reimport");
    assert_eq!(again.masters[0].title_style, p.masters[0].title_style);
    assert_eq!(again.masters[0].body_style, p.masters[0].body_style);
}
