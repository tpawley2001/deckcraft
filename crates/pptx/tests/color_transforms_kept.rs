//! Colour transforms beyond tint/shade/Mod/Off (ECMA-376 Part 1 §20.1.2.3: gamma, invGamma, red,
//! redOff, green, greenOff, blue, blueOff, hue, sat, lum) are read, applied and kept on save.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_color::{ColorTransform, Rgba, apply};
use deckcraft_model::{LayoutType, defaults};

fn t(name: &str, val: Option<i32>) -> ColorTransform {
    ColorTransform::from_xml(name, val).unwrap_or_else(|| panic!("{name} is not a known colour transform"))
}

fn hex(c: Rgba) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

#[test]
fn transforms_resolve() {
    // Expected values computed with Python's colorsys / the sRGB transfer function.
    let base = Rgba::from_hex("336699").unwrap();
    let cases: &[(&[(&str, Option<i32>)], &str)] = &[
        (&[("red", Some(100_000))], "FF6699"),
        (&[("redOff", Some(20_000))], "856699"),
        (&[("green", Some(0))], "330099"),
        (&[("blueOff", Some(-20_000))], "336661"),
        (&[("hue", Some(0))], "993333"),
        (&[("sat", Some(0))], "666666"),
        (&[("lum", Some(60_000))], "6699CC"),
        (&[("invGamma", None), ("gamma", None)], "336699"),
    ];
    for (mods, want) in cases {
        let mods: Vec<ColorTransform> = mods.iter().map(|(n, v)| t(n, *v)).collect();
        assert_eq!(hex(apply(base, &mods)), *want, "{mods:?}");
    }
    let grey = Rgba::from_hex("808080").unwrap();
    assert_eq!(hex(apply(grey, &[t("invGamma", None)])), "373737"); // 128 -> 55
    assert_eq!(hex(apply(Rgba::from_hex("373737").unwrap(), &[t("gamma", None)])), "808080");
}

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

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

const MODS: &str = r#"<a:invGamma/><a:hue val="1200000"/><a:sat val="50000"/><a:lum val="40000"/><a:red val="10000"/><a:redOff val="5000"/><a:green val="20000"/><a:greenOff val="-5000"/><a:blue val="30000"/><a:blueOff val="7000"/><a:gamma/>"#;

fn with_mods() -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            let sp = format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="336699">{MODS}</a:srgbClr></a:solidFill></p:spPr></p:sp></p:spTree>"#
            );
            *d = String::from_utf8(d.clone()).unwrap().replacen("</p:spTree>", &sp, 1).into_bytes();
        }
    }
    pack(&list)
}

fn slide_xml(bytes: &[u8]) -> String {
    let e = entries(bytes);
    String::from_utf8(e.into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").expect("slide1").1).unwrap()
}

#[test]
fn transforms_kept_in_order_on_save() {
    let p = deckcraft_pptx::import(&with_mods()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export 2");
    for bytes in [&once, &twice] {
        let xml = slide_xml(bytes);
        let start = xml.find(r#"<a:srgbClr val="336699">"#).expect("fill colour kept");
        let end = start + xml[start..].find("</a:srgbClr>").expect("closed");
        let inner = &xml[start + r#"<a:srgbClr val="336699">"#.len()..end];
        assert_eq!(inner.replace(" />", "/>"), MODS);
    }
}
