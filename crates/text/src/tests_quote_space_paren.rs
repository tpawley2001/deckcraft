//! A closing quotation mark followed by spaces does not glue an opening bracket to it (UAX #14
//! 15.1 LB15a/LB15b; the 15.0 rule `QU SP* × OP` did). PowerPoint's PDF export of a legacy deck
//! puts "(Nassif: 3246A)" whole on its own line after `“Workforce Resiliency”` + spaces; we drew
//! "(N" at the end of the line and "assif: 3246A)" on the next (emergency character break).

use super::breaking::break_opportunities;
use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::{Align, BodyProps, Paragraph, Run};
use deckcraft_model::{LayoutType, Presentation, Xfrm};

/// Whether a line may start at the first `needle` char of `text`.
fn may_start_at(text: &str, needle: char) -> bool {
    let i = text.chars().position(|c| c == needle).expect("needle in text");
    break_opportunities(text, false).0[i]
}

#[test]
fn closing_curly_quote_spaces_then_paren_may_break() {
    assert!(may_start_at("\u{201C}Workforce Resiliency\u{201D}   (Nassif: 3246A)", '('));
}

#[test]
fn ascii_quote_spaces_then_paren_may_break() {
    assert!(may_start_at("say \"hi\"  (x)", '('));
}

#[test]
fn right_single_quote_spaces_then_bracket_may_break() {
    assert!(may_start_at("it\u{2019}s \u{2019}  [x]", '['));
}

#[test]
fn opening_quote_spaces_then_paren_stays_together() {
    // LB15a: no break after an opening (Pi) quote and its spaces.
    assert!(!may_start_at("\u{201C}  (x)", '('));
}

#[test]
fn unchanged_cases() {
    assert!(may_start_at("word  (x)", '('));
    assert!(!may_start_at("\u{201C}a\u{201D}(b)", '('));
}

fn lay(text: &str, w: f64) -> (TextLayout, Vec<char>) {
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
    let mut para = Paragraph { runs: vec![Run::new(text)], ..Default::default() };
    para.props.align = Some(Align::Left);
    para.props.indent = Some(0.0);
    para.props.margin_left = Some(0.0);
    para.props.bullet = Some(deckcraft_model::text::Bullet::None);
    for r in &mut para.runs {
        r.props.size = Some(10.0);
        r.props.font = Some("Arial".into());
    }
    tb.paragraphs = vec![para];
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    (layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts), text.chars().collect())
}

#[test]
fn bracketed_word_after_closing_quote_wraps_whole() {
    let text = format!("\u{201C}Workforce Resiliency\u{201D}{}(Nassif: 3246A)", " ".repeat(19));
    let (l, chars) = lay(&text, 115.0);
    let paren = chars.iter().position(|&c| c == '(').unwrap();
    for line in l.lines.iter().skip(1) {
        let s = line.start;
        assert!(
            s == 0 || chars[s - 1] == ' ' || !chars[s - 1].is_alphanumeric() || !chars.get(s).is_some_and(|c| c.is_alphanumeric()),
            "a line starts inside a word at char {s}: {:?}",
            chars[s.saturating_sub(3)..(s + 3).min(chars.len())].iter().collect::<String>()
        );
    }
    assert!(
        l.lines.iter().any(|line| line.start == paren),
        "no line starts at the '(' (line starts: {:?})",
        l.lines.iter().map(|x| x.start).collect::<Vec<_>>()
    );
}
