//! A Wipe entrance effect's `p:animEffect/@filter` (ECMA-376 Part 1 §19.5) names the side the wipe comes
//! from, the way PowerPoint writes it: subtype 1 (From Top) `wipe(up)`, 2 (From Right) `wipe(right)`,
//! 4 (From Bottom) `wipe(down)`, 8 (From Left) `wipe(left)` (measured from PowerPoint-authored decks).

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{LayoutType, Shape, ShapeId, defaults};

fn deck_with_wipe(option: &str) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() });
    slide.animations.push(Animation { shape: id, class: AnimClass::Entrance, effect: "wipe".into(), option: option.into(), ..Default::default() });
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

const CASES: &[(&str, u32, &str)] = &[("t", 1, "wipe(up)"), ("r", 2, "wipe(right)"), ("b", 4, "wipe(down)"), ("l", 8, "wipe(left)")];

#[test]
fn wipe_filter_names_the_side_it_comes_from() {
    for &(option, sub, filter) in CASES {
        let xml = slide_xml(&deck_with_wipe(option));
        assert!(xml.contains(&format!("presetID=\"22\" presetClass=\"entr\" presetSubtype=\"{sub}\"")), "option {option}: {xml}");
        assert!(xml.contains(&format!("filter=\"{filter}\"")), "option {option} should write {filter}: {xml}");
    }
}

#[test]
fn wipe_direction_survives_a_round_trip() {
    for &(option, _, filter) in CASES {
        let back = deckcraft_pptx::import(&deck_with_wipe(option)).expect("import");
        let a = &back.slides[0].animations[0];
        assert_eq!((a.effect.as_str(), a.option.as_str()), ("wipe", option));
        let again = slide_xml(&deckcraft_pptx::export(&back).expect("export"));
        assert!(again.contains(&format!("filter=\"{filter}\"")), "option {option}: {again}");
    }
}
