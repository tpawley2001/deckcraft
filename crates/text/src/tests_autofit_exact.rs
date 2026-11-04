//! Shrink on overflow (`normAutofit fontScale lnSpcReduction`) as PowerPoint draws it: exact line
//! spacing (`spcPts`) keeps its pitch, and each scaled run size is rounded to a whole point.
//! Expected values measured from PowerPoint's PDF exports of decks with saved shrink values.

use super::{AutoFit, Ctx, NoFields, Opts, Rect, Shape, Spacing, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const LONG: &str = "The Paragraphs and Rich Formatting portion of the framework stores text and related \
formatting information for a text body contained within a shape, broken down into three levels of \
precision, namely body, paragraph, and run formatting properties.";

fn setup(text: &str, size: f64, line: Option<Spacing>, fit: Option<AutoFit>) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut body = s.shapes.remove(1);
    body.xfrm = Some(Xfrm::new(0.0, 0.0, 400.0, 2000.0));
    let mut tb = TextBody::from_text(text);
    for para in &mut tb.paragraphs {
        para.props.line_spacing = line;
        for r in &mut para.runs {
            r.props.size = Some(size);
        }
    }
    tb.body.autofit = fit;
    body.text = Some(tb);
    s.shapes = vec![body.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, body)
}

fn lay(p: &Presentation, sh: &Shape) -> TextLayout {
    let ctx = Ctx::for_slide(p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, 400.0, 2000.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, sh, sh.text.as_ref().unwrap(), &opts)
}

fn shrink(scale: f64, reduce: f64) -> Option<AutoFit> {
    Some(AutoFit::Shrink { font_scale: Some(scale), line_reduction: reduce })
}

fn pitches(l: &TextLayout) -> Vec<f64> {
    l.lines.windows(2).map(|w| w[1].baseline - w[0].baseline).collect()
}

#[test]
fn exact_line_spacing_is_not_reduced() {
    // PowerPoint: fontScale 85 %, lnSpcReduction 10 %; spcPts 2000 -> 20.0 pt pitch, 3000 -> 30.0 pt.
    for (pts, size) in [(20.0, 20.0), (30.0, 16.0)] {
        let (p, sh) = setup(LONG, size, Some(Spacing::Pts(pts)), shrink(0.85, 0.1));
        let l = lay(&p, &sh);
        assert_eq!((l.font_scale, l.line_reduction), (0.85, 0.1));
        let ps = pitches(&l);
        assert!(ps.len() >= 2, "need wrapped lines, got {} lines", l.lines.len());
        for d in ps {
            assert!((d - pts).abs() < 0.05, "spcPts {pts}: pitch {d}, want {pts}");
        }
    }
}

#[test]
fn percentage_line_spacing_is_still_reduced() {
    // Guard: spcPct 100 % with a 20 % reduction is drawn at 80 % of the 100 % pitch (both at the
    // same font scale, so only the reduction differs).
    let (p, sh) = setup(LONG, 20.0, Some(Spacing::Pct(1.0)), shrink(0.85, 0.0));
    let full = pitches(&lay(&p, &sh))[0];
    let (p, sh) = setup(LONG, 20.0, Some(Spacing::Pct(1.0)), shrink(0.85, 0.2));
    let reduced = pitches(&lay(&p, &sh))[0];
    assert!((reduced / full - 0.8).abs() < 0.01, "full {full} reduced {reduced}");
}

#[test]
fn scaled_sizes_round_to_whole_points() {
    // (run size, fontScale, PowerPoint's drawn size) from nine corpus decks' PDFs.
    for (size, scale, want) in [
        (14.0, 0.775, 11.0),
        (24.0, 0.925, 22.0),
        (20.0, 0.85, 17.0),
        (16.0, 0.85, 14.0),
        (28.0, 0.85, 24.0),
        (36.0, 0.9, 32.0),
        (47.0, 0.775, 36.0),
        (44.0, 0.85, 37.0),
        (44.0, 0.775, 34.0),
        (44.0, 0.625, 28.0),
        (28.0, 0.925, 26.0),
    ] {
        let (p, sh) = setup("Short text", size, None, shrink(scale, 0.0));
        let l = lay(&p, &sh);
        assert_eq!(l.font_scale, scale);
        let r = l.runs.iter().find(|r| !r.glyphs.is_empty()).expect("a run");
        assert!((r.size - want).abs() < 1e-6, "{size} pt x {scale}: drawn {} pt, PowerPoint {want} pt", r.size);
    }
}

#[test]
fn unscaled_sizes_are_not_rounded() {
    let (p, sh) = setup("Short text", 10.5, None, None);
    let l = lay(&p, &sh);
    let r = l.runs.iter().find(|r| !r.glyphs.is_empty()).expect("a run");
    assert!((r.size - 10.5).abs() < 1e-6, "drawn {} pt", r.size);
}

#[test]
fn bullets_take_the_rounded_text_size() {
    // A bullet follows its text: `buSzPct` is a percentage of the drawn (rounded) size, and
    // `buSzPts` is scaled and rounded like a run.
    for (pct, pts, want) in [(None, None, 17.0), (Some(1.5), None, 26.0), (None, Some(20.0), 17.0)] {
        let (p, mut sh) = setup("One", 20.0, None, shrink(0.85, 0.0));
        let para = &mut sh.text.as_mut().unwrap().paragraphs[0];
        para.props.bullet = Some(super::Bullet::Char { char: "\u{2022}".into() });
        para.props.bullet_size = pct;
        para.props.bullet_size_points = pts;
        let l = lay(&p, &sh);
        let bullet = l.runs.iter().find(|r| r.chars == (0, 0)).expect("bullet run");
        assert!((bullet.size - want).abs() < 1e-6, "{pct:?} {pts:?}: bullet {} pt, want {want}", bullet.size);
    }
}

#[test]
fn shrink_search_lands_on_a_scale_that_fits() {
    // Sizes round to whole points under shrink, so the height steps with the scale: the search
    // still returns a layout that fits.
    for (size, h) in [(20.0, 120.0), (16.0, 100.0), (28.0, 160.0), (14.0, 80.0)] {
        let (p, sh) = setup(LONG, size, None, shrink(1.0, 0.0));
        let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
        let opts = Opts { rect: Rect::new(0.0, 0.0, 400.0, h), fields: &NoFields, prompt_color: None, no_shrink: false };
        let l = layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts);
        assert!(l.font_scale < 1.0, "{size} pt: scale {}", l.font_scale);
        assert!(!l.overflow, "{size} pt: scale {} overflows", l.font_scale);
    }
}
