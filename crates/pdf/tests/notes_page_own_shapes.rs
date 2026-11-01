//! A notes slide's own header, date, footer and slide-number placeholders win over the notes
//! master's on printed notes pages, and its other text shapes print too.

use std::sync::Arc;

use deckcraft_model::text::{Align, TextBody};
use deckcraft_model::{Master, PhType, Placeholder, Presentation, Shape, Size, Xfrm};
use deckcraft_pdf::{master_texts, notes_page_texts};

const PAPER: (f64, f64) = (612.0, 792.0);

fn ph(kind: PhType, xfrm: Option<Xfrm>, text: &str) -> Shape {
    Shape { xfrm, ph: Some(Placeholder { kind, ..Default::default() }), text: Some(TextBody::from_text(text)), ..Default::default() }
}

fn text_box(x: f64, y: f64, w: f64, h: f64, text: &str) -> Shape {
    Shape { xfrm: Some(Xfrm::new(x, y, w, h)), text: Some(TextBody::from_text(text)), ..Default::default() }
}

/// A two-slide deck whose notes master (notes size = Letter, so page points = notes points) has a
/// header, an empty date, a footer and a slide number.
fn deck() -> Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let layout = p.slides[0].layout;
    while p.slides.len() < 2 {
        let s = deckcraft_model::defaults::new_slide(&mut p, layout).expect("slide");
        p.slides.push(Arc::new(s));
    }
    p.notes_size = Size::new(612.0, 792.0);
    p.notes_master = Some(Arc::new(Master {
        shapes: vec![
            ph(PhType::SlideImage, Some(Xfrm::new(100.0, 60.0, 412.0, 300.0)), ""),
            ph(PhType::Body, Some(Xfrm::new(60.0, 380.0, 492.0, 300.0)), ""),
            ph(PhType::Header, Some(Xfrm::new(0.0, 0.0, 300.0, 30.0)), "Q3 review"),
            ph(PhType::Date, Some(Xfrm::new(312.0, 0.0, 300.0, 30.0)), ""),
            ph(PhType::Footer, Some(Xfrm::new(0.0, 760.0, 300.0, 30.0)), "Master footer"),
            ph(PhType::SlideNum, Some(Xfrm::new(312.0, 760.0, 300.0, 30.0)), "<#>"),
        ],
        ..Default::default()
    }));
    p
}

fn with_notes_shapes(shapes: Vec<Shape>) -> Presentation {
    let mut p = deck();
    Arc::make_mut(&mut p.slides[0]).notes_shapes = shapes;
    p
}

fn texts(p: &Presentation, n: usize) -> Vec<String> {
    notes_page_texts(p, 0, PAPER, n).into_iter().map(|(_, t, _, _)| t).collect()
}

fn rect_of(p: &Presentation, text: &str) -> kurbo::Rect {
    notes_page_texts(p, 0, PAPER, 1).into_iter().find(|(_, t, _, _)| t == text).unwrap_or_else(|| panic!("{text:?} not printed")).0
}

#[test]
fn without_own_shapes_the_page_matches_the_master() {
    let p = deck();
    let master = master_texts(&p, p.notes_master.as_deref().unwrap(), PAPER, 4);
    assert_eq!(texts(&p, 4), ["Q3 review", "Master footer", "4"]);
    assert_eq!(notes_page_texts(&p, 0, PAPER, 4), master);
    // Out of range never panics.
    let _ = notes_page_texts(&p, 99, PAPER, 1);
}

#[test]
fn own_footer_replaces_the_masters_and_keeps_the_master_position() {
    let p = with_notes_shapes(vec![ph(PhType::Footer, None, "Board draft")]);
    assert_eq!(texts(&p, 1), ["Q3 review", "Board draft", "1"]);
    assert_eq!(rect_of(&p, "Board draft"), kurbo::Rect::new(0.0, 760.0, 300.0, 790.0));
    // The other slide still prints the master's footer.
    let other: Vec<String> = notes_page_texts(&p, 1, PAPER, 2).into_iter().map(|(_, t, _, _)| t).collect();
    assert_eq!(other, ["Q3 review", "Master footer", "2"]);
}

#[test]
fn an_emptied_own_footer_prints_nothing() {
    let p = with_notes_shapes(vec![ph(PhType::Footer, None, "")]);
    assert_eq!(texts(&p, 1), ["Q3 review", "1"]);
}

#[test]
fn own_header_uses_its_own_position() {
    let p = with_notes_shapes(vec![ph(PhType::Header, Some(Xfrm::new(10.0, 10.0, 200.0, 20.0)), "Own header")]);
    assert_eq!(texts(&p, 1), ["Own header", "Master footer", "1"]);
    assert_eq!(rect_of(&p, "Own header"), kurbo::Rect::new(10.0, 10.0, 210.0, 30.0));
}

#[test]
fn other_text_shapes_print_after_the_placeholders() {
    let mut right = text_box(320.0, 700.0, 250.0, 40.0, "Right note");
    right.text.as_mut().unwrap().paragraphs[0].props.align = Some(Align::Right);
    let mut hidden = text_box(50.0, 650.0, 300.0, 40.0, "Hidden note");
    hidden.hidden = true;
    let p = with_notes_shapes(vec![text_box(50.0, 700.0, 300.0, 40.0, "See appendix B"), hidden, right]);
    assert_eq!(texts(&p, 1), ["Q3 review", "Master footer", "1", "See appendix B", "Right note"]);
    let got = notes_page_texts(&p, 0, PAPER, 1);
    assert_eq!(got[3].0, kurbo::Rect::new(50.0, 700.0, 350.0, 740.0));
    assert!(!got[3].2, "left-aligned box");
    assert!(got[4].2, "right-aligned box");
}

#[test]
fn positions_scale_from_the_notes_size_to_the_paper() {
    let mut p = with_notes_shapes(vec![text_box(50.0, 700.0, 300.0, 40.0, "See appendix B")]);
    // Notes size half the paper: everything doubles.
    p.notes_size = Size::new(306.0, 396.0);
    let r = rect_of(&p, "See appendix B");
    assert_eq!(r, kurbo::Rect::new(100.0, 1400.0, 700.0, 1480.0));
}
