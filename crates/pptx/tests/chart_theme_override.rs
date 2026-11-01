//! A chart's theme override part (`a:themeOverride`, ECMA-376 Part 1 §14.2.8) survives open and
//! save, still referenced from the chart part.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};

const REL_TYPE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride";
const CT: &str = "application/vnd.openxmlformats-officedocument.themeOverride+xml";
const OVERRIDE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:clrScheme name="Source"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2><a:lt2><a:srgbClr val="EEECE1"/></a:lt2><a:accent1><a:srgbClr val="00B050"/></a:accent1><a:accent2><a:srgbClr val="C0504D"/></a:accent2><a:accent3><a:srgbClr val="9BBB59"/></a:accent3><a:accent4><a:srgbClr val="8064A2"/></a:accent4><a:accent5><a:srgbClr val="4BACC6"/></a:accent5><a:accent6><a:srgbClr val="F79646"/></a:accent6><a:hlink><a:srgbClr val="0000FF"/></a:hlink><a:folHlink><a:srgbClr val="800080"/></a:folHlink></a:clrScheme><a:fontScheme name="Source"><a:majorFont><a:latin typeface="Cambria"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Office"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="38100"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeOverride>"#;

fn chart_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Bars".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 300.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    for s in &mut chart.series {
        s.fill = None;
    }
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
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
    let opts = zip::write::SimpleFileOptions::default();
    for (n, d) in list {
        out.start_file(n, opts).expect("start");
        out.write_all(d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

/// Add `ppt/theme/themeOverride1.xml` to the first chart part, as Office does for a pasted chart.
fn with_override(bytes: &[u8]) -> Vec<u8> {
    let mut list = entries(bytes);
    let chart = list.iter().map(|(n, _)| n.clone()).find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml")).expect("chart part");
    let file = chart.rsplit('/').next().unwrap().to_string();
    let rels_name = format!("ppt/charts/_rels/{file}.rels");
    let rel = format!(r#"<Relationship Id="rIdTo1" Type="{REL_TYPE}" Target="../theme/themeOverride1.xml"/>"#);
    match list.iter_mut().find(|(n, _)| *n == rels_name) {
        Some((_, d)) => {
            let s = String::from_utf8(d.clone()).unwrap().replacen("</Relationships>", &format!("{rel}</Relationships>"), 1);
            *d = s.into_bytes();
        }
        None => list.push((
            rels_name,
            format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rel}</Relationships>"#).into_bytes(),
        )),
    }
    let ct = list.iter_mut().find(|(n, _)| n == "[Content_Types].xml").expect("content types");
    let s = String::from_utf8(ct.1.clone()).unwrap().replacen(
        "</Types>",
        &format!(r#"<Override PartName="/ppt/theme/themeOverride1.xml" ContentType="{CT}"/></Types>"#),
        1,
    );
    ct.1 = s.into_bytes();
    list.push(("ppt/theme/themeOverride1.xml".into(), OVERRIDE.as_bytes().to_vec()));
    pack(&list)
}

#[test]
fn chart_theme_override_survives_a_round_trip() {
    let p = deckcraft_pptx::import(&with_override(&chart_deck())).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let list = entries(&out);
    let text = |n: &str| list.iter().find(|(m, _)| m == n).map(|(_, d)| String::from_utf8_lossy(d).into_owned());
    // Some chart part's rels points at a theme override part that exists and holds accent1 00B050.
    let mut found = false;
    for (n, d) in &list {
        if !(n.starts_with("ppt/charts/_rels/") && n.ends_with(".rels")) {
            continue;
        }
        let s = String::from_utf8_lossy(d);
        for rel in s.split("<Relationship ").filter(|r| r.contains(REL_TYPE)) {
            let target = rel.split("Target=\"").nth(1).and_then(|t| t.split('"').next()).expect("target");
            let part = format!("ppt/{}", target.trim_start_matches("../"));
            let xml = text(&part).unwrap_or_else(|| panic!("override part {part} missing"));
            assert!(xml.contains("themeOverride") && xml.contains("00B050"), "{xml}");
            let ct = text("[Content_Types].xml").unwrap();
            assert!(ct.contains(&format!("/{part}")) && ct.contains(CT), "content type for {part}");
            found = true;
        }
    }
    assert!(found, "no chart keeps its theme override");
}
