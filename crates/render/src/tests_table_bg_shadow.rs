//! A table style's background (`a:tblBg`, ECMA-376 §20.1.4.2) may carry an effect besides its fill:
//! a theme effect style (`a:effectRef`, 1-based into `a:effectStyleLst`, 0 for none) or an effect
//! list given in place (`a:effect/a:effectLst`). Its outer shadow is cast once, from the whole
//! table. A table's own effect list (`a:tblPr/a:effectLst`) wins over the style's, even empty.
//! The theme's first effect style here is a 5 pt blur, 2 pt straight down, black at 43.137 %, as in
//! a measured "Themed Style 1" deck. Expected reds follow the shape-shadow rule (sigma = blur / 3)
//! from the cells' union, a table 36..684 x 126..486 pt at 1 px/pt. PowerPoint's PDF export of that
//! deck (72 dpi) reads 198 at x = 35, 242 at x = 686, 244 at y = 125, and 177 / 230 at y = 488 / 490:
//! its shadow sits up to about 1 px further out than the cells' union (most below the table).

use std::sync::Arc;

use deckcraft_color::{Rgba, SchemeSlot};
use deckcraft_model::ColorTransform;
use deckcraft_model::style::{ColorRef, Effects, Shadow};
use deckcraft_model::table::{TablePartStyle, TableStyleDef};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Table, Xfrm};

use crate::{RenderOpts, render_slide};

const STYLE: &str = "{3C2FFA5D-87B4-456A-9821-1D502468CF0F}";

fn shadow() -> Effects {
    Effects {
        outer_shadow: Some(Shadow {
            color: ColorRef::rgb(Rgba::BLACK).with(ColorTransform::Alpha(43_137)),
            blur: 5.0,
            dist: 2.0,
            dir: 90.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        }),
        ..Default::default()
    }
}

enum Bg {
    Ref(u32),
    None,
    Inline,
}

fn deck(bg: Bg, uses_style: bool, own: Option<Effects>) -> Presentation {
    let mut p = Presentation::default();
    p.slide_size.width = 720.0;
    p.slide_size.height = 540.0;
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.format.effects = vec![shadow(), Effects::default(), Effects::default()];
    }
    let accent1 = ColorRef::scheme(SchemeSlot::Accent1);
    let mut background = TablePartStyle { fill_ref: Some((2, accent1.clone())), ..Default::default() };
    match bg {
        Bg::Ref(idx) => background.effect_ref = Some((idx, accent1)),
        Bg::None => {}
        Bg::Inline => background.effects = Some(shadow()),
    }
    p.table_styles.push(TableStyleDef { id: STYLE.into(), name: "Themed Style 1".into(), background: Some(background), ..Default::default() });
    let mut t = Table::new(5, 5, 648.0, 72.0);
    t.style = if uses_style { STYLE.into() } else { "none".into() };
    t.effects = own.map(Box::new);
    let sh = Shape { id: ShapeId(700), xfrm: Some(Xfrm::new(36.0, 126.0, 648.0, 360.0)), kind: ShapeKind::Table(t), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn check(p: &Presentation, what: &str, samples: &[((u32, u32), u8)]) {
    let img = render_slide(p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    for &((x, y), want) in samples {
        let r = img.pixel(x, y)[0];
        assert!(r.abs_diff(want) <= 6, "{what}: red at ({x}, {y}) is {r} (expected {want})");
    }
}

#[test]
fn effect_ref_casts_the_theme_shadow_under_the_table() {
    check(
        &deck(Bg::Ref(1), true, None),
        "effectRef 1",
        &[((300, 486), 165), ((300, 488), 213), ((300, 490), 248), ((35, 300), 213), ((686, 300), 248), ((300, 495), 255), ((300, 125), 248)],
    );
}

#[test]
fn effect_ref_zero_or_missing_casts_nothing() {
    check(&deck(Bg::Ref(0), true, None), "effectRef 0", &[((300, 488), 255)]);
    check(&deck(Bg::None, true, None), "no effect", &[((300, 488), 255)]);
    // An index past the theme's list: no effect, no panic.
    check(&deck(Bg::Ref(9), true, None), "effectRef 9", &[((300, 488), 255)]);
}

#[test]
fn inline_effect_list_casts_its_shadow() {
    check(&deck(Bg::Inline, true, None), "inline effectLst", &[((300, 488), 213)]);
}

#[test]
fn a_table_not_using_the_style_casts_nothing() {
    check(&deck(Bg::Ref(1), false, None), "style off", &[((300, 488), 255)]);
}

#[test]
fn the_tables_own_effect_list_wins() {
    check(&deck(Bg::Ref(1), true, Some(Effects::default())), "empty tblPr effectLst", &[((300, 488), 255)]);
    check(&deck(Bg::None, true, Some(shadow())), "tblPr effectLst", &[((300, 488), 213)]);
}

#[test]
fn a_table_shadow_needs_filters() {
    let p = deck(Bg::Ref(1), true, None);
    assert!(crate::slide::needs_filters(&p, &p.slides[0]));
    let p = deck(Bg::Ref(0), true, None);
    assert!(!crate::slide::needs_filters(&p, &p.slides[0]));
}
