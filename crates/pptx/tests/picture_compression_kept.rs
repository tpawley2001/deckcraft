//! A picture's compression markers survive a save: `a:blip/@cstate` (ECMA-376 Part 1 §20.1.8.13,
//! ST_BlipCompression §20.1.10.12), the `a14:useLocalDpi` blip extension (MS-ODRAWXML) and
//! `p:blipFill/@dpi` (§20.1.8.14).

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

const IMG_PROPS_URI: &str = "{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}";
const LOCAL_DPI_URI: &str = "{28A0092B-C50C-407E-A947-70E740481C1C}";
const A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";

/// A picture with `fill_attrs` on `p:blipFill`, `blip_attrs` on `a:blip` and `exts` inside `a:blip/a:extLst`.
fn pic(fill_attrs: &str, blip_attrs: &str, exts: &str) -> String {
    let blip = if exts.is_empty() {
        format!(r#"<a:blip r:embed="rIdPng"{blip_attrs}/>"#)
    } else {
        format!(r#"<a:blip r:embed="rIdPng"{blip_attrs}><a:extLst>{exts}</a:extLst></a:blip>"#)
    };
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="40" name="Picture 40"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill{fill_attrs}>{blip}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    )
}

fn local_dpi(val: &str) -> String {
    format!(r#"<a:ext uri="{LOCAL_DPI_URI}"><a14:useLocalDpi xmlns:a14="{A14}" val="{val}"/></a:ext>"#)
}

fn img_props() -> String {
    format!(
        r#"<a:ext uri="{IMG_PROPS_URI}"><a14:imgProps xmlns:a14="{A14}"><a14:imgLayer r:embed="rIdWdp"><a14:imgEffect><a14:saturation sat="200000"/></a14:imgEffect></a14:imgLayer></a14:imgProps></a:ext>"#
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

/// The saved `p:blipFill` start tag of the first picture on slide 1.
fn saved_fill_tag(bytes: &[u8]) -> String {
    let xml = text(bytes, "ppt/slides/slide1.xml");
    let start = xml.find("<p:blipFill").expect("p:blipFill");
    let end = start + xml[start..].find('>').expect(">") + 1;
    xml[start..end].to_string()
}

fn round_trip(pic_xml: &str) -> Vec<u8> {
    let p = deckcraft_pptx::import(&deck_with(pic_xml)).expect("import");
    deckcraft_pptx::export(&p).expect("export")
}

fn assert_stable(out: &[u8]) {
    let again = deckcraft_pptx::export(&deckcraft_pptx::import(out).expect("reimport")).expect("re-export");
    assert_eq!(saved_blip(&again), saved_blip(out), "blip stable on a second round trip");
    assert_eq!(saved_fill_tag(&again), saved_fill_tag(out), "blipFill stable on a second round trip");
}

#[test]
fn blip_compression_state_is_kept() {
    for cstate in ["email", "screen", "print", "hqprint"] {
        let out = round_trip(&pic("", &format!(r#" cstate="{cstate}""#), ""));
        let blip = saved_blip(&out);
        assert!(blip.contains(&format!(r#"cstate="{cstate}""#)), "cstate={cstate} kept: {blip}");
        assert_stable(&out);
    }
}

#[test]
fn an_invalid_compression_state_is_not_written() {
    let out = round_trip(&pic("", r#" cstate="bogus""#, ""));
    let blip = saved_blip(&out);
    assert!(!blip.contains("cstate"), "only ST_BlipCompression values are written: {blip}");
}

#[test]
fn use_local_dpi_extension_is_kept() {
    for val in ["0", "1"] {
        let out = round_trip(&pic("", "", &local_dpi(val)));
        let blip = saved_blip(&out);
        assert!(blip.contains(LOCAL_DPI_URI), "useLocalDpi extension kept: {blip}");
        let tag = blip.split("<a14:useLocalDpi").nth(1).expect("a14:useLocalDpi element");
        let tag = &tag[..tag.find('>').expect(">")];
        let got = tag.split("val=\"").nth(1).expect("val").split('"').next().expect("val value");
        assert!(matches!((val, got), ("0", "0" | "false") | ("1", "1" | "true")), "val={val} kept, got {got}: {blip}");
        assert_eq!(blip.matches("<a:extLst").count(), 1, "one extLst: {blip}");
        assert_stable(&out);
    }
}

#[test]
fn use_local_dpi_and_image_layer_share_one_ext_list() {
    let out = round_trip(&pic("", r#" cstate="print""#, &format!("{}{}", img_props(), local_dpi("0"))));
    let blip = saved_blip(&out);
    assert!(blip.contains(r#"cstate="print""#), "{blip}");
    assert_eq!(blip.matches("<a:extLst").count(), 1, "one extLst: {blip}");
    let a = blip.find(IMG_PROPS_URI).unwrap_or_else(|| panic!("imgProps kept: {blip}"));
    let b = blip.find(LOCAL_DPI_URI).unwrap_or_else(|| panic!("useLocalDpi kept: {blip}"));
    assert!(a < b, "imgProps ext first, then useLocalDpi (PowerPoint's order): {blip}");
    assert!(blip.contains(r#"<a14:saturation sat="200000"/>"#), "{blip}");
    assert_stable(&out);
}

#[test]
fn blip_fill_dpi_is_kept() {
    for dpi in ["0", "96", "220"] {
        let out = round_trip(&pic(&format!(r#" dpi="{dpi}""#), "", ""));
        let tag = saved_fill_tag(&out);
        assert!(tag.contains(&format!(r#"dpi="{dpi}""#)), "dpi={dpi} kept: {tag}");
        assert_stable(&out);
    }
}

#[test]
fn a_plain_picture_gains_no_compression_markup() {
    let out = round_trip(&pic("", "", ""));
    let blip = saved_blip(&out);
    let tag = saved_fill_tag(&out);
    assert!(!blip.contains("cstate") && !blip.contains("useLocalDpi") && !blip.contains("extLst"), "{blip}");
    assert!(!tag.contains("dpi="), "{tag}");
}
