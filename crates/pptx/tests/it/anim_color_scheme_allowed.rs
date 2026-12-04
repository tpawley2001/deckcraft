//! PowerPoint rejects `a:schemeClr` values dk1, lt1, dk2, lt2, accent3-6 and phClr inside a timing
//! `p:to`/`p:from` (ECMA-376 Part 1 §19.5.90, §19.5.43; Office's implementation notes); those colours are
//! written resolved to RGB, the allowed ones keep their theme link.

use std::io::{Cursor, Read};

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::style::ColorRef;
use deckcraft_model::{Presentation, SchemeSlot, Shape, ShapeId, defaults};

fn deck(effect: &str, slot: SchemeSlot) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let shape = Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(10.0, 10.0, 200.0, 100.0)), ..Default::default() };
    let sl = std::sync::Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![shape];
    sl.animations.push(Animation {
        shape: id,
        class: AnimClass::Emphasis,
        effect: effect.into(),
        duration_ms: 1000,
        color: Some(ColorRef::scheme(slot)),
        ..Default::default()
    });
    p
}

fn slide_xml(p: &Presentation) -> String {
    let bytes = deckcraft_pptx::export(p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The contents of every `<p:to>…</p:to>` inside a `p:animClr`.
fn anim_clr_tos(xml: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = xml;
    while let Some(a) = rest.find("<p:animClr") {
        let body = &rest[a..];
        let end = body.find("</p:animClr>").expect("animClr closed");
        let clr = &body[..end];
        if let Some(t) = clr.find("<p:to>") {
            let te = clr[t..].find("</p:to>").expect("to closed");
            out.push(clr[t + 6..t + te].to_string());
        }
        rest = &body[end..];
    }
    out
}

fn resolved_hex(p: &Presentation, slot: SchemeSlot) -> String {
    ColorRef::scheme(slot).resolve(&p.masters[0].scheme(), None).hex()
}

fn assert_resolved(effect: &str, slot: SchemeSlot, count: usize) {
    let p = deck(effect, slot);
    let tos = anim_clr_tos(&slide_xml(&p));
    assert_eq!(tos.len(), count, "{effect}: animClr p:to count");
    let want = format!("<a:srgbClr val=\"{}\"", resolved_hex(&p, slot));
    for t in &tos {
        assert!(!t.contains("a:schemeClr"), "{effect}: disallowed scheme colour written in p:to: {t}");
        assert!(t.contains(&want), "{effect}: expected {want} in p:to, got {t}");
    }
}

#[test]
fn fill_color_accent5_is_written_as_rgb() {
    assert_resolved("fillColor", SchemeSlot::Accent5, 1);
}

#[test]
fn font_color_dk2_is_written_as_rgb() {
    assert_resolved("fontColor", SchemeSlot::Dk2, 1);
}

#[test]
fn color_pulse_accent3_is_written_as_rgb() {
    assert_resolved("colorPulse", SchemeSlot::Accent3, 2);
}

#[test]
fn allowed_scheme_colours_keep_their_theme_link() {
    for (effect, slot, name) in [("fillColor", SchemeSlot::Accent1, "accent1"), ("lineColor", SchemeSlot::Tx1, "tx1")] {
        let tos = anim_clr_tos(&slide_xml(&deck(effect, slot)));
        assert_eq!(tos.len(), 1);
        assert!(tos[0].contains(&format!("<a:schemeClr val=\"{name}\"")), "{effect}: {name} kept, got {}", tos[0]);
    }
}

#[test]
fn line_color_accent6_round_trips_to_the_same_rgb() {
    let p = deck("lineColor", SchemeSlot::Accent6);
    let want = ColorRef::scheme(SchemeSlot::Accent6).resolve(&p.masters[0].scheme(), None);
    let q = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    let c = q.slides[0].animations[0].color.clone().expect("colour kept");
    assert_eq!(c.resolve(&q.masters[0].scheme(), None).hex(), want.hex());
}
