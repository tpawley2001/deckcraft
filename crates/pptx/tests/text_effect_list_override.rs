//! An explicit text effect list (`a:effectLst` in `a:rPr` / `a:defRPr`) replaces the inherited one
//! as a whole: an empty list means "no shadow/glow" over a master or list-style shadow, and it is
//! kept on save (ECMA-376 Part 1 §21.1.2.3.9, §21.1.2.3.2, §20.1.8.26).
//! NOTE FOR THE IMPLEMENTER: this file was not compile-checked when written; fixing a compile error in
//! its helper code is fine, never its assertions.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, Shape, defaults, resolve};

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).expect("entry");
            let mut d = vec![];
            e.read_to_end(&mut d).expect("read");
            (e.name().to_string(), d)
        })
        .collect()
}

fn pack(list: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (n, d) in list {
        out.start_file(n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn shapes_xml() -> String {
    let lst = r#"<a:lstStyle><a:lvl1pPr><a:defRPr>SHDW</a:defRPr></a:lvl1pPr></a:lstStyle>"#;
    let p1 = concat!(
        r#"<a:p><a:r><a:rPr lang="en-US" dirty="0"><a:effectLst/></a:rPr><a:t>NoFx</a:t></a:r>"#,
        r#"<a:r><a:rPr lang="en-US" dirty="0"/><a:t>Inherit</a:t></a:r>"#,
        r#"<a:r><a:rPr lang="en-US" dirty="0"><a:effectLst>GLOW</a:effectLst></a:rPr><a:t>GlowOnly</a:t></a:r></a:p>"#,
    );
    let p2 = r#"<a:p><a:pPr><a:defRPr><a:effectLst/></a:defRPr></a:pPr><a:r><a:rPr lang="en-US" dirty="0"/><a:t>ParaNoFx</a:t></a:r><a:endParaRPr lang="en-US" dirty="0"><a:effectLst/></a:endParaRPr></a:p>"#;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Fx"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="4572000" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/>{lst}{p1}{p2}</p:txBody></p:sp></p:spTree>"#
    )
    .replace("SHDW", r#"<a:outerShdw blurRad="38100" dist="38100" dir="2700000" algn="tl"><a:srgbClr val="000000"><a:alpha val="43137"/></a:srgbClr></a:outerShdw>"#)
    .replace("GLOW", r#"<a:glow rad="63500"><a:srgbClr val="FFC000"/></a:glow>"#)
}

fn source() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    let mut list = entries(&deckcraft_pptx::export(&p).expect("export"));
    let mut done = false;
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            let s = String::from_utf8(d.clone()).unwrap();
            assert!(s.contains("</p:spTree>"));
            *d = s.replacen("</p:spTree>", &shapes_xml(), 1).into_bytes();
            done = true;
        }
    }
    assert!(done, "no slide1.xml");
    pack(&list)
}

fn slide1(bytes: &[u8]) -> String {
    let (_, d) = entries(bytes).into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").expect("slide1");
    String::from_utf8(d).unwrap()
}

/// The XML of the element starting at `<tag` whose text contains `name="..."`.
fn element<'a>(xml: &'a str, tag: &str, name: &str) -> &'a str {
    let close = format!("</{tag}>");
    let mut from = 0;
    while let Some(i) = xml[from..].find(&format!("<{tag}>")).map(|i| i + from) {
        let end = xml[i..].find(&close).map(|e| i + e + close.len()).expect("closed");
        let el = &xml[i..end];
        if el.contains(&format!(r#"name="{name}""#)) {
            return el;
        }
        from = end;
    }
    panic!("no {tag} named {name} in {xml}");
}

/// The `a:rPr` of the run whose text is `text`.
fn rpr<'a>(el: &'a str, text: &str) -> &'a str {
    let t = el.find(&format!("<a:t>{text}</a:t>")).expect("run text");
    let i = el[..t].rfind("<a:rPr").expect("rPr");
    &el[i..t]
}

fn shape(p: &deckcraft_model::Presentation) -> &Shape {
    p.slides[0].shapes.iter().find(|s| s.name == "Fx").expect("shape Fx")
}

/// Resolved props of run `run` in paragraph `para` of the "Fx" box.
fn resolved(p: &deckcraft_model::Presentation, para: usize, run: usize) -> deckcraft_model::text::RunProps {
    let s = shape(p);
    let ctx = resolve::Ctx::for_slide(p, &p.slides[0]).expect("ctx");
    let paras = &s.text.as_ref().expect("text").paragraphs;
    resolve::run(&ctx, s, &paras[para], &paras[para].runs[run].props)
}

fn saved() -> String {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reopen")).expect("export again");
    element(&slide1(&twice), "p:sp", "Fx").to_string()
}

/// The XML of the last `<tag ...>` element (self-closing or not) starting before the end of the first `text`.
fn props_before<'a>(el: &'a str, tag: &str, text: &str) -> &'a str {
    let t = el.find(text).expect("marker") + text.len();
    let i = el[..t].rfind(&format!("<{tag}")).expect("props");
    let rest = &el[i..];
    let close = format!("</{tag}>");
    let selfclose = rest.find("/>").expect("tag end");
    let open_end = rest.find('>').expect(">");
    if open_end == selfclose + 1 {
        return &rest[..selfclose + 2];
    }
    &rest[..rest.find(&close).expect("closed") + close.len()]
}

fn has_empty_effect_list(xml: &str) -> bool {
    xml.contains("<a:effectLst/>") || xml.contains("<a:effectLst></a:effectLst>")
}

#[test]
fn inherited_shadow_reaches_a_run_without_its_own_list() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let r = resolved(&p, 0, 1);
    assert!(r.shadow.is_some(), "list-style shadow should apply: {r:?}");
}

#[test]
fn empty_list_on_the_run_removes_the_inherited_shadow() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let r = resolved(&p, 0, 0);
    assert!(r.shadow.is_none() && r.glow.is_none() && r.inner_shadow.is_none() && r.reflection.is_none() && r.soft_edge.is_none(), "{r:?}");
}

#[test]
fn own_list_replaces_the_inherited_one_as_a_whole() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let r = resolved(&p, 0, 2);
    let g = r.glow.as_ref().expect("own glow");
    assert!((g.radius - 5.0).abs() < 0.01, "63500 EMU = 5 pt: {g:?}");
    assert!(r.shadow.is_none(), "the run's own list has no shadow, so none is inherited: {r:?}");
}

#[test]
fn empty_list_on_the_paragraph_defaults_reaches_its_runs() {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let r = resolved(&p, 1, 0);
    assert!(r.shadow.is_none(), "paragraph defRPr has an empty effect list: {r:?}");
}

#[test]
fn empty_lists_are_kept_on_save() {
    let sp = saved();
    let nofx = props_before(&sp, "a:rPr", "<a:t>NoFx</a:t>");
    assert!(has_empty_effect_list(nofx), "{nofx}");
    let inherit = props_before(&sp, "a:rPr", "<a:t>Inherit</a:t>");
    assert!(!inherit.contains("effectLst"), "no list was written for this run: {inherit}");
    let glow = props_before(&sp, "a:rPr", "<a:t>GlowOnly</a:t>");
    assert!(glow.contains("<a:glow ") && !glow.contains("outerShdw"), "{glow}");
    let def = props_before(&sp, "a:defRPr", "<a:t>ParaNoFx</a:t>");
    assert!(has_empty_effect_list(def), "{def}");
    let end = props_before(&sp, "a:endParaRPr", "<a:endParaRPr");
    assert!(has_empty_effect_list(end), "{end}");
    // The list style's shadow is still there.
    let lst = &sp[sp.find("<a:lstStyle").expect("lstStyle")..];
    assert!(lst[..lst.find("</a:lstStyle>").expect("closed")].contains("<a:outerShdw "), "{sp}");
}
