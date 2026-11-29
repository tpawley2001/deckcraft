//! Clicking a zoom tile in the slide show zooms into its slide over the zoom's transition
//! duration; with no duration it jumps at once.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use deckcraft_model::text::Action;

/// Two slides, a zoom tile on the first jumping to the second over `ms` milliseconds.
fn zoom_deck(ms: u32) -> (Presentation, Hyperlink) {
    let mut doc = Presentation {
        slides: vec![
            std::sync::Arc::new(deckcraft_model::Slide { id: deckcraft_model::SlideId(7001), ..Default::default() }),
            std::sync::Arc::new(deckcraft_model::Slide { id: deckcraft_model::SlideId(7002), ..Default::default() }),
        ],
        ..Default::default()
    };
    let link = Hyperlink {
        action: Action::Slide { slide: deckcraft_model::SlideId(7002) },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    };
    let tile = deckcraft_model::Shape {
        id: ShapeId(9),
        xfrm: Some(deckcraft_geom::Xfrm::new(100.0, 100.0, 200.0, 112.5)),
        kind: deckcraft_model::ShapeKind::Picture { fill: Default::default() },
        click: Some(link.clone()),
        zoom: Some(deckcraft_model::Zoom { target: deckcraft_model::SlideId(7002), transition_ms: ms, ..Default::default() }),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut doc.slides[0]).shapes.push(tile);
    (doc, link)
}

/// The show clicks the tile at time 0.
fn click_tile(ms: u32) -> (Show, Presentation) {
    let (doc, link) = zoom_deck(ms);
    let mut show = Show::new(&doc, 0, false, false);
    let LinkJump::Show(a) = show.state.follow_link(&doc, &link, None) else { panic!("the tile jumps") };
    show.arm_zoom(&doc, 0, Some(ShapeId(9)), &Click::Show(a));
    assert!(show.apply(a, &doc, 0.0));
    (show, doc)
}

#[test]
fn a_zoom_without_a_duration_jumps_at_once() {
    let (show, _) = click_tile(0);
    assert!(!show.zooming());
    assert_eq!(show.shown_slide(), 1);
}

#[test]
fn a_zoom_plays_over_its_duration_then_shows_its_slide() {
    let (mut show, doc) = click_tile(1000);
    assert!(show.land_zoom(&doc, 0.5, false));
    assert!(show.zooming(), "still zooming half way");
    assert_eq!(show.shown_slide(), 0, "the zoom slide stays on screen under the zoom");
    assert!(show.land_zoom(&doc, 1.0, false));
    assert!(!show.zooming());
    assert_eq!(show.shown_slide(), 1);
}

#[test]
fn a_click_during_the_zoom_ends_it_at_once() {
    let (mut show, doc) = click_tile(1000);
    assert!(show.land_zoom(&doc, 0.2, true));
    assert!(!show.zooming());
    assert_eq!(show.shown_slide(), 1);
}
