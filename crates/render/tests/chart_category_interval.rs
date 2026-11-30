//! A text category axis' label interval (`c:tickLblSkip`, ECMA-376 Part 1 §21.2.2.208, applied as
//! [MS-OI29500] describes): `n` labels categories 0, n, 2n, ... only; with none every label is drawn.

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::place_slide;

const CATS: [&str; 6] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];

fn deck(skip: Option<u32>) -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = CATS.iter().map(|s| (*s).to_string()).collect();
    for s in &mut c.series {
        s.values = (0..CATS.len()).map(|i| Some(i as f64 + 1.0)).collect();
    }
    c.title = None;
    c.legend = None;
    c.cat_label_skip = skip;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(60.0, 60.0, 600.0, 320.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

/// The category names drawn on slide 0, in drawing order.
fn drawn_categories(p: &Presentation) -> Vec<String> {
    place_slide(p, 0).texts.iter().map(|t| t.body.text().trim().to_string()).filter(|s| CATS.contains(&s.as_str())).collect()
}

#[test]
fn label_interval_draws_every_nth_category_from_the_first() {
    let mut every_other = drawn_categories(&deck(Some(2)));
    every_other.sort();
    assert_eq!(every_other, ["Jan", "Mar", "May"]);
    assert_eq!(drawn_categories(&deck(None)).len(), CATS.len());
    assert_eq!(drawn_categories(&deck(Some(1))).len(), CATS.len());
}
