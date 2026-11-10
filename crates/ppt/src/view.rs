//! Drawing guides, snap settings and grid spacing of the slide view ([MS-PPT] §2.4.21): the
//! `SlideViewInfoContainer` with instance 0 in the document's `DocInfoListContainer`. The notes
//! view's container (instance 1) has guides of its own; they are not slide guides. The grid
//! spacing is a `GridSpacing10Atom` in the document's `___PPT10` programmable tag
//! ([MS-PPT] `PP10DocBinaryTagExtension`).

use deckcraft_model::DrawGuide;

use crate::doc::rt;
use crate::record::{Rec, Records};

/// Master units per point (576 per inch).
const MU_PER_POINT: f64 = 8.0;
/// Valid `GuideAtom.pos` range in master units.
const POS_RANGE: std::ops::RangeInclusive<i32> = -15840..=32255;
/// Guides kept per direction.
const MAX_PER_DIRECTION: usize = 8;
/// `RT_GridSpacing10Atom`.
const GRID_SPACING10: u16 = 0x040D;
/// Grid spacing units per inch (576 master units x 1024).
const GRID_UNITS_PER_INCH: i64 = 589_824;
/// EMU per inch.
const EMU_PER_INCH: i64 = 914_400;

/// The slide view's `SlideViewInfoContainer`, if any.
fn slide_view<'a>(document: &Rec<'a>) -> Option<Rec<'a>> {
    document
        .children_of(rt::LIST)
        .flat_map(|list| list.children().filter(|r| r.kind == rt::SLIDE_VIEW_INFO))
        .find(|v| v.instance == 0 && v.is_container())
}

/// The slide view's drawing guides in file order, positions in points.
pub fn guides(document: &Rec) -> Vec<DrawGuide> {
    let Some(view) = slide_view(document) else { return Vec::new() };
    let (mut vertical, mut horizontal) = (0usize, 0usize);
    let mut out = Vec::new();
    for atom in view.children_of(rt::GUIDE_ATOM) {
        let (Some(kind), Some(pos)) = (atom.u32(0), atom.i32(4)) else { continue };
        if !POS_RANGE.contains(&pos) {
            continue;
        }
        let count = match kind {
            0 => &mut horizontal,
            1 => &mut vertical,
            _ => continue,
        };
        if *count >= MAX_PER_DIRECTION {
            continue;
        }
        *count += 1;
        out.push(DrawGuide { vertical: kind == 1, pos: f64::from(pos) / MU_PER_POINT });
    }
    out
}

/// `(fSnapToGrid, fSnapToShape)` of the slide view's `SlideViewInfoAtom`, if present.
pub fn snap(document: &Rec) -> Option<(bool, bool)> {
    let atom = slide_view(document)?.child(rt::SLIDE_VIEW_INFO_ATOM)?;
    Some((atom.u8(1)? != 0, atom.u8(2)? != 0))
}

/// The `BinaryTagDataBlob` bodies of the programmable binary tags named `name` in `holder`'s own
/// `ProgTags` containers.
fn prog_tag_blobs<'a>(holder: &Rec<'a>, name: &str) -> impl Iterator<Item = &'a [u8]> {
    holder
        .children_of(rt::PROG_TAGS)
        .flat_map(|tags| tags.children_of(rt::PROG_BINARY_TAG).collect::<Vec<_>>())
        .filter(move |tag| tag.children_of(rt::CSTRING).any(|n| n.instance == 0 && cstring(n.data) == name))
        .filter_map(|tag| tag.child(rt::BINARY_TAG_DATA_BLOB))
        .map(|blob| blob.data)
}

/// A `CString` body as text, up to its terminator.
fn cstring(data: &[u8]) -> String {
    let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).take(16).collect();
    String::from_utf16_lossy(&units)
}

/// The slide grid spacing `(cx, cy)` in EMU from the document's `___PPT10` tag's
/// `GridSpacing10Atom`; `None` when there is none or it is unusable.
pub fn grid_spacing(document: &Rec) -> Option<(i64, i64)> {
    let atom = prog_tag_blobs(document, "___PPT10").find_map(|blob| Records::new(blob).find(|r| r.kind == GRID_SPACING10))?;
    let (x, y) = (atom.i32(0)?, atom.i32(4)?);
    if x <= 0 || y <= 0 {
        return None;
    }
    let emu = |v: i32| (i64::from(v) * EMU_PER_INCH + GRID_UNITS_PER_INCH / 2) / GRID_UNITS_PER_INCH;
    Some((emu(x), emu(y)))
}
