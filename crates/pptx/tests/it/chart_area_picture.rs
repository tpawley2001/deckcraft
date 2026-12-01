//! A chart area filled with a picture or texture (`a:blipFill` in `c:chartSpace/c:spPr`, image
//! resolved through the chart part's relationships) and its outline are read, drawn and kept.
//! Stretch and tile modes, the outline, the solid case, an unchanged save and a rebuilt chart.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::style::{ColorBase, Fill, PictureMode};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

/// `a:ln w="28575"` in points.
const OUTLINE_PT: f64 = 28575.0 / 12700.0;

const IMAGE: &str = "ppt/media/chartfill1.png";

const STRETCH: &str = r#"<c:spPr><a:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:ln w="28575"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#;
const TILE: &str =
    r#"<c:spPr><a:blipFill><a:blip r:embed="rIdImg"/><a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/></a:blipFill></c:spPr>"#;
const SOLID: &str = r#"<c:spPr><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></c:spPr>"#;
const SCHEME_LINE: &str = r#"<c:spPr><a:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:ln w="28575"><a:solidFill><a:schemeClr val="accent1"><a:lumMod val="75000"/></a:schemeClr></a:solidFill></a:ln></c:spPr>"#;

fn png() -> Vec<u8> {
    let img = image::RgbImage::from_pixel(4, 4, image::Rgb([255, 0, 0]));
    let mut out = Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).expect("png");
    out.into_inner()
}

fn base_pptx() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut c = Chart::sample(ChartType::Column);
    c.chart_fill = None;
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 300.0)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(c));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn parts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).expect("entry");
            let mut data = vec![];
            f.read_to_end(&mut data).expect("read");
            (f.name().to_string(), data)
        })
        .collect()
}

/// The deck with `sp_pr` as the chart area's `c:spPr` and an image relationship from the chart
/// part to a 4 × 4 red PNG.
fn deck(sp_pr: &str) -> Vec<u8> {
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut chart_part = None;
    for (name, mut data) in parts(&base_pptx()) {
        // The workbook written for the chart goes: the chart part gets relationships of its own.
        if name.starts_with("ppt/charts/_rels/") || name.starts_with("ppt/embeddings/") {
            continue;
        }
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            let xml = String::from_utf8(data).expect("chart xml");
            let xml = match (xml.find("<c:externalData"), xml.find("</c:externalData>")) {
                (Some(a), Some(b)) => format!("{}{}", &xml[..a], &xml[b + "</c:externalData>".len()..]),
                _ => xml,
            };
            assert!(xml.contains("</c:chart>") && !xml.contains("<c:spPr><a:blipFill"), "{xml}");
            data = xml.replacen("</c:chart>", &format!("</c:chart>{sp_pr}"), 1).into_bytes();
            chart_part = Some(name.clone());
        } else if name == "[Content_Types].xml" {
            let xml = String::from_utf8(data).expect("content types");
            data = xml.replacen("</Types>", &format!(r#"<Override PartName="/{IMAGE}" ContentType="image/png"/></Types>"#), 1).into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    let chart_part = chart_part.expect("chart part");
    let file = chart_part.rsplit('/').next().unwrap_or("chart1.xml");
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/chartfill1.png"/></Relationships>"#;
    out.start_file(format!("ppt/charts/_rels/{file}.rels"), opts).expect("rels");
    out.write_all(rels.as_bytes()).expect("rels bytes");
    out.start_file(IMAGE, opts).expect("image");
    out.write_all(&png()).expect("image bytes");
    out.finish().expect("finish").into_inner()
}

fn chart_of(p: &Presentation) -> Chart {
    p.slides
        .iter()
        .flat_map(|s| s.shapes.iter())
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some((**c).clone()),
            _ => None,
        })
        .expect("chart")
}

/// The picture fill's image bytes and mode.
fn picture(p: &Presentation, f: Option<&Fill>) -> (Vec<u8>, PictureMode) {
    let Some(Fill::Picture(pf)) = f else { panic!("not a picture fill: {f:?}") };
    let m = p.media(pf.media).expect("media");
    (m.data.to_vec(), pf.mode.clone())
}

#[test]
fn stretched_picture_fills_the_chart_area() {
    let p = deckcraft_pptx::import(&deck(STRETCH)).expect("import");
    let c = chart_of(&p);
    let (bytes, mode) = picture(&p, c.chart_fill.as_ref());
    assert_eq!(bytes, png());
    assert!(matches!(mode, PictureMode::Stretch { .. }), "{mode:?}");
}

#[test]
fn texture_is_tiled_at_its_own_size_from_the_top_left() {
    let p = deckcraft_pptx::import(&deck(TILE)).expect("import");
    let c = chart_of(&p);
    let (bytes, mode) = picture(&p, c.chart_fill.as_ref());
    assert_eq!(bytes, png());
    let PictureMode::Tile { sx, sy, tx, ty, align, flip } = mode else { panic!("not tiled: {mode:?}") };
    assert!((sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9, "{sx} {sy}");
    assert_eq!((tx, ty), (0.0, 0.0));
    assert_eq!(align, "tl");
    assert_eq!(flip, "none");
    assert!(c.chart_line.is_none());
}

#[test]
fn chart_area_outline_is_read() {
    let p = deckcraft_pptx::import(&deck(STRETCH)).expect("import");
    let c = chart_of(&p);
    let l = c.chart_line.expect("chart line");
    assert!((l.width.expect("width") - OUTLINE_PT).abs() < 1e-6);
    let Some(Fill::Solid { color }) = &l.fill else { panic!("{:?}", l.fill) };
    assert_eq!(color.base, ColorBase::Rgb { rgb: Rgba::rgb(255, 0, 0) });

    let p = deckcraft_pptx::import(&deck(SCHEME_LINE)).expect("import");
    let l = chart_of(&p).chart_line.expect("chart line");
    let Some(Fill::Solid { color }) = &l.fill else { panic!("{:?}", l.fill) };
    assert!(matches!(color.base, ColorBase::Scheme { .. }), "{color:?}");
    assert_eq!(color.mods.len(), 1, "{color:?}");
}

#[test]
fn solid_chart_area_is_unchanged() {
    let p = deckcraft_pptx::import(&deck(SOLID)).expect("import");
    let c = chart_of(&p);
    let Some(Fill::Solid { color }) = &c.chart_fill else { panic!("{:?}", c.chart_fill) };
    assert_eq!(color.base, ColorBase::Rgb { rgb: Rgba::rgb(0, 255, 0) });
    assert!(c.chart_line.is_none());
}

#[test]
fn picture_fill_survives_a_save() {
    let p = deckcraft_pptx::import(&deck(STRETCH)).expect("import");
    let saved = deckcraft_pptx::export(&p).expect("export");
    let back = deckcraft_pptx::import(&saved).expect("reimport");
    let c = chart_of(&back);
    let (bytes, mode) = picture(&back, c.chart_fill.as_ref());
    assert_eq!(bytes, png());
    assert!(matches!(mode, PictureMode::Stretch { .. }), "{mode:?}");
    assert!(c.chart_line.is_some());
    let saved_parts = parts(&saved);
    let rels = saved_parts
        .iter()
        .find(|(n, _)| n.starts_with("ppt/charts/_rels/chart") && n.ends_with(".xml.rels"))
        .map(|(_, d)| String::from_utf8_lossy(d).into_owned())
        .expect("chart relationships");
    assert!(rels.contains("relationships/image") && rels.contains(r#"Id="rIdImg""#), "{rels}");
}

#[test]
fn rebuilt_chart_writes_the_picture_fill_and_outline() {
    let mut p = deckcraft_pptx::import(&deck(STRETCH)).expect("import");
    let slide = Arc::make_mut(p.slides.get_mut(0).expect("slide"));
    let chart = slide
        .shapes
        .iter_mut()
        .find_map(|s| match &mut s.kind {
            ShapeKind::Chart(c) => Some(c),
            _ => None,
        })
        .expect("chart");
    // An edit: the chart part is written afresh.
    chart.title = Some("Edited".into());
    let saved = deckcraft_pptx::export(&p).expect("export");
    let xml = parts(&saved)
        .into_iter()
        .find(|(n, _)| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
        .map(|(_, d)| String::from_utf8_lossy(&d).into_owned())
        .expect("chart xml");
    assert!(xml.contains("Edited") && xml.contains("a:blipFill"), "{xml}");
    let back = deckcraft_pptx::import(&saved).expect("reimport");
    let c = chart_of(&back);
    assert_eq!(picture(&back, c.chart_fill.as_ref()).0, png());
    assert!((c.chart_line.and_then(|l| l.width).expect("outline") - OUTLINE_PT).abs() < 1e-3);
}

#[test]
fn rebuilt_chart_with_theme_override_writes_one_relationships_part() {
    let mut p = deckcraft_pptx::import(&deck(STRETCH)).expect("import");
    let slide = Arc::make_mut(p.slides.get_mut(0).expect("slide"));
    let chart = slide
        .shapes
        .iter_mut()
        .find_map(|s| match &mut s.kind {
            ShapeKind::Chart(c) => Some(c),
            _ => None,
        })
        .expect("chart");
    chart.title = Some("Edited".into());
    let raw = br#"<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:clrScheme name="T"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2><a:lt2><a:srgbClr val="EEECE1"/></a:lt2><a:accent1><a:srgbClr val="00B050"/></a:accent1><a:accent2><a:srgbClr val="C0504D"/></a:accent2><a:accent3><a:srgbClr val="9BBB59"/></a:accent3><a:accent4><a:srgbClr val="8064A2"/></a:accent4><a:accent5><a:srgbClr val="4BACC6"/></a:accent5><a:accent6><a:srgbClr val="F79646"/></a:accent6><a:hlink><a:srgbClr val="0000FF"/></a:hlink><a:folHlink><a:srgbClr val="800080"/></a:folHlink></a:clrScheme></a:themeOverride>"#;
    chart.theme_override = Some(deckcraft_model::chart::ChartThemeOverride { colors: None, raw: raw.to_vec() });
    let saved = deckcraft_pptx::export(&p).expect("export");
    let rels: Vec<String> = parts(&saved)
        .into_iter()
        .filter(|(n, _)| n.starts_with("ppt/charts/_rels/chart") && n.ends_with(".xml.rels"))
        .map(|(_, d)| String::from_utf8_lossy(&d).into_owned())
        .collect();
    assert_eq!(rels.len(), 1, "{rels:?}");
    let rels = rels.first().expect("chart relationships");
    assert!(rels.contains("relationships/image") && rels.contains("relationships/themeOverride"), "{rels}");
    let ids: Vec<&str> = rels.split(r#"Id=""#).skip(1).filter_map(|s| s.split('"').next()).collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(ids.len(), unique.len(), "{rels}");
    let back = deckcraft_pptx::import(&saved).expect("reimport");
    let c = chart_of(&back);
    assert_eq!(picture(&back, c.chart_fill.as_ref()).0, png());
    assert!(c.theme_override.is_some());
}
