//! Text effect list replacement using a deck generated entirely from model values.
use std::sync::Arc;

use deckcraft_color::SchemeSlot;
use deckcraft_model::style::{ColorRef, Glow, Shadow};
use deckcraft_model::text::{LevelStyle, ListStyle, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{LayoutType, Shape, ShapeId, defaults, resolve};

#[test]
fn explicit_lists_replace_parent_effects_through_two_saves() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let empty = RunProps { effects_own: Some(true), ..Default::default() };
    let own =
        RunProps { effects_own: Some(true), glow: Some(Glow { color: ColorRef::scheme(SchemeSlot::Accent1), radius: 5.0 }), ..Default::default() };
    let shadow = Shadow {
        color: ColorRef::scheme(SchemeSlot::Tx1),
        blur: 3.0,
        dist: 3.0,
        dir: 45.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: "tl".into(),
        rotate_with_shape: false,
    };
    slide.shapes.push(Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        name: "Effect lists".into(),
        text: Some(TextBody {
            list_style: ListStyle {
                levels: vec![Some(LevelStyle {
                    run: RunProps { effects_own: Some(true), shadow: Some(shadow), soft_edge: Some(3.0), ..Default::default() },
                    ..Default::default()
                })],
                ..Default::default()
            },
            paragraphs: vec![
                Paragraph { runs: vec![Run::with("Empty", empty.clone()), Run::new("Inherited"), Run::with("Glow", own)], ..Default::default() },
                Paragraph { def_props: empty.clone(), end_props: empty, runs: vec![Run::new("Paragraph")], ..Default::default() },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    for _ in 0..2 {
        let bytes = deckcraft_pptx::export(&p).expect("export");
        p = deckcraft_pptx::import(&bytes).expect("import");
        let slide = p.slides.first().expect("slide");
        let shape = slide.shapes.iter().find(|s| s.name == "Effect lists").expect("shape");
        let text = shape.text.as_ref().expect("text");
        let para = &text.paragraphs[0];
        let ctx = resolve::Ctx::for_slide(&p, slide).expect("context");
        let nofx = resolve::run(&ctx, shape, para, &para.runs[0].props);
        assert_eq!(nofx.shadow, None);
        assert_eq!(nofx.soft_edge, None);
        assert_eq!(nofx.glow, None);
        assert_eq!(para.runs[0].props.effects_own, Some(true));
        let inherited = resolve::run(&ctx, shape, para, &para.runs[1].props);
        assert!(inherited.shadow.is_some());
        assert_eq!(inherited.soft_edge, Some(3.0));
        assert_eq!(para.runs[1].props.effects_own, None);
        let glow = resolve::run(&ctx, shape, para, &para.runs[2].props);
        assert_eq!(glow.shadow, None);
        assert_eq!(glow.soft_edge, None);
        assert_eq!(glow.glow.as_ref().expect("glow").radius, 5.0);
        let para = &text.paragraphs[1];
        assert_eq!(para.def_props.effects_own, Some(true));
        assert_eq!(para.end_props.effects_own, Some(true));
        let paragraph_run = resolve::run(&ctx, shape, para, &para.runs[0].props);
        assert_eq!(paragraph_run.shadow, None);
        assert_eq!(paragraph_run.soft_edge, None);
    }
}
