//! Empty and unresolved picture references retain formatting without fabricated images.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, ShapeKind, defaults};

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
        if name == "ppt/slides/_rels/slide1.xml.rels" {
            let xml = String::from_utf8(data).expect("rels UTF-8");
            data = xml.replace("</Relationships>", r#"<Relationship Id="rIdMissingPart" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/absent.png"/></Relationships>"#).into_bytes();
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

#[test]
fn unresolved_images_keep_picture_formatting_and_write_no_image_relationship() {
    for blip in [
        "<p:blipFill/>",
        r#"<p:blipFill><a:blip r:embed="rIdAbsent"/></p:blipFill>"#,
        r#"<p:blipFill><a:blip r:embed="rIdMissingPart"/></p:blipFill>"#,
    ] {
        let pic = PIC.replace("<p:blipFill/>", blip);
        let bytes = patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{pic}</p:spTree>"), 1));
        let p = deckcraft_pptx::import(&bytes).expect("import");
        let sh = p.slides[0].shapes.iter().find(|s| s.name == "Shape 662").expect("picture");
        let ShapeKind::Picture { fill } = &sh.kind else { panic!("expected a picture") };
        assert!(p.media(fill.media).is_none());
        assert_eq!(sh.fill, Some(deckcraft_model::Fill::solid(deckcraft_model::ColorRef::rgb(deckcraft_model::Rgba::rgb(255, 255, 255)))));
        assert!(matches!(&sh.line, Some(line) if matches!(line.fill, Some(deckcraft_model::Fill::None))));
        let out = deckcraft_pptx::export(&p).expect("export");
        let xml = slide_xml(&out);
        let pic_xml = xml.split("<p:pic>").nth(1).expect("p:pic").split("</p:pic>").next().expect("picture XML");
        assert!(pic_xml.contains("<p:blipFill/>"), "{pic_xml}");
        assert!(!pic_xml.contains("r:embed") && !pic_xml.contains("<a:blip"), "{pic_xml}");
        let mut zip = zip::ZipArchive::new(Cursor::new(&out)).expect("zip");
        if let Ok(mut rels) = zip.by_name("ppt/slides/_rels/slide1.xml.rels") {
            let mut xml = String::new();
            rels.read_to_string(&mut xml).expect("rels");
            assert!(!xml.contains("/image"), "{xml}");
        }
        let again = deckcraft_pptx::import(&out).expect("reimport");
        let reopened = again.slides[0].shapes.iter().find(|s| s.name == sh.name).expect("reopened picture");
        assert_eq!(reopened.kind, sh.kind);
        assert_eq!(reopened.xfrm, sh.xfrm);
        assert_eq!(reopened.geom, sh.geom);
        assert_eq!(reopened.fill, sh.fill);
        assert_eq!(reopened.line, sh.line);
    }
}
