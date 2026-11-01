//! Text reflection: a run's `a:reflection` (ECMA-376 §20.1.8.50) draws a mirrored, fading copy of
//! the text under it. Expected values measured from PowerPoint's own rendering of 32 pt caps with
//! the same reflection (`stA` 50 %, `endPos` 50 %, `dist` 0.39 pt, `blurRad` 1 pt): it starts at the
//! glyphs' bottom at about half strength and is gone 16 pt below them.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Presentation, defaults};
use deckcraft_render::{Image, RenderOpts, render_slide};

const REFLECTION: &str = r#"<a:effectLst><a:reflection blurRad="12700" stA="50000" endPos="50000" dist="5000" dir="5400000" sy="-100000" rotWithShape="0"/></a:effectLst>"#;

/// A text box at (100 pt, 100 pt), 500 x 200 pt, holding "TEXT" in 32 pt, colour 2050A0, with
/// `effects` in its run properties.
fn text_box(effects: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="40" name="Box R"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="6350000" cy="2540000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" rtlCol="0"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="3200"><a:solidFill><a:srgbClr val="2050A0"/></a:solidFill>{effects}</a:rPr><a:t>TEXT</a:t></a:r></a:p></p:txBody></p:sp>"#
    )
}

fn blank_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// Rewrite `ppt/slides/slide1.xml` through `f`.
fn patch_slide(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            data = f(&String::from_utf8(data).expect("utf8")).into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn deck(effects: &str) -> Presentation {
    let bytes = patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{}</p:spTree>", text_box(effects)), 1));
    deckcraft_pptx::import(&bytes).expect("import")
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() })
}

/// Text-coloured pixels (2050A0 drawn opaque, antialiasing aside).
fn text(px: [u8; 4]) -> bool {
    px[0] < 70 && px[1] < 110 && px[2] > 120
}

fn white(px: [u8; 4]) -> bool {
    px[0] >= 250 && px[1] >= 250 && px[2] >= 250
}

/// The text's columns and its lowest row, inside the box (200..1200 x 200..600 px at scale 2).
fn glyphs(img: &Image) -> (Vec<u32>, u32) {
    let pts: Vec<(u32, u32)> = (200..600u32).flat_map(|y| (200..1200u32).map(move |x| (x, y))).filter(|&(x, y)| text(img.pixel(x, y))).collect();
    assert!(!pts.is_empty(), "the text is drawn");
    let bottom = pts.iter().map(|p| p.1).max().unwrap();
    let mut cols: Vec<u32> = pts.iter().filter(|p| p.1 + 2 >= bottom).map(|p| p.0).collect();
    cols.sort_unstable();
    cols.dedup();
    (cols, bottom)
}

/// Summed RGB over `cols` on row `y` (higher = lighter).
fn lightness(img: &Image, cols: &[u32], y: u32) -> u64 {
    cols.iter().map(|&x| img.pixel(x, y)[..3].iter().map(|&c| c as u64).sum::<u64>()).sum()
}

#[test]
fn text_reflection_starts_under_the_glyphs() {
    let img = render(&deck(REFLECTION));
    let (cols, bottom) = glyphs(&img);
    // From 3 px down: the rows right under the glyphs are their own antialiased edge.
    for dy in 3..=6 {
        let y = bottom + dy;
        let blend = cols
            .iter()
            .filter(|&&x| {
                let p = img.pixel(x, y);
                // Between the text colour (32, 80, 160) and white: 25..75 % of the text.
                let r = p[0] as i32;
                p[2] as i32 > r + 15 && (32 + 55..=32 + 168).contains(&r)
            })
            .count();
        assert!(blend * 2 >= cols.len(), "row +{dy}: {blend} of {} columns show the reflection", cols.len());
    }
}

#[test]
fn text_reflection_fades_out() {
    let img = render(&deck(REFLECTION));
    let (cols, bottom) = glyphs(&img);
    assert!(lightness(&img, &cols, bottom + 24) >= lightness(&img, &cols, bottom + 10), "fades with distance");
    assert!(lightness(&img, &cols, bottom + 10) < 765 * cols.len() as u64, "still visible 5 pt under the text");
    for y in bottom + 34..=bottom + 60 {
        assert!(cols.iter().all(|&x| white(img.pixel(x, y))), "nothing 17 pt or more under the text (row {y})");
    }
}

#[test]
fn text_without_reflection_draws_nothing_below() {
    let img = render(&deck(""));
    let (cols, bottom) = glyphs(&img);
    for y in bottom + 3..=bottom + 20 {
        assert!(cols.iter().all(|&x| white(img.pixel(x, y))), "row {y} is background");
    }
}
