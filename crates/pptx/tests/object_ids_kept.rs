//! Object identity ids PowerPoint stamps on shapes (a16:creationId), slides (p14:creationId),
//! tables (p14:modId) and table rows/columns (a16:rowId / a16:colId) survive open -> save -> save.
//! Modern comments anchor to these ids.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const SHAPE_GUID: &str = "{6A1C3F0E-2B7D-4E59-9C11-0D4E8B7A5F21}";
const PIC_FREE_GUID: &str = "{0B9E4D2A-77C1-4F0A-B3E6-5C8D1A2F9E44}";
const TABLE_GUID: &str = "{C3D2E1F0-1111-4A2B-8C3D-4E5F60718293}";
const SLIDE_ID: &str = "3115270001";
const MOD_ID: &str = "2203917744";
const ROW_IDS: [&str; 2] = ["10000", "10001"];
const COL_IDS: [&str; 2] = ["20000", "20001"];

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

fn creation_ext(guid: &str) -> String {
    format!(
        r#"<a:extLst><a:ext uri="{{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}}"><a16:creationId xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main" id="{guid}"/></a:ext></a:extLst>"#
    )
}

fn shape(id: u32, name: &str, guid: &str, y: i64) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}">{ext}</p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="{y}"/><a:ext cx="1828800" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{name}</a:t></a:r></a:p></p:txBody></p:sp>"#,
        ext = creation_ext(guid)
    )
}

fn cell(text: &str) -> String {
    format!(r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>"#)
}

fn table() -> String {
    let a16 = r#"xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main""#;
    let cols: String = COL_IDS
        .iter()
        .map(|c| format!(r#"<a:gridCol w="1828800"><a:extLst><a:ext uri="{{9D8B030D-6E8A-4147-A177-3AD203B41FA5}}"><a16:colId {a16} val="{c}"/></a:ext></a:extLst></a:gridCol>"#))
        .collect();
    let rows: String = ROW_IDS
        .iter()
        .enumerate()
        .map(|(i, r)| {
            format!(
                r#"<a:tr h="370840">{}{}<a:extLst><a:ext uri="{{0D108BD9-81ED-4DB2-BD59-A6C34878D82A}}"><a16:rowId {a16} val="{r}"/></a:ext></a:extLst></a:tr>"#,
                cell(&format!("r{i}c0")),
                cell(&format!("r{i}c1"))
            )
        })
        .collect();
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="20" name="Table 1">{ext}</p:cNvPr><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr><p:extLst><p:ext uri="{{D42A27DB-BD31-4B8C-83A1-F6EECF244321}}"><p14:modId xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="{MOD_ID}"/></p:ext></p:extLst></p:nvPr></p:nvGraphicFramePr><p:xfrm><a:off x="914400" y="3657600"/><a:ext cx="3657600" cy="741680"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1" bandRow="1"/><a:tblGrid>{cols}</a:tblGrid>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#,
        ext = creation_ext(TABLE_GUID)
    )
}

fn slide_ext() -> String {
    format!(
        r#"<p:extLst><p:ext uri="{{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}}"><p14:creationId xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" val="{SLIDE_ID}"/></p:ext></p:extLst>"#
    )
}

fn with_ids() -> Vec<u8> {
    let mut list = entries(&deck());
    for (n, d) in list.iter_mut() {
        if n == "ppt/slides/slide1.xml" {
            let mut x = String::from_utf8(d.clone()).unwrap();
            assert!(!x.contains("<p:extLst>"), "fixture assumes the writer emits no slide extLst: {x}");
            let body = format!("{}{}{}</p:spTree>", shape(10, "Box A", SHAPE_GUID, 914400), shape(11, "Box B", PIC_FREE_GUID, 2057400), table());
            x = x.replacen("</p:spTree>", &body, 1);
            x = x.replacen("</p:cSld>", &format!("{}</p:cSld>", slide_ext()), 1);
            *d = x.into_bytes();
        }
    }
    pack(&list)
}

fn saved_twice() -> String {
    let once = deckcraft_pptx::export(&deckcraft_pptx::import(&with_ids()).expect("import")).expect("export");
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export again");
    entries(&out).into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").map(|(_, d)| String::from_utf8(d).unwrap()).expect("slide1.xml")
}

/// The XML of the shape (p:sp or p:graphicFrame) whose cNvPr name is `name`.
fn object<'a>(xml: &'a str, name: &str) -> &'a str {
    let at = xml.find(&format!("name=\"{name}\"")).unwrap_or_else(|| panic!("{name} missing: {xml}"));
    let start = xml[..at].rfind("<p:sp>").max(xml[..at].rfind("<p:graphicFrame>")).expect("object start");
    let end = [xml[at..].find("</p:sp>"), xml[at..].find("</p:graphicFrame>")].into_iter().flatten().min().expect("object end");
    &xml[start..at + end]
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

#[test]
fn shape_creation_ids_stay_on_their_shapes() {
    let xml = saved_twice();
    let a = object(&xml, "Box A");
    let b = object(&xml, "Box B");
    assert!(a.contains(&format!("id=\"{SHAPE_GUID}\"")) && a.contains("creationId"), "Box A lost its creationId: {a}");
    assert!(b.contains(&format!("id=\"{PIC_FREE_GUID}\"")) && !b.contains(SHAPE_GUID), "Box B: {b}");
    assert!(a.contains("FF2B5EF4-FFF2-40B4-BE49-F238E27FC236"), "ext uri: {a}");
    assert_eq!(count(&xml, SHAPE_GUID), 1, "{xml}");
}

#[test]
fn slide_creation_id_kept() {
    let xml = saved_twice();
    assert!(xml.contains("BB962C8B-B14F-4D97-AF65-F5344CB8AC3E"), "slide ext uri: {xml}");
    assert!(xml.contains(&format!("val=\"{SLIDE_ID}\"")), "p14:creationId: {xml}");
    // PowerPoint keeps it in the common slide data: extLst is the last child of p:cSld.
    let csld = &xml[..xml.find("</p:cSld>").expect("p:cSld end") + "</p:cSld>".len()];
    let tail = &csld[csld.rfind("</p:extLst>").expect("extLst in p:cSld")..];
    assert_eq!(tail, "</p:extLst></p:cSld>", "slide extLst not last in p:cSld: {xml}");
    assert_eq!(count(&xml, "<p:extLst>"), count(&xml, "</p:extLst>"));
}

#[test]
fn table_mod_id_and_row_col_ids_kept() {
    let xml = saved_twice();
    let t = object(&xml, "Table 1");
    assert!(t.contains(&format!("id=\"{TABLE_GUID}\"")), "table creationId: {t}");
    assert!(t.contains("D42A27DB-BD31-4B8C-83A1-F6EECF244321") && t.contains(&format!("val=\"{MOD_ID}\"")), "modId: {t}");
    for c in COL_IDS {
        assert!(t.contains(&format!("val=\"{c}\"")), "colId {c}: {t}");
    }
    for r in ROW_IDS {
        assert!(t.contains(&format!("val=\"{r}\"")), "rowId {r}: {t}");
    }
    // ids stay on the right row/column, in order
    let p0 = t.find(ROW_IDS[0]).unwrap();
    let p1 = t.find(ROW_IDS[1]).unwrap();
    let c1 = t.find("r1c0").unwrap();
    assert!(p0 < c1 && c1 < p1, "rowIds moved between rows: {t}");
    assert!(t.find(COL_IDS[0]).unwrap() < t.find(COL_IDS[1]).unwrap() && t.find(COL_IDS[1]).unwrap() < t.find("r0c0").unwrap());
}

#[test]
fn deck_without_ids_writes_none() {
    let out = deckcraft_pptx::export(&deckcraft_pptx::import(&deck()).expect("import")).expect("export");
    let xml = entries(&out).into_iter().find(|(n, _)| n == "ppt/slides/slide1.xml").map(|(_, d)| String::from_utf8(d).unwrap()).unwrap();
    assert!(!xml.contains("creationId") && !xml.contains("<p:extLst/>") && !xml.contains("<a:extLst/>"), "{xml}");
}
