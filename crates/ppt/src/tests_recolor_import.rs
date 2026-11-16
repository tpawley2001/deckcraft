//! A shape whose client data holds a `RecolorInfoAtom` (0x0FE7) shows its WMF picture recoloured, as its
//! own media item; another shape showing the same blip without the atom keeps the original colours.
//! Registered from `tests_fill_recolor.rs` (a child of `tests`, for the deck builders).

use deckcraft_model::{Presentation, ShapeKind};

use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};
use crate::tests::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};

/// META_HEADER, META_SETTEXTCOLOR black, META_CREATEPENINDIRECT black, META_EOF.
fn black_wmf() -> Vec<u8> {
    let mut records = vec![];
    records.extend([5, 0, 0, 0, 0x09, 0x02, 0, 0, 0, 0]);
    records.extend([8, 0, 0, 0, 0xFA, 0x02, 0, 0, 15, 0, 0, 0, 0, 0, 0, 0]);
    records.extend([3, 0, 0, 0, 0, 0]);
    let words = (18 + records.len()) / 2;
    let mut w = vec![1, 0, 9, 0, 0, 3];
    w.extend((words as u32).to_le_bytes());
    w.extend([1, 0, 8, 0, 0, 0, 0, 0]);
    w.extend(records);
    w
}

/// The Pictures stream: one uncompressed WMF blip.
fn wmf_pictures(wmf: &[u8]) -> Vec<u8> {
    let mut header = vec![0u8; 34];
    header[..4].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
    header[28..32].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
    header[32] = 0xFE;
    header[33] = 0xFE;
    atom(0xF01B, 0x216, &[&[0x11u8; 16][..], &header, wmf].concat())
}

/// The equation atom: black -> #FF3300, white listed unchanged.
fn recolor_atom() -> Vec<u8> {
    let entry = |apply: u8, from: u8, to: [u8; 3]| {
        let mut e = vec![apply, 0];
        for c in to {
            e.extend([0, c]);
        }
        e.extend([8, 0, 0, 0]);
        for _ in 0..3 {
            e.extend([0, from]);
        }
        e.resize(44, 0);
        e
    };
    let mut b = vec![1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    b.extend(entry(1, 0, [255, 51, 0]));
    b.extend(entry(0, 255, [255, 255, 255]));
    atom(rt::RECOLOR_INFO_ATOM, 0, &b)
}

fn picture(spid: u32, client_data: Option<Vec<u8>>) -> Vec<u8> {
    let mut parts = vec![fsp(75, spid, 0xA00), fopt(&[(prop::PIB, 1)]), anchor(100, 100, 1000, 1000)];
    parts.extend(client_data.map(|c| container(rt::CLIENT_DATA, 0, &[c])));
    container(rt::SP_CONTAINER, 0, &parts)
}

fn import() -> Presentation {
    let shapes = [picture(2050, Some(recolor_atom())), picture(2051, None)];
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &shapes)]);
    let (cu, doc, _) = streams_with_slide(0xE391_C05F, slide);
    let pics = wmf_pictures(&black_wmf());
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// The bytes of the picture the `i`th slide shape shows.
fn picture_bytes(p: &Presentation, i: usize) -> Vec<u8> {
    let Some(ShapeKind::Picture { fill }) = p.slides[0].shapes.get(i).map(|s| &s.kind) else { panic!("shape {i} is no picture") };
    p.media.iter().find(|m| m.id == fill.media).map(|m| m.data.to_vec()).expect("media")
}

#[test]
fn recolour_atom_gives_the_shape_its_own_recoloured_metafile() {
    let p = import();
    let recoloured = picture_bytes(&p, 0);
    let original = picture_bytes(&p, 1);
    assert_eq!(original, black_wmf());
    let mut want = black_wmf();
    // Text colour at 18 + 6, pen colour at 28 + 12.
    want[24..27].copy_from_slice(&[255, 51, 0]);
    want[40..43].copy_from_slice(&[255, 51, 0]);
    assert_eq!(recoloured, want);
}

#[test]
fn emf_ext_create_pen_colour_is_recoloured() {
    use crate::recolor_info::{RecolorEntry, RecolorInfo, recolor_emf};
    let emr = |kind: u32, params: &[u8]| {
        let mut r = kind.to_le_bytes().to_vec();
        r.extend(((8 + params.len()) as u32).to_le_bytes());
        r.extend(params);
        r
    };
    // ihPen, offBmi, cbBmi, offBits, cbBits, LogPenEx: style, width, brush style, colour, no style entries.
    let pen = |rgb: [u8; 3]| {
        let mut p = vec![0u8; 32];
        p.extend([rgb[0], rgb[1], rgb[2], 0]);
        p.extend([0u8; 8]);
        emr(95, &p)
    };
    let file = |rgb| [emr(1, &[0u8; 80]), pen(rgb), emr(14, &[0u8; 12])].concat();
    let info = RecolorInfo { colors: vec![RecolorEntry { apply: true, from: [0, 0, 0], to: [255, 51, 0] }], fills: vec![] };
    assert_eq!(recolor_emf(&file([0, 0, 0]), &info), Some(file([255, 51, 0])));
    // Fill entries leave pens alone.
    let fills = RecolorInfo { colors: vec![], fills: info.colors.clone() };
    assert_eq!(recolor_emf(&file([0, 0, 0]), &fills), None);
}

#[path = "tests_recolor_scheme.rs"]
mod tests_recolor_scheme;

#[path = "tests_recolor_scheme_slide.rs"]
mod tests_recolor_scheme_slide;
