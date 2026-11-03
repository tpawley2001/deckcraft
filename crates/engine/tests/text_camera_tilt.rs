//! 3-D text seen through a tilted camera (`bodyPr` `scene3d` camera `rot`, ECMA-376 §21.1.2.1.1,
//! §20.1.5.5): PowerPoint projects the text plane, so an orthographic camera tilted by `lat` draws the
//! text with its height scaled by cos(lat) about the box centre and its width unchanged.
//!
//! Measured from PowerPoint's own PDF of a deck with the same camera (orthographicFront, lat 30 deg):
//! six body lines at a pitch of 48.2 px against 55.4 px flat (ratio 0.870, cos 30 deg = 0.866), the
//! same horizontal extent, and the block's vertical centre unmoved (337 vs 336 px at 96 dpi).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Presentation, defaults};
use deckcraft_render::{Image, RenderOpts, render_slide};

const TILTED: &str = r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="1800000" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
const FRONT: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;

/// A text box at (100 pt, 100 pt), 500 x 200 pt, holding three centred lines of black 40 pt text,
/// anchored in the middle; `three_d` goes into its `a:bodyPr` after the autofit element.
fn text_box(three_d: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="40" name="Box 3D"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1270000" y="1270000"/><a:ext cx="6350000" cy="2540000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" rtlCol="0" anchor="ctr"><a:noAutofit/>{three_d}</a:bodyPr><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr><a:t>HHHH</a:t></a:r></a:p><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr><a:t>HHHH</a:t></a:r></a:p><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="4000"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:rPr><a:t>HHHH</a:t></a:r></a:p></p:txBody></p:sp>"#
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
    px[0] < 100 && px[1] < 100 && px[2] < 100
}

/// Inside the text box (slide 100..600 x 100..300 pt, so 200..1200 x 200..600 px at scale 2).
fn box_pixels() -> impl Iterator<Item = (u32, u32)> {
    (200..600u32).flat_map(|y| (200..1200u32).map(move |x| (x, y)))
}

/// The ink's bounding box inside the text box: (left, top, right, bottom) in pixels.
fn ink(img: &Image) -> (f64, f64, f64, f64) {
    let px: Vec<(u32, u32)> = box_pixels().filter(|&(x, y)| black(img.pixel(x, y))).collect();
    assert!(!px.is_empty(), "the text is drawn");
    let x0 = px.iter().map(|p| p.0).min().unwrap() as f64;
    let x1 = px.iter().map(|p| p.0).max().unwrap() as f64 + 1.0;
    let y0 = px.iter().map(|p| p.1).min().unwrap() as f64;
    let y1 = px.iter().map(|p| p.1).max().unwrap() as f64 + 1.0;
    (x0, y0, x1, y1)
}

#[test]
fn tilted_camera_scales_text_height_by_cos_lat() {
    let flat = ink(&render(&deck(FRONT)));
    let tilt = ink(&render(&deck(TILTED)));
    let ratio = (tilt.3 - tilt.1) / (flat.3 - flat.1);
    let want = (30f64).to_radians().cos();
    assert!(
        (ratio - want).abs() <= 0.03,
        "tilted / flat text height {ratio:.3}, PowerPoint draws cos 30 = {want:.3} (flat {flat:?}, tilted {tilt:?})"
    );
}

#[test]
fn tilted_camera_keeps_text_width_and_centre() {
    let flat = ink(&render(&deck(FRONT)));
    let tilt = ink(&render(&deck(TILTED)));
    let (wf, wt) = (flat.2 - flat.0, tilt.2 - tilt.0);
    assert!((wt / wf - 1.0).abs() <= 0.02, "width {wt} vs flat {wf}: a lat-only tilt leaves x alone");
    let (cf, ct) = ((flat.1 + flat.3) / 2.0, (tilt.1 + tilt.3) / 2.0);
    // Box height 400 px at scale 2: the centre stays within 2 % of it.
    assert!((ct - cf).abs() <= 8.0, "vertical centre {ct} vs flat {cf}: the tilt turns about the box centre");
}

#[test]
fn front_camera_text_matches_plain_text() {
    let flat = ink(&render(&deck(FRONT)));
    let plain = ink(&render(&deck("")));
    assert!((flat.3 - flat.1 - (plain.3 - plain.1)).abs() <= 2.0, "an untilted camera draws the text as it is: {flat:?} vs {plain:?}");
}
