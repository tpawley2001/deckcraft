//! 3-D text: the colour of the extrusion sides (`bodyPr` `scene3d` + `sp3d`, ECMA-376 §21.1.2.1.1).
//!
//! Expected values measured from PowerPoint's own PDF of a deck with the same 3-D settings
//! (orthographicFront camera tilted 30 degrees, threePt light rig from the top, 10 pt extrusion in
//! C0504D, black text): the up-facing sides the tilt shows have a median colour of (144, 60, 57),
//! i.e. 0.75 x the extrusion colour, darker than it, not brighter.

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

fn deck(three_d: &str) -> Presentation {
    let bytes = patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{}</p:spTree>", text_box(three_d)), 1));
    deckcraft_pptx::import(&bytes).expect("import")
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

fn median(mut v: Vec<i32>) -> i32 {
    v.sort_unstable();
    v[v.len() / 2]
}

#[test]
fn extrusion_sides_are_shaded_like_powerpoint() {
    let img = render(&deck(THREE_D));
    let blacks: Vec<(u32, u32)> = box_pixels().filter(|&(x, y)| black(img.pixel(x, y))).collect();
    assert!(!blacks.is_empty(), "the H's face is still drawn black");
    let top = blacks.iter().map(|p| p.1).min().unwrap();
    // Interior extrusion pixels above the glyph: reddish with all four neighbours reddish (no
    // anti-aliased edges), as measured on PowerPoint's render.
    let red = |x: u32, y: u32| reddish(img.pixel(x, y));
    let side: Vec<[u8; 4]> = (top.saturating_sub(12).max(201)..top)
        .flat_map(|y| (201..1199u32).map(move |x| (x, y)))
        .filter(|&(x, y)| red(x, y) && red(x - 1, y) && red(x + 1, y) && red(x, y - 1) && red(x, y + 1))
        .map(|(x, y)| img.pixel(x, y))
        .collect();
    assert!(side.len() >= 40, "the extrusion's sides show above the glyph ({} interior pixels)", side.len());
    let m = [0, 1, 2].map(|k| median(side.iter().map(|p| p[k] as i32).collect()));
    let want = [144, 60, 57];
    let tol = [18, 14, 14];
    for k in 0..3 {
        assert!((m[k] - want[k]).abs() <= tol[k], "median side colour {m:?}, PowerPoint draws {want:?} (0.75 x C0504D)");
    }
}

#[test]
fn glyph_face_stays_black() {
    let img = render(&deck(THREE_D));
    let blacks = box_pixels().filter(|&(x, y)| black(img.pixel(x, y))).count();
    // The same text through the same camera without the extrusion: the tilt foreshortens the face
    // (text_camera_tilt.rs), the sides must not cover it.
    let flat =
        render(&deck(&THREE_D.replacen(r#"<a:sp3d extrusionH="127000"><a:extrusionClr><a:srgbClr val="C0504D"/></a:extrusionClr></a:sp3d>"#, "", 1)));
    let flat_blacks = box_pixels().filter(|&(x, y)| black(flat.pixel(x, y))).count();
    // The face is drawn over the sides as the text without sides is: about as many black pixels
    // (the sides may darken a few anti-aliased edge pixels).
    assert!(blacks * 10 >= flat_blacks * 9, "face pixels {blacks} vs flat text {flat_blacks}");
}

#[test]
fn light_rig_without_extrusion_draws_no_sides() {
    let img = render(&deck(
        r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="1800000" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#,
    ));
    assert!(box_pixels().any(|(x, y)| black(img.pixel(x, y))), "the H is drawn");
    assert!(box_pixels().all(|(x, y)| !reddish(img.pixel(x, y))), "no extrusion, no sides");
}

#[test]
fn text_camera_survives_save() {
    let p = deck(THREE_D);
    let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    let raws: Vec<String> = back.slides[0].shapes.iter().filter_map(|s| s.text.as_ref().and_then(|t| t.body.raw3d.clone())).collect();
    assert!(
        raws.iter().any(|r| r.contains(r#"<a:rot lat="1800000" lon="0" rev="0"/>"#) && r.contains("extrusionH")),
        "bodyPr scene3d kept: {raws:?}"
    );
}
