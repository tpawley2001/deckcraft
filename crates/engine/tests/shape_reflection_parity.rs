//! Shape reflection (`a:effectLst/a:reflection`, ECMA-376 Part 1 §20.1.8.50) matches PowerPoint: the
//! mirrored copy starts at `stA` opacity on the axis (not weaker), and it mirrors the whole drawn
//! shape: its text and its outline / line geometry as well as its fill. Expected values measured from
//! PowerPoint's own PDF of the same shapes and reflection (`stA` 50 %, `endA` 0.3 %, `endPos` 95 %,
//! `dist` 8 pt): 6 pt under the axis the reflection shows at alpha 0.47 = 0.5 x (1 - 6 / (0.95 x 78)).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Presentation, defaults};
use deckcraft_render::{Image, RenderOpts, render_slide};

const REFLECTION: &str = r#"<a:effectLst><a:reflection stA="50000" endA="300" endPos="95000" dist="101600" dir="5400000" sy="-100000" algn="bl" rotWithShape="0"/></a:effectLst>"#;

/// A 114 x 78 pt roundRect at (`x_pt`, 100 pt) filled 4F81BD with no outline; `text` (white 18 pt,
/// centred) when not empty.
fn filled(id: u32, x_pt: i64, effects: &str, text: &str) -> String {
    let body = if text.is_empty() {
        String::new()
    } else {
        format!(
            r#"<p:txBody><a:bodyPr rtlCol="0" anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="1800"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody>"#
        )
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Shape {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="1270000"/><a:ext cx="1447800" cy="990600"/></a:xfrm><a:prstGeom prst="roundRect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="4F81BD"/></a:solidFill><a:ln><a:noFill/></a:ln>{effects}</p:spPr>{body}</p:sp>"#,
        x_pt * 12700
    )
}

/// A straight connector from (500, 100) pt to (600, 200) pt, 1 pt black, no fill.
fn connector(effects: &str) -> String {
    format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="60" name="Connector 60"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="6350000" y="1270000"/><a:ext cx="1270000" cy="1270000"/></a:xfrm><a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom><a:ln w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>{effects}</p:spPr></p:cxnSp>"#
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

/// All three shapes, each with `effects`.
fn deck(effects: &str) -> Presentation {
    let shapes = format!("{}{}{}", filled(41, 100, effects, ""), filled(42, 300, effects, "With text"), connector(effects));
    let bytes = patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{shapes}</p:spTree>"), 1));
    deckcraft_pptx::import(&bytes).expect("import")
}

/// 2 px per point.
fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() })
}

fn luma(px: [u8; 4]) -> f64 {
    0.299 * px[0] as f64 + 0.587 * px[1] as f64 + 0.114 * px[2] as f64
}

#[test]
fn reflection_starts_at_the_start_opacity() {
    let img = render(&deck(REFLECTION));
    // Shape 41 bottom 178 pt, axis 186 pt; 6 pt under it at the centre column (157 pt).
    let a = 0.5 * (1.0 - 6.0 / (0.95 * 78.0));
    let want = [79.0, 129.0, 189.0].map(|c: f64| 255.0 - a * (255.0 - c));
    let p = img.pixel(314, 384);
    for ch in 0..3 {
        assert!((p[ch] as f64 - want[ch]).abs() <= 12.0, "channel {ch}: got {:?}, want ~{want:?} (alpha {a:.3})", p);
    }
}

#[test]
fn reflection_keeps_the_gap_and_ends_at_end_pos() {
    let img = render(&deck(REFLECTION));
    // The 8 pt gap (179..185 pt) and everything from axis + 0.95 x 78 + 4 pt down stay white.
    for y in (358..=370).chain(532..=560) {
        let p = img.pixel(314, y);
        assert!(luma(p) >= 250.0, "row {y} px is background, got {p:?}");
    }
}

#[test]
fn reflection_mirrors_the_shape_text() {
    let img = render(&deck(REFLECTION));
    // Shape 42 (300 pt) holds "With text"; its glyphs (about 131..150 pt) mirror to about 214..233 pt.
    // Row contrast across the text columns (323..391 pt): a plain fill reflection is flat there.
    let best = (432..=466u32)
        .map(|y| {
            let l: Vec<f64> = (646..=782u32).map(|x| luma(img.pixel(x, y))).collect();
            l.iter().cloned().fold(f64::MIN, f64::max) - l.iter().cloned().fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max);
    assert!(best > 15.0, "the mirrored text shows in the reflection (best row contrast {best:.1})");
}

#[test]
fn reflection_mirrors_a_line_only_connector() {
    let img = render(&deck(REFLECTION));
    // The line (500,100)-(600,200) pt mirrors about y = 208 pt: 20 pt under the axis it passes x = 580 pt.
    let min = (1150..=1170u32).flat_map(|x| (454..=458u32).map(move |y| (x, y))).map(|(x, y)| luma(img.pixel(x, y))).fold(f64::MAX, f64::min);
    assert!(min < 225.0, "the connector's reflection is drawn (darkest {min:.1})");
}

#[test]
fn no_reflection_draws_nothing_below() {
    let img = render(&deck(""));
    for (x, y) in [(314, 384), (700, 450), (1160, 456)] {
        assert!(luma(img.pixel(x, y)) >= 250.0, "({x},{y}) is background");
    }
    let row: Vec<f64> = (646..=782u32).map(|x| luma(img.pixel(x, 450))).collect();
    assert!(row.iter().all(|&l| l >= 250.0), "no text below shape 42");
}
