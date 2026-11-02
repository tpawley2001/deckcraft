//! PowerPoint zoom objects ([MS-PPTX] slide zoom, `pslz`) survive open and save as zooms: the
//! `mc:AlternateContent` Choice with `pslz:sldZm` is written back, pointing at the target slide's
//! `p:sldId/@id`, with Return to Zoom and the transition duration kept, plus the linked-picture
//! Fallback that older readers use.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65,
    84, 120, 156, 99, 248, 207, 192, 0, 0, 3, 1, 1, 0, 201, 254, 146, 239, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    for _ in 0..2 {
        let slide = defaults::new_slide(&mut p, layout).expect("slide");
        p.slides.push(Arc::new(slide));
    }
    deckcraft_pptx::export(&p).expect("export")
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect(name).read_to_string(&mut s).expect("read");
    s
}

/// The `p:sldId/@id` values in presentation.xml, in slide order.
fn slide_ids(bytes: &[u8]) -> Vec<String> {
    let pres = part(bytes, "ppt/presentation.xml");
    pres.split("<p:sldId ")
        .skip(1)
        .map(|s| {
            let at = if s.starts_with("id=\"") { 0 } else { s.find(" id=\"").expect("id") + 1 } + 4;
            s[at..at + s[at..].find('"').unwrap()].to_string()
        })
        .collect()
}

fn zoom_xml(sld_id: &str, ret: &str, dur: &str) -> String {
    format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:pslz="http://schemas.microsoft.com/office/powerpoint/2016/slidezoom" Requires="pslz"><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="40" name="Slide Zoom 39"/><p:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="3048000" cy="1714500"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/powerpoint/2016/slidezoom"><pslz:sldZm><pslz:sldZmObj sldId="{sld_id}" cId="0"><pslz:zmPr id="{{8C2F6B4E-1D3A-4F5B-9E7C-2A6D8B0C4E1F}}" returnToParent="{ret}" transitionDur="{dur}"><p166:blipFill xmlns:p166="http://schemas.microsoft.com/office/powerpoint/2016/6/main"><a:blip r:embed="rIdZoomImg"/><a:stretch><a:fillRect/></a:stretch></p166:blipFill><p166:spPr xmlns:p166="http://schemas.microsoft.com/office/powerpoint/2016/6/main"><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="3048000" cy="1714500"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p166:spPr></pslz:zmPr></pslz:sldZmObj></pslz:sldZm></a:graphicData></a:graphic></p:graphicFrame></mc:Choice><mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="40" name="Slide Zoom 39"><a:hlinkClick r:id="rIdZoomSlide" action="ppaction://hlinksldjump"/></p:cNvPr><p:cNvPicPr><a:picLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdZoomImg"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="3048000" cy="1714500"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></mc:Fallback></mc:AlternateContent>"#
    )
}

/// The default two-slide deck with a PowerPoint slide zoom on slide 1 pointing at slide 2.
fn with_zoom(ret: &str, dur: &str) -> Vec<u8> {
    let base = deck();
    let target = slide_ids(&base)[1].clone();
    let mut zip = zip::ZipArchive::new(Cursor::new(&base[..])).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        let mut s = String::from_utf8_lossy(&d).into_owned();
        match name.as_str() {
            "ppt/slides/slide1.xml" => s = s.replacen("</p:spTree>", &format!("{}</p:spTree>", zoom_xml(&target, ret, dur)), 1),
            "ppt/slides/_rels/slide1.xml.rels" => {
                s = s.replacen(
                    "</Relationships>",
                    r#"<Relationship Id="rIdZoomSlide" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slide2.xml"/><Relationship Id="rIdZoomImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/zoomtest1.png"/></Relationships>"#,
                    1,
                )
            }
            "[Content_Types].xml" if !s.contains("Extension=\"png\"") => {
                s = s.replacen("<Default ", r#"<Default Extension="png" ContentType="image/png"/><Default "#, 1)
            }
            _ => {
                out.start_file(&name, opts).expect("start");
                out.write_all(&d).expect("write");
                continue;
            }
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(s.as_bytes()).expect("write");
    }
    out.start_file("ppt/media/zoomtest1.png", opts).expect("start");
    out.write_all(PNG).expect("png");
    out.finish().expect("finish").into_inner()
}

fn resave(bytes: &[u8]) -> Vec<u8> {
    let p = deckcraft_pptx::import(bytes).expect("import");
    deckcraft_pptx::export(&p).expect("export")
}

fn assert_native_zoom(saved: &[u8], ret: &str, dur: &str) {
    let target = slide_ids(saved)[1].clone();
    let xml = part(saved, "ppt/slides/slide1.xml");
    assert!(xml.contains("Requires=\"pslz\""), "slide zoom Choice missing:\n{xml}");
    assert!(xml.contains("http://schemas.microsoft.com/office/powerpoint/2016/slidezoom"), "slidezoom namespace missing");
    let obj = xml.find("sldZmObj ").expect("sldZmObj");
    let tag = &xml[obj..obj + xml[obj..].find('>').unwrap()];
    assert!(tag.contains(&format!("sldId=\"{target}\"")), "zoom must point at slide 2's sldId {target}: {tag}");
    let zm = xml.find("zmPr ").expect("zmPr");
    let tag = &xml[zm..zm + xml[zm..].find('>').unwrap()];
    if ret == "1" {
        assert!(tag.contains("returnToParent=\"1\""), "Return to Zoom lost: {tag}");
    } else {
        assert!(!tag.contains("returnToParent=\"1\""), "Return to Zoom invented: {tag}");
    }
    assert!(tag.contains(&format!("transitionDur=\"{dur}\"")), "transition duration lost: {tag}");
    let fb = xml.find("<mc:Fallback>").expect("Fallback picture for older readers");
    let fallback = &xml[fb..];
    assert!(fallback.contains("<p:pic>") || fallback.contains("<p:pic "), "Fallback must be a picture");
    assert!(fallback.contains("ppaction://hlinksldjump"), "Fallback must link to the slide");
    // Exactly one zoom: the fallback is not also written as a second, separate picture.
    assert_eq!(xml.matches("sldZmObj ").count(), 1, "one zoom object");
    assert_eq!(xml.matches("hlinksldjump").count(), 1, "one linked picture (the Fallback)");
}

#[test]
fn slide_zoom_with_return_survives_save() {
    let saved = resave(&with_zoom("1", "1500"));
    assert_native_zoom(&saved, "1", "1500");
    // And survives a second open and save unchanged.
    assert_native_zoom(&resave(&saved), "1", "1500");
}

#[test]
fn slide_zoom_without_return_survives_save() {
    let saved = resave(&with_zoom("0", "1000"));
    assert_native_zoom(&saved, "0", "1000");
}

#[test]
fn imported_zoom_keeps_return_to_zoom_in_the_model() {
    let p = deckcraft_pptx::import(&with_zoom("1", "1500")).expect("import");
    let shapes = &p.slides[0].shapes;
    let zoom = shapes.iter().find(|s| s.name == "Slide Zoom 39").expect("the zoom imports as one shape");
    let link = zoom.click.as_ref().expect("the zoom keeps its click link");
    assert_eq!(link.zoom_return, Some(p.slides[0].id), "Return to Zoom goes back to the zoom's slide");
    assert_eq!(shapes.iter().filter(|s| s.name == "Slide Zoom 39").count(), 1);
}

#[test]
fn zoom_to_a_deleted_slide_saves_as_a_plain_picture() {
    let mut p = deckcraft_pptx::import(&with_zoom("1", "1500")).expect("import");
    p.slides.truncate(1);
    let saved = deckcraft_pptx::export(&p).expect("export");
    let xml = part(&saved, "ppt/slides/slide1.xml");
    assert!(!xml.contains("sldZmObj"), "no zoom to a slide that is gone:\n{xml}");
    assert!(xml.contains("Slide Zoom 39"), "the picture itself stays");
}
