//! Legacy OLE objects whose VML preview shape carries the object's spid in `o:spid` (its `id` is a
//! name), as PowerPoint 2007 writes for objects in content placeholders.

use std::io::{Cursor, Read, Write};

use deckcraft_model::ShapeKind;
use deckcraft_model::defaults;

fn frame(id: u32, name: &str, spid: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><p:oleObj spid="{spid}" name="Document" r:id="rIdOle" progId="Word.Document.8"><p:embed/></p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"#
    )
}

const VML: &str = r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shape id="Content_x0020_3" o:spid="_x0000_s2050"><v:imagedata o:relid="rIdA" o:title=""/></v:shape><v:shape id="_x0000_s2051"><v:imagedata o:relid="rIdB" o:title=""/></v:shape><v:shape id="_x0000_s2052"><v:imagedata o:relid="rIdC" o:title=""/></v:shape><v:shape id="x" o:spid="_x0000_s2052"><v:imagedata o:relid="rIdD" o:title=""/></v:shape></xml>"#;

const VML_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdA" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/preview.png"/><Relationship Id="rIdB" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/other.png"/><Relationship Id="rIdC" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/decoy.png"/><Relationship Id="rIdD" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/real.png"/></Relationships>"#;

const SLIDE_RELS: &str = r#"<Relationship Id="rIdVml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing" Target="../drawings/vmlDrawing1.vml"/><Relationship Id="rIdOle" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="../embeddings/oleObject1.bin"/>"#;

fn png(v: u8) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(3, 2, image::Rgb([v, v, v])))
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("png");
    out.into_inner()
}

/// A new deck whose first slide holds three legacy OLE frames and the VML drawing they look up.
fn deck() -> Vec<u8> {
    let frames = [frame(90, "Obj A", "_x0000_s2050"), frame(91, "Obj B", "_x0000_s2051"), frame(92, "Obj C", "_x0000_s2052")].concat();
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        let name = f.name().to_string();
        if name == "ppt/slides/slide1.xml" {
            let s = String::from_utf8(d).expect("utf8");
            let at = s.rfind("</p:spTree>").expect("spTree");
            d = format!("{}{frames}{}", &s[..at], &s[at..]).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            let s = String::from_utf8(d).expect("utf8");
            d = s.replace("</Relationships>", &format!("{SLIDE_RELS}</Relationships>")).into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    for (name, data) in [
        ("ppt/drawings/vmlDrawing1.vml", VML.as_bytes().to_vec()),
        ("ppt/drawings/_rels/vmlDrawing1.vml.rels", VML_RELS.as_bytes().to_vec()),
        ("ppt/embeddings/oleObject1.bin", b"not really an OLE file".to_vec()),
        ("ppt/media/preview.png", png(200)),
        ("ppt/media/other.png", png(10)),
        ("ppt/media/decoy.png", png(60)),
        ("ppt/media/real.png", png(120)),
    ] {
        out.start_file(name, o).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn preview_name(p: &deckcraft_model::Presentation, shape: &str) -> Option<String> {
    let s = p.slides[0].shapes.iter().find(|s| s.name == shape).expect("frame");
    let ShapeKind::Opaque { preview, .. } = &s.kind else { panic!("{:?}", s.kind) };
    preview.and_then(|m| p.media.iter().find(|x| x.id == m)).map(|m| m.name.clone())
}

#[test]
fn the_preview_is_found_by_o_spid() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    assert_eq!(preview_name(&p, "Obj A").as_deref(), Some("preview.png"));
}

#[test]
fn a_shape_with_only_an_id_still_matches() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    assert_eq!(preview_name(&p, "Obj B").as_deref(), Some("other.png"));
}

#[test]
fn an_o_spid_match_wins_over_an_earlier_id_match() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    assert_eq!(preview_name(&p, "Obj C").as_deref(), Some("real.png"));
}

#[test]
fn the_saved_object_carries_its_real_preview_not_the_placeholder() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(out)).expect("zip");
    let read = |z: &mut zip::ZipArchive<Cursor<Vec<u8>>>, n: &str| {
        let mut d = vec![];
        z.by_name(n).unwrap_or_else(|_| panic!("{n}")).read_to_end(&mut d).expect("read");
        d
    };
    let slide = String::from_utf8(read(&mut z, "ppt/slides/slide1.xml")).expect("utf8");
    let rels = String::from_utf8(read(&mut z, "ppt/slides/_rels/slide1.xml.rels")).expect("utf8");
    // The first object: its p:oleObj, then the blip inside its p:pic.
    let at = slide.find("name=\"Obj A\"").expect("Obj A written");
    let ole = &slide[at..];
    let ole = &ole[..ole.find("</p:oleObj>").expect("oleObj end")];
    let rid = ole.split("r:embed=\"").nth(1).and_then(|s| s.split('"').next()).expect("p:pic blip in the oleObj");
    let rel = rels.split("<Relationship ").find(|r| r.contains(&format!("Id=\"{rid}\""))).expect("blip relationship");
    let target = rel.split("Target=\"").nth(1).and_then(|s| s.split('"').next()).expect("target");
    let part = format!("ppt/{}", target.trim_start_matches("../"));
    assert_eq!(read(&mut z, &part), png(200), "{part} should hold the VML preview's bytes");
}
