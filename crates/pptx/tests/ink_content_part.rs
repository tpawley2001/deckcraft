//! Ink drawn in PowerPoint: a `p:contentPart` (inside `mc:AlternateContent`, `p14` choice) whose
//! relationship points to an InkML part. It opens as ink strokes in slide points and saves back as
//! the same content part.

use std::io::{Cursor, Read, Write};

use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

/// Frame: 100 pt, 50 pt; the bounding box of the traces (500 × 400 units of 0.01 mm).
const INK_FRAME: &str = r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><mc:Choice Requires="p14"><p:contentPart p14:bwMode="auto" r:id="rIdInk"><p14:nvContentPartPr><p14:cNvPr id="50" name="Ink 49"/><p14:cNvContentPartPr/><p14:nvPr/></p14:nvContentPartPr><p14:xfrm><a:off x="1270000" y="635000"/><a:ext cx="180000" cy="144000"/></p14:xfrm></p:contentPart></mc:Choice><mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="50" name="Ink 49"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill/><p:spPr/></p:pic></mc:Fallback></mc:AlternateContent>"#;

const INKML: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:definitions><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" min="-2.14748E9" max="2.14748E9" units="cm"/><inkml:channel name="Y" type="integer" min="-2.14748E9" max="2.14748E9" units="cm"/><inkml:channel name="F" type="integer" max="32767" units="dev"/></inkml:traceFormat><inkml:channelProperties><inkml:channelProperty channel="X" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="Y" name="resolution" value="1000" units="1/cm"/><inkml:channelProperty channel="F" name="resolution" value="0" units="1/dev"/></inkml:channelProperties></inkml:inkSource><inkml:timestamp xml:id="ts0" timeString="2016-07-14T21:07:39.960"/></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.10583" units="cm"/><inkml:brushProperty name="height" value="0.10583" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/><inkml:brushProperty name="ignorePressure" value="1"/></inkml:brush><inkml:brush xml:id="br1"><inkml:brushProperty name="width" value="0.21167" units="cm"/><inkml:brushProperty name="height" value="0.21167" units="cm"/><inkml:brushProperty name="color" value="#0000FF"/><inkml:brushProperty name="ignorePressure" value="1"/></inkml:brush></inkml:definitions><inkml:traceGroup><inkml:trace contextRef="#ctx0" brushRef="#br0">1000 2000 16384, 1500 2000 16384, 1500 2400 16384</inkml:trace><inkml:trace contextRef="#ctx0" brushRef="#br1" timeOffset="1867">1200 2200 16384</inkml:trace></inkml:traceGroup></inkml:ink>"##;

const REL_INK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";

fn deck() -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        let name = f.name().to_string();
        let s = String::from_utf8(d.clone()).unwrap_or_default();
        if name == "ppt/slides/slide1.xml" {
            let at = s.rfind("</p:spTree>").expect("spTree");
            d = format!("{}{INK_FRAME}{}", &s[..at], &s[at..]).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            d = s
                .replace("</Relationships>", &format!(r#"<Relationship Id="rIdInk" Type="{REL_INK}" Target="../ink/ink1.xml"/></Relationships>"#))
                .into_bytes();
        } else if name == "[Content_Types].xml" {
            d = s.replace("</Types>", r#"<Override PartName="/ppt/ink/ink1.xml" ContentType="application/inkml+xml"/></Types>"#).into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    out.start_file("ppt/ink/ink1.xml", o).expect("start");
    out.write_all(INKML.as_bytes()).expect("write");
    out.finish().expect("finish").into_inner()
}

fn ink(p: &Presentation) -> &Shape {
    let inks: Vec<&Shape> = p.slides[0].shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Ink { .. })).collect();
    assert_eq!(inks.len(), 1, "one ink shape: {:?}", p.slides[0].shapes.iter().map(|s| (&s.name, &s.kind)).collect::<Vec<_>>());
    inks[0]
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// 0.01 mm in points.
const K: f64 = 360.0 / 12700.0;

fn check_strokes(p: &Presentation) {
    let s = ink(p);
    assert_eq!(s.name, "Ink 49");
    let ShapeKind::Ink { strokes } = &s.kind else { unreachable!() };
    assert_eq!(strokes.len(), 2, "one stroke per trace");
    let a = &strokes[0];
    let want = [(100.0, 50.0), (100.0 + 500.0 * K, 50.0), (100.0 + 500.0 * K, 50.0 + 400.0 * K)];
    assert_eq!(a.points.len(), 3);
    for (got, want) in a.points.iter().zip(want) {
        assert!(near(got.0, want.0) && near(got.1, want.1), "point {got:?} want {want:?}");
    }
    // 0.10583 cm = 3 pt; red; ignorePressure.
    assert!((a.width - 0.10583 * 72.0 / 2.54).abs() < 0.01, "width {}", a.width);
    assert_eq!((a.color.r, a.color.g, a.color.b, a.color.a), (255, 0, 0, 255));
    assert!(!a.highlighter);
    assert!(a.points.iter().all(|p| (p.2 - 1.0).abs() < 1e-3), "ignorePressure draws at full width: {:?}", a.points);
    let b = &strokes[1];
    assert_eq!(b.points.len(), 1);
    assert!(near(b.points[0].0, 100.0 + 200.0 * K) && near(b.points[0].1, 50.0 + 200.0 * K), "{:?}", b.points);
    assert!((b.width - 0.21167 * 72.0 / 2.54).abs() < 0.01, "width {}", b.width);
    assert_eq!((b.color.r, b.color.g, b.color.b), (0, 0, 255));
}

#[test]
fn powerpoint_ink_opens_as_ink_strokes_in_slide_points() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    check_strokes(&p);
}

#[test]
fn the_empty_fallback_picture_is_not_imported() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    assert!(
        !p.slides[0].shapes.iter().any(|s| matches!(s.kind, ShapeKind::Picture { .. })),
        "fallback p:pic imported: {:?}",
        p.slides[0].shapes.iter().map(|s| (&s.name, &s.kind)).collect::<Vec<_>>()
    );
}

#[test]
fn saved_ink_is_still_the_same_content_part() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(out.clone())).expect("zip");
    let mut text = |n: &str| {
        let mut d = String::new();
        z.by_name(n).unwrap_or_else(|_| panic!("{n}")).read_to_string(&mut d).expect("read");
        d
    };
    let slide = text("ppt/slides/slide1.xml");
    let rels = text("ppt/slides/_rels/slide1.xml.rels");
    let ct = text("[Content_Types].xml");
    let at = slide.find("<p:contentPart").expect("p:contentPart written");
    let cp = &slide[at..at + slide[at..].find("</p:contentPart>").expect("contentPart end")];
    assert!(cp.contains("name=\"Ink 49\""), "{cp}");
    assert!(cp.contains("<a:off x=\"1270000\" y=\"635000\"/>") && cp.contains("<a:ext cx=\"180000\" cy=\"144000\"/>"), "frame kept: {cp}");
    let rid = cp.split("r:id=\"").nth(1).and_then(|s| s.split('"').next()).expect("r:id");
    let rel = rels.split("<Relationship ").find(|r| r.contains(&format!("Id=\"{rid}\""))).expect("relationship");
    assert!(rel.contains(&format!("Type=\"{REL_INK}\"")), "{rel}");
    let target = rel.split("Target=\"").nth(1).and_then(|s| s.split('"').next()).expect("target");
    let part = format!("ppt/{}", target.trim_start_matches("../"));
    assert_eq!(text(&part), INKML, "InkML kept byte for byte");
    assert!(ct.contains(&format!("PartName=\"/{part}\" ContentType=\"application/inkml+xml\"")), "content type for {part}");
    // Reopening gives the same strokes.
    check_strokes(&deckcraft_pptx::import(&out).expect("reimport"));
}
