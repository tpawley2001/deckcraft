//! A picture's saturation set in Format Picture (`PictureAdjust::saturation`) is written as
//! `a14:saturation` in the blip's `a14:imgLayer` and read back, with and without an artistic
//! effect in the same layer (from storytold/deckcraft#1990).

use std::io::Cursor;
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::style::{Artistic, PictureAdjust, PictureFill};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Slide, defaults};

fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
    let mut out = Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).expect("png");
    out.into_inner()
}

fn shape(p: &mut Presentation, name: &str, x: f64, y: f64, w: f64, h: f64) -> Shape {
    Shape { id: ShapeId(p.alloc_id().expect("id")), name: name.into(), xfrm: Some(Xfrm::new(x, y, w, h)), ..Default::default() }
}

fn round(p: &Presentation) -> Presentation {
    let bytes = deckcraft_pptx::export(p).expect("export");
    deckcraft_pptx::import(&bytes).expect("import")
}

fn by_name<'a>(s: &'a Slide, name: &str) -> &'a Shape {
    s.shapes.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("no shape {name}"))
}

type Seen = (Option<f64>, f64, f64, Option<Artistic>);

fn seen(q: &Presentation, name: &str) -> Seen {
    match &by_name(&q.slides[0], name).kind {
        ShapeKind::Picture { fill } => (fill.adjust.saturation, fill.adjust.brightness, fill.adjust.contrast, fill.artistic.clone()),
        other => panic!("{name} is not a picture: {other:?}"),
    }
}

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    let shown = p.add_media("shown.png", "image/png", png(8, 8, [10, 200, 30])).expect("media");
    let original = p.add_media("original.png", "image/png", png(8, 8, [90, 90, 90])).expect("media");
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    for (name, saturation, artistic) in [
        ("Plain", Some(2.5), None),
        ("Grey", Some(0.0), None),
        ("Default", None, None),
        ("Unchanged", Some(1.0), None),
        ("Artistic", Some(0.5), Some(Artistic { effect: "artisticBlur".into(), original, svg: None })),
    ] {
        let mut pic = shape(&mut p, name, 10.0, 10.0, 100.0, 80.0);
        let adjust = PictureAdjust { brightness: 0.4, contrast: 0.2, saturation, ..Default::default() };
        pic.kind = ShapeKind::Picture { fill: PictureFill { media: shown, adjust, artistic, ..Default::default() } };
        s.shapes.push(pic);
    }
    // new_presentation starts with a title slide: the pictures' slide is the only one, so it is slide1.xml.
    p.slides = vec![Arc::new(s)];
    p
}

#[test]
fn picture_saturation_survives_a_save_with_and_without_an_artistic_effect() {
    let q = round(&deck());
    let (sat, bright, contrast, _) = seen(&q, "Plain");
    assert_eq!((sat, bright, contrast), (Some(2.5), 0.4, 0.2));
    assert_eq!(seen(&q, "Grey").0, Some(0.0));
    // Nothing to write for the default, and 100% is the default.
    assert_eq!(seen(&q, "Default").0, None);
    assert_eq!(seen(&q, "Unchanged").0, None);
    let (sat, bright, _, art) = seen(&q, "Artistic");
    assert_eq!((sat, bright), (Some(0.5), 0.4));
    assert!(art.is_some_and(|a| a.effect == "artisticBlur"));
}

#[test]
fn saving_a_read_saturation_again_keeps_one_value() {
    let q = round(&round(&deck()));
    assert_eq!(seen(&q, "Plain").0, Some(2.5));
    assert_eq!(seen(&q, "Artistic").0, Some(0.5));
    let bytes = deckcraft_pptx::export(&round(&deck())).expect("export");
    let xml = slide1_xml(&bytes);
    assert_eq!(xml.matches("a14:saturation").count(), 3, "one saturation each for Plain, Grey and Artistic: {xml}");
    assert!(xml.contains("sat=\"250000\""), "{xml}");
}

fn slide1_xml(bytes: &[u8]) -> String {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide1").read_to_string(&mut s).expect("read");
    s
}
