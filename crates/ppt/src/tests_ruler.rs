//! Tab stops and the default tab size from a text box's `TextRulerAtom` (0x0FA6, [MS-PPT]
//! TextRuler): master units (576 per inch) / 8 = points.
#![allow(clippy::unwrap_used)]

use super::super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

/// A `TextRulerAtom` with the given mask bits' fields.
fn ruler(default_tab: Option<u16>, tabs: Option<&[(i16, u16)]>, margin0: Option<u16>) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    if let Some(d) = default_tab {
        mask |= 1;
        body.extend_from_slice(&d.to_le_bytes());
    }
    if let Some(t) = tabs {
        mask |= 1 << 2;
        body.extend_from_slice(&(t.len() as u16).to_le_bytes());
        for (pos, kind) in t {
            body.extend_from_slice(&pos.to_le_bytes());
            body.extend_from_slice(&kind.to_le_bytes());
        }
    }
    if let Some(m) = margin0 {
        mask |= 1 << 3;
        body.extend_from_slice(&m.to_le_bytes());
    }
    atom(rt::TEXT_RULER, 0, &[&mask.to_le_bytes()[..], &body].concat())
}

/// Paragraph (default tab, tabs as (pt, align)) of a one-shape slide whose text box holds `ruler`.
fn import(ruler: Vec<u8>) -> Vec<(Option<f64>, Option<Vec<(f64, String)>>)> {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(100, 100, 400, 400), text_box(4, "a\tb\tc\rd\te", &[ruler])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref()).unwrap();
    tb.paragraphs
        .iter()
        .map(|para| (para.props.default_tab, para.props.tabs.as_ref().map(|t| t.iter().map(|s| (s.pos, s.align.clone())).collect())))
        .collect()
}

#[test]
fn ruler_tabs_and_default_tab_apply_to_every_paragraph() {
    let got = import(ruler(Some(576), Some(&[(1152, 0), (2304, 2)]), None));
    let want = (Some(72.0), Some(vec![(144.0, "l".to_string()), (288.0, "r".to_string())]));
    assert_eq!(got, vec![want.clone(), want]);
}

#[test]
fn negative_ruler_tabs_are_dropped() {
    let got = import(ruler(None, Some(&[(-8, 0), (400, 3), (800, 1)]), None));
    assert_eq!(got[0].1, Some(vec![(50.0, "dec".to_string()), (100.0, "ctr".to_string())]));
}

/// Guard: a ruler with only a margin leaves tabs as they were.
#[test]
fn a_margin_only_ruler_sets_no_tabs() {
    let got = import(ruler(None, None, Some(288)));
    assert_eq!(got[0], (None, None));
}
