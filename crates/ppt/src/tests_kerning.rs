//! PowerPoint pair-kerns the text of legacy `.ppt` files (measured: Arial "Trauma" at 32 pt is
//! 109.06 pt wide in PowerPoint's PDF, 110.24 pt unkerned; the T-r pair is -0.037 em). Imported runs
//! and master text style levels carry PowerPoint's default kerning threshold, 12 pt
//! (`a:rPr/@kern="1200"`, ECMA-376 21.1.2.3.9), so the shaper kerns 12 pt and larger text.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::{RunProps, TextBody};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// CF exception with typeface 0, the given size and an RGB colour.
fn cf(size: u16) -> Vec<u8> {
    let mut v = 0x0007_0000u32.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&[0xFF, 0xFF, 0x00, 0xFE]);
    v
}

/// A presentation with one text box: `text` with the given (char count, CF bytes) runs.
fn import(text: &str, runs: &[(u32, Vec<u8>)]) -> deckcraft_model::Presentation {
    let n = u32::try_from(text.encode_utf16().count()).unwrap() + 1;
    let mut style = vec![];
    style.extend_from_slice(&n.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    for (count, bytes) in runs {
        style.extend_from_slice(&count.to_le_bytes());
        style.extend_from_slice(bytes);
    }
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 1200), text_box(4, text, &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn body(p: &deckcraft_model::Presentation) -> &TextBody {
    p.slides[0].shapes[0].text.as_ref().unwrap()
}

#[test]
fn slide_text_run_kerns_from_12pt() {
    let p = import("Trauma", &[(7, cf(32))]);
    let r: &RunProps = &body(&p).paragraphs[0].runs[0].props;
    assert_eq!(r.size, Some(32.0));
    assert_eq!(r.kern, Some(12.0));
}

#[test]
fn mixed_size_runs_all_kern() {
    // "Historical" at 36 pt then " Context for the Study of Trauma and Addiction" at 32 pt (one title).
    let a = "Historical";
    let b = " Context for the Study of Trauma and Addiction";
    let text = format!("{a}{b}");
    let p = import(&text, &[(10, cf(36)), (u32::try_from(b.len()).unwrap() + 1, cf(32))]);
    let runs = &body(&p).paragraphs[0].runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].props.size, Some(36.0));
    assert_eq!(runs[1].props.size, Some(32.0));
    for r in runs {
        assert_eq!(r.props.kern, Some(12.0), "run {:?}", r.text);
    }
}

#[test]
fn small_text_carries_the_same_threshold() {
    // The threshold is a property of the run, not of its size: 10 pt text carries 12 pt too
    // (and so stays unkerned in the shaper).
    let p = import("Tiny", &[(5, cf(10))]);
    assert_eq!(body(&p).paragraphs[0].runs[0].props.kern, Some(12.0));
}

#[test]
fn master_text_styles_kern_from_12pt() {
    let p = import("x", &[(2, cf(18))]);
    let m = &p.masters[0];
    for (name, ls) in [("title", &m.title_style), ("body", &m.body_style)] {
        let l0 = ls.levels.first().and_then(Option::as_ref).unwrap_or_else(|| panic!("{name} level 1"));
        assert_eq!(l0.run.kern, Some(12.0), "{name} level 1");
    }
}
