//! 3-D text: `a:scene3d` / `a:sp3d` inside a text body's `a:bodyPr` (ECMA-376 §21.1.2.1.1) are
//! kept on save, and the extrusion is drawn behind the glyphs as PowerPoint draws it.
//!
//! Expected values measured from PowerPoint's own rendering of a deck with the same 3-D settings
//! (orthographicFront camera tilted 30 degrees, 10 pt extrusion): the back face sits 5 pt above the
//! glyph with no horizontal shift, and nothing of the extrusion shows below the glyph.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Presentation, defaults};
use deckcraft_render::{Image, RenderOpts, render_slide};

const THREE_D: &str = r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="1800000" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="127000"><a:extrusionClr><a:srgbClr val="C0504D"/></a:extrusionClr></a:sp3d>"#;

/// A text box at (100 pt, 100 pt), 500 x 200 pt, holding one black 60 pt "H"; `three_d` goes
/// into its `a:bodyPr` after the autofit element.
fn text_box(three_d: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="40" name="Box 3D"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="6350000" cy="2540000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" rtlCol="0"><a:noAutofit/>{three_d}</a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="6000"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr><a:t>H</a:t></a:r></a:p></p:txBody></p:sp>"#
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

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide1").read_to_string(&mut s).expect("read");
    s
}

fn deck(three_d: &str) -> Presentation {
    let bytes = patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{}</p:spTree>", text_box(three_d)), 1));
    deckcraft_pptx::import(&bytes).expect("import")
}

/// The `a:bodyPr` element of the shape named "Box 3D" in slide XML.
fn box_body_pr(xml: &str) -> String {
    let at = xml.find("name=\"Box 3D\"").expect("the text box is saved");
    let rest = &xml[at..];
    let s = rest.find("<a:bodyPr").expect("bodyPr");
    let e = rest[s..].find("</a:bodyPr>").map(|e| s + e + "</a:bodyPr>".len()).expect("bodyPr with children");
    rest[s..e].to_string()
}

#[test]
fn text_3d_survives_save() {
    let out = deckcraft_pptx::export(&deck(THREE_D)).expect("export");
    let body = box_body_pr(&slide_xml(&out));
    // A kept element may repeat the `a:` declaration (`<a:scene3d xmlns:a="...">`): valid XML.
    assert!(body.contains("<a:scene3d") && body.contains("lat=\"1800000\""), "{body}");
    assert!(
        body.contains("<a:sp3d")
            && body.contains("extrusionH=\"127000\"")
            && body.contains("<a:extrusionClr><a:srgbClr val=\"C0504D\"/></a:extrusionClr>"),
        "{body}"
    );
    // Schema order: any autofit element, then scene3d, then sp3d.
    let (scene, sp) = (body.find("<a:scene3d").unwrap(), body.find("<a:sp3d").unwrap());
    let fit = ["<a:noAutofit", "<a:normAutofit", "<a:spAutoFit"].iter().filter_map(|t| body.find(t)).min();
    assert!(fit.is_none_or(|f| f < scene) && scene < sp, "{body}");
    let again = deckcraft_pptx::export(&deckcraft_pptx::import(&out).expect("reimport")).expect("export again");
    let body = box_body_pr(&slide_xml(&again));
    assert!(body.contains("<a:scene3d") && body.contains("extrusionH=\"127000\""), "kept through a second save: {body}");
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() })
}

fn black(px: [u8; 4]) -> bool {
    px[0] < 60 && px[1] < 60 && px[2] < 60
}

fn reddish(px: [u8; 4]) -> bool {
    px[0] as i32 > px[1] as i32 + 40 && px[0] as i32 > px[2] as i32 + 40
}

/// Inside the text box (slide 100..600 x 100..300 pt, so 200..1200 x 200..600 px at scale 2).
fn box_pixels() -> impl Iterator<Item = (u32, u32)> {
    (200..600u32).flat_map(|y| (200..1200u32).map(move |x| (x, y)))
}

#[test]
fn extruded_text_draws_its_sides_above_the_glyph() {
    let img = render(&deck(THREE_D));
    let blacks: Vec<(u32, u32)> = box_pixels().filter(|&(x, y)| black(img.pixel(x, y))).collect();
    assert!(!blacks.is_empty(), "the H's face is still drawn black");
    let top = blacks.iter().map(|p| p.1).min().unwrap();
    let bottom = blacks.iter().map(|p| p.1).max().unwrap();
    // The H's stems: columns black on its lowest row.
    let stems: Vec<u32> = blacks.iter().filter(|p| p.1 == bottom).map(|p| p.0).collect();
    // 5 pt = 10 px above the glyph: the sides fill rows 1..8 px above its top over the stems.
    for dy in 1..=8 {
        let y = top - dy;
        let red = stems.iter().filter(|&&x| reddish(img.pixel(x, y))).count();
        assert!(red * 2 >= stems.len(), "row {dy} px above the glyph: {red} of {} stem columns reddish", stems.len());
    }
    for y in bottom + 3..=bottom + 10 {
        assert!((200..1200).all(|x| !reddish(img.pixel(x, y))), "no extrusion below the glyph (row {y})");
    }
}

#[test]
fn flat_text_has_no_extrusion() {
    let img = render(&deck(""));
    assert!(box_pixels().any(|(x, y)| black(img.pixel(x, y))), "the H is drawn");
    assert!(box_pixels().all(|(x, y)| !reddish(img.pixel(x, y))), "flat text draws no sides");
}
