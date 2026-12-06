//! Text units (words, letters) animated one after another: a unit's state applies to its glyphs only,
//! and never moves the others.

use super::{Image, ParaState, RenderOpts, ShapeState, render_slide};
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

fn deck(text: &str) -> Presentation {
    let mut t = TextBody::from_text(text);
    for r in &mut t.paragraphs[0].runs {
        r.props.size = Some(80.0);
    }
    let sh = Shape { id: ShapeId(1), xfrm: Some(Xfrm::new(40.0, 40.0, 600.0, 200.0)), text_box: true, text: Some(t), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn render(text: &str, units: Vec<((usize, usize, usize), ParaState)>) -> Image {
    let p = deck(text);
    let st = move |_: ShapeId| ShapeState { units: units.clone(), ..Default::default() };
    render_slide(&p, 0, &RenderOpts { scale: 1.0, state: Some(&st), ..Default::default() })
}

/// Columns holding ink.
fn ink_columns(img: &Image) -> Vec<u32> {
    (0..img.width).filter(|&x| (0..img.height).any(|y| img.pixel(x, y)[0] < 200)).collect()
}

const HIDDEN: ParaState = ParaState { visible: false, opacity: 1.0, offset: deckcraft_geom::Vec2::ZERO, text_desaturation: 0.0 };

#[test]
fn a_hidden_letter_is_not_drawn_and_the_others_stay_in_place() {
    let one = ink_columns(&render("H", vec![]));
    let both = ink_columns(&render("HM", vec![]));
    assert!(!one.is_empty() && both.len() > one.len(), "{} vs {}", one.len(), both.len());
    // The second letter hidden: exactly the one-letter line.
    let second_hidden = ink_columns(&render("HM", vec![((0, 0, 1), ParaState::default()), ((0, 1, 2), HIDDEN)]));
    assert_eq!(second_hidden, one);
    // The first letter hidden: the second stays where it was, right of the first.
    let first_hidden = ink_columns(&render("HM", vec![((0, 0, 1), HIDDEN)]));
    assert!(!first_hidden.is_empty());
    assert!(first_hidden.iter().all(|x| both.contains(x)));
    assert!(first_hidden.first() > one.last(), "{first_hidden:?} vs {one:?}");
}

#[test]
fn a_unit_fades_and_moves_on_its_own() {
    let one = ink_columns(&render("H", vec![]));
    let moved = ParaState { visible: true, opacity: 1.0, offset: deckcraft_geom::Vec2::new(300.0, 0.0), text_desaturation: 0.0 };
    let img = render("HM", vec![((0, 0, 1), moved), ((0, 1, 2), HIDDEN)]);
    let cols = ink_columns(&img);
    assert_eq!(cols.first().map(|x| x - 300), one.first().copied(), "the letter moved 300 pt right");
    // Half opacity: lighter ink than fully drawn.
    let darkest = |img: &Image| (0..img.width).flat_map(|x| (0..img.height).map(move |y| (x, y))).map(|(x, y)| img.pixel(x, y)[0]).min();
    let half = render("H", vec![((0, 0, 1), ParaState { opacity: 0.5, ..Default::default() })]);
    assert!(darkest(&half) > darkest(&render("H", vec![])));
}
