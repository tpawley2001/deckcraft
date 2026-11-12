//! A field run (`a:fld`, ECMA-376 Part 1 §21.1.2.2.4) whose saved text is empty still draws its
//! value: PowerPoint shows the date of an automatic date field (and the slide number) whatever
//! text the file saved, and `.ppt` imports save automatic dates with no text. Protected acceptance test.

use super::{Image, RenderOpts, render_slide};
use deckcraft_model::text::{Paragraph, Run, RunKind, TextBody};
use deckcraft_model::{Presentation, RunProps, Shape, ShapeId, Xfrm};
use deckcraft_text::datetime::DateTime;

fn deck_with(shapes: Vec<Shape>) -> Presentation {
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = shapes;
    p
}

/// A 40 pt text box at (40, 40) with one run: a `kind` field (or plain text) saved as `saved`.
fn shape(kind: Option<&str>, saved: &str) -> Shape {
    let props = RunProps { size: Some(40.0), ..Default::default() };
    let mut run = Run::with(saved, props);
    if let Some(k) = kind {
        run.kind = RunKind::Field { field: k.into() };
    }
    let para = Paragraph { runs: vec![run], ..Default::default() };
    let text = TextBody { paragraphs: vec![para], ..Default::default() };
    Shape { id: ShapeId(1), xfrm: Some(Xfrm::new(40.0, 40.0, 600.0, 120.0)), text_box: true, text: Some(text), ..Default::default() }
}

fn at(p: &Presentation, now: Option<DateTime>) -> Image {
    render_slide(p, 0, &RenderOpts { scale: 0.5, now, ..Default::default() })
}

fn diff_px(a: &Image, b: &Image) -> usize {
    a.pixels.iter().zip(&b.pixels).filter(|(x, y)| x.abs_diff(**y) > 64).count()
}

fn fri() -> Option<DateTime> {
    Some(DateTime::new(2026, 10, 9, 20, 5, 7))
}

#[test]
fn empty_date_field_draws_the_date() {
    let blank = deck_with(vec![]);
    let _ = at(&blank, fri()); // faces load lazily
    let field = at(&deck_with(vec![shape(Some("datetime1"), "")]), fri());
    let shown = at(&deck_with(vec![shape(None, "10/9/2026")]), fri());
    assert!(diff_px(&field, &at(&blank, fri())) > 0, "an empty datetime1 field draws something");
    assert_eq!(diff_px(&field, &shown), 0, "an empty datetime1 field draws M/D/YYYY like a non-empty one");
}

#[test]
fn empty_date_field_matches_the_same_field_with_saved_text() {
    let empty = at(&deck_with(vec![shape(Some("datetime4"), "")]), fri());
    let saved = at(&deck_with(vec![shape(Some("datetime4"), "January 1, 2000")]), fri());
    assert_eq!(diff_px(&empty, &saved), 0, "the saved text never shows for a date the app computes");
}

#[test]
fn empty_slide_number_field_draws_the_number() {
    let field = at(&deck_with(vec![shape(Some("slidenum"), "")]), fri());
    let shown = at(&deck_with(vec![shape(None, "1")]), fri());
    assert_eq!(diff_px(&field, &shown), 0, "an empty slidenum field on slide 1 draws 1");
}

#[test]
fn unresolvable_empty_field_still_draws_nothing() {
    // Guard: no clock and an unknown type keep the (empty) saved text.
    let blank = at(&deck_with(vec![]), None);
    assert_eq!(diff_px(&at(&deck_with(vec![shape(Some("datetime99"), "")]), fri()), &blank), 0);
}
