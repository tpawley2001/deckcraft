//! Stretch, Crawl, Spiral, Ease In, Spinner, Boomerang and Basic Zoom created in DeckCraft write the behaviours PowerPoint
//! writes for those presets (ECMA-376 Part 1 §19.5), not a plain Fade, and read back as the same effect.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck(effect: &str, class: AnimClass, option: &str, dur: u32) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }];
    sl.animations = vec![Animation { shape: id, class, effect: effect.into(), option: option.into(), duration_ms: dur, ..Default::default() }];
    p
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// The effect's `p:childTnLst` (the behaviour list) under the `p:cTn` with this presetID.
fn effect_block(xml: &str, preset: u32) -> String {
    let key = format!("presetID=\"{preset}\"");
    let at = xml.find(&key).unwrap_or_else(|| panic!("presetID {preset} not written:\n{xml}"));
    let rest = &xml[at..];
    let end = rest.find("</p:childTnLst>").expect("childTnLst end");
    rest[..end].to_string()
}

/// The `p:anim` on `attr` in `block`: (first tav value, last tav value, first tav fmla).
fn anim_on(block: &str, attr: &str) -> Option<(String, String, Option<String>)> {
    let tag = format!("<p:attrName>{attr}</p:attrName>");
    let mut search = block;
    while let Some(i) = search.find("<p:anim ") {
        let a = &search[i..];
        let end = a.find("</p:anim>").expect("anim end");
        let anim = &a[..end];
        if anim.contains(&tag) {
            let vals: Vec<String> = anim.split("val=\"").skip(1).map(|s| s[..s.find('"').expect("quote")].to_string()).collect();
            let fmla = anim.find("fmla=\"").map(|f| {
                let s = &anim[f + 6..];
                s[..s.find('"').expect("quote")].to_string()
            });
            assert!(vals.len() >= 2, "{attr}: expected two keyframes in {anim}");
            return Some((vals[0].clone(), vals[vals.len() - 1].clone(), fmla));
        }
        search = &a[end..];
    }
    None
}

fn check(block: &str, attr: &str, from: &str, to: &str) {
    let (f, t, _) = anim_on(block, attr).unwrap_or_else(|| panic!("no p:anim on {attr} in\n{block}"));
    assert_eq!((f.as_str(), t.as_str()), (from, to), "{attr} keyframes in\n{block}");
}

fn written(effect: &str, option: &str, preset: u32, dur: u32) -> (String, Presentation) {
    let p = deck(effect, AnimClass::Entrance, option, dur);
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let block = effect_block(&slide_xml(&bytes), preset);
    let back = deckcraft_pptx::import(&bytes).expect("import");
    (block, back)
}

fn round_trips(back: &Presentation, effect: &str, option: &str, dur: u32) {
    let a = back.slides[0].animations.first().expect("animation read back");
    assert_eq!((a.effect.as_str(), a.option.as_str(), a.duration_ms), (effect, option, dur));
}

#[test]
fn stretch_grows_width_or_height_from_zero_not_a_fade() {
    let (b, back) = written("stretch", "horz", 17, 500);
    assert!(!b.contains("filter=\"fade\""), "Stretch must not fade:\n{b}");
    check(&b, "ppt_w", "0", "#ppt_w");
    check(&b, "ppt_h", "#ppt_h", "#ppt_h");
    round_trips(&back, "stretch", "horz", 500);

    let (b, back) = written("stretch", "vert", 17, 500);
    check(&b, "ppt_w", "#ppt_w", "#ppt_w");
    check(&b, "ppt_h", "0", "#ppt_h");
    round_trips(&back, "stretch", "vert", 500);
}

#[test]
fn crawl_moves_in_from_off_the_slide_edge() {
    for (opt, x_from, y_from) in
        [("b", "#ppt_x", "1+#ppt_h/2"), ("t", "#ppt_x", "0-#ppt_h/2"), ("l", "0-#ppt_w/2", "#ppt_y"), ("r", "1+#ppt_w/2", "#ppt_y")]
    {
        let (b, back) = written("crawl", opt, 7, 5000);
        assert!(!b.contains("filter=\"fade\""), "Crawl {opt} must not fade:\n{b}");
        check(&b, "ppt_x", x_from, "#ppt_x");
        check(&b, "ppt_y", y_from, "#ppt_y");
        round_trips(&back, "crawl", opt, 5000);
    }
}

#[test]
fn ease_in_slides_from_the_left_behind_a_soft_wipe() {
    let (b, back) = written("easeIn", "", 29, 1000);
    check(&b, "ppt_x", "#ppt_x-.2", "#ppt_x");
    check(&b, "ppt_y", "#ppt_y", "#ppt_y");
    assert!(b.contains("filter=\"wipe(right)\""), "Ease In wipes from the left:\n{b}");
    assert!(b.contains("gradientSize: 0.1"), "Ease In's wipe has a soft edge:\n{b}");
    assert!(!b.contains("filter=\"fade\""), "Ease In must not fade:\n{b}");
    round_trips(&back, "easeIn", "", 1000);
}

#[test]
fn spiral_grows_from_nothing_along_a_formula_path() {
    let (b, back) = written("spiral", "", 15, 1000);
    assert!(!b.contains("filter=\"fade\""), "Spiral must not fade:\n{b}");
    check(&b, "ppt_w", "0", "#ppt_w");
    check(&b, "ppt_h", "0", "#ppt_h");
    for attr in ["ppt_x", "ppt_y"] {
        let (from, to, fmla) = anim_on(&b, attr).unwrap_or_else(|| panic!("no p:anim on {attr}"));
        assert_eq!((from.as_str(), to.as_str()), ("0", "1"), "{attr}: the formula is driven 0 -> 1");
        let fmla = fmla.unwrap_or_else(|| panic!("{attr}: spiral needs a fmla"));
        for part in ["$", "#ppt_x", "#ppt_y", "pi"] {
            assert!(fmla.contains(part), "{attr} fmla {fmla} lacks {part}");
        }
    }
    round_trips(&back, "spiral", "", 1000);
}

#[test]
fn spinner_turns_a_full_circle_while_it_zooms_and_fades_in() {
    let p = deck("spinner", AnimClass::Entrance, "", 500);
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let xml = slide_xml(&bytes);
    let at = xml.find("presetID=\"49\"").expect("spinner preset");
    let ctn = &xml[at..at + xml[at..].find('>').expect("ctn end")];
    assert!(ctn.contains("decel=\"100000\""), "Spinner decelerates: {ctn}");
    let b = effect_block(&xml, 49);
    check(&b, "ppt_w", "0", "#ppt_w");
    check(&b, "ppt_h", "0", "#ppt_h");
    check(&b, "style.rotation", "360", "0");
    assert!(b.contains("filter=\"fade\""), "Spinner also fades in:\n{b}");
    round_trips(&deckcraft_pptx::import(&bytes).expect("import"), "spinner", "", 500);
}

#[test]
fn crawl_out_mirrors_crawl_and_hides_at_the_end() {
    let p = deck("crawlOut", AnimClass::Exit, "b", 5000);
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let b = effect_block(&slide_xml(&bytes), 7);
    assert!(!b.contains("filter=\"fade\""), "Crawl Out must not fade:\n{b}");
    check(&b, "ppt_x", "#ppt_x", "#ppt_x");
    check(&b, "ppt_y", "#ppt_y", "1+#ppt_h/2");
    assert!(b.contains("hidden"), "an exit hides the shape at its end:\n{b}");
    let back = deckcraft_pptx::import(&bytes).expect("import");
    let a = back.slides[0].animations.first().expect("animation read back");
    assert_eq!((a.effect.as_str(), a.option.as_str()), ("crawlOut", "b"));
}

/// One `p:anim` of a behaviour list: attribute, keyframe values, and its `p:cTn` accel / decel / dur
/// and start delay.
#[derive(Debug, PartialEq)]
struct Keyed {
    attr: String,
    from: String,
    to: String,
    accel: Option<String>,
    decel: Option<String>,
    dur: String,
    delay: Option<String>,
}

fn attr_of(s: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let i = s.find(&key)? + key.len();
    Some(s[i..i + s[i..].find('"').expect("quote")].to_string())
}

/// Every `p:anim` in `block`, in order.
fn anims(block: &str) -> Vec<Keyed> {
    block
        .split("<p:anim ")
        .skip(1)
        .map(|a| {
            let a = &a[..a.find("</p:anim>").expect("anim end")];
            let ctn = &a[a.find("<p:cTn ").expect("cTn")..];
            let ctn_tag = &ctn[..ctn.find('>').expect("cTn end")];
            let attr = a.split("<p:attrName>").nth(1).expect("attrName");
            let vals: Vec<String> = a.split("val=\"").skip(1).map(|s| s[..s.find('"').expect("quote")].to_string()).collect();
            Keyed {
                attr: attr[..attr.find('<').expect("attrName end")].to_string(),
                from: vals[0].clone(),
                to: vals[vals.len() - 1].clone(),
                accel: attr_of(ctn_tag, "accel"),
                decel: attr_of(ctn_tag, "decel"),
                dur: attr_of(ctn_tag, "dur").expect("dur"),
                delay: a.find("<p:cond ").and_then(|c| attr_of(&a[c..], "delay")),
            }
        })
        .collect()
}

#[test]
fn boomerang_writes_its_eased_halves() {
    let (b, back) = written("boomerang", "", 25, 1000);
    let k = |attr: &str, from: &str, to: &str, accel: Option<&str>, decel: Option<&str>, dur: &str, delay: Option<&str>| Keyed {
        attr: attr.into(),
        from: from.into(),
        to: to.into(),
        accel: accel.map(String::from),
        decel: decel.map(String::from),
        dur: dur.into(),
        delay: delay.map(String::from),
    };
    let half = Some("50000");
    assert_eq!(
        anims(&b),
        vec![
            k("style.rotation", "-90", "0", None, half, "500", None),
            k("ppt_w", "#ppt_w", "#ppt_w*.05", None, half, "500", None),
            k("ppt_w", "#ppt_w*.05", "#ppt_w", half, None, "500", Some("500")),
            k("ppt_h", "#ppt_h", "#ppt_h", None, None, "1000", None),
            k("ppt_x", "#ppt_x+.4", "#ppt_x", None, half, "500", None),
            k("ppt_y", "#ppt_y-.2", "#ppt_y+.1", None, half, "500", None),
            k("ppt_y", "#ppt_y+.1", "#ppt_y", half, None, "500", Some("500")),
        ],
        "Boomerang behaviours in\n{b}"
    );
    let fade = &b[b.find("<p:animEffect transition=\"in\" filter=\"fade\">").unwrap_or_else(|| panic!("Boomerang fades in:\n{b}"))..];
    let fade_ctn = &fade[fade.find("<p:cTn ").expect("fade cTn")..];
    let fade_ctn = &fade_ctn[..fade_ctn.find('>').expect("cTn end")];
    assert_eq!((attr_of(fade_ctn, "dur").as_deref(), attr_of(fade_ctn, "decel").as_deref()), (Some("1000"), Some("50000")), "{fade_ctn}");
    round_trips(&back, "boomerang", "", 1000);
}

#[test]
fn basic_zoom_grows_from_nothing_or_two_thirds_without_a_fade() {
    for (opt, sub, w_from, h_from) in [("in", 16, "0", "0"), ("inSlightly", 272, "2/3*#ppt_w", "2/3*#ppt_h")] {
        let p = deck("basicZoom", AnimClass::Entrance, opt, 500);
        let bytes = deckcraft_pptx::export(&p).expect("export");
        let xml = slide_xml(&bytes);
        let b = effect_block(&xml, 23);
        assert!(b.contains(&format!("presetSubtype=\"{sub}\"")), "Basic Zoom {opt} subtype {sub}:\n{b}");
        assert!(!b.contains("filter=\"fade\""), "Basic Zoom {opt} must not fade:\n{b}");
        let got = anims(&b);
        assert_eq!(got.len(), 2, "{b}");
        for (a, (attr, from, to)) in got.iter().zip([("ppt_w", w_from, "#ppt_w"), ("ppt_h", h_from, "#ppt_h")]) {
            assert_eq!((a.attr.as_str(), a.from.as_str(), a.to.as_str()), (attr, from, to), "{b}");
            assert_eq!((a.accel.as_deref(), a.decel.as_deref(), a.delay.as_deref(), a.dur.as_str()), (None, None, None, "500"), "{b}");
        }
        round_trips(&deckcraft_pptx::import(&bytes).expect("import"), "basicZoom", opt, 500);
    }
}
