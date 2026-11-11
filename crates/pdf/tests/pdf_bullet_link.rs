//! A bulleted paragraph that starts with hyperlinked text: PowerPoint's Export to PDF puts a link
//! annotation over the bullet as well as over the text (both to the same URL), so clicking the
//! bullet follows the link. Paragraphs without links get no annotations.

use std::sync::Arc;

use deckcraft_model::text::{Action, Bullet, Hyperlink, Paragraph, Run, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Slide, Xfrm};
use deckcraft_pdf::{PdfOptions, export};

const URL: &str = "https://example.org/linked";

fn link(url: &str) -> Hyperlink {
    Hyperlink {
        action: Action::Url { url: url.into() },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    }
}

/// One slide holding a text box with one bulleted paragraph made of `runs` (text, linked?).
fn deck(runs: &[(&str, bool)]) -> Presentation {
    let mut p = Presentation::default();
    let mut para = Paragraph::default();
    for &(t, linked) in runs {
        let mut r = Run::new(t);
        if linked {
            r.props.link = Some(link(URL));
        }
        para.runs.push(r);
    }
    para.props.bullet = Some(Bullet::Char { char: "\u{2022}".into() });
    para.props.margin_left = Some(36.0);
    para.props.indent = Some(-18.0);
    let mut body = TextBody::from_text("");
    body.paragraphs = vec![para];
    let shape = Shape { id: ShapeId(10), xfrm: Some(Xfrm::new(60.0, 100.0, 600.0, 150.0)), text_box: true, text: Some(body), ..Default::default() };
    let s: &mut Slide = Arc::make_mut(&mut p.slides[0]);
    s.shapes = vec![shape];
    p
}

/// The `/Rect` of every link annotation in the file, read from the raw bytes (the exporter
/// writes annotation dictionaries uncompressed).
fn link_rects(pdf: &[u8]) -> Vec<[f64; 4]> {
    let s = String::from_utf8_lossy(pdf);
    let mut out = Vec::new();
    for (i, _) in s.match_indices("/Subtype/Link") {
        let rest = &s[i..];
        let Some(a) = rest.find("/Rect") else { continue };
        let rest = &rest[a + 5..];
        let (Some(o), Some(c)) = (rest.find('['), rest.find(']')) else { continue };
        let nums: Vec<f64> = rest[o + 1..c].split_whitespace().filter_map(|n| n.parse().ok()).collect();
        if let [x0, y0, x1, y1] = nums[..] {
            out.push([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]);
        }
    }
    out
}

fn export_both(p: &Presentation) -> Vec<(bool, Vec<u8>)> {
    [true, false].into_iter().map(|vector| (vector, export(p, &PdfOptions { vector, ..Default::default() }).unwrap())).collect()
}

#[test]
fn bullet_of_a_paragraph_starting_with_a_link_is_linked_too() {
    for (vector, pdf) in export_both(&deck(&[("linked words", true)])) {
        let mut rects = link_rects(&pdf);
        assert_eq!(rects.len(), 2, "bullet + text annotations (vector: {vector}): {rects:?}");
        rects.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let (bullet, text) = (rects[0], rects[1]);
        // The bullet's box sits left of the text's, on the same line.
        assert!(bullet[2] <= text[0] + 0.5, "bullet left of text (vector: {vector}): {rects:?}");
        assert!(bullet[1] < text[3] && text[1] < bullet[3], "same line (vector: {vector}): {rects:?}");
        // Bullet box is about one bullet wide (well under the 18 pt hanging indent).
        assert!(bullet[2] - bullet[0] < 18.0, "bullet-sized (vector: {vector}): {rects:?}");
        let s = String::from_utf8_lossy(&pdf);
        assert_eq!(s.matches(URL).count(), 2, "both point at the URL (vector: {vector})");
    }
}

#[test]
fn unlinked_bulleted_paragraph_has_no_annotations() {
    for (vector, pdf) in export_both(&deck(&[("plain words", false)])) {
        assert!(link_rects(&pdf).is_empty(), "vector: {vector}");
    }
}
