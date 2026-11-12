//! A missing "Arial Narrow" exports as the embedded Liberation Sans subset drawn under a
//! horizontal scale of 0.82 (Arial's glyphs condensed as Arial Narrow's are), with its text intact.

use std::sync::Arc;

use deckcraft_fonts::FontDb;
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Name, Object, Stream};

fn deck(font: &str) -> Presentation {
    let mut p = Presentation::default();
    let mut body = TextBody::from_text("HHHH");
    for paragraph in &mut body.paragraphs {
        for run in &mut paragraph.runs {
            run.props.font = Some(font.into());
            run.props.size = Some(40.0);
        }
    }
    let shape = Shape { id: ShapeId(9200), xfrm: Some(Xfrm::new(40.0, 40.0, 500.0, 100.0)), text_box: true, text: Some(body), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

/// |a / d| of every `cm` on the first page.
fn x_scales(bytes: &[u8]) -> Vec<f64> {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let mut out = Vec::new();
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        if let TypedInstruction::Transform(t) = op {
            let (a, d) = (t.0.as_f64(), t.3.as_f64());
            if d != 0.0 {
                out.push((a / d).abs());
            }
        }
    }
    out
}

/// Every `/BaseFont` name in the file and every character the ToUnicode maps give.
fn fonts_and_chars(bytes: &[u8]) -> (Vec<String>, String) {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let (mut names, mut chars) = (Vec::new(), String::new());
    for obj in pdf.objects() {
        if let Object::Dict(d) = obj {
            if let Some(n) = d.get::<Name<'_>>(b"BaseFont".as_slice()) {
                names.push(String::from_utf8_lossy(n.as_ref()).into_owned());
            }
            if let Some(cmap) = d.get::<Stream<'_>>(b"ToUnicode".as_slice())
                && let Ok(data) = cmap.decoded()
            {
                chars.push_str(&String::from_utf8_lossy(&data));
            }
        }
    }
    (names, chars)
}

#[test]
fn arial_narrow_pdf_is_scaled_liberation_sans() {
    if FontDb::global().has_family("Arial Narrow") {
        return;
    }
    let opts = PdfOptions { layout: PageLayout::Slides, ..Default::default() };
    let narrow = export(&deck("Arial Narrow"), &opts).expect("export");
    let arial = export(&deck("Arial"), &opts).expect("export");
    let condensed = |v: &[f64]| v.iter().any(|r| (r - 0.82).abs() < 0.005);
    assert!(condensed(&x_scales(&narrow)), "no 0.82 horizontal scale: {:?}", x_scales(&narrow));
    assert!(!condensed(&x_scales(&arial)), "Arial is condensed: {:?}", x_scales(&arial));
    let (names, cmap) = fonts_and_chars(&narrow);
    assert!(names.iter().any(|n| n.contains("LiberationSans")), "{names:?}");
    // 'H' is U+0048: the text layer still reads "H".
    assert!(cmap.contains("<0048>"), "no H in the ToUnicode map: {cmap}");
}
