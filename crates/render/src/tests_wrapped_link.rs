//! A hyperlink whose text wraps onto further lines is clickable on every line it covers,
//! including a long address with no spaces that breaks mid-word (the common case: a pasted URL).

use super::place_slide;
use deckcraft_model::text::{Action, Hyperlink, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

fn link() -> Hyperlink {
    Hyperlink {
        action: Action::Url { url: "https://example.com/".into() },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    }
}

fn deck_with(shape: Shape) -> Presentation {
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

/// A narrow text box whose one paragraph is `plain` (no link) followed by `linked`.
fn wrapped(plain: &str, linked: &str) -> Shape {
    let mut body = TextBody::from_text(&format!("{plain}{linked}"));
    let para = &mut body.paragraphs[0];
    let mut first = para.runs[0].clone();
    let mut second = para.runs[0].clone();
    first.text = plain.to_string();
    second.text = linked.to_string();
    second.props.link = Some(link());
    para.runs = if plain.is_empty() { vec![second] } else { vec![first, second] };
    Shape { id: ShapeId(5), xfrm: Some(Xfrm::new(100.0, 100.0, 160.0, 300.0)), text: Some(body), ..Default::default() }
}

/// (line tops of the laid-out text, text link rects).
fn place(shape: Shape) -> (Vec<f64>, Vec<kurbo::Rect>) {
    let placed = place_slide(&deck_with(shape), 0);
    let text = placed.texts.first().expect("the text is placed");
    let tops = text.layout.lines.iter().map(|l| text.transform.transform_rect_bbox(kurbo::Rect::new(0.0, l.top, 1.0, l.bottom)).y0).collect();
    let links = placed.links.iter().filter(|l| l.text).map(|l| l.rect).collect();
    (tops, links)
}

fn assert_real_boxes(links: &[kurbo::Rect]) {
    for r in links {
        assert!(r.width() > 1.0 && r.height() > 1.0, "every link box is clickable, got {r:?}");
    }
}

#[test]
fn a_wrapped_link_has_a_box_on_every_line() {
    let (tops, links) = place(wrapped("", "http://example.com/wiki/File:A_Very_Long_Picture_Name_With_No_Spaces_At_All.JPG"));
    assert!(tops.len() >= 2, "the link wraps (lines: {})", tops.len());
    assert_real_boxes(&links);
    for top in &tops {
        assert!(links.iter().any(|r| (r.y0 - top).abs() < 1.0), "line at y={top} has a link box; boxes {links:?}");
    }
}

#[test]
fn a_link_after_plain_text_has_a_box_on_its_last_line() {
    let (tops, links) = place(wrapped("Photo, Example commons<", "http://example.com/wiki/File:Another_Long_Name_Without_Spaces_In_It.JPG"));
    assert!(tops.len() >= 2, "the paragraph wraps (lines: {})", tops.len());
    assert_real_boxes(&links);
    let last = tops.last().copied().unwrap_or_default();
    assert!(links.iter().any(|r| (r.y0 - last).abs() < 1.0), "the last line, all link text, has a box; boxes {links:?}");
}
