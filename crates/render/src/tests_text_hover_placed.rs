//! Text runs with a Mouse Over action (`a:hlinkMouseOver`) are placed apart from click links: a
//! box on every line the run covers, one run identity shared by those boxes, and never a click box.

use super::place_slide;
use deckcraft_model::text::{Action, Hyperlink, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

fn next() -> Hyperlink {
    Hyperlink {
        action: Action::NextSlide,
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    }
}

/// A narrow text box: plain text, then a long hover-only run that wraps, then a second hover run.
fn deck() -> Presentation {
    let mut body = TextBody::from_text("x");
    let para = &mut body.paragraphs[0];
    let base = para.runs[0].clone();
    let run = |text: &str, hover: bool| {
        let mut r = base.clone();
        r.text = text.to_string();
        r.props.hover = hover.then(next);
        r
    };
    para.runs = vec![run("Plain ", false), run("pointing here moves on to the following slide ", true), run("end", false), run("again", true)];
    let shape = Shape { id: ShapeId(5), xfrm: Some(Xfrm::new(100.0, 100.0, 160.0, 300.0)), text: Some(body), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

#[test]
fn hover_runs_are_placed_apart_from_click_links() {
    let placed = place_slide(&deck(), 0);
    assert!(placed.links.iter().all(|l| !l.text), "a hover-only run takes no click");
    let first: Vec<_> = placed.hover_links.iter().filter(|h| h.run == placed.hover_links[0].run).collect();
    assert!(first.len() >= 2, "the wrapped hover run has a box on each of its lines");
    assert!(placed.hover_links.iter().all(|h| h.shape == ShapeId(5) && h.rect.width() > 0.0 && h.rect.height() > 0.0));
    let runs: std::collections::BTreeSet<_> = placed.hover_links.iter().map(|h| h.run).collect();
    assert_eq!(runs.len(), 2, "each hover run is told apart from the other");
    let text = placed.texts.first().expect("the text is placed");
    let shape_box = text.transform.transform_rect_bbox(text.layout.lines.iter().fold(kurbo::Rect::ZERO, |r, l| {
        let line = kurbo::Rect::new(0.0, l.top, 1.0, l.bottom);
        if r == kurbo::Rect::ZERO { line } else { r.union(line) }
    }));
    assert!(placed.hover_links.iter().all(|h| h.rect.y0 >= shape_box.y0 - 0.5 && h.rect.y1 <= shape_box.y1 + 0.5), "boxes sit on the text's lines");
}
