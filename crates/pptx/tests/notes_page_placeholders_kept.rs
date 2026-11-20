//! A notes page keeps its slide number placeholder and the custom position of its slide image and
//! notes body placeholders (ECMA-376 Part 1 §13.3.5 `p:notes`, §19.3.1.37 `p:spPr`) through open and
//! save; a notes page with nothing but an empty body and a slide number is still not written.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::text::TextBody;
use deckcraft_model::{LayoutType, defaults};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const IMG_XFRM: &str = r#"<a:xfrm><a:off x="1143000" y="685800"/><a:ext cx="4572000" cy="3429000"/></a:xfrm>"#;
const BODY_XFRM: &str = r#"<a:xfrm><a:off x="685800" y="4400550"/><a:ext cx="5486400" cy="4114800"/></a:xfrm>"#;

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    slide.notes = TextBody::from_text("placeholder notes");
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

fn is_notes(name: &str) -> bool {
    name.starts_with("ppt/notesSlides/notesSlide") && name.ends_with(".xml")
}

/// A full notes slide: slide image, body (with `body_text`, empty for none) and optionally a slide
/// number placeholder; `img_xfrm` / `body_xfrm` go into the placeholders' `p:spPr`.
fn notes_xml(img_xfrm: &str, body_xfrm: &str, body_text: &str, sld_num: bool) -> String {
    let run = if body_text.is_empty() { String::new() } else { format!(r#"<a:r><a:rPr lang="en-US"/><a:t>{body_text}</a:t></a:r>"#) };
    let num = if sld_num {
        r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="Slide Number Placeholder 3"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldNum" sz="quarter" idx="5"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:fld id="{C6CEF212-FD9A-4DB3-935E-BC39C48A1187}" type="slidenum"><a:rPr lang="en-US"/><a:t>1</a:t></a:fld><a:endParaRPr lang="en-US"/></a:p></p:txBody></p:sp>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:notes {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide Image Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr>{img_xfrm}</p:spPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id="3" name="Notes Placeholder 2"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr>{body_xfrm}</p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p>{run}<a:endParaRPr lang="en-US"/></a:p></p:txBody></p:sp>{num}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#
    )
}

/// The synthetic deck with its one notes slide replaced by `xml`.
fn with_notes(xml: &str) -> Vec<u8> {
    let mut list = read_all(&deck());
    let (_, d) = list.iter_mut().find(|(n, _)| is_notes(n)).expect("a notes slide");
    *d = xml.as_bytes().to_vec();
    pack(&list)
}

fn round_trip(bytes: &[u8]) -> Vec<u8> {
    let p = deckcraft_pptx::import(bytes).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let p = deckcraft_pptx::import(&once).expect("reimport");
    deckcraft_pptx::export(&p).expect("export again")
}

fn notes_parts(bytes: &[u8]) -> Vec<String> {
    read_all(bytes).into_iter().filter(|(n, _)| is_notes(n)).map(|(_, d)| String::from_utf8_lossy(&d).into_owned()).collect()
}

/// The `p:sp` element (as text) whose placeholder type attribute is `ph`.
fn placeholder<'a>(xml: &'a str, ph: &str) -> &'a str {
    let at = xml.find(ph).unwrap_or_else(|| panic!("{ph} in {xml}"));
    let start = xml[..at].rfind("<p:sp>").expect("shape start");
    let end = at + xml[at..].find("</p:sp>").expect("shape end");
    &xml[start..end]
}

/// `(off x, off y, ext cx, ext cy)` of the shape's `a:xfrm`, or `None` without one.
fn xfrm(sp: &str) -> Option<(i64, i64, i64, i64)> {
    let x = &sp[sp.find("<a:xfrm")?..];
    let num = |el: &str, key: &str| -> i64 {
        let e = &x[x.find(el).unwrap_or_else(|| panic!("{el} in {x}"))..];
        let v = &e[e.find(&format!(" {key}=\"")).expect("attribute") + key.len() + 3..];
        v[..v.find('"').expect("quote")].parse().expect("number")
    };
    Some((num("<a:off", "x"), num("<a:off", "y"), num("<a:ext", "cx"), num("<a:ext", "cy")))
}

#[test]
fn slide_number_placeholder_survives() {
    let out = round_trip(&with_notes(&notes_xml("", "", "Speaker notes here", true)));
    let parts = notes_parts(&out);
    assert_eq!(parts.len(), 1);
    let xml = &parts[0];
    assert_eq!(xml.matches("type=\"sldNum\"").count(), 1, "{xml}");
    let num = placeholder(xml, "type=\"sldNum\"");
    assert!(num.contains("type=\"slidenum\""), "{num}");
    assert!(xml.contains("Speaker notes here"), "{xml}");
}

#[test]
fn slide_image_position_survives() {
    let out = round_trip(&with_notes(&notes_xml(IMG_XFRM, "", "Speaker notes here", false)));
    let xml = &notes_parts(&out)[0];
    assert_eq!(xfrm(placeholder(xml, "type=\"sldImg\"")), Some((1_143_000, 685_800, 4_572_000, 3_429_000)), "{xml}");
}

#[test]
fn notes_body_position_survives() {
    let out = round_trip(&with_notes(&notes_xml("", BODY_XFRM, "Speaker notes here", false)));
    let xml = &notes_parts(&out)[0];
    assert_eq!(xfrm(placeholder(xml, "type=\"body\"")), Some((685_800, 4_400_550, 5_486_400, 4_114_800)), "{xml}");
}

#[test]
fn empty_notes_page_is_kept_as_it_was_read() {
    // An imported notes slide stays on save even when its body is empty (#2025).
    let out = round_trip(&with_notes(&notes_xml("", "", "", true)));
    assert_eq!(notes_parts(&out).len(), 1);
}

#[test]
fn plain_notes_have_no_xfrm() {
    let xml = &notes_parts(&round_trip(&deck()))[0];
    assert_eq!(xfrm(placeholder(xml, "type=\"sldImg\"")), None, "{xml}");
    assert_eq!(xfrm(placeholder(xml, "type=\"body\"")), None, "{xml}");
}
