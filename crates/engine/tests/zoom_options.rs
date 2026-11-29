//! Zoom options on a selected zoom (`zoom.options`): Zoom Background, Change Image / Reset Image,
//! Return to Zoom and Duration, as on PowerPoint's Zoom tab.

use deckcraft_engine::Session;
use deckcraft_model::{Presentation, Shape};
use serde_json::json;

/// Two slides: the first white, the second red with no shapes; a slide zoom to slide 2 sits on
/// slide 1 and is selected.
fn zoomed() -> Session {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).expect("slide.new");
    s.execute("design.background", &json!({"index": 0, "color": "#FFFFFF"})).expect("white");
    s.execute("design.background", &json!({"index": 1, "color": "#FF0000"})).expect("red");
    s.execute("slide.go", &json!({"index": 0})).expect("slide.go");
    s.execute("insert.zoom", &json!({"kind": "slide", "slides": [1]})).expect("insert.zoom");
    s
}

fn doc(s: &Session) -> Presentation {
    (*s.doc().expect("doc").doc).clone()
}

fn zoom_shape(d: &Presentation) -> Shape {
    d.slides[0].shapes.iter().find(|sh| sh.zoom.is_some()).expect("a zoom").clone()
}

fn attr(sh: &Shape, key: &str) -> Option<String> {
    sh.zoom.as_ref().and_then(|z| z.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
}

/// The zoom tile's centre on the rendered slide 1 (RGBA).
fn tile_centre(d: &Presentation) -> [u8; 4] {
    let x = zoom_shape(d).xfrm.expect("placed");
    let img = deckcraft_render::render_slide(d, 0, &deckcraft_render::RenderOpts::default());
    let px = img.to_straight();
    let (cx, cy) = ((x.x + x.w / 2.0) as usize, (x.y + x.h / 2.0) as usize);
    let i = (cy * img.width as usize + cx) * 4;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("deckcraft-zoom-options-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join(name)
}

/// A PNG file of one solid colour, made by exporting a blank slide of that colour from another deck.
fn solid_png(name: &str, color: &str) -> std::path::PathBuf {
    let mut other = Session::with_new();
    other.execute("design.background", &json!({"index": 0, "color": color})).expect("colour");
    let path = temp(name);
    other.execute("file.export", &json!({"path": path.to_str().unwrap(), "format": "png", "slide": 0})).expect("export png");
    assert!(path.exists(), "the png was written");
    path
}

#[test]
fn zoom_background_on_shows_the_slide_behind_and_writes_show_bg_0() {
    let mut s = zoomed();
    let [r, g, b, _] = tile_centre(&doc(&s));
    assert!(r > 200 && g < 60 && b < 60, "before: the tile shows the red target background: {r} {g} {b}");
    s.execute("zoom.options", &json!({"background": true})).expect("zoom background on");
    let d = doc(&s);
    assert_eq!(attr(&zoom_shape(&d), "showBg").as_deref(), Some("0"));
    let [r, g, b, _] = tile_centre(&d);
    assert!(r > 200 && g > 200 && b > 200, "the white slide behind shows through the tile: {r} {g} {b}");
}

#[test]
fn zoom_background_off_brings_the_target_background_back() {
    let mut s = zoomed();
    s.execute("zoom.options", &json!({"background": true})).expect("on");
    s.execute("zoom.options", &json!({"background": false})).expect("off");
    let d = doc(&s);
    assert_ne!(attr(&zoom_shape(&d), "showBg").as_deref(), Some("0"));
    let [r, g, b, _] = tile_centre(&d);
    assert!(r > 200 && g < 60 && b < 60, "the red background is back: {r} {g} {b}");
}

#[test]
fn change_image_shows_the_chosen_picture_and_stops_following_the_slide() {
    let mut s = zoomed();
    let png = solid_png("blue.png", "#0000FF");
    s.execute("zoom.options", &json!({"image": png.to_str().unwrap()})).expect("change image");
    assert_eq!(attr(&zoom_shape(&doc(&s)), "imageType").as_deref(), Some("cover"));
    // The target turns green; the tile keeps the blue picture.
    s.execute("design.background", &json!({"index": 1, "color": "#00FF00"})).expect("green");
    let [r, g, b, _] = tile_centre(&doc(&s));
    assert!(b > 200 && r < 60 && g < 60, "the tile shows the chosen blue picture: {r} {g} {b}");
}

#[test]
fn reset_image_follows_the_target_slide_again() {
    let mut s = zoomed();
    let png = solid_png("blue2.png", "#0000FF");
    s.execute("zoom.options", &json!({"image": png.to_str().unwrap()})).expect("change image");
    s.execute("zoom.options", &json!({"resetImage": true})).expect("reset image");
    assert_ne!(attr(&zoom_shape(&doc(&s)), "imageType").as_deref(), Some("cover"));
    s.execute("design.background", &json!({"index": 1, "color": "#00FF00"})).expect("green");
    let [r, g, b, _] = tile_centre(&doc(&s));
    assert!(g > 200 && r < 60 && b < 60, "the tile follows the green slide: {r} {g} {b}");
}

#[test]
fn an_unreadable_image_changes_nothing() {
    let mut s = zoomed();
    let before = zoom_shape(&doc(&s));
    let missing = temp("no-such-picture.png");
    assert!(s.execute("zoom.options", &json!({"image": missing.to_str().unwrap()})).is_err());
    assert_eq!(zoom_shape(&doc(&s)), before);
}

#[test]
fn return_to_zoom_and_duration_set_the_link_and_the_transition() {
    let mut s = zoomed();
    let target = doc(&s).slides[1].id;
    // A slide zoom starts without Return to Zoom.
    assert!(zoom_shape(&doc(&s)).click.as_ref().is_none_or(|l| l.zoom_return.is_none()));
    s.execute("zoom.options", &json!({"returnToZoom": true, "durationMs": 2500})).expect("options");
    let sh = zoom_shape(&doc(&s));
    assert_eq!(sh.click.as_ref().and_then(|l| l.zoom_return), Some(target));
    assert_eq!(sh.zoom.as_ref().map(|z| z.transition_ms), Some(2500));
    s.execute("zoom.options", &json!({"returnToZoom": false, "durationMs": 100_000})).expect("options off");
    let sh = zoom_shape(&doc(&s));
    assert_eq!(sh.click.as_ref().and_then(|l| l.zoom_return), None);
    assert_eq!(sh.zoom.as_ref().map(|z| z.transition_ms), Some(59_000), "Duration stops at 59 s");
}

#[test]
fn options_need_a_selected_zoom() {
    let mut s = zoomed();
    s.execute("slide.go", &json!({"index": 1})).expect("slide.go");
    assert!(s.execute("zoom.options", &json!({"background": true})).is_err());
}

#[test]
fn zoom_background_and_a_chosen_picture_survive_save_and_reopen() {
    let mut s = zoomed();
    let png = solid_png("blue3.png", "#0000FF");
    s.execute("zoom.options", &json!({"background": true, "image": png.to_str().unwrap()})).expect("options");
    let path = temp("zoom-options.pptx");
    s.execute("file.save", &json!({"path": path.to_str().unwrap()})).expect("save");
    let mut t = Session::with_new();
    t.execute("file.open", &json!({"path": path.to_str().unwrap()})).expect("open");
    let sh = zoom_shape(&doc(&t));
    assert_eq!(attr(&sh, "showBg").as_deref(), Some("0"));
    assert_eq!(attr(&sh, "imageType").as_deref(), Some("cover"));
}
