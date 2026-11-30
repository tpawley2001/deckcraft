//! Shapes drawn on a chart (`c:userShapes`, ECMA-376 Part 1, 21.2.2.228 and 21.3) are read into
//! `Chart::user_shapes`, placed as fractions of the chart's graphic frame.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};

const RT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CDR: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// A one-slide deck with a 400 x 300 pt chart frame (5080000 x 3810000 EMU) whose chart part
/// points at `drawing` through a `chartUserShapes` relationship.
fn deck_with_drawing(drawing: &str) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 300.0)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column)));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    let base = deckcraft_pptx::export(&p).expect("export");

    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdUs" Type="{RT}/chartUserShapes" Target="../drawings/drawing1.xml"/></Relationships>"#
    );
    let mut zip = zip::ZipArchive::new(Cursor::new(base)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let us_rel = format!(r#"<Relationship Id="rIdUs" Type="{RT}/chartUserShapes" Target="../drawings/drawing1.xml"/>"#);
    let (mut saw_chart, mut saw_rels) = (false, false);
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = vec![];
        f.read_to_end(&mut data).expect("read");
        if name == "ppt/charts/_rels/chart1.xml.rels" {
            saw_rels = true;
            let xml = String::from_utf8(data).expect("rels xml");
            data = xml.replacen("</Relationships>", &format!("{us_rel}</Relationships>"), 1).into_bytes();
        }
        if name == "ppt/charts/chart1.xml" {
            saw_chart = true;
            let xml = String::from_utf8(data).expect("chart xml");
            data = xml
                .replacen(
                    "</c:chartSpace>",
                    r#"<c:userShapes xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rIdUs"/></c:chartSpace>"#,
                    1,
                )
                .into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    assert!(saw_chart, "the exported deck has ppt/charts/chart1.xml");
    if !saw_rels {
        out.start_file("ppt/charts/_rels/chart1.xml.rels", opts).expect("start");
        out.write_all(rels.as_bytes()).expect("write");
    }
    out.start_file("ppt/drawings/drawing1.xml", opts).expect("start");
    out.write_all(drawing.as_bytes()).expect("write");
    out.finish().expect("finish").into_inner()
}

fn chart_of(bytes: &[u8]) -> Chart {
    let p = deckcraft_pptx::import(bytes).expect("import");
    for s in &p.slides[0].shapes {
        if let ShapeKind::Chart(c) = &s.kind {
            return (**c).clone();
        }
    }
    panic!("no chart on slide 1");
}

fn text_of(s: &Shape) -> String {
    s.text.as_ref().map(|t| t.paragraphs.iter().flat_map(|p| p.runs.iter()).map(|r| r.text.as_str()).collect()).unwrap_or_default()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn text_box(anchor_open: &str, anchor_close: &str, body: &str, xfrm: &str) -> String {
    format!(
        r#"{anchor_open}<cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="2" name="TextBox 1"/><cdr:cNvSpPr txBox="1"/></cdr:nvSpPr><cdr:spPr>{xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></cdr:spPr><cdr:txBody><a:bodyPr wrap="square"/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1100"/><a:t>{body}</a:t></a:r></a:p></cdr:txBody></cdr:sp>{anchor_close}"#
    )
}

#[test]
fn rel_size_anchor_places_a_text_box_by_frame_fractions() {
    let shape = text_box(
        r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.25</cdr:x><cdr:y>0.5</cdr:y></cdr:from><cdr:to><cdr:x>0.75</cdr:x><cdr:y>0.75</cdr:y></cdr:to>"#,
        "</cdr:relSizeAnchor>",
        "2012",
        "",
    );
    let c = chart_of(&deck_with_drawing(&format!("<c:userShapes {CDR}>{shape}</c:userShapes>")));
    assert_eq!(c.user_shapes.len(), 1);
    let u = &c.user_shapes[0];
    assert!(close(u.x, 0.25) && close(u.y, 0.5) && close(u.width, 0.5) && close(u.height, 0.25), "{u:?}");
    assert_eq!(text_of(&u.shape), "2012");
}

#[test]
fn reversed_rel_anchor_falls_back_to_the_shape_xfrm() {
    // from is right of to: PowerPoint uses the shape's own a:xfrm (relative to the chart) instead.
    // off (1270000, 952500) ext (2540000, 952500) EMU in a 5080000 x 3810000 frame.
    let shape = text_box(
        r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.9</cdr:x><cdr:y>0.1</cdr:y></cdr:from><cdr:to><cdr:x>0.2</cdr:x><cdr:y>0.3</cdr:y></cdr:to>"#,
        "</cdr:relSizeAnchor>",
        "xfrm",
        r#"<a:xfrm><a:off x="1270000" y="952500"/><a:ext cx="2540000" cy="952500"/></a:xfrm>"#,
    );
    let c = chart_of(&deck_with_drawing(&format!("<c:userShapes {CDR}>{shape}</c:userShapes>")));
    assert_eq!(c.user_shapes.len(), 1);
    let u = &c.user_shapes[0];
    assert!(close(u.x, 0.25) && close(u.y, 0.25) && close(u.width, 0.5) && close(u.height, 0.25), "{u:?}");
}

#[test]
fn reversed_rel_anchor_without_xfrm_is_not_drawn() {
    let shape = text_box(
        r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.5</cdr:x><cdr:y>0.8</cdr:y></cdr:from><cdr:to><cdr:x>0.6</cdr:x><cdr:y>0.2</cdr:y></cdr:to>"#,
        "</cdr:relSizeAnchor>",
        "gone",
        "",
    );
    let c = chart_of(&deck_with_drawing(&format!("<c:userShapes {CDR}>{shape}</c:userShapes>")));
    assert!(c.user_shapes.is_empty(), "{:?}", c.user_shapes);
}

#[test]
fn abs_size_anchor_converts_its_extent_to_fractions() {
    // from (0.5, 0.5); ext 1270000 x 762000 EMU = 100 x 60 pt of a 400 x 300 pt frame.
    let shape = text_box(
        r#"<cdr:absSizeAnchor><cdr:from><cdr:x>0.5</cdr:x><cdr:y>0.5</cdr:y></cdr:from><cdr:ext cx="1270000" cy="762000"/>"#,
        "</cdr:absSizeAnchor>",
        "abs",
        "",
    );
    let c = chart_of(&deck_with_drawing(&format!("<c:userShapes {CDR}>{shape}</c:userShapes>")));
    assert_eq!(c.user_shapes.len(), 1);
    let u = &c.user_shapes[0];
    assert!(close(u.x, 0.5) && close(u.y, 0.5) && close(u.width, 0.25) && close(u.height, 0.2), "{u:?}");
    assert_eq!(text_of(&u.shape), "abs");
}

#[test]
fn line_connector_and_graphic_frame() {
    // A straight line drawn as cdr:sp prst="line" with a red dashed outline is kept with its
    // outline; a cdr:graphicFrame (not displayed inside charts) is skipped.
    let line = r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.6</cdr:x><cdr:y>0.36</cdr:y></cdr:from><cdr:to><cdr:x>0.96</cdr:x><cdr:y>0.41</cdr:y></cdr:to><cdr:sp macro="" textlink=""><cdr:nvSpPr><cdr:cNvPr id="3" name="Straight Connector 2"/><cdr:cNvSpPr/></cdr:nvSpPr><cdr:spPr><a:xfrm flipV="1"><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="lgDash"/></a:ln></cdr:spPr></cdr:sp></cdr:relSizeAnchor>"#;
    let frame = r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.1</cdr:x><cdr:y>0.1</cdr:y></cdr:from><cdr:to><cdr:x>0.2</cdr:x><cdr:y>0.2</cdr:y></cdr:to><cdr:graphicFrame macro=""><cdr:nvGraphicFramePr><cdr:cNvPr id="4" name="Frame"/><cdr:cNvGraphicFramePr/></cdr:nvGraphicFramePr><cdr:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></cdr:xfrm><a:graphic><a:graphicData uri="urn:x"/></a:graphic></cdr:graphicFrame></cdr:relSizeAnchor>"#;
    let c = chart_of(&deck_with_drawing(&format!("<c:userShapes {CDR}>{line}{frame}</c:userShapes>")));
    assert_eq!(c.user_shapes.len(), 1, "{:?}", c.user_shapes);
    let u = &c.user_shapes[0];
    assert!(close(u.x, 0.6) && close(u.y, 0.36) && close(u.width, 0.36) && close(u.height, 0.05), "{u:?}");
    let ln = u.shape.line.as_ref().expect("outline");
    assert!(close(ln.width.expect("width"), 1.0), "{ln:?}");
    assert!(u.shape.xfrm.as_ref().is_some_and(|x| x.flip_v), "flipV is kept on the shape");
}

#[test]
fn a_chart_without_user_shapes_has_none_and_an_unchanged_save_keeps_the_drawing() {
    let c = chart_of(&deck_with_drawing(&format!("<c:userShapes {CDR}/>")));
    assert!(c.user_shapes.is_empty());
    let shape = text_box(
        r#"<cdr:relSizeAnchor><cdr:from><cdr:x>0.25</cdr:x><cdr:y>0.5</cdr:y></cdr:from><cdr:to><cdr:x>0.75</cdr:x><cdr:y>0.75</cdr:y></cdr:to>"#,
        "</cdr:relSizeAnchor>",
        "kept",
        "",
    );
    let src = deck_with_drawing(&format!("<c:userShapes {CDR}>{shape}</c:userShapes>"));
    let saved = deckcraft_pptx::export(&deckcraft_pptx::import(&src).expect("import")).expect("export");
    let again = chart_of(&saved);
    assert_eq!(again.user_shapes.len(), 1);
    assert_eq!(text_of(&again.user_shapes[0].shape), "kept");
}
