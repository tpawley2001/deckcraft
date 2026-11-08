//! Drawing guides and snap settings of the slide view ([MS-PPT] §2.4.21): the
//! `SlideViewInfoContainer` with instance 0 in the document's `DocInfoListContainer`. The notes
//! view's container (instance 1) has guides of its own; they are not slide guides.

use deckcraft_model::DrawGuide;

use crate::doc::rt;
use crate::record::Rec;

/// Master units per point (576 per inch).
const MU_PER_POINT: f64 = 8.0;
/// Valid `GuideAtom.pos` range in master units.
const POS_RANGE: std::ops::RangeInclusive<i32> = -15840..=32255;
/// Guides kept per direction.
const MAX_PER_DIRECTION: usize = 8;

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
