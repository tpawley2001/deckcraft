//! Presenter View drives the laser pointer: its Laser button, and pointing at the current-slide
//! preview moves the audience window's dot.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::zoom::laser_dot;
use super::*;

fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
}

fn close(a: Option<Pos2>, b: Option<Pos2>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01,
        (None, None) => true,
        _ => false,
    }
}

#[test]
fn presenter_position_maps_to_the_audience_slide() {
    let srect = r(100.0, 50.0, 900.0, 500.0);
    let got = laser_dot(srect, r(0.0, 0.0, 1.0, 1.0), Some((0.5, 0.5)), Some(pos2(10.0, 10.0)));
    assert!(close(got, Some(pos2(500.0, 275.0))), "presenter point wins over the hover: {got:?}");
}

#[test]
fn without_a_presenter_point_the_hover_draws_the_dot() {
    let srect = r(100.0, 50.0, 900.0, 500.0);
    let got = laser_dot(srect, r(0.0, 0.0, 1.0, 1.0), None, Some(pos2(10.0, 10.0)));
    assert!(close(got, Some(pos2(10.0, 10.0))), "{got:?}");
}

#[test]
fn presenter_position_follows_the_zoomed_view() {
    let srect = r(100.0, 50.0, 900.0, 500.0);
    let zoomed = r(0.0, 0.5, 0.5, 1.0);
    let got = laser_dot(srect, zoomed, Some((0.25, 0.75)), None);
    assert!(close(got, Some(pos2(500.0, 275.0))), "{got:?}");
    let off = laser_dot(srect, zoomed, Some((0.9, 0.1)), Some(pos2(10.0, 10.0)));
    assert!(off.is_none(), "a point outside the zoomed area is not drawn: {off:?}");
}

#[test]
fn presenter_laser_button_and_preview_pointing() {
    use egui_kittest::kittest::Queryable;

    let mut session = deckcraft_engine::Session::with_new();
    session.execute("slide.new", &json!({})).unwrap();
    let doc = session.active().unwrap().doc.clone();
    let show = Show::new(&doc, 0, false, true);
    let mut harness = egui_kittest::Harness::builder().with_size(vec2(1100.0, 700.0)).build_ui_state(
        |ui, (doc, show, keep): &mut (std::sync::Arc<Presentation>, Show, bool)| {
            let now = ui.input(|i| i.time);
            presenter_window(ui.ctx(), show, doc, now, keep);
        },
        (doc, show, true),
    );
    harness.run_steps(2);
    harness.get_by_label("Laser").click();
    harness.run_steps(2);
    assert!(harness.state().1.laser, "the Laser button turns the laser on");
    assert!(harness.query_by_label("Laser on").is_some(), "and reads Laser on");
    // Well inside the current-slide preview (left 62% of the window, under the two button rows).
    harness.hover_at(pos2(300.0, 260.0));
    harness.run_steps(2);
    let at = harness.state().1.laser_at;
    let (x, y) = at.expect("pointing at the current slide sets the laser position");
    assert!((0.05..0.95).contains(&x) && (0.05..0.95).contains(&y), "{at:?}");
    // The notes side of the window is not the slide.
    harness.hover_at(pos2(1050.0, 660.0));
    harness.run_steps(2);
    assert_eq!(harness.state().1.laser_at, None, "pointing off the preview clears it");
    harness.hover_at(pos2(300.0, 260.0));
    harness.run_steps(2);
    harness.get_by_label("Laser on").click();
    harness.run_steps(2);
    assert!(!harness.state().1.laser, "Laser on turns it off");
    assert_eq!(harness.state().1.laser_at, None, "and clears the presenter position");
}
