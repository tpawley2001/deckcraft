//! Children of `p:presentationPr` (ECMA-376 Part 1 §19.2.1.27) that DeckCraft doesn't edit are written
//! back in schema order: web and print options, the colour pickers' recent colours and the extension
//! list (image compression settings).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn rewrite(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let n = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if n == name {
            d = f(&String::from_utf8(d).unwrap()).into_bytes();
        }
        out.start_file(&n, zip::write::SimpleFileOptions::default()).expect("start");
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

const WEB: &str = r#"<p:webPr showAnimation="1" resizeGraphics="0" allowPng="1" relyOnVml="0" organizeInFolders="1" useLongFilenames="1" imgSz="800x600" encoding="windows-1252" clr="blackTextOnWhite"/>"#;
const PRN: &str = r#"<p:prnPr prnWhat="handouts6" clrMode="gray" frameSlides="1"/>"#;
const MRU: &str = r#"<p:clrMru><a:srgbClr val="F5CACA"/><a:srgbClr val="C32727"/><a:srgbClr val="006A51"/></p:clrMru>"#;
const EXT: &str = r#"<p:extLst><p:ext uri="{E76CE94A-603C-4142-B9EB-6D1370010A27}"><p14:discardImageEditData xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="1"/></p:ext><p:ext uri="{D31A062A-798A-4329-ABDD-BBA856620510}"><p14:defaultImageDpi xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="150"/></p:ext><p:ext uri="{FD5EFAAD-0ECE-453E-9831-46B23BE46B34}"><p15:chartTrackingRefBased xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" val="1"/></p:ext></p:extLst>"#;

/// presProps.xml with `WEB`, `PRN` before `p:showPr` and `MRU`, `EXT` after it.
fn with_props() -> Vec<u8> {
    rewrite(&deck(), "ppt/presProps.xml", |xml| {
        let a = xml.find("<p:showPr").expect("showPr");
        let close = if let Some(i) = xml.find("</p:showPr>") { i + "</p:showPr>".len() } else { a + xml[a..].find("/>").unwrap() + 2 };
        format!("{}{WEB}{PRN}{}{MRU}{EXT}{}", &xml[..a], &xml[a..close], &xml[close..])
    })
}

fn saved_props() -> String {
    let p = deckcraft_pptx::import(&with_props()).expect("import");
    part(&deckcraft_pptx::export(&p).expect("export"), "ppt/presProps.xml")
}

/// Position of `needle` in `hay`, panicking with the document when missing.
fn at(hay: &str, needle: &str) -> usize {
    hay.find(needle).unwrap_or_else(|| panic!("{needle} missing from {hay}"))
}

#[test]
fn kept_elements_are_written_back() {
    let xml = saved_props();
    // Every attribute as read (empty elements may be written either way).
    for (tag, src) in [("<p:webPr", WEB), ("<p:prnPr", PRN)] {
        let start = at(&xml, tag);
        let el = &xml[start..start + xml[start..].find('>').unwrap()];
        for attr in src.trim_start_matches(tag).trim_end_matches("/>").split_whitespace() {
            assert!(el.contains(attr), "{attr} missing from {el}");
        }
    }
    for c in ["F5CACA", "C32727", "006A51"] {
        at(&xml, &format!(r#"<a:srgbClr val="{c}"/>"#));
    }
    at(&xml, "{E76CE94A-603C-4142-B9EB-6D1370010A27}");
    at(&xml, r#"val="150""#);
    at(&xml, "chartTrackingRefBased");
}

#[test]
fn schema_order() {
    let xml = saved_props();
    let order = [at(&xml, "<p:webPr"), at(&xml, "<p:prnPr"), at(&xml, "<p:showPr"), at(&xml, "<p:clrMru"), at(&xml, "defaultImageDpi")];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "order {order:?} in {xml}");
}

#[test]
fn kept_prefixes_resolve() {
    // Every prefix used by a kept element is declared somewhere on the way to it: parsing the
    // package back must still find the image settings.
    let p = deckcraft_pptx::import(&with_props()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let again = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export");
    assert_eq!(part(&once, "ppt/presProps.xml"), part(&again, "ppt/presProps.xml"), "stable over two saves");
    let xml = part(&again, "ppt/presProps.xml");
    for prefix in ["a:", "p14:", "p15:"] {
        let declared = xml.contains(&format!("xmlns:{}=", prefix.trim_end_matches(':')));
        assert!(!xml.contains(&format!("<{prefix}")) || declared, "{prefix} used but not declared: {xml}");
    }
}

#[test]
fn decks_without_them_are_unchanged() {
    let plain = deck();
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&plain).expect("import")).expect("export");
    assert_eq!(part(&plain, "ppt/presProps.xml"), part(&out, "ppt/presProps.xml"));
}
