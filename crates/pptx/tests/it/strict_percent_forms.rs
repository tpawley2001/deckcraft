//! DrawingML percentages written in the Strict form with a trailing percent sign (`val="75%"`)
//! read exactly like the Transitional 1000ths-of-a-percent form (`val="75000"`): colour transforms
//! (ECMA-376 Part 1 §20.1.2.3), `hslClr` / `scrgbClr` components, gradient stops and rectangles
//! (§20.1.8.33, §20.1.8.31, §20.1.8.59).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![Shape { id, name: "Pct".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 300.0, 100.0)), ..Default::default() }];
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

/// Import the deck with the "Pct" shape's fill replaced by `fill` (an spPr fill fragment).
fn shape_with(fill: &str) -> Shape {
    let bytes = deckcraft_pptx::export(&deck()).expect("export");
    let bytes = edit_slide(&bytes, |xml| {
        let named = xml.find("name=\"Pct\"").unwrap_or_else(|| panic!("shape not written:\n{xml}"));
        let start = named + xml[named..].find("<p:spPr").expect("spPr");
        let start = start + xml[start..].find('>').expect("spPr open end") + 1;
        let end = named + xml[named..].find("</p:spPr>").expect("spPr end");
        let geom =
            r#"<a:xfrm><a:off x="508000" y="508000"/><a:ext cx="3810000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
        format!("{}{geom}{fill}{}", &xml[..start], &xml[end..])
    });
    let p = deckcraft_pptx::import(&bytes).expect("import");
    p.slides[0].shapes.iter().find(|s| s.name == "Pct").expect("shape").clone()
}

/// `template` with each `{N}` replaced by `vals[N]`.
fn fill(template: &str, vals: &[&str]) -> String {
    let mut s = template.to_string();
    for (i, v) in vals.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), v);
    }
    s
}

/// The percent form reads like the 1000ths form, and the attribute is actually read
/// (a different 1000ths value gives a different shape).
fn check(case: &str, template: &str, thousandths: &[&str], percent: &[&str], other: &[&str]) {
    let a = shape_with(&fill(template, thousandths));
    let b = shape_with(&fill(template, percent));
    let c = shape_with(&fill(template, other));
    assert_ne!(a, c, "{case}: test premise, the 1000ths value must be read at all");
    assert_eq!(a, b, "{case}: {percent:?} must read like {thousandths:?}");
}

#[test]
fn colour_transforms_lum_mod_off() {
    check(
        "lumMod/lumOff",
        r#"<a:solidFill><a:schemeClr val="accent1"><a:lumMod val="{0}"/><a:lumOff val="{1}"/></a:schemeClr></a:solidFill>"#,
        &["75000", "25000"],
        &["75%", "25%"],
        &["50000", "10000"],
    );
}

#[test]
fn colour_transforms_tint_alpha_sat_mod() {
    check(
        "tint/alpha/satMod",
        r#"<a:solidFill><a:srgbClr val="336699"><a:tint val="{0}"/><a:alpha val="{1}"/><a:satMod val="{2}"/></a:srgbClr></a:solidFill>"#,
        &["40000", "50000", "120000"],
        &["40%", "50%", "120%"],
        &["60000", "80000", "100000"],
    );
}

#[test]
fn colour_transform_fractional_percent() {
    check(
        "shade 62.5%",
        r#"<a:solidFill><a:srgbClr val="CC3300"><a:shade val="{0}"/></a:srgbClr></a:solidFill>"#,
        &["62500"],
        &["62.5%"],
        &["90000"],
    );
}

#[test]
fn hsl_colour_components() {
    check(
        "hslClr sat/lum",
        r#"<a:solidFill><a:hslClr hue="7200000" sat="{0}" lum="{1}"/></a:solidFill>"#,
        &["100000", "50000"],
        &["100%", "50%"],
        &["40000", "30000"],
    );
}

#[test]
fn scrgb_colour_components() {
    check(
        "scrgbClr r/g/b",
        r#"<a:solidFill><a:scrgbClr r="{0}" g="{1}" b="{2}"/></a:solidFill>"#,
        &["100000", "50000", "0"],
        &["100%", "50%", "0%"],
        &["20000", "50000", "70000"],
    );
}

#[test]
fn gradient_stops_and_rectangles() {
    check(
        "gradFill gs pos / fillToRect / tileRect",
        r#"<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="{0}"><a:srgbClr val="FF0000"/></a:gs><a:gs pos="{1}"><a:srgbClr val="00FF00"/></a:gs><a:gs pos="{2}"><a:srgbClr val="0000FF"/></a:gs></a:gsLst><a:path path="circle"><a:fillToRect l="{3}" t="{3}" r="{3}" b="{3}"/></a:path><a:tileRect l="{4}" t="{4}" r="{4}" b="{4}"/></a:gradFill>"#,
        &["0", "35000", "100000", "50000", "-10000"],
        &["0%", "35%", "100%", "50%", "-10%"],
        &["0", "60000", "100000", "20000", "0"],
    );
}
