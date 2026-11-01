use deckcraft_model::{Master, PhType, Placeholder, Shape, Xfrm, text::TextBody};

fn shape(kind: Option<PhType>, text: &str, xfrm: Option<Xfrm>) -> Shape {
    Shape { ph: kind.map(|kind| Placeholder { kind, ..Default::default() }), text: Some(TextBody::from_text(text)), xfrm, ..Default::default() }
}

#[test]
fn notes_page_places_overrides_and_extra_text_only() {
    let pres = deckcraft_model::defaults::new_presentation(None);
    let mut slide = pres.slides[0].as_ref().clone();
    let footer_rect = Xfrm::new(30.0, 700.0, 250.0, 40.0);
    let master = Master {
        shapes: vec![
            shape(Some(PhType::Header), "Master header", Some(Xfrm::new(10.0, 10.0, 250.0, 40.0))),
            shape(Some(PhType::Footer), "Master footer", Some(footer_rect)),
            shape(Some(PhType::SlideNum), "<#>", Some(Xfrm::new(400.0, 700.0, 100.0, 40.0))),
        ],
        ..Default::default()
    };
    let mut hidden = shape(None, "Hidden", Some(footer_rect));
    hidden.hidden = true;
    slide.notes_shapes = vec![
        shape(Some(PhType::Header), "   ", None),
        shape(Some(PhType::Footer), "Board draft", None),
        shape(Some(PhType::SlideNum), "999", None),
        shape(None, "See appendix B", Some(Xfrm::new(50.0, 600.0, 300.0, 40.0))),
        shape(Some(PhType::Body), "Notes body", Some(footer_rect)),
        shape(Some(PhType::SlideImage), "Slide image", Some(footer_rect)),
        shape(None, "No position", None),
        hidden,
    ];
    let placed = deckcraft_render::place_notes_page_texts(&pres, &master, &slide, 7);
    assert_eq!(placed.iter().map(|p| p.body.text()).collect::<Vec<_>>(), ["Board draft", "7", "See appendix B"]);
    assert_eq!(placed[0].transform * kurbo::Point::ORIGIN, kurbo::Point::new(30.0, 700.0));
    assert_eq!(placed[2].transform * kurbo::Point::ORIGIN, kurbo::Point::new(50.0, 600.0));
}
