//! OpenDocument (.odp): a shape's outer shadow is written as the `draw:shadow*` graphic properties
//! and read back from them, so shadows survive Save As .odp and open from .odp files.

use std::io::Read;

use deckcraft_color::ColorTransform;
use deckcraft_geom::Xfrm;
use deckcraft_model::style::{ColorBase, Shadow};
use deckcraft_model::{ColorRef, Effects, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, defaults};

fn shadow(dist: f64, dir: f64) -> Shadow {
    Shadow {
        // 128 of 255 opaque.
        color: ColorRef::rgb(Rgba::rgb(255, 0, 0)).with(ColorTransform::Alpha(50_196)),
        blur: 0.0,
        dist,
        dir,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: true,
    }
}

fn deck(sh: Option<Shadow>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut rect =
        Shape { id, name: "Box".into(), xfrm: Some(Xfrm { x: 100.0, y: 100.0, w: 200.0, h: 100.0, ..Default::default() }), ..Default::default() };
    rect.fill = Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x2e, 0x6f, 0xd8)) });
    rect.effects = sh.map(|s| Effects { outer_shadow: Some(s), ..Default::default() });
    slide.shapes.push(rect);
    p.slides.push(slide.into());
    p
}

fn content(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("content.xml").expect("content.xml").read_to_string(&mut s).expect("read");
    s
}

/// The `style:graphic-properties` element that sets `draw:shadow="visible"`.
fn shadow_props(xml: &str) -> &str {
    let at = xml.find("draw:shadow=\"visible\"").expect("a graphic style with draw:shadow=\"visible\"");
    let start = xml[..at].rfind('<').expect("element start");
    let end = at + xml[at..].find('>').expect("element end");
    &xml[start..=end]
}

fn attr<'a>(el: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = el.find(&key)? + key.len();
    Some(&el[i..i + el[i..].find('"')?])
}

fn read_back(p: &Presentation) -> Option<Shadow> {
    let bytes = deckcraft_pptx::odp_write::export_odp(p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let shape = back.slides.first().expect("slide").shapes.iter().find(|s| matches!(s.fill, Some(Fill::Solid { .. }))).expect("the filled rectangle");
    shape.effects.as_ref().and_then(|e| e.outer_shadow.clone())
}

fn rgb_and_alpha(c: &ColorRef) -> (Rgba, f64) {
    let ColorBase::Rgb { rgb } = c.base else { panic!("shadow colour read as RGB, got {:?}", c.base) };
    (rgb, c.alpha() * f64::from(rgb.a) / 255.0 * 255.0)
}

#[test]
fn an_outer_shadow_is_written_as_draw_shadow_properties() {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck(Some(shadow(6.0, 45.0)))).expect("export");
    let xml = content(&bytes);
    let el = shadow_props(&xml);
    // 6 pt at 45 deg: 4.2426 pt each way = 0.150 cm.
    assert_eq!(attr(el, "draw:shadow-offset-x"), Some("0.150cm"), "{el}");
    assert_eq!(attr(el, "draw:shadow-offset-y"), Some("0.150cm"), "{el}");
    assert_eq!(attr(el, "draw:shadow-color").map(str::to_ascii_lowercase).as_deref(), Some("#ff0000"), "{el}");
    assert_eq!(attr(el, "draw:shadow-opacity"), Some("50%"), "{el}");
}

#[test]
fn an_outer_shadow_survives_export_and_import() {
    let s = read_back(&deck(Some(shadow(6.0, 45.0)))).expect("the shadow is read back");
    assert!((s.dist - 6.0).abs() < 0.05, "dist {}", s.dist);
    assert!((s.dir - 45.0).abs() < 0.5, "dir {}", s.dir);
    assert!(!s.inner);
    let (rgb, alpha) = rgb_and_alpha(&s.color);
    assert_eq!((rgb.r, rgb.g, rgb.b), (255, 0, 0));
    assert!((alpha - 128.0).abs() <= 1.0, "alpha {alpha}");
}

#[test]
fn a_shape_without_a_shadow_writes_and_reads_none() {
    let p = deck(None);
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    assert!(!content(&bytes).contains("draw:shadow=\"visible\""));
    assert!(read_back(&p).is_none(), "no shadow is invented");
}

#[test]
fn a_down_left_shadow_keeps_its_direction() {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck(Some(shadow(6.0, 135.0)))).expect("export");
    let xml = content(&bytes);
    let el = shadow_props(&xml);
    assert_eq!(attr(el, "draw:shadow-offset-x"), Some("-0.150cm"), "{el}");
    assert_eq!(attr(el, "draw:shadow-offset-y"), Some("0.150cm"), "{el}");
    let s = read_back(&deck(Some(shadow(6.0, 135.0)))).expect("the shadow is read back");
    assert!((s.dir - 135.0).abs() < 0.5, "dir {}", s.dir);
    assert!((s.dist - 6.0).abs() < 0.05, "dist {}", s.dist);
}
