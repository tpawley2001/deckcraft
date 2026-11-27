//! A hyperlink whose internal relationship target is only a fragment (`#_ftn1`, as text pasted
//! from a word processor carries for its footnote links) is written back as it was read.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const SLIDE: &str = "ppt/slides/slide1.xml";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";

fn blank_pptx() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

const SHAPE: &str = r#"<p:sp><p:nvSpPr><p:cNvPr id="900" name="Links"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="4572000" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:hlinkClick r:id="rIdFrag1"/></a:rPr><a:t>[1]</a:t></a:r><a:r><a:rPr lang="en-US"><a:hlinkClick r:id="rIdWeb1"/></a:rPr><a:t>site</a:t></a:r></a:p></p:txBody></p:sp>"#;
const RELS: &str = r##"<Relationship Id="rIdFrag1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="#_ftn1"/><Relationship Id="rIdWeb1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/" TargetMode="External"/>"##;

fn with_links(src: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(src)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut saw = (false, false);
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = vec![];
        f.read_to_end(&mut data).expect("read");
        if name == SLIDE {
            let xml = String::from_utf8(data).expect("slide xml");
            assert!(xml.contains("</p:spTree>") && xml.contains("xmlns:r="), "{xml}");
            data = xml.replacen("</p:spTree>", &format!("{SHAPE}</p:spTree>"), 1).into_bytes();
            saw.0 = true;
        } else if name == SLIDE_RELS {
            let xml = String::from_utf8(data).expect("rels xml");
            data = xml.replacen("</Relationships>", &format!("{RELS}</Relationships>"), 1).into_bytes();
            saw.1 = true;
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    assert!(saw.0 && saw.1, "blank deck has slide1 and its rels");
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).expect(name);
    let mut s = String::new();
    f.read_to_string(&mut s).expect("utf8");
    s
}

/// The `<Relationship …>` elements of a rels part.
fn rels_of(xml: &str) -> Vec<String> {
    xml.split("<Relationship ").skip(1).map(|r| r.split('>').next().unwrap_or("").to_string()).collect()
}

fn attr(el: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let start = el.find(&key)? + key.len();
    let end = el[start..].find('"')?;
    Some(el[start..start + end].to_string())
}

fn saved() -> Vec<u8> {
    let src = with_links(&blank_pptx());
    deckcraft_pptx::export(&deckcraft_pptx::import(&src).expect("import")).expect("export")
}

#[test]
fn a_fragment_hyperlink_keeps_its_target_and_stays_internal() {
    let out = saved();
    let rels = part(&out, SLIDE_RELS);
    let frag: Vec<_> = rels_of(&rels).into_iter().filter(|r| r.contains("/hyperlink\"") && r.contains("Target=\"#_ftn1\"")).collect();
    assert_eq!(frag.len(), 1, "the #_ftn1 hyperlink must be written back as written: {rels}");
    assert!(!frag[0].contains("TargetMode"), "a fragment link stays internal: {}", frag[0]);
    assert!(!rels.contains("Target=\"ppt/slides\""), "{rels}");
    let id = attr(&frag[0], "Id").expect("Id");
    let slide = part(&out, SLIDE);
    assert!(slide.contains(&format!("<a:hlinkClick r:id=\"{id}\"")), "the run keeps its link: {slide}");
}

#[test]
fn an_external_hyperlink_beside_it_is_unchanged() {
    let out = saved();
    let rels = part(&out, SLIDE_RELS);
    let web: Vec<_> = rels_of(&rels).into_iter().filter(|r| r.contains("/hyperlink\"") && r.contains("Target=\"https://example.com/\"")).collect();
    assert_eq!(web.len(), 1, "{rels}");
    assert!(web[0].contains("TargetMode=\"External\""), "{}", web[0]);
}
