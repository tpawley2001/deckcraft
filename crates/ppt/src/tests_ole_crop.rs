//! An embedded object's preview keeps the shape's picture crop ([MS-ODRAW] 2.3.23: cropFromTop
//! 0x0100, cropFromBottom 0x0101, cropFromLeft 0x0102, cropFromRight 0x0103, signed 16.16
//! fractions) as `a:srcRect` in the frame's `p:pic/p:blipFill` (ECMA-376 Part 1 §20.1.8.55, in
//! 1/1000 percent), as PowerPoint draws it: Word tables saved as objects carry large crops.

use super::*;

/// `ole_shape` with extra shape properties `props` beside the picture index.
fn cropped_shape(spid: u32, props: &[(u16, u32)]) -> Vec<u8> {
    let mut opt = vec![(prop::PIB, 1)];
    opt.extend_from_slice(props);
    let kids = vec![
        super::super::fsp(75, spid, 0xA00 | 0x10),
        super::super::fopt(&opt),
        super::super::anchor(800, 1600, 2400, 2400),
        container(rt::CLIENT_DATA, 0, &[atom(0x0BC1, 0, &OBJ_ID.to_le_bytes())]),
    ];
    container(rt::SP_CONTAINER, 0, &kids)
}

fn frame_xml(props: &[(u16, u32)]) -> String {
    let p = import(&[ex_obj_list(0, 1, STG_ID)], &[cropped_shape(2049, props)], Some(stg(&storage(), true)));
    object(&p).xml
}

/// The `a:blipFill` element of the frame's picture.
fn blip_fill(xml: &str) -> &str {
    let at = xml.find("<p:blipFill").expect("p:blipFill");
    let end = xml[at..].find("</p:blipFill>").expect("</p:blipFill>") + at;
    &xml[at..end]
}

/// Right 0x5000 (0.3125) and bottom 0x8000 (0.5): `a:srcRect r="31250" b="50000"`, after the blip
/// and before the stretch, no left/top.
#[test]
fn an_object_keeps_its_preview_crop() {
    let xml = frame_xml(&[(prop::CROP_RIGHT, 0x5000), (prop::CROP_BOTTOM, 0x8000)]);
    let bf = blip_fill(&xml);
    let src = &bf[bf.find("<a:srcRect").unwrap_or_else(|| panic!("no a:srcRect in {bf}"))..];
    let src = &src[..src.find('>').unwrap()];
    assert_eq!(attr(src, "r"), Some("31250"), "{src}");
    assert_eq!(attr(src, "b"), Some("50000"), "{src}");
    assert_eq!(attr(src, "l"), None, "{src}");
    assert_eq!(attr(src, "t"), None, "{src}");
    let (blip, rect, stretch) = (bf.find("<a:blip ").unwrap(), bf.find("<a:srcRect").unwrap(), bf.find("<a:stretch").unwrap());
    assert!(blip < rect && rect < stretch, "{bf}");
}

/// A negative crop (padding) stays negative: top -0.25 -> `t="-25000"`.
#[test]
fn a_negative_crop_is_kept() {
    let xml = frame_xml(&[(prop::CROP_TOP, 0xFFFF_C000)]);
    let bf = blip_fill(&xml);
    let src = &bf[bf.find("<a:srcRect").unwrap_or_else(|| panic!("no a:srcRect in {bf}"))..];
    let src = &src[..src.find('>').unwrap()];
    assert_eq!(attr(src, "t"), Some("-25000"), "{src}");
}

/// Guard: no crop properties, no `a:srcRect` (the frame XML is as before).
#[test]
fn an_uncropped_object_writes_no_src_rect() {
    let xml = frame_xml(&[]);
    assert!(!blip_fill(&xml).contains("srcRect"), "{xml}");
}
