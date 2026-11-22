//! A run in a symbol font (Symbol, Wingdings) on a line of ordinary text does not make the line
//! taller: PowerPoint keeps the plain line pitch (measured on an old .ppt science deck whose
//! 24 pt body carries inline Greek letters in Symbol). A missing Symbol resolves to a stand-in whose
//! ascent/descent split differs from the body face, and mixing the two splits grew the line.
use super::{Bullet, Ctx, NoFields, Opts, Rect, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{Paragraph, Run};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

fn run(text: &str, font: &str, size: f64) -> Run {
    let mut r = Run::new(text);
    r.props.size = Some(size);
    r.props.font = Some(font.into());
    r
}

/// One paragraph per entry of `paras`, each made of `runs`; no bullets, no spacing.
fn lay(paras: Vec<Vec<Run>>) -> TextLayout {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, 2000.0, 600.0));
    let mut body = TextBody::from_text("x");
    let tmpl = body.paragraphs[0].clone();
    body.paragraphs = paras
        .into_iter()
        .map(|runs| {
            let mut para: Paragraph = tmpl.clone();
            para.runs = runs;
            para.props.bullet = Some(Bullet::None);
            para.props.margin_left = Some(0.0);
            para.props.indent = Some(0.0);
            para.props.space_before = None;
            para.props.space_after = None;
            para
        })
        .collect();
    sh.text = Some(body);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 2000.0, 600.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

#[test]
fn symbol_run_keeps_the_plain_line_height() {
    let l = lay(vec![vec![run("Abc ", "Arial", 24.0), run("p", "Symbol", 24.0)], vec![run("Abc", "Arial", 24.0)]]);
    let (a, b) = (&l.lines[0], &l.lines[1]);
    // The body's line spacing scales both lines alike: compare with the Arial-only line.
    assert!((a.bottom - a.top - (b.bottom - b.top)).abs() < 0.01, "mixed line height {} vs plain {}", a.bottom - a.top, b.bottom - b.top);
    assert!(((a.baseline - a.top) - (b.baseline - b.top)).abs() < 0.01, "baseline {} vs {}", a.baseline - a.top, b.baseline - b.top);
}

#[test]
fn wingdings_run_keeps_the_plain_line_height() {
    let l = lay(vec![vec![run("Abc ", "Arial", 24.0), run("l", "Wingdings", 24.0)], vec![run("Abc", "Arial", 24.0)]]);
    let (a, b) = (&l.lines[0], &l.lines[1]);
    // The body's line spacing scales both lines alike: compare with the Arial-only line.
    assert!((a.bottom - a.top - (b.bottom - b.top)).abs() < 0.01, "mixed line height {} vs plain {}", a.bottom - a.top, b.bottom - b.top);
    assert!(((a.baseline - a.top) - (b.baseline - b.top)).abs() < 0.01, "baseline {} vs {}", a.baseline - a.top, b.baseline - b.top);
}

#[test]
fn guard_bigger_symbol_run_still_grows_the_line() {
    let l = lay(vec![vec![run("Abc ", "Arial", 24.0), run("p", "Symbol", 36.0)], vec![run("Abc", "Arial", 24.0)]]);
    let (a, b) = (&l.lines[0], &l.lines[1]);
    let plain = b.bottom - b.top;
    assert!((a.bottom - a.top - plain * 36.0 / 24.0).abs() < 0.01, "line height {} vs {}", a.bottom - a.top, plain * 1.5);
}

#[test]
fn guard_symbol_only_line_keeps_its_pitch() {
    let l = lay(vec![vec![run("pqr", "Symbol", 24.0)], vec![run("Abc", "Arial", 24.0)]]);
    let (a, b) = (&l.lines[0], &l.lines[1]);
    assert!((a.bottom - a.top - (b.bottom - b.top)).abs() < 0.01, "line height {} vs {}", a.bottom - a.top, b.bottom - b.top);
}

#[test]
fn absent_symbol_run_uses_measured_mu_advance() {
    // U+F06D is Symbol's mu code. The shaped substitute remains the same glyph, but its cell
    // uses Symbol's measured 0.576 em advance when the Symbol face is absent.
    let l = lay(vec![vec![run("\u{f06d}", "Symbol", 24.0)]]);
    let advance = (l.lines[0].caret_x[1] - l.lines[0].caret_x[0]).abs();
    assert!((advance - 24.0 * 0.576).abs() < 24.0e-6, "advance {advance}");

    // The same code in Wingdings is not governed by Symbol's table.
    let wingdings = lay(vec![vec![run("\u{f06d}", "Wingdings", 24.0)]]);
    let wingdings_advance = (wingdings.lines[0].caret_x[1] - wingdings.lines[0].caret_x[0]).abs();
    assert!((wingdings_advance - advance).abs() > 24.0e-6, "Wingdings advance {wingdings_advance}");
}
