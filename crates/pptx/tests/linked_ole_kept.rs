//! A linked OLE object (`p:oleObj` with `p:link`, external oleObject relationship) is written back
//! as a linked object, not flattened into its preview picture.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const OLE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";
const IMG_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const TARGET: &str = "file:///C:\\Reports\\Q3.xlsx";

fn frame() -> String {
    let ole = |pic: &str| {
        format!(
            r#"<p:oleObj name="Worksheet" r:id="rIdLink" imgW="12001554" imgH="7711450" progId="Excel.Sheet.12"><p:link updateAutomatic="1"/>{pic}</p:oleObj>"#
        )
    };
    let pic = r#"<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdPrev"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="1262063" y="1049338"/><a:ext cx="4000000" cy="2000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="90" name="Object 3"/><p:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="1262063" y="1049338"/><a:ext cx="4000000" cy="2000000"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole"><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent></a:graphicData></a:graphic></p:graphicFrame>"#,
        ole(""),
        ole(pic)
    )
}

/// A 1×1 PNG for the preview.
fn png() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 30, 30, 255])).write_to(&mut out, image::ImageFormat::Png).expect("png");
    out.into_inner()
}

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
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

fn with_linked_object() -> Vec<u8> {
    let mut list = entries(&deck());
    let rels_name = "ppt/slides/_rels/slide1.xml.rels".to_string();
    let rels = format!(
        r#"<Relationship Id="rIdLink" Type="{OLE_REL}" Target="{}" TargetMode="External"/><Relationship Id="rIdPrev" Type="{IMG_REL}" Target="../media/olepreview1.png"/></Relationships>"#,
        TARGET.replace('\\', "\\")
    );
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            *d = String::from_utf8(d.clone()).unwrap().replacen("</p:spTree>", &format!("{}</p:spTree>", frame()), 1).into_bytes();
        } else if *n == rels_name {
            *d = String::from_utf8(d.clone()).unwrap().replacen("</Relationships>", &rels, 1).into_bytes();
        } else if n == "[Content_Types].xml" {
            let s = String::from_utf8(d.clone()).unwrap();
            if !s.contains("Extension=\"png\"") {
                *d = s.replacen("<Default ", r#"<Default Extension="png" ContentType="image/png"/><Default "#, 1).into_bytes();
            }
        }
    }
    list.push(("ppt/media/olepreview1.png".into(), png()));
    pack(&list)
}

fn text(bytes: &[u8], name: &str) -> String {
    entries(bytes).into_iter().find(|(n, _)| n == name).map(|(_, d)| String::from_utf8_lossy(&d).into_owned()).expect(name)
}

#[test]
fn linked_object_survives_two_saves() {
    let p = deckcraft_pptx::import(&with_linked_object()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    let xml = text(&out, "ppt/slides/slide1.xml");
    assert!(xml.contains("<p:graphicFrame") && xml.contains("<p:oleObj") && xml.contains("<p:link"), "{xml}");
    let rels = text(&out, "ppt/slides/_rels/slide1.xml.rels");
    let rel = rels.split("<Relationship ").find(|r| r.contains(OLE_REL)).expect("oleObject relationship");
    assert!(rel.contains(&format!("Target=\"{TARGET}\"")) && rel.contains("TargetMode=\"External\""), "{rel}");
}
