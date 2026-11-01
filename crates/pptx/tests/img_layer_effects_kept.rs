//! A picture's `a14:imgLayer` (MS-ODRAWXML imgProps) keeps every `a14:imgEffect` and the original
//! image it points at through a save, not only artistic effects.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

/// A 1x1 opaque white PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xFF, 0xFF, 0x3F,
    0x00, 0x05, 0xFE, 0x02, 0xFE, 0xDC, 0xCC, 0x59, 0xE7, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Stand-in bytes for the HD Photo original (never decoded).
const WDP: &[u8] = b"II\xbc\x01original-hd-photo-bytes";

const EXT_URI: &str = "{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}";

fn pic(effects: &str, layer_rel: &str) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="40" name="Picture 40"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdPng"><a:extLst><a:ext uri="{EXT_URI}"><a14:imgProps xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><a14:imgLayer r:embed="{layer_rel}">{effects}</a14:imgLayer></a14:imgProps></a:ext></a:extLst></a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
}

fn blank_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// The blank deck with `pic_xml` on slide 1, its PNG at `rIdPng` and the original at `rIdWdp`.
fn deck_with(pic_xml: &str) -> Vec<u8> {
    let bytes = blank_deck();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut has_rels = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        let text = || String::from_utf8(data.clone()).expect("utf8");
        if name == "ppt/slides/slide1.xml" {
            data = text().replacen("</p:spTree>", &format!("{pic_xml}</p:spTree>"), 1).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            has_rels = true;
            data = text().replace("</Relationships>", &format!("{}</Relationships>", rels())).into_bytes();
        } else if name == "[Content_Types].xml" {
            let mut x = text();
            for (ext, ct) in [("png", "image/png"), ("wdp", "image/vnd.ms-photo")] {
                if !x.contains(&format!("Extension=\"{ext}\"")) {
                    x = x.replacen("<Default ", &format!(r#"<Default Extension="{ext}" ContentType="{ct}"/><Default "#), 1);
                }
            }
            data = x.into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    if !has_rels {
        out.start_file("ppt/slides/_rels/slide1.xml.rels", opts).expect("start");
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#,
            rels()
        );
        out.write_all(xml.as_bytes()).expect("write");
    }
    out.start_file("ppt/media/image90.png", opts).expect("start");
    out.write_all(PNG).expect("png");
    out.start_file("ppt/media/hdphoto1.wdp", opts).expect("start");
    out.write_all(WDP).expect("wdp");
    out.finish().expect("finish").into_inner()
}

fn rels() -> &'static str {
    concat!(
        r#"<Relationship Id="rIdPng" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image90.png"/>"#,
        r#"<Relationship Id="rIdWdp" Type="http://schemas.microsoft.com/office/2007/relationships/hdphoto" Target="../media/hdphoto1.wdp"/>"#,
    )
}

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).ok()?;
    let mut v = vec![];
    f.read_to_end(&mut v).expect("read");
    Some(v)
}

fn text(bytes: &[u8], name: &str) -> String {
    String::from_utf8(part(bytes, name).unwrap_or_else(|| panic!("{name} missing"))).expect("utf8")
}

/// The saved `a:blip` element of the first picture on slide 1.
fn saved_blip(bytes: &[u8]) -> String {
    let xml = text(bytes, "ppt/slides/slide1.xml");
    let start = xml.find("<a:blip ").expect("a:blip");
    let head = &xml[start..];
    let end = if head[..head.find('>').expect(">")].ends_with('/') {
        start + head.find("/>").expect("/>") + 2
    } else {
        start + head.find("</a:blip>").expect("</a:blip>") + "</a:blip>".len()
    };
    xml[start..end].to_string()
}

/// The part (zip name) a slide-1 relationship id points at.
fn rel_target(bytes: &[u8], id: &str) -> String {
    let rels = text(bytes, "ppt/slides/_rels/slide1.xml.rels");
    let at = rels.find(&format!("Id=\"{id}\"")).unwrap_or_else(|| panic!("{id} not in {rels}"));
    let rel = &rels[rels[..at].rfind('<').expect("<")..];
    let rel = &rel[..rel.find("/>").expect("/>")];
    let t = rel.split("Target=\"").nth(1).expect("Target").split('"').next().expect("target");
    format!("ppt/{}", t.trim_start_matches("../"))
}

fn round_trip(effects: &str) -> Vec<u8> {
    let p = deckcraft_pptx::import(&deck_with(&pic(effects, "rIdWdp"))).expect("import");
    deckcraft_pptx::export(&p).expect("export")
}

#[test]
fn image_layer_effects_and_their_original_survive_a_save() {
    let cases: [(&str, &[&str]); 4] = [
        // Fails before this change too: the HD Photo (.wdp) original PowerPoint writes is not kept.
        (r#"<a14:imgEffect><a14:artisticBlur/></a14:imgEffect>"#, &[r#"<a14:artisticBlur/>"#]),
        (r#"<a14:imgEffect><a14:saturation sat="200000"/></a14:imgEffect>"#, &[r#"<a14:saturation sat="200000"/>"#]),
        (r#"<a14:imgEffect><a14:colorTemperature colorTemp="11500"/></a14:imgEffect>"#, &[r#"<a14:colorTemperature colorTemp="11500"/>"#]),
        (
            r#"<a14:imgEffect><a14:brightnessContrast bright="20000" contrast="-20000"/></a14:imgEffect><a14:imgEffect><a14:sharpenSoften amount="25000"/></a14:imgEffect>"#,
            &[r#"<a14:brightnessContrast bright="20000" contrast="-20000"/>"#, r#"<a14:sharpenSoften amount="25000"/>"#],
        ),
    ];
    for (effects, want) in cases {
        let out = round_trip(effects);
        let blip = saved_blip(&out);
        assert!(blip.contains(EXT_URI), "imgProps extension kept: {blip}");
        let mut at = 0;
        for w in want {
            let i = blip[at..].find(w).unwrap_or_else(|| panic!("{w} (in order) not in {blip}"));
            at += i + w.len();
        }
        let layer_rel = blip.split("a14:imgLayer r:embed=\"").nth(1).expect("imgLayer r:embed").split('"').next().expect("rel id").to_string();
        assert_eq!(part(&out, &rel_target(&out, &layer_rel)).as_deref(), Some(WDP), "the layer's original image is kept byte for byte");
        // A second save writes the same blip.
        let again = deckcraft_pptx::export(&deckcraft_pptx::import(&out).expect("reimport")).expect("re-export");
        assert_eq!(saved_blip(&again), blip, "stable on a second round trip");
    }
}

#[test]
fn an_image_layer_with_a_missing_original_is_dropped() {
    let p = deckcraft_pptx::import(&deck_with(&pic(r#"<a14:imgEffect><a14:saturation sat="0"/></a14:imgEffect>"#, "rIdAbsent"))).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let blip = saved_blip(&out);
    assert!(!blip.contains("imgLayer"), "no layer without its original: {blip}");
}
