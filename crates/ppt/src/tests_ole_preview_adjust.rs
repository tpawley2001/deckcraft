//! An embedded object's preview keeps the shape's picture colour settings ([MS-ODRAW] 2.3.23:
//! pictureTransparent 0x0107, pictureBrightness 0x0109, blipBooleanProperties 0x013F) as the
//! `a:blip` effects of the frame's `p:pic/p:blipFill` (ECMA-376 Part 1 §20.1.8.16 clrChange,
//! §20.1.8.33 grayscl, §20.1.8.11 biLevel, §20.1.8.40 lum), as PowerPoint draws it: an "Image"
//! object keyed on white shows the slide through its white parts.

use deckcraft_model::Rgba;

use super::*;

const PICTURE_TRANSPARENT: u16 = 0x0107;
const PICTURE_BRIGHTNESS: u16 = 0x0109;
const BLIP_BOOLS: u16 = 0x013F;
/// fUsefPictureGray | fPictureGray.
const GRAY: u32 = (1 << 18) | (1 << 2);
/// fUsefPictureBiLevel | fPictureBiLevel.
const BILEVEL: u32 = (1 << 17) | (1 << 1);

/// A picture frame showing blip 1 with extra properties `props`, referring to the embedded object
/// when `obj` is set.
fn shape(props: &[(u16, u32)], obj: bool) -> Vec<u8> {
    let mut opt = vec![(prop::PIB, 1)];
    opt.extend_from_slice(props);
    let mut kids = vec![super::super::fsp(75, 2049, 0xA00 | 0x10), super::super::fopt(&opt), super::super::anchor(800, 1600, 2400, 2400)];
    if obj {
        kids.push(container(rt::CLIENT_DATA, 0, &[atom(0x0BC1, 0, &OBJ_ID.to_le_bytes())]));
    }
    container(rt::SP_CONTAINER, 0, &kids)
}

fn deck(props: &[(u16, u32)], obj: bool) -> Presentation {
    import(&[ex_obj_list(0, 1, STG_ID)], &[shape(props, obj)], Some(stg(&storage(), true)))
}

/// The `a:blip` element of the frame's picture, start tag to end (or the self-closing tag).
fn blip(props: &[(u16, u32)]) -> String {
    let xml = object(&deck(props, true)).xml;
    let at = xml.find("<a:blip ").unwrap_or_else(|| panic!("no a:blip in {xml}"));
    let rest = &xml[at..];
    let open_end = rest.find('>').unwrap();
    let end = if rest[..open_end].ends_with('/') { open_end + 1 } else { rest.find("</a:blip>").unwrap() + "</a:blip>".len() };
    rest[..end].to_string()
}

#[test]
fn an_object_without_colour_settings_writes_a_bare_blip() {
    let b = blip(&[]);
    assert!(b.ends_with("/>"), "{b}");
    assert_eq!(b.matches('<').count(), 1, "{b}");
}

#[test]
fn the_transparent_colour_is_a_colour_change_to_none() {
    let b = blip(&[(PICTURE_TRANSPARENT, 0x00FE_FEFE)]);
    assert!(
        b.contains(
            "<a:clrChange><a:clrFrom><a:srgbClr val=\"FEFEFE\"/></a:clrFrom><a:clrTo><a:srgbClr val=\"FEFEFE\"><a:alpha val=\"0\"/></a:srgbClr></a:clrTo></a:clrChange>"
        ),
        "{b}"
    );
}

#[test]
fn the_transparent_colour_keeps_its_channel_order() {
    // OfficeArtCOLORREF 0x000000FF: red 0xFF, green 0, blue 0.
    let b = blip(&[(PICTURE_TRANSPARENT, 0x0000_00FF)]);
    assert!(b.contains("<a:clrFrom><a:srgbClr val=\"FF0000\"/>"), "{b}");
}

#[test]
fn a_grayscale_object_preview() {
    let b = blip(&[(BLIP_BOOLS, GRAY)]);
    assert!(b.contains("<a:grayscl/>"), "{b}");
    assert!(!b.contains("biLevel"), "{b}");
}

#[test]
fn a_black_and_white_object_preview() {
    let b = blip(&[(BLIP_BOOLS, BILEVEL)]);
    assert!(b.contains("<a:biLevel thresh=\"50000\"/>"), "{b}");
}

#[test]
fn a_brightened_object_preview() {
    let b = blip(&[(PICTURE_BRIGHTNESS, 16384)]);
    assert!(b.contains("<a:lum bright=\"50000\""), "{b}");
}

#[test]
fn crop_and_transparent_colour_together() {
    let xml = object(&deck(&[(prop::CROP_LEFT, 0x8000), (PICTURE_TRANSPARENT, 0x00FE_FEFE)], true)).xml;
    assert!(xml.contains("<a:srcRect l=\"50000\"/>"), "{xml}");
    assert!(xml.contains("<a:clrFrom><a:srgbClr val=\"FEFEFE\"/>"), "{xml}");
    // The blip's effects come before the crop, as ECMA-376 orders a blipFill's children.
    assert!(xml.find("</a:blip>").unwrap() < xml.find("<a:srcRect").unwrap(), "{xml}");
}

/// Guard: the same shape without an object reference stays a picture with its transparent colour.
#[test]
fn a_plain_picture_keeps_its_transparent_colour() {
    let p = deck(&[(PICTURE_TRANSPARENT, 0x00FE_FEFE)], false);
    let ShapeKind::Picture { fill } = &p.slides[0].shapes[0].kind else { panic!("expected a picture") };
    assert_eq!(fill.adjust.clear_color, Some(Rgba::rgb(0xFE, 0xFE, 0xFE)));
}
