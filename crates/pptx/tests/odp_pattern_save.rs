//! Save As `.odp` keeps dotted and textured preset patterns (`pct5`..`pct90`, confetti, dots,
//! shingles, ...) as a tiled 8x8 two-colour bitmap fill (ODF 1.3 Part 3
//! `draw:fill-image`, `style:repeat`) instead of one blended solid colour. Line patterns
//! keep their hatch.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::style::PatternFill;
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, defaults};

const FG: Rgba = Rgba::rgb(0xc0, 0x10, 0x20);
const BG: Rgba = Rgba::rgb(0xf0, 0xe8, 0x60);

fn pattern(preset: &str) -> Fill {
    Fill::Pattern(PatternFill { preset: preset.into(), fg: ColorRef::rgb(FG), bg: ColorRef::rgb(BG) })
}

/// One slide with one rectangle per fill, named `S0`, `S1`, ...
fn deck(fills: Vec<Fill>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    for (i, f) in fills.into_iter().enumerate() {
        let id = ShapeId(p.alloc_id().expect("id"));
        slide.shapes.push(Shape {
            id,
            name: format!("S{i}"),
            xfrm: Some(Xfrm::new(20.0 + 110.0 * i as f64, 40.0, 100.0, 80.0)),
            fill: Some(f),
            ..Default::default()
        });
    }
    p.slides.push(Arc::new(slide));
    p
}

fn entry_bytes(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).unwrap_or_else(|_| panic!("missing {name}"));
    let mut v = Vec::new();
    f.read_to_end(&mut v).expect("read");
    v
}

fn entry(bytes: &[u8], name: &str) -> String {
    String::from_utf8(entry_bytes(bytes, name)).expect("utf8")
}

/// Every `<draw:fill-image .../>` start tag in styles.xml and content.xml.
fn fill_images(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for part in ["styles.xml", "content.xml"] {
        let xml = entry(bytes, part);
        let mut rest = xml.as_str();
        while let Some(i) = rest.find("<draw:fill-image ") {
            let end = rest[i..].find('>').expect("tag end") + i;
            out.push(rest[i..=end].to_string());
            rest = &rest[end..];
        }
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')? + i;
    Some(tag[i..j].to_string())
}

fn export(p: &Presentation) -> Vec<u8> {
    deckcraft_pptx::odp_write::export_odp(p).expect("export")
}

/// The 8x8 cell of a preset, from the shared model table.
fn tile(preset: &str) -> [u8; 8] {
    deckcraft_model::pattern::PRESET_TILES.iter().find(|(n, _)| *n == preset).map(|(_, t)| *t).expect("preset")
}

fn rgb(c: Rgba) -> [u8; 3] {
    [c.r, c.g, c.b]
}

/// The single fill-image of a one-shape deck: (tag, decoded RGB pixels, width, height).
fn only_image(bytes: &[u8]) -> (String, Vec<[u8; 3]>, u32, u32) {
    let imgs = fill_images(bytes);
    assert_eq!(imgs.len(), 1, "one draw:fill-image expected: {imgs:?}");
    let tag = imgs[0].clone();
    let href = attr(&tag, "xlink:href").expect("href");
    let png = entry_bytes(bytes, href.trim_start_matches("./"));
    let img = image::load_from_memory(&png).expect("decodable PNG").to_rgb8();
    let (w, h) = img.dimensions();
    let px = img.pixels().map(|p| p.0).collect();
    (tag, px, w, h)
}

#[test]
fn dotted_pattern_saves_as_tiled_bitmap_with_exact_cells() {
    for preset in ["pct20", "pct50", "smConfetti", "dotDmnd"] {
        let bytes = export(&deck(vec![pattern(preset)]));
        let content = entry(&bytes, "content.xml");
        assert!(content.contains("draw:fill=\"bitmap\""), "{preset}: bitmap fill expected");
        assert!(content.contains("style:repeat=\"repeat\""), "{preset}: tiled");
        let (_tag, px, w, h) = only_image(&bytes);
        assert_eq!((w, h), (8, 8), "{preset}: 8x8 tile");
        for (y, row) in tile(preset).iter().enumerate() {
            for x in 0..8usize {
                let fg = row & (0x80u8 >> x) != 0;
                let want = if fg { rgb(FG) } else { rgb(BG) };
                assert_eq!(px[y * 8 + x], want, "{preset}: cell ({x},{y})");
            }
        }
    }
}

#[test]
fn tile_is_six_points_square() {
    // One pattern cell is one 96-dpi pixel (0.75 pt), so the 8-cell tile is 6 pt = 0.2117 cm.
    let bytes = export(&deck(vec![pattern("pct25")]));
    let content = entry(&bytes, "content.xml");
    let style_w = content.split("draw:fill-image-width=\"").nth(1).and_then(|s| s.split('"').next()).expect("fill-image-width");
    let style_h = content.split("draw:fill-image-height=\"").nth(1).and_then(|s| s.split('"').next()).expect("fill-image-height");
    for v in [style_w, style_h] {
        let cm: f64 = v.strip_suffix("cm").expect("cm unit").parse().expect("number");
        assert!((cm - 0.2117).abs() < 0.0006, "tile side {v}");
    }
}

#[test]
fn same_pattern_and_colours_share_one_image() {
    let bytes = export(&deck(vec![pattern("pct40"), pattern("pct40"), pattern("pct60")]));
    assert_eq!(fill_images(&bytes).len(), 2, "pct40 written once, pct60 once");
}

#[test]
fn line_patterns_still_save_as_hatches() {
    let bytes = export(&deck(vec![pattern("ltHorz")]));
    let content = entry(&bytes, "content.xml");
    assert!(content.contains("draw:fill=\"hatch\""));
    assert!(fill_images(&bytes).is_empty());
}

#[test]
fn reopened_dotted_pattern_is_a_tiled_picture_fill() {
    let bytes = export(&deck(vec![pattern("pct20")]));
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let shape = back.slides[0].shapes.iter().find(|s| s.name == "S0").expect("S0");
    match &shape.fill {
        Some(Fill::Picture(pf)) => {
            assert!(matches!(pf.mode, deckcraft_model::style::PictureMode::Tile { .. }), "tiled, got {:?}", pf.mode)
        }
        other => panic!("expected a tiled picture fill, got {other:?}"),
    }
}
