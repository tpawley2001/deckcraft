//! `a:uFill` (ECMA-376 Part 1 §21.1.2.3, `CT_TextUnderlineFillGroupWrapper`) keeps a gradient,
//! pattern or explicit `a:noFill` underline fill through import and export, and an explicit
//! `a:uFillTx` or solid `a:uFill` still reads as before.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::style::Fill;
use deckcraft_model::{LayoutType, defaults};

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const SLIDE: &str = "ppt/slides/slide1.xml";

fn base() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let s = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(s));
    deckcraft_pptx::export(&p).expect("export")
}

fn patch(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).expect("entry");
        let n = e.name().to_owned();
        let mut b = Vec::new();
        e.read_to_end(&mut b).expect("read");
        if n == name {
            b = f(std::str::from_utf8(&b).expect("xml")).into_bytes();
        }
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&b).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect("part").read_to_string(&mut s).expect("UTF-8");
    s
}

/// A one-shape slide whose run carries `rpr` children.
fn slide(rpr: &str) -> Vec<u8> {
    let xml = format!(
        r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="{A}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="probe"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr u="sng">{rpr}</a:rPr><a:t>Underlined</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    );
    patch(&base(), SLIDE, |_| xml.clone())
}

fn run_props(bytes: &[u8]) -> deckcraft_model::text::RunProps {
    let p = deckcraft_pptx::import(bytes).expect("import");
    p.slides[0].shapes[0].text.as_ref().expect("text").paragraphs[0].runs[0].props.clone()
}

fn roundtrip(bytes: &[u8]) -> (deckcraft_model::text::RunProps, String) {
    let p = deckcraft_pptx::import(bytes).expect("import");
    let props = p.slides[0].shapes[0].text.as_ref().expect("text").paragraphs[0].runs[0].props.clone();
    let p: deckcraft_model::Presentation = serde_json::from_slice(&serde_json::to_vec(&p).expect("native encode")).expect("native decode");
    let out = deckcraft_pptx::export(&p).expect("export");
    (props, part(&out, SLIDE))
}

const GRADIENT: &str = r#"<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="123456"/></a:gs><a:gs pos="100000"><a:srgbClr val="ABCDEF"/></a:gs></a:gsLst><a:lin ang="5400000" scaled="1"/></a:gradFill>"#;

#[test]
fn explicit_no_fill_underline_is_kept() {
    let (props, xml) = roundtrip(&slide("<a:uFill><a:noFill/></a:uFill>"));
    assert_eq!(props.underline_fill, Some(Fill::None));
    assert_eq!((props.underline_color, props.underline_fill_follows_text), (None, None));
    assert!(xml.contains("<a:uFill><a:noFill/></a:uFill>"), "{xml}");
}

#[test]
fn solid_underline_keeps_the_legacy_colour_field() {
    let (props, xml) = roundtrip(&slide(r#"<a:uFill><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:uFill>"#));
    assert_eq!(props.underline_fill, None);
    assert!(props.underline_color.is_some());
    assert!(xml.contains(r#"<a:uFill><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:uFill>"#), "{xml}");
}

#[test]
fn follow_text_underline_is_kept() {
    let (props, xml) = roundtrip(&slide("<a:uFillTx/>"));
    assert_eq!((props.underline_fill, props.underline_fill_follows_text), (None, Some(true)));
    assert!(xml.contains("<a:uFillTx/>"), "{xml}");
}

#[test]
fn first_authored_underline_fill_choice_wins() {
    let (props, xml) = roundtrip(&slide(&format!("<a:uFill>{GRADIENT}</a:uFill><a:uFillTx/>")));
    assert!(matches!(props.underline_fill, Some(Fill::Gradient(_))));
    assert_eq!(props.underline_fill_follows_text, None);
    assert!(!xml.contains("uFillTx"), "{xml}");
    let (props, xml) = roundtrip(&slide(&format!("<a:uFillTx/><a:uFill>{GRADIENT}</a:uFill>")));
    assert_eq!((props.underline_fill, props.underline_fill_follows_text), (None, Some(true)));
    assert!(!xml.contains("gradFill"), "{xml}");
}

#[test]
fn underline_fill_is_written_before_the_typefaces() {
    let (_, xml) = roundtrip(&slide(&format!(r#"<a:uFill>{GRADIENT}</a:uFill><a:latin typeface="Liberation Serif"/>"#)));
    let fill = xml.find("<a:uFill>").expect("uFill");
    let latin = xml.find("<a:latin").expect("latin");
    assert!(fill < latin, "{xml}");
}

#[test]
fn picture_underline_fill_is_not_kept() {
    let (props, xml) = roundtrip(&slide(r#"<a:uFill><a:blipFill><a:blip r:embed="rId9"/></a:blipFill></a:uFill>"#));
    assert_eq!(props.underline_fill, Some(Fill::None));
    assert!(!xml.contains("blipFill"), "{xml}");
}

#[test]
fn underline_fill_inherits_from_the_list_style() {
    let xml = format!(
        r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="{A}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="probe"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle><a:lvl1pPr><a:defRPr u="sng"><a:uFill>{GRADIENT}</a:uFill></a:defRPr></a:lvl1pPr></a:lstStyle><a:p><a:r><a:rPr lang="en-US"/><a:t>Inherited</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    );
    let bytes = patch(&base(), SLIDE, |_| xml.clone());
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let body = p.slides[0].shapes[0].text.as_ref().expect("text");
    let level = body.list_style.level(0).expect("level");
    assert!(matches!(level.run.underline_fill, Some(Fill::Gradient(_))));
    assert_eq!(body.paragraphs[0].runs[0].props.underline_fill, None);
    let out = deckcraft_pptx::export(&p).expect("export");
    let xml = part(&out, SLIDE);
    assert!(xml.contains("<a:uFill><a:gradFill"), "{xml}");
    let p = deckcraft_pptx::import(&out).expect("reimport");
    let level = p.slides[0].shapes[0].text.as_ref().expect("text").list_style.level(0).expect("level");
    assert!(matches!(level.run.underline_fill, Some(Fill::Gradient(_))));
}

#[test]
fn explicit_choice_on_the_run_suppresses_the_inherited_fill() {
    let xml = format!(
        r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="{A}"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="probe"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle><a:lvl1pPr><a:defRPr u="sng"><a:uFill>{GRADIENT}</a:uFill></a:defRPr></a:lvl1pPr></a:lstStyle><a:p><a:r><a:rPr lang="en-US"><a:uFillTx/></a:rPr><a:t>Own</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    );
    let props = run_props(&patch(&base(), SLIDE, |_| xml.clone()));
    assert_eq!((props.underline_fill, props.underline_fill_follows_text), (None, Some(true)));
}
