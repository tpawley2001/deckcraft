//! A hanging indent's `marL` is an implicit first tab stop, as PowerPoint lays it out (upstream
//! issue #1683): with `marL` 27 pt and `indent` -27 pt the first line's first tab lands at 27 pt and
//! the next at the default stop (72 pt); without the hang a tab goes straight to 72 pt.
use super::{Bullet, Ctx, NoFields, Opts, Rect, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::TabStop;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

/// One 18 pt paragraph `text`, no bullet, `marL` 27, `indent`, default tab 72, left stops `stops`.
fn lay(text: &str, indent: f64, stops: &[f64]) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 2000.0, 300.0));
    sh.text = Some(TextBody::from_text(text));
    let para = &mut sh.text.as_mut().unwrap().paragraphs[0];
    for r in &mut para.runs {
        r.props.size = Some(18.0);
    }
    let pp = &mut para.props;
    pp.bullet = Some(Bullet::None);
    pp.margin_left = Some(27.0);
    pp.indent = Some(indent);
    pp.default_tab = Some(72.0);
    if !stops.is_empty() {
        pp.tabs = Some(stops.iter().map(|&pos| TabStop { pos, align: "l".into() }).collect());
    }
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 2000.0, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

#[test]
fn hanging_indent_first_tab_lands_at_marl() {
    let l = lay("\t\tw", -27.0, &[]);
    let x0 = l.inner.x0;
    assert!((l.lines[0].edges[1].0 - x0 - 27.0).abs() < 0.01, "{:?}", l.lines[0].edges);
    assert!((l.lines[0].edges[2].0 - x0 - 72.0).abs() < 0.01, "{:?}", l.lines[0].edges);
}

#[test]
fn hanging_indent_label_then_tab_lines_up_at_marl() {
    // "1.\tText": the text after the number starts at marL.
    let l = lay("1.\tText", -27.0, &[]);
    let x0 = l.inner.x0;
    assert!((l.lines[0].edges[3].0 - x0 - 27.0).abs() < 0.01, "{:?}", l.lines[0].edges);
}

#[test]
fn guard_no_hang_tabs_to_default_stop() {
    let l = lay("\tw", 0.0, &[]);
    let x0 = l.inner.x0;
    assert!((l.lines[0].edges[1].0 - x0 - 72.0).abs() < 0.01, "{:?}", l.lines[0].edges);
}

#[test]
fn guard_explicit_stop_at_marl_is_not_doubled() {
    // An explicit stop at marL: second tab goes to the default stop, not to a duplicate 27.
    let l = lay("\t\tw", -27.0, &[27.0]);
    let x0 = l.inner.x0;
    assert!((l.lines[0].edges[1].0 - x0 - 27.0).abs() < 0.01, "{:?}", l.lines[0].edges);
    assert!((l.lines[0].edges[2].0 - x0 - 72.0).abs() < 0.01, "{:?}", l.lines[0].edges);
}
