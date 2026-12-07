//! .ppt 3-D WordArt: the 3D Object properties ([MS-ODRAW] 0x0284/0x0285 extrusion depth, 0x0287
//! extrusion colour, 0x02BF ThreeDObjectBooleanProperties) on a WordArt shape (types 136..=175)
//! import onto the WordArt's text body (`TextBody.body.raw3d`), whatever the camera, because the
//! letters are what PowerPoint extrudes; the shape box itself (no fill, no line) carries no 3-D.
//! On WordArt a stored extrusion colour is used even with fc3DUseExtrusionColor clear: measured on
//! PowerPoint's PDF of a legacy deck, a WordArt with booleans 0x000F0009 and colour 0x00CC6600
//! (RGB 0066CC) draws blue sides.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const COMPLEX: u16 = 0x8000;
const GTEXT_UNICODE: u16 = 0x00C0;
const GTEXT_BOOLS: u16 = 0x00FF;
/// fUsefGtext | fGtext.
const HAS_GTEXT: u32 = (1 << 30) | (1 << 14);
const EXTRUDE_BACKWARD: u16 = 0x0285;
const EXTRUSION_COLOR: u16 = 0x0287;
const THREE_D_BOOLS: u16 = 0x02BF;
/// All four fUse bits; fc3D + fc3DLightFace; fc3DUseExtrusionColor clear (as stored by real decks).
const ON_NO_COLOR_FLAG: u32 = 0x000F_0009;
/// Plain Text WordArt.
const TEXT_PLAIN: u16 = 136;

/// One WordArt shape of `shape_type` saying "Ahoy" with the extra simple properties `extra`.
fn import(shape_type: u16, extra: &[(u16, u32)]) -> Presentation {
    let mut t = utf16("Ahoy");
    t.extend_from_slice(&[0, 0]);
    let mut entries: Vec<(u16, u32)> = vec![(GTEXT_UNICODE | COMPLEX, t.len() as u32), (GTEXT_BOOLS, HAS_GTEXT)];
    entries.extend_from_slice(extra);
    let mut b = vec![];
    for (id, op) in &entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(&t);
    let fopt = atom(rt::FOPT, entries.len() as u16, &b);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(shape_type, 2050, 0xA00), fopt, anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (text body raw3d, shape effects raw3d) of the imported WordArt.
fn three_d(extra: &[(u16, u32)]) -> (Option<String>, Option<String>) {
    let p = import(TEXT_PLAIN, extra);
    let s = &p.slides[0].shapes[0];
    let body = s.text.as_ref().expect("WordArt text is imported");
    assert_eq!(body.text(), "Ahoy");
    (body.body.raw3d.clone(), s.effects.as_ref().and_then(|e| e.raw3d.clone()))
}

#[test]
fn unturned_wordart_3d_goes_on_the_letters() {
    let (text, shape) = three_d(&[(EXTRUDE_BACKWARD, 228_600), (THREE_D_BOOLS, ON_NO_COLOR_FLAG)]);
    let text = text.expect("the oblique 3-D is on the text body");
    assert!(text.contains(r#"prst="legacyObliqueTopRight""#), "default skew angle 225 -> back face up-right: {text}");
    assert!(text.contains(r#"extrusionH="228600""#), "{text}");
    assert_eq!(shape, None, "the WordArt box carries no 3-D of its own");
}

#[test]
fn wordart_extrusion_colour_kept_without_its_flag() {
    // OfficeArtCOLORREF 0x00CC6600: red 0x00, green 0x66, blue 0xCC.
    let (text, _) = three_d(&[(EXTRUDE_BACKWARD, 228_600), (EXTRUSION_COLOR, 0x00CC_6600), (THREE_D_BOOLS, ON_NO_COLOR_FLAG)]);
    let text = text.expect("3-D on the text");
    assert!(text.contains("<a:extrusionClr>") && text.to_uppercase().contains("0066CC"), "{text}");
}

#[test]
fn wordart_without_stored_colour_has_no_extrusion_colour() {
    let (text, _) = three_d(&[(EXTRUDE_BACKWARD, 228_600), (THREE_D_BOOLS, ON_NO_COLOR_FLAG)]);
    assert!(!text.expect("3-D on the text").contains("extrusionClr"));
}

#[test]
fn wordart_without_3d_stays_flat() {
    let (text, shape) = three_d(&[(EXTRUDE_BACKWARD, 228_600), (EXTRUSION_COLOR, 0x00CC_6600), (THREE_D_BOOLS, 0x000F_0001)]);
    assert_eq!((text, shape), (None, None));
}

/// fUsefShadow + fShadow (ShadowBooleanProperties, 0x023F).
const SHADOW_ON: u32 = 0x0002_0002;
const SHADOW_BOOLS: u16 = 0x023F;

/// A WordArt's shadow falls from its letters, as PowerPoint draws it (measured on a legacy deck:
/// a shadowed "Water" WordArt shows a grey copy of the letters offset down and right), so it is
/// imported onto the runs (`RunProps::shadow`), not onto the unfilled, unlined box.
#[test]
fn wordart_shadow_goes_on_the_letters() {
    let p = import(TEXT_PLAIN, &[(SHADOW_BOOLS, SHADOW_ON)]);
    let s = &p.slides[0].shapes[0];
    assert!(s.effects.as_ref().and_then(|e| e.outer_shadow.as_ref()).is_none(), "the box casts no shadow of its own");
    let body = s.text.as_ref().expect("WordArt text is imported");
    let runs: Vec<_> = body.paragraphs.iter().flat_map(|p| p.runs.iter()).collect();
    assert!(!runs.is_empty());
    for r in runs {
        let sh = r.props.shadow.as_ref().expect("every run carries the WordArt's shadow");
        // Default offsets 25400 EMU (2 pt) right and down.
        assert!((sh.dist - 2.0 * 2f64.sqrt()).abs() < 0.01, "dist {}", sh.dist);
        assert!((sh.dir - 45.0).abs() < 0.5, "dir {}", sh.dir);
    }
}
