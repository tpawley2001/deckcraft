//! Placeholder text stored in the slide list keeps the shape's own `TextRulerAtom` ([MS-PPT] 2.9.42): the
//! client text box holds an `OutlineTextRefAtom` ([MS-PPT] 2.9.78) and, next to it, the ruler whose per-level
//! left margins (text position), indents (bullet position), default tab and tab stops PowerPoint draws with.
//! Master units: 576 per inch, so 8 per point.
#![allow(clippy::unwrap_used)]

use super::{MASTER_ID, anchor, drawing, fsp, placeholder, slide_atom, streams_with_outline, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

/// A `TextRulerAtom`: optional default tab, tab stops (position, kind), then per level (left margin, indent).
fn ruler(default_tab: Option<u16>, tabs: &[(i16, u16)], levels: &[(Option<u16>, Option<u16>)]) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    if let Some(d) = default_tab {
        mask |= 1;
        body.extend_from_slice(&d.to_le_bytes());
    }
    if !tabs.is_empty() {
        mask |= 1 << 2;
        body.extend_from_slice(&(tabs.len() as u16).to_le_bytes());
        for (pos, kind) in tabs {
            body.extend_from_slice(&pos.to_le_bytes());
            body.extend_from_slice(&kind.to_le_bytes());
        }
    }
    for (l, (margin, indent)) in levels.iter().enumerate() {
        if let Some(m) = margin {
            mask |= 1 << (3 + l);
            body.extend_from_slice(&m.to_le_bytes());
        }
        if let Some(i) = indent {
            mask |= 1 << (8 + l);
            body.extend_from_slice(&i.to_le_bytes());
        }
    }
    atom(rt::TEXT_RULER, 0, &[&mask.to_le_bytes()[..], &body].concat())
}

/// Slide-list block 1: a body, "First" at indent level 0 and "Second" at level 1.
fn body_block() -> Vec<Vec<u8>> {
    let mut style = vec![];
    for (count, level) in [(6u32, 0u16), (7, 1)] {
        style.extend_from_slice(&count.to_le_bytes());
        style.extend_from_slice(&level.to_le_bytes());
        style.extend_from_slice(&pf_bytes(0, false));
    }
    style.extend_from_slice(&13u32.to_le_bytes());
    style.extend_from_slice(&cf_bytes(false, 0, 24, [0, 0, 0]));
    vec![atom(rt::TEXT_HEADER, 0, &1u32.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &utf16("First\rSecond")), atom(rt::STYLE_TEXT_PROP, 0, &style)]
}

/// A one-slide deck: a body placeholder whose client text box refers to block 1 and holds `extra` records.
fn import(extra: Vec<Vec<u8>>) -> deckcraft_model::Presentation {
    let mut kids = vec![atom(rt::OUTLINE_TEXT_REF, 0, &1u32.to_le_bytes())];
    kids.extend(extra);
    let text_box = container(rt::CLIENT_TEXTBOX, 0, &kids);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(1400, 500, 5260, 2200), placeholder(0x0E), text_box]);
    let title_block = vec![atom(rt::TEXT_HEADER, 0, &0u32.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &utf16("Title"))];
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let outline = [title_block, body_block()].concat();
    let (cu, doc, pics) = streams_with_outline(0xE391_C05F, slide, &[], &outline);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn paragraphs(p: &deckcraft_model::Presentation) -> &[deckcraft_model::text::Paragraph] {
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref()).unwrap();
    assert_eq!(tb.text(), "First\nSecond");
    &tb.paragraphs
}

fn close(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-6)
}

#[test]
fn slide_list_text_takes_the_shapes_ruler_margins_and_indents() {
    // Measured from PowerPoint: level 1 at +0 pt, level 2 bullet at +9 pt (72) and text at +29.25 pt (234).
    let p = import(vec![ruler(None, &[], &[(Some(0), None), (Some(234), Some(72))])]);
    let paras = paragraphs(&p);
    assert!(close(paras[0].props.margin_left, 0.0), "level 1 margin: {:?}", paras[0].props.margin_left);
    assert!(close(paras[1].props.margin_left, 29.25), "level 2 margin: {:?}", paras[1].props.margin_left);
    assert!(close(paras[1].props.indent, -20.25), "level 2 indent: {:?}", paras[1].props.indent);
}

#[test]
fn slide_list_text_takes_the_shapes_ruler_tabs() {
    let p = import(vec![ruler(Some(288), &[(396, 0)], &[])]);
    let paras = paragraphs(&p);
    for para in paras {
        assert_eq!(para.props.default_tab, Some(36.0));
        let tabs: Vec<(f64, String)> = para.props.tabs.as_ref().unwrap().iter().map(|s| (s.pos, s.align.clone())).collect();
        assert_eq!(tabs, vec![(49.5, "l".to_string())]);
    }
}

#[test]
fn without_a_ruler_the_slide_list_text_is_unchanged() {
    // Guard: no ruler in the shape, so neither the ruler margin nor its tabs appear.
    let p = import(vec![]);
    let paras = paragraphs(&p);
    assert!(!close(paras[1].props.margin_left, 29.25));
    assert!(paras[0].props.tabs.as_ref().is_none_or(|t| t.is_empty()));
}
