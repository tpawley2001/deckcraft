//! A centred line is centred on its visible text: trailing spaces (before a line break or at the
//! end of the paragraph) don't count. Measured from PowerPoint's PDF export of a legacy deck:
//! centred 36 pt Arial titles "DSM-IV Criteria for " + line break and "Women's Health Project " +
//! line break start 5.0 pt (half a 10.0 pt space) right of a layout that counts the space, and a
//! paragraph ending in two spaces starts 10.1 pt right. Lines without trailing spaces already match.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{Align, BodyProps, Paragraph, Run, RunKind};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const W: f64 = 600.0;

fn brk() -> Run {
    Run { text: String::new(), props: Default::default(), kind: RunKind::Break, field_id: None, field_ppr: None }
}

/// One paragraph made of `runs`, 36 pt Arial, aligned `align`, in a zero-inset wrapping box.
fn lay(runs: Vec<Run>, align: Align, w: f64) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh: Shape = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, 300.0));
    let mut tb = TextBody::from_text("");
    tb.body = BodyProps {
        inset_l: Some(0.0),
        inset_t: Some(0.0),
        inset_r: Some(0.0),
        inset_b: Some(0.0),
        wrap: Some(true),
        ..tb.body.clone()
    };
    let mut para = Paragraph { runs, ..Default::default() };
    para.props.align = Some(align);
    para.props.indent = Some(0.0);
    para.props.margin_left = Some(0.0);
    para.props.bullet = Some(deckcraft_model::text::Bullet::None);
    for r in &mut para.runs {
        r.props.size = Some(36.0);
        r.props.font = Some("Arial".into());
    }
    tb.paragraphs = vec![para];
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

fn line_x(l: &TextLayout, i: usize) -> f64 {
    l.lines[i].caret_x[0]
}

#[test]
fn centred_line_before_break_ignores_trailing_space() {
    let with = lay(vec![Run::new("Criteria for "), brk(), Run::new("Posttraumatic")], Align::Center, W);
    let without = lay(vec![Run::new("Criteria for"), brk(), Run::new("Posttraumatic")], Align::Center, W);
    assert!(with.lines.len() >= 2 && without.lines.len() >= 2);
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - b).abs() <= 0.05, "centred line with a trailing space starts at {a}, without at {b}: PowerPoint centres the visible text");
    // The line after the break is unaffected.
    assert!((line_x(&with, 1) - line_x(&without, 1)).abs() <= 0.05);
}

#[test]
fn centred_paragraph_end_ignores_two_trailing_spaces() {
    let with = lay(vec![Run::new("Stress and Addiction "), Run::new(" ")], Align::Center, W);
    let without = lay(vec![Run::new("Stress and Addiction")], Align::Center, W);
    let (a, b) = (line_x(&with, 0), line_x(&without, 0));
    assert!((a - b).abs() <= 0.05, "centred paragraph ending in two spaces starts at {a}, without them at {b}");
}

#[test]
fn centred_wrapped_line_ignores_space_at_wrap() {
    // Narrow enough that "Health Project" wraps after "Health ".
    let one = lay(vec![Run::new("Health")], Align::Center, W);
    let wrapped = lay(vec![Run::new("Health Project")], Align::Center, 150.0);
    assert!(wrapped.lines.len() >= 2, "expected a wrap");
    let alone = lay(vec![Run::new("Health")], Align::Center, 150.0);
    let (a, b) = (line_x(&wrapped, 0), line_x(&alone, 0));
    assert!((a - b).abs() <= 0.05, "wrapped centred line starts at {a}, the word alone at {b}");
    assert!(one.lines.len() == 1);
}

#[test]
fn left_aligned_line_is_unaffected() {
    let with = lay(vec![Run::new("Criteria for "), brk(), Run::new("Posttraumatic")], Align::Left, W);
    assert!((line_x(&with, 0) - with.inner.x0).abs() <= 0.05);
}
