//! Text and bullet font elements keep `panose`, `pitchFamily` and `charset` on save
//! (`CT_TextFont`, ECMA-376 Part 1 §21.1.2.3.7 latin, §21.1.2.3.3 ea, §21.1.2.3.1 cs,
//! §21.1.2.3.10 sym, §21.1.2.4.10 buFont).
//! NOTE FOR THE IMPLEMENTER: this file was not compile-checked when written; fixing a compile error in
//! its helper code is fine, never its assertions.
//! SPEC ADDENDUM (overrides the spec's "don't change theme fonts"): also keep panose/pitchFamily/charset
//! on the theme's `a:majorFont`/`a:minorFont` `a:latin`/`a:ea`/`a:cs` (read/theme.rs and write/theme.rs
//! `font_set`; `FontSet` in crates/model/src/theme.rs gets `latin_attrs`/`ea_attrs`/`cs_attrs:
//! Option<FontAttrs>`, reusing `FontAttrs`). `theme_fonts_keep_their_panose` covers it. Still don't touch
//! font substitution in crates/fonts.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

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
    let lst = r#"<a:lstStyle><a:lvl1pPr><a:defRPr><a:latin typeface="Georgia" panose="02040502050405020303" pitchFamily="18" charset="0"/></a:defRPr></a:lvl1pPr></a:lstStyle>"#;
    let p1 = concat!(
        r#"<a:p><a:r><a:rPr lang="en-US" dirty="0"><a:latin typeface="Trebuchet MS" panose="020B0603020202020204" pitchFamily="34" charset="0"/><a:ea typeface="MS Gothic" panose="020B0609070205080204" pitchFamily="49" charset="-128"/><a:cs typeface="Tahoma" panose="020B0604030504040204" pitchFamily="34" charset="-79"/></a:rPr><a:t>Fonts</a:t></a:r>"#,
        r#"<a:r><a:rPr lang="en-US" dirty="0"><a:sym typeface="Wingdings" pitchFamily="2" charset="2"/></a:rPr><a:t>Sym</a:t></a:r></a:p>"#,
    );
    let p2 = r#"<a:p><a:pPr marL="342900" indent="-342900"><a:buFont typeface="Wingdings" panose="05000000000000000000" pitchFamily="2" charset="2"/><a:buChar char="&#167;"/></a:pPr><a:r><a:rPr lang="en-US" dirty="0"/><a:t>Bullet</a:t></a:r></a:p>"#;
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Fonts"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="4572000" cy="1828800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/>{lst}{p1}{p2}</p:txBody></p:sp></p:spTree>"#
    )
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
        if n == "ppt/theme/theme1.xml" {
            *d = with_theme_font_attrs(&String::from_utf8(d.clone()).unwrap()).into_bytes();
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
#[expect(dead_code, reason = "helper kept for run-level checks")]
fn rpr<'a>(el: &'a str, text: &str) -> &'a str {
    let t = el.find(&format!("<a:t>{text}</a:t>")).expect("run text");
    let i = el[..t].rfind("<a:rPr").expect("rPr");
    &el[i..t]
}

/// Give the theme's major and minor latin fonts a panose (PowerPoint's themes always carry one).
fn with_theme_font_attrs(xml: &str) -> String {
    let mut out = xml.to_string();
    for (set, face, panose) in [("<a:majorFont>", "Calibri Light", "020F0302020204030204"), ("<a:minorFont>", "Calibri", "020F0502020204030204")] {
        let i = out.find(set).unwrap_or_else(|| panic!("no {set} in theme"));
        let l = out[i..].find("<a:latin ").expect("latin") + i;
        let e = out[l..].find("/>").expect("latin end") + l + 2;
        out.replace_range(l..e, &format!(r#"<a:latin typeface="{face}" panose="{panose}"/>"#));
    }
    out
}

fn saved_theme() -> String {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reopen")).expect("export again");
    let (_, d) = entries(&twice).into_iter().find(|(n, _)| n.starts_with("ppt/theme/theme") && n.ends_with(".xml")).expect("theme");
    String::from_utf8(d).unwrap()
}

fn saved() -> String {
    let p = deckcraft_pptx::import(&source()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reopen")).expect("export again");
    element(&slide1(&twice), "p:sp", "Fonts").to_string()
}

/// The self-closing `<tag .../>` element whose `typeface` is `face`.
fn font_el<'a>(xml: &'a str, tag: &str, face: &str) -> &'a str {
    let key = format!(r#"<{tag} typeface="{face}""#);
    let i = xml.find(&key).unwrap_or_else(|| panic!("no {key} in {xml}"));
    let end = xml[i..].find("/>").expect("self-closing") + i + 2;
    &xml[i..end]
}

fn check(xml: &str, tag: &str, face: &str, panose: Option<&str>, pitch: &str, charset: &str) {
    let el = font_el(xml, tag, face);
    if let Some(p) = panose {
        assert!(el.contains(&format!(r#"panose="{p}""#)), "{el}");
    } else {
        assert!(!el.contains("panose="), "{el}");
    }
    assert!(el.contains(&format!(r#"pitchFamily="{pitch}""#)), "{el}");
    assert!(el.contains(&format!(r#"charset="{charset}""#)), "{el}");
    // Schema attribute order: typeface, panose, pitchFamily, charset.
    let t = el.find("typeface=").unwrap();
    let pf = el.find("pitchFamily=").unwrap();
    let cs = el.find("charset=").unwrap();
    assert!(t < pf && pf < cs, "{el}");
    if let Some(pa) = el.find("panose=") {
        assert!(t < pa && pa < pf, "{el}");
    }
}

#[test]
fn run_fonts_keep_their_attributes() {
    let sp = saved();
    check(&sp, "a:latin", "Trebuchet MS", Some("020B0603020202020204"), "34", "0");
    check(&sp, "a:ea", "MS Gothic", Some("020B0609070205080204"), "49", "-128");
    check(&sp, "a:cs", "Tahoma", Some("020B0604030504040204"), "34", "-79");
    check(&sp, "a:sym", "Wingdings", None, "2", "2");
}

#[test]
fn list_style_fonts_keep_their_attributes() {
    let sp = saved();
    let lst = &sp[sp.find("<a:lstStyle").expect("lstStyle")..];
    let lst = &lst[..lst.find("</a:lstStyle>").expect("closed")];
    check(lst, "a:latin", "Georgia", Some("02040502050405020303"), "18", "0");
}

#[test]
fn bullet_font_keeps_its_attributes() {
    let sp = saved();
    check(&sp, "a:buFont", "Wingdings", Some("05000000000000000000"), "2", "2");
}

#[test]
fn inherited_fonts_are_not_written_onto_runs() {
    // The "Bullet" run sets no font: saving must not copy the list style's Georgia attrs onto it.
    let sp = saved();
    let t = sp.find("<a:t>Bullet</a:t>").expect("run");
    let r = &sp[sp[..t].rfind("<a:rPr").expect("rPr")..t];
    assert!(!r.contains("panose") && !r.contains("pitchFamily"), "{r}");
}

#[test]
fn theme_fonts_keep_their_panose() {
    let th = saved_theme();
    for (set, face, panose) in [("<a:majorFont>", "Calibri Light", "020F0302020204030204"), ("<a:minorFont>", "Calibri", "020F0502020204030204")] {
        let fs = &th[th.find(set).unwrap_or_else(|| panic!("no {set}"))..];
        let el = font_el(fs, "a:latin", face);
        assert!(el.contains(&format!(r#"panose="{panose}""#)), "{el}");
    }
}
