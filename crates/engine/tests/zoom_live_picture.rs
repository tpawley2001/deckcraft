//! A zoom's picture follows its target slide: editing the slide changes the tile on the zoom
//! slide and the picture saved for older readers, unless the user chose the picture
//! (`imageType="cover"`).

use deckcraft_engine::Session;
use deckcraft_model::{Presentation, ShapeKind};
use serde_json::json;

/// Two slides, the second red, and a slide zoom to it on the first.
fn zoomed() -> Session {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).expect("slide.new");
    s.execute("design.background", &json!({"index": 1, "color": "#FF0000"})).expect("red");
    s.execute("slide.go", &json!({"index": 0})).expect("slide.go");
    s.execute("insert.zoom", &json!({"kind": "slide", "slides": [1]})).expect("insert.zoom");
    s
}

fn doc(s: &Session) -> Presentation {
    (*s.doc().expect("doc").doc).clone()
}

fn turn_blue(s: &mut Session) {
    s.execute("design.background", &json!({"index": 1, "color": "#0000FF"})).expect("blue");
}

/// The zoom tile's centre on the rendered slide 1.
fn tile_centre(doc: &Presentation) -> [u8; 4] {
    let z = doc.slides[0].shapes.iter().find(|sh| sh.zoom.is_some()).expect("a zoom");
    let x = z.xfrm.expect("placed");
    let img = deckcraft_render::render_slide(doc, 0, &deckcraft_render::RenderOpts::default());
    let px = img.to_straight();
    let (cx, cy) = ((x.x + x.w / 2.0) as usize, (x.y + x.h / 2.0) as usize);
    let i = (cy * img.width as usize + cx) * 4;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn set_cover(s: &mut Session) {
    let mut d = doc(s);
    let slide = std::sync::Arc::make_mut(&mut d.slides[0]);
    let z = slide.shapes.iter_mut().find_map(|sh| sh.zoom.as_mut()).expect("a zoom");
    z.attrs.push(("imageType".into(), "cover".into()));
    s.doc_mut().expect("doc").doc = std::sync::Arc::new(d);
}

#[test]
fn the_tile_shows_the_target_slide_as_it_is_now() {
    let mut s = zoomed();
    turn_blue(&mut s);
    let [r, _, b, _] = tile_centre(&doc(&s));
    assert!(b > 200 && r < 60, "the tile shows the blue slide: {r} {b}");
}

#[test]
fn a_chosen_picture_stays_as_it_is() {
    let mut s = zoomed();
    set_cover(&mut s);
    turn_blue(&mut s);
    let [r, _, b, _] = tile_centre(&doc(&s));
    assert!(r > 200 && b < 60, "the tile keeps its own (red) picture: {r} {b}");
}

#[test]
fn a_zoom_to_a_deleted_slide_draws_its_stored_picture() {
    let mut s = zoomed();
    let mut d = doc(&s);
    d.slides.remove(1);
    s.doc_mut().expect("doc").doc = std::sync::Arc::new(d);
    let [r, _, b, _] = tile_centre(&doc(&s));
    assert!(r > 200 && b < 60, "the stored (red) picture: {r} {b}");
}

fn zoom_picture_centre(doc: &Presentation) -> [u8; 4] {
    let z = doc.slides[0].shapes.iter().find(|sh| sh.zoom.is_some()).expect("still a zoom");
    let ShapeKind::Picture { fill } = &z.kind else { panic!("a picture") };
    let item = doc.media(fill.media).expect("its picture");
    let img = image::load_from_memory(&item.data).expect("a picture file").to_rgba8();
    img.get_pixel(img.width() / 2, img.height() / 2).0
}

#[test]
fn the_saved_picture_is_the_target_slide_as_it_is_now() {
    let mut s = zoomed();
    let mut d = doc(&s);
    let slide = std::sync::Arc::make_mut(&mut d.slides[0]);
    let z = slide.shapes.iter_mut().find_map(|sh| sh.zoom.as_mut()).expect("a zoom");
    z.attrs.push(("imageType".into(), "preview".into()));
    z.attrs.push(("showBg".into(), "0".into()));
    z.transition_ms = 1500;
    s.doc_mut().expect("doc").doc = std::sync::Arc::new(d);
    turn_blue(&mut s);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&doc(&s), "pptx").expect("save");
    let back = deckcraft_pptx::import(&bytes).expect("reopen");
    let [r, _, b, _] = zoom_picture_centre(&back);
    assert!(b > 200 && r < 60, "the saved picture is blue: {r} {b}");
    let z = back.slides[0].shapes.iter().find_map(|sh| sh.zoom.as_ref()).expect("still a zoom");
    let attr = |k: &str| z.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(attr("imageType"), Some("preview"));
    assert_eq!(attr("showBg"), Some("0"));
    assert_eq!(z.transition_ms, 1500);
}

#[test]
fn a_chosen_picture_is_saved_as_it_is() {
    let mut s = zoomed();
    set_cover(&mut s);
    turn_blue(&mut s);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&doc(&s), "pptx").expect("save");
    let back = deckcraft_pptx::import(&bytes).expect("reopen");
    let [r, _, b, _] = zoom_picture_centre(&back);
    assert!(r > 200 && b < 60, "the chosen (red) picture: {r} {b}");
    let z = back.slides[0].shapes.iter().find_map(|sh| sh.zoom.as_ref()).expect("still a zoom");
    assert!(z.attrs.iter().any(|(k, v)| k == "imageType" && v == "cover"));
}
