//! A table frame whose `a:tblGrid` has no `a:gridCol` (and whose rows hold no cells) must not be saved
//! with an empty grid: PowerPoint requires 1..=1000 grid columns ([MS-OI29500] note on ECMA-376
//! §21.1.3.14) and one `a:tc` per grid column in every row (note on §21.1.3.18).

use std::io::{Cursor, Read, Write};

use deckcraft_model::defaults;

fn frame(id: u32, tbl: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Table {id}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="508000" y="635000"/><a:ext cx="3048000" cy="741680"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">{tbl}</a:graphicData></a:graphic></p:graphicFrame>"#
    )
}

fn cell(t: &str) -> String {
    format!(r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{t}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>"#)
}

fn deck(frames: &str) -> Vec<u8> {
    let base = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(base)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name == "ppt/slides/slide1.xml" {
            d = String::from_utf8(d).expect("utf8").replacen("</p:spTree>", &format!("{frames}</p:spTree>"), 1).into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn saved_slide(bytes: &[u8]) -> String {
    let p = deckcraft_pptx::import(bytes).expect("import");
    let out = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(out)).expect("zip");
    let mut f = z.by_name("ppt/slides/slide1.xml").expect("slide1");
    let mut s = String::new();
    f.read_to_string(&mut s).expect("read");
    s
}

/// For each saved `a:tbl`: (gridCol widths as written, tc count per tr).
fn tables(xml: &str) -> Vec<(Vec<String>, Vec<usize>)> {
    xml.split("<a:tbl>")
        .skip(1)
        .map(|t| {
            let t = t.split("</a:tbl>").next().unwrap_or("");
            let grid = t.split("<a:tblGrid").nth(1).map(|g| g.split("</a:tblGrid>").next().unwrap_or("")).unwrap_or("");
            let widths = grid
                .split("<a:gridCol ")
                .skip(1)
                .map(|g| g.split("w=\"").nth(1).and_then(|w| w.split('"').next()).unwrap_or("").to_string())
                .collect();
            let rows = t
                .split("<a:tr ")
                .skip(1)
                .map(|r| {
                    let r = r.split("</a:tr>").next().unwrap_or("");
                    r.matches("<a:tc>").count() + r.matches("<a:tc ").count() + r.matches("<a:tc/>").count()
                })
                .collect();
            (widths, rows)
        })
        .collect()
}

fn assert_well_formed(xml: &str, n: usize) {
    let ts = tables(xml);
    assert_eq!(ts.len(), n, "every table frame is kept: {xml}");
    for (grid, rows) in &ts {
        assert!(!grid.is_empty() && grid.len() <= 1000, "1..=1000 gridCol, got {}", grid.len());
        for tc in rows {
            assert_eq!(*tc, grid.len(), "each a:tr holds one a:tc per gridCol");
        }
    }
}

#[test]
fn empty_grid_and_no_rows_saves_one_column() {
    let xml = saved_slide(&deck(&frame(10, "<a:tbl><a:tblPr/><a:tblGrid/></a:tbl>")));
    assert_well_formed(&xml, 1);
}

#[test]
fn empty_grid_with_cell_less_rows_saves_one_column() {
    let tbl = r#"<a:tbl><a:tblPr/><a:tblGrid/><a:tr h="370840"></a:tr><a:tr h="370840"></a:tr></a:tbl>"#;
    let xml = saved_slide(&deck(&frame(11, tbl)));
    assert_well_formed(&xml, 1);
    assert_eq!(tables(&xml)[0].1.len(), 2, "both rows are kept");
}

#[test]
fn ordinary_table_is_unchanged() {
    let tbl = format!(
        r#"<a:tbl><a:tblPr/><a:tblGrid><a:gridCol w="1524000"/><a:gridCol w="1524000"/></a:tblGrid><a:tr h="370840">{}{}</a:tr><a:tr h="370840">{}{}</a:tr></a:tbl>"#,
        cell("a"),
        cell("b"),
        cell("c"),
        cell("d")
    );
    let xml = saved_slide(&deck(&frame(12, &tbl)));
    assert_well_formed(&xml, 1);
    assert_eq!(tables(&xml)[0].0, vec!["1524000".to_string(), "1524000".to_string()]);
}
