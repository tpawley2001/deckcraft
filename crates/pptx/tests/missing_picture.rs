//! A `p:pic` whose `p:blipFill` carries no image stays a picture through import and save
//! (PowerPoint keeps it and draws a hairline frame; see the render test for the frame).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Presentation, ShapeKind, defaults};

const PIC: &str = r#"<p:pic><p:nvPicPr><p:cNvPr id="662" name="Shape 662"/><p:cNvPicPr preferRelativeResize="0"/><p:nvPr/></p:nvPicPr><p:blipFill/><p:spPr><a:xfrm><a:off x="4193219" y="2356454"/><a:ext cx="3890466" cy="2371189"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:pic>"#;

fn blank_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// Rewrite `ppt/slides/slide1.xml` through `f`.
fn patch_slide(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            data = f(&String::from_utf8(data).expect("utf8")).into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide1").read_to_string(&mut s).expect("read");
    s
}

fn deck_with_missing_picture() -> Presentation {
    let bytes = patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{PIC}</p:spTree>"), 1));
    deckcraft_pptx::import(&bytes).expect("import")
}

#[test]
fn picture_without_image_is_still_a_picture() {
    let p = deck_with_missing_picture();
    let sh = p.slides[0].shapes.iter().find(|s| s.name == "Shape 662").expect("the picture is kept");
    assert!(matches!(sh.kind, ShapeKind::Picture { .. }), "kind is {}", sh.kind_name());
    let x = sh.xfrm.expect("xfrm");
    // 4193219 EMU = 330.17 pt; 3890466 EMU = 306.34 pt (12700 EMU per point).
    assert!((x.x - 330.17).abs() < 0.05 && (x.w - 306.34).abs() < 0.05, "{x:?}");
}

#[test]
fn picture_without_image_saves_back_as_p_pic() {
    let p = deck_with_missing_picture();
    let out = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&out);
    assert!(xml.contains("<p:pic>") && xml.contains("name=\"Shape 662\""), "{xml}");
    let again = deckcraft_pptx::import(&out).expect("reimport");
    assert!(again.slides[0].shapes.iter().any(|s| s.name == "Shape 662" && matches!(s.kind, ShapeKind::Picture { .. })));
}
