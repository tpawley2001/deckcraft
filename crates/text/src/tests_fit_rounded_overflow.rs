//! A line whose rounded advances ([`super::breaking`]: each glyph advance rounded to 1/8 pt, the
//! 1/576-inch layout unit) run past the line's width wraps, even by a fraction of a point. Measured
//! from PowerPoint's PDF export of a legacy deck: "There are more than 160 large natural gas
//! pipeline systems in the U.S." in 20 pt bold Times New Roman, on a 597.125 pt line (text box
//! 648 pt wide, 7.25 pt insets, 36.375 pt left margin) wraps "U.S." to the second line. PowerPoint's
//! own glyph positions put the end of "U.S." at about 0.12 pt past the line; our exact advances put
//! it 0.64 pt past. Font-independent checks: widths come from the face our layout picked.

use super::{Ctx, NoFields, Opts, Rect, Shape, TextBody, TextLayout, layout};
use deckcraft_model::defaults;
use deckcraft_model::text::BodyProps;
use deckcraft_model::{LayoutType, Presentation, Xfrm};

const TEXT: &str = "There are more than 160 large natural gas pipeline systems in the U.S.";
const SIZE: f64 = 20.0;
/// The measured line width (pt) of the PowerPoint case.
const LINE: f64 = 597.125;

fn setup(w: f64) -> (Presentation, Shape) {
    let mut p = Presentation::default();
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).unwrap();
    let mut s = defaults::new_slide(&mut p, lay).expect("slide");
    let mut sh = s.shapes.remove(1);
    sh.xfrm = Some(Xfrm::new(0.0, 0.0, w, 300.0));
    let mut tb = TextBody::from_text(TEXT);
    tb.body = BodyProps {
        inset_l: Some(0.0),
        inset_t: Some(0.0),
        inset_r: Some(0.0),
        inset_b: Some(0.0),
        wrap: Some(true),
        ..tb.body.clone()
    };
    for para in &mut tb.paragraphs {
        para.props.align = Some(deckcraft_model::text::Align::Left);
        para.props.indent = Some(0.0);
        para.props.margin_left = Some(0.0);
        para.props.bullet = Some(deckcraft_model::text::Bullet::None);
        for r in &mut para.runs {
            r.props.size = Some(SIZE);
            r.props.bold = Some(true);
            r.props.italic = Some(false);
            r.props.font = Some("Times New Roman".into());
            // The deck has kern="1200": pair kerning from 12 pt up, so on at 20 pt.
            r.props.kern = Some(12.0);
        }
    }
    sh.text = Some(tb);
    s.shapes = vec![sh.clone()];
    p.slides = vec![std::sync::Arc::new(s)];
    (p, sh)
}

fn lay(w: f64) -> TextLayout {
    let (p, sh) = setup(w);
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let opts = Opts { rect: Rect::new(0.0, 0.0, w, 300.0), fields: &NoFields, prompt_color: None, no_shrink: false };
    layout(&ctx, &sh, sh.text.as_ref().unwrap(), &opts)
}

fn line_texts(w: f64) -> Vec<String> {
    let l = lay(w);
    let chars: Vec<char> = TEXT.chars().collect();
    l.lines.iter().map(|ln| chars[ln.start.min(chars.len())..ln.end.min(chars.len())].iter().collect::<String>()).collect()
}

#[test]
fn the_measured_powerpoint_line_wraps_us() {
    let natural = lay(900.0).content_width;
    let lines = line_texts(LINE);
    assert_eq!(lines.len(), 2, "natural width {natural} pt on a {LINE} pt line: PowerPoint wraps \"U.S.\", got {lines:?}");
    assert_eq!(lines[1].trim(), "U.S.", "{lines:?}");
}

#[test]
fn a_line_one_point_wider_keeps_the_sentence_whole() {
    // PowerPoint's overflow is about 0.12 pt: one more point of room keeps everything on one line.
    let lines = line_texts(LINE + 1.0);
    assert_eq!(lines.len(), 1, "{lines:?}");
}
