//! `a:normAutofit` (ECMA-376 Part 1 §21.1.2.1.3) percentages written with a trailing percent sign
//! (`fontScale="62.5%"`, `lnSpcReduction="20%"`) read the same as the 1000ths-of-a-percent form
//! (`62500`, `20000`); a save always writes the 1000ths form.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::text::{AutoFit, BodyProps, Paragraph, Run, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![Shape {
        id,
        name: "Fit".into(),
        xfrm: Some(Xfrm::new(40.0, 40.0, 300.0, 100.0)),
        text: Some(TextBody {
            body: BodyProps { autofit: Some(AutoFit::Shrink { font_scale: Some(0.8), line_reduction: 0.1 }), ..Default::default() },
            paragraphs: vec![Paragraph { runs: vec![Run::new("Shrunk text")], ..Default::default() }],
            ..Default::default()
        }),
        ..Default::default()
    }];
    p
}

/// Re-zip `bytes` with `ppt/slides/slide1.xml` passed through `edit`.
fn edit_slide(bytes: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut src = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            data = edit(std::str::from_utf8(&data).expect("utf8")).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut s).expect("read");
    s
}

/// Import a deck whose `a:normAutofit` attributes are replaced by `attrs`.
fn read_with(attrs: &str) -> Option<AutoFit> {
    let bytes = deckcraft_pptx::export(&deck()).expect("export");
    let bytes = edit_slide(&bytes, |xml| {
        let at = xml.find("<a:normAutofit").unwrap_or_else(|| panic!("no normAutofit written:\n{xml}"));
        let end = at + xml[at..].find("/>").expect("normAutofit end") + 2;
        format!("{}<a:normAutofit {attrs}/>{}", &xml[..at], &xml[end..])
    });
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let s = p.slides[0].shapes.iter().find(|s| s.name == "Fit").expect("shape");
    s.text.as_ref().expect("text").body.autofit
}

fn assert_shrink(got: Option<AutoFit>, scale: f64, red: f64) {
    match got {
        Some(AutoFit::Shrink { font_scale: Some(f), line_reduction: l }) => {
            assert!((f - scale).abs() < 1e-9, "font_scale {f}, want {scale}");
            assert!((l - red).abs() < 1e-9, "line_reduction {l}, want {red}");
        }
        other => panic!("want Shrink {{ {scale}, {red} }}, got {other:?}"),
    }
}

#[test]
fn thousandths_form_reads() {
    assert_shrink(read_with(r#"fontScale="62500" lnSpcReduction="20000""#), 0.625, 0.2);
}

#[test]
fn percent_sign_form_reads() {
    assert_shrink(read_with(r#"fontScale="62.5%" lnSpcReduction="20%""#), 0.625, 0.2);
}

#[test]
fn percent_sign_font_scale_alone() {
    assert_shrink(read_with(r#"fontScale="85%""#), 0.85, 0.0);
}

#[test]
fn percent_sign_resaves_as_thousandths() {
    let bytes = deckcraft_pptx::export(&deck()).expect("export");
    let bytes = edit_slide(&bytes, |xml| {
        let at = xml.find("<a:normAutofit").expect("normAutofit");
        let end = at + xml[at..].find("/>").expect("end") + 2;
        format!("{}<a:normAutofit fontScale=\"62.5%\" lnSpcReduction=\"20%\"/>{}", &xml[..at], &xml[end..])
    });
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("resave"));
    assert!(xml.contains(r#"fontScale="62500""#) && xml.contains(r#"lnSpcReduction="20000""#), "resave:\n{xml}");
    assert!(!xml.contains('%'), "a save must not write the percent-sign form:\n{xml}");
}

/// `a:spcPct` (§21.1.2.2.11) under `a:lnSpc` / `a:spcBef`: the percent-sign form reads like `150000`.
fn line_spacing_read_with(val: &str) -> Option<deckcraft_model::text::Spacing> {
    let bytes = deckcraft_pptx::export(&deck()).expect("export");
    let bytes = edit_slide(&bytes, |xml| {
        let at = xml.find("<a:p>").unwrap_or_else(|| panic!("no plain <a:p> written:\n{xml}"));
        let ins = at + "<a:p>".len();
        format!(
            "{}<a:pPr><a:lnSpc><a:spcPct val=\"{val}\"/></a:lnSpc><a:spcBef><a:spcPct val=\"{val}\"/></a:spcBef></a:pPr>{}",
            &xml[..ins],
            &xml[ins..]
        )
    });
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let s = p.slides[0].shapes.iter().find(|s| s.name == "Fit").expect("shape");
    let para = &s.text.as_ref().expect("text").paragraphs[0].props;
    assert_eq!(para.line_spacing, para.space_before, "lnSpc and spcBef were written with the same value");
    para.line_spacing
}

#[test]
fn spacing_percent_both_forms() {
    use deckcraft_model::text::Spacing;
    for (val, want) in [("150000", 1.5), ("150%", 1.5), ("87.5%", 0.875)] {
        match line_spacing_read_with(val) {
            Some(Spacing::Pct(v)) => assert!((v - want).abs() < 1e-9, "spcPct val={val}: got {v}, want {want}"),
            other => panic!("spcPct val={val}: want Pct({want}), got {other:?}"),
        }
    }
}
