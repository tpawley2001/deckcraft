//! Slide show set-up (ODF 1.3 Part 3 §9.7.1 `presentation:settings`) and custom shows (§9.7.2
//! `presentation:show`) open from `.odp` and survive Save As `.odp`.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_model::{CustomShow, LayoutType, Presentation, defaults};
use deckcraft_pptx::odp_write::export_odp;

fn deck(slides: usize) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    for _ in 0..slides {
        let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
        let slide = defaults::new_slide(&mut p, layout).expect("slide");
        p.slides.push(Arc::new(slide));
    }
    p
}

fn save(p: &Presentation) -> (Presentation, String) {
    let bytes = export_odp(p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    let mut content = String::new();
    zip.by_name("content.xml").expect("content").read_to_string(&mut content).expect("read");
    (deckcraft_pptx::import_odp(&bytes).expect("import"), content)
}

#[test]
fn loop_manual_advance_and_no_animation_round_trip() {
    let mut p = deck(2);
    p.show.loop_until_esc = true;
    p.show.use_timings = false;
    p.show.without_animation = true;
    let (back, xml) = save(&p);
    assert!(xml.contains("<presentation:settings"), "{xml}");
    assert!(back.show.loop_until_esc);
    assert!(!back.show.use_timings);
    assert!(back.show.without_animation);
}

#[test]
fn start_slide_round_trips() {
    let mut p = deck(4);
    p.show.range = Some((3, 4));
    let (back, _) = save(&p);
    let (start, _) = back.show.range.expect("range");
    assert_eq!(start, 3);
}

#[test]
fn custom_shows_keep_their_slides_in_order() {
    let mut p = deck(4);
    let ids: Vec<_> = p.slides.iter().map(|s| s.id).collect();
    p.custom_shows.push(CustomShow { name: "Short & sweet".into(), slides: vec![ids[3], ids[1]] });
    p.custom_shows.push(CustomShow { name: "Opening".into(), slides: vec![ids[0]] });
    p.show.custom_show = Some("Opening".into());
    let (back, xml) = save(&p);
    assert!(xml.contains("Short &amp; sweet"), "{xml}");
    assert_eq!(back.custom_shows.len(), 2, "{:?}", back.custom_shows);
    let pos = |id| back.slides.iter().position(|s| s.id == id).expect("slide in deck");
    let short = back.custom_shows.iter().find(|c| c.name == "Short & sweet").expect("short show");
    assert_eq!(short.slides.iter().map(|id| pos(*id)).collect::<Vec<_>>(), vec![3, 1]);
    let opening = back.custom_shows.iter().find(|c| c.name == "Opening").expect("opening show");
    assert_eq!(opening.slides.iter().map(|id| pos(*id)).collect::<Vec<_>>(), vec![0]);
    assert_eq!(back.show.custom_show.as_deref(), Some("Opening"));
}

#[test]
fn default_show_writes_no_settings() {
    let (back, xml) = save(&deck(2));
    assert!(!xml.contains("<presentation:settings"), "{xml}");
    assert!(!back.show.loop_until_esc);
    assert!(back.show.use_timings);
    assert!(back.custom_shows.is_empty());
}
