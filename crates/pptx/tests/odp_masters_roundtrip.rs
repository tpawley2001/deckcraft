//! OpenDocument (.odp) save: each layout in use is written once as a `style:master-page` (ODF 1.3
//! Part 3 §16.9) with its background and decoration, slides point at it with
//! `draw:master-page-name` (§10.2.4), and opening the file again restores the layouts.

use std::io::Read;
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{Background, ColorRef, Fill, LayoutId, LayoutType, Presentation, Rgba, Shape, ShapeId, defaults};

const RED: Rgba = Rgba::rgb(0xC0, 0x10, 0x10);
const BLUE: Rgba = Rgba::rgb(0x10, 0x20, 0xC0);

fn read(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect(name).read_to_string(&mut s).expect("utf-8");
    s
}

fn decoration(p: &mut Presentation, name: &str, y: f64) -> Shape {
    let id = ShapeId(p.alloc_id().expect("id"));
    Shape {
        id,
        name: name.into(),
        xfrm: Some(Xfrm { x: 0.0, y, w: 960.0, h: 30.0, ..Default::default() }),
        fill: Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(0x33, 0x33, 0x33)) }),
        ..Default::default()
    }
}

fn layout_mut(p: &mut Presentation, id: LayoutId) -> &mut deckcraft_model::Layout {
    for m in &mut p.masters {
        if let Some(l) = Arc::make_mut(m).layouts.iter_mut().find(|l| l.id == id) {
            return l;
        }
    }
    panic!("no layout {id:?}")
}

/// Slides 1 and 3 on "Title Slide" (red, "Band A"), slide 2 on "Blank" (blue, "Band B"); the master
/// carries "Logo bar". No slide has its own background.
fn deck() -> (Presentation, LayoutId, LayoutId) {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let a = defaults::layout_of_kind(&p, LayoutType::Title).expect("title layout");
    let b = defaults::layout_of_kind(&p, LayoutType::Blank).expect("blank layout");
    let logo = decoration(&mut p, "Logo bar", 500.0);
    Arc::make_mut(&mut p.masters[0]).shapes.push(logo);
    let band_a = decoration(&mut p, "Band A", 0.0);
    let band_b = decoration(&mut p, "Band B", 0.0);
    {
        let la = layout_mut(&mut p, a);
        la.background = Some(Background::fill(Fill::Solid { color: ColorRef::rgb(RED) }));
        la.shapes.push(band_a);
    }
    {
        let lb = layout_mut(&mut p, b);
        lb.background = Some(Background::fill(Fill::Solid { color: ColorRef::rgb(BLUE) }));
        lb.shapes.push(band_b);
    }
    for lay in [a, b, a] {
        let s = defaults::new_slide(&mut p, lay).expect("slide");
        p.slides.push(Arc::new(s));
    }
    (p, a, b)
}

fn master_page_names(content: &str) -> Vec<String> {
    content.split("draw:master-page-name=\"").skip(1).map(|rest| rest.split('"').next().unwrap_or_default().to_string()).collect()
}

#[test]
fn each_layout_in_use_is_one_master_page() {
    let (p, _, _) = deck();
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let styles = read(&bytes, "styles.xml");
    let content = read(&bytes, "content.xml");
    assert_eq!(styles.matches("<style:master-page ").count(), 2, "{styles}");
    let names = master_page_names(&content);
    assert_eq!(names.len(), 3, "{content}");
    assert_eq!(names[0], names[2], "slides on the same layout share a master page");
    assert_ne!(names[0], names[1], "slides on different layouts use different master pages");
    for n in &names {
        assert!(styles.contains(&format!("style:name=\"{n}\"")), "master page {n} is defined in styles.xml");
    }
}

#[test]
fn decoration_is_written_on_the_master_pages_not_on_every_slide() {
    let (p, _, _) = deck();
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let styles = read(&bytes, "styles.xml");
    let content = read(&bytes, "content.xml");
    for name in ["Logo bar", "Band A", "Band B"] {
        assert!(!content.contains(&format!("draw:name=\"{name}\"")), "{name} repeated on the slides");
    }
    assert_eq!(styles.matches("draw:name=\"Band A\"").count(), 1, "{styles}");
    assert_eq!(styles.matches("draw:name=\"Band B\"").count(), 1, "{styles}");
    assert_eq!(styles.matches("draw:name=\"Logo bar\"").count(), 2, "once per master page");
}

#[test]
fn layouts_backgrounds_and_decoration_come_back() {
    let (p, a, b) = deck();
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    assert_eq!(back.slides.len(), 3);
    let ls: Vec<LayoutId> = back.slides.iter().map(|s| s.layout).collect();
    assert_eq!(ls[0], ls[2]);
    assert_ne!(ls[0], ls[1]);
    let name_of = |p: &Presentation, id| p.layout(id).map(|(_, l)| l.name.clone()).expect("layout");
    assert_eq!(name_of(&back, ls[0]), name_of(&p, a));
    assert_eq!(name_of(&back, ls[1]), name_of(&p, b));
    for (id, colour, band) in [(ls[0], RED, "Band A"), (ls[1], BLUE, "Band B")] {
        let (_, lay) = back.layout(id).expect("layout");
        match &lay.background {
            Some(Background::Fill { fill: Fill::Solid { color }, .. }) => assert_eq!(*color, ColorRef::rgb(colour), "{}", lay.name),
            other => panic!("{}: background {other:?}", lay.name),
        }
        let names: Vec<&str> = lay.shapes.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&band) && names.contains(&"Logo bar"), "{}: {names:?}", lay.name);
    }
    for s in &back.slides {
        assert!(s.background.is_none(), "a slide without its own background inherits the master page's");
        assert!(s.shapes.iter().all(|sh| !["Logo bar", "Band A", "Band B"].contains(&sh.name.as_str())), "decoration copied onto a slide");
    }
}

#[test]
fn hiding_master_graphics_on_a_slide_survives() {
    let (mut p, _, _) = deck();
    Arc::make_mut(&mut p.slides[1]).show_master_shapes = false;
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    assert!(read(&bytes, "content.xml").contains("presentation:background-objects-visible=\"false\""));
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let shown: Vec<bool> = back.slides.iter().map(|s| s.show_master_shapes).collect();
    assert_eq!(shown, vec![true, false, true]);
}
