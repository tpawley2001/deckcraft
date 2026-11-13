//! Picture and texture fills of .ppt backgrounds and shapes:
//! * `fRecolorFillAsPicture` (Fill Style Boolean Properties 0x01BF bit 6, use bit 22, [MS-ODRAW] 2.3.7) with
//!   `pictureRecolor` (0x011A, [MS-ODRAW] 2.3.23). Measured from PowerPoint's PDF export of real decks: every
//!   pixel becomes `c + (255 - c) * L` (L = Rec.709 luma / 255), i.e. a duotone from the recolour colour to
//!   white. Real files keep the flag in the TERTIARY FOPT while the primary FOPT has its own 0x01BF word.
//! * `fillBlip` (0x0186) values with a non-zero high word: PowerPoint uses the low 16 bits as the index.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{Fill, PictureFill};
use deckcraft_model::{Background, Presentation};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const PICTURE_RECOLOR: u16 = 0x011A;
/// fUsefRecolorFillAsPicture | fRecolorFillAsPicture.
const RECOLOR: u32 = (1 << 22) | (1 << 6);
/// fUsefFilled | fFilled (+ fUsefHitTestFill | fHitTestFill as real decks store it).
const FILLED: u32 = 0x0012_0012;
/// Scheme colour 0 (the background colour).
const SCHEME_BG: u32 = 0x0800_0000;

fn tertiary(entries: &[(u16, u32)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    atom(rt::TERTIARY_FOPT, u16::try_from(entries.len()).unwrap(), &b)
}

/// One slide with its own background (picture fill, blip 1) and one shape; `bg_ter` / `shape_ter` are the
/// tertiary FOPT entries (none when empty). A sibling solid shape filled with scheme colour 0 gives the
/// colour the scheme reference resolves to.
fn import(bg_primary: &[(u16, u32)], bg_ter: &[(u16, u32)], shape_primary: &[(u16, u32)], shape_ter: &[(u16, u32)]) -> Presentation {
    let with_ter = |p: &[(u16, u32)], t: &[(u16, u32)]| {
        let mut v = vec![fopt(p)];
        if !t.is_empty() {
            v.push(tertiary(t));
        }
        v
    };
    let mut bg = vec![fsp(1, 1025, 0x400 | 0x800)];
    bg.extend(with_ter(bg_primary, bg_ter));
    let bg = container(rt::SP_CONTAINER, 0, &bg);
    let mut sh = vec![fsp(1, 2050, 0xA00)];
    sh.extend(with_ter(shape_primary, shape_ter));
    sh.push(anchor(800, 800, 4000, 2400));
    let shape = container(rt::SP_CONTAINER, 0, &sh);
    let probe = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 2051, 0xA00), fopt(&[(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_COLOR, SCHEME_BG)]), anchor(100, 100, 200, 200)],
    );
    // Slide flags 0x3: own background (no fMasterBackground).
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x3), drawing(Some(bg), &[shape, probe])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn hex(p: &Presentation, c: &deckcraft_model::ColorRef) -> String {
    let scheme = p.masters[0].scheme();
    let c = c.resolve(&scheme, None);
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn bg_picture(p: &Presentation) -> PictureFill {
    match &p.slides[0].background {
        Some(Background::Fill { fill: Fill::Picture(pf), .. }) => pf.clone(),
        other => panic!("slide background is not a picture: {other:?}"),
    }
}

fn shape_fill(p: &Presentation) -> Fill {
    p.slides[0].shapes.first().and_then(|s| s.fill.clone()).expect("shape fill")
}

/// The probe shape's resolved scheme-colour-0 fill.
fn scheme_bg_hex(p: &Presentation) -> String {
    let s = p.slides[0].shapes.last().expect("probe");
    let Some(Fill::Solid { color: c }) = &s.fill else { panic!("probe not solid: {:?}", s.fill) };
    hex(p, c)
}

fn duotone_hex(p: &Presentation, pf: &PictureFill) -> Option<(String, String)> {
    pf.adjust.duotone.as_ref().map(|(d, l)| (hex(p, d), hex(p, l)))
}

const BG_PICTURE: [(u16, u32); 3] = [(prop::FILL_TYPE, 3), (prop::FILL_BLIP, 1), (prop::FILL_BOOLS, FILLED)];

#[test]
fn background_recolour_in_tertiary_table_becomes_duotone_to_white() {
    let p = import(&BG_PICTURE, &[(prop::FILL_BOOLS, RECOLOR), (PICTURE_RECOLOR, SCHEME_BG)], &[(prop::FILL_BOOLS, FILLED)], &[]);
    let pf = bg_picture(&p);
    let want = scheme_bg_hex(&p);
    assert_eq!(duotone_hex(&p, &pf), Some((want, "ffffff".to_string())));
}

#[test]
fn background_recolour_with_rgb_colour() {
    // OfficeArtCOLORREF bytes [r, g, b, 0]: #336699.
    let p = import(&BG_PICTURE, &[(prop::FILL_BOOLS, RECOLOR), (PICTURE_RECOLOR, 0x0099_6633)], &[(prop::FILL_BOOLS, FILLED)], &[]);
    assert_eq!(duotone_hex(&p, &bg_picture(&p)), Some(("336699".to_string(), "ffffff".to_string())));
}

#[test]
fn recolour_flag_in_primary_table_also_works() {
    let mut primary = BG_PICTURE.to_vec();
    primary[2] = (prop::FILL_BOOLS, FILLED | RECOLOR);
    primary.push((PICTURE_RECOLOR, 0x0099_6633));
    let p = import(&primary, &[], &[(prop::FILL_BOOLS, FILLED)], &[]);
    assert_eq!(duotone_hex(&p, &bg_picture(&p)), Some(("336699".to_string(), "ffffff".to_string())));
}

#[test]
fn no_recolour_without_flag_or_colour() {
    // Colour but no flag.
    let p = import(&BG_PICTURE, &[(PICTURE_RECOLOR, 0x0099_6633)], &[(prop::FILL_BOOLS, FILLED)], &[]);
    assert_eq!(bg_picture(&p).adjust.duotone, None);
    // Value bit without its use bit.
    let p = import(&BG_PICTURE, &[(prop::FILL_BOOLS, 1 << 6), (PICTURE_RECOLOR, 0x0099_6633)], &[(prop::FILL_BOOLS, FILLED)], &[]);
    assert_eq!(bg_picture(&p).adjust.duotone, None);
    // Flag but no pictureRecolor: left as is.
    let p = import(&BG_PICTURE, &[(prop::FILL_BOOLS, RECOLOR)], &[(prop::FILL_BOOLS, FILLED)], &[]);
    assert_eq!(bg_picture(&p).adjust.duotone, None);
}

#[test]
fn primary_bool_bits_still_win_over_tertiary() {
    // Primary says not filled (use bit set, value clear); a tertiary table claiming filled must not override it.
    let p = import(
        &BG_PICTURE,
        &[],
        &[(prop::FILL_BOOLS, 0x0010_0000), (prop::FILL_COLOR, 0x0000_00FF)],
        &[(prop::FILL_BOOLS, 0x0010_0010)],
    );
    assert!(p.slides[0].shapes.first().unwrap().fill.as_ref().is_none_or(|f| !matches!(f, Fill::Solid { .. })), "primary fFilled=0 must win");
}

#[test]
fn texture_shape_recolour_and_fill_blip_high_word() {
    // Texture fill (type 2) whose fillBlip is stored as 0xFFFF0001 (seen in a real deck): blip 1.
    let shape = [(prop::FILL_TYPE, 2), (prop::FILL_BLIP, 0xFFFF_0001), (prop::FILL_COLOR, 0x00CC_CCFF), (prop::FILL_BOOLS, FILLED)];
    let p = import(&BG_PICTURE, &[], &shape, &[]);
    let f = shape_fill(&p);
    let Fill::Picture(pf) = f else { panic!("texture with fillBlip 0xFFFF0001 fell back to {f:?}") };
    assert_eq!(pf.adjust.duotone, None);
    // Same shape with the recolour flag in its tertiary table.
    let p = import(&BG_PICTURE, &[], &shape, &[(prop::FILL_BOOLS, RECOLOR), (PICTURE_RECOLOR, 0x0099_6633)]);
    let Fill::Picture(pf) = shape_fill(&p) else { panic!("not a picture") };
    assert_eq!(duotone_hex(&p, &pf), Some(("336699".to_string(), "ffffff".to_string())));
}

#[path = "tests_recolor_import.rs"]
mod tests_recolor_import;
