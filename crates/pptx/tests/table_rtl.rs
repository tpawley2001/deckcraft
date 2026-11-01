//! Right-to-left tables (`a:tblPr rtl="1"`, ECMA-376 Part 1 §21.1.3.15): the flag is kept on
//! save and the first grid column is laid out at the right edge, as PowerPoint draws it.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::table_cell_rects;
use deckcraft_model::table::Table;
use deckcraft_model::{LayoutType, ShapeKind, defaults};

/// 140.37 pt and 465.00 pt (1782704 and 5905559 EMU), two rows.
const TWO_COLS: [u64; 2] = [1782704, 5905559];
const EMU_PT: f64 = 12700.0;

fn tbl_xml(rtl: bool, cols: &[u64], rows: &[&[&str]]) -> String {
    let w: u64 = cols.iter().sum();
    let grid: String = cols.iter().map(|c| format!(r#"<a:gridCol w="{c}"/>"#)).collect();
    let trs: String = rows
        .iter()
        .map(|cells| {
            let tcs: String = cells
                .iter()
                .map(|c| match *c {
                    "span2" => r#"<a:tc gridSpan="2"><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="he-IL"/><a:t>א</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>"#.to_string(),
                    "hmerge" => r#"<a:tc hMerge="1"><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="he-IL"/></a:p></a:txBody><a:tcPr/></a:tc>"#.to_string(),
                    t => format!(r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="he-IL"/><a:t>{t}</a:t></a:r></a:p></a:txBody><a:tcPr/></a:tc>"#),
                })
                .collect();
            format!(r#"<a:tr h="370840">{tcs}</a:tr>"#)
        })
        .collect();
    let rtl_attr = if rtl { r#" rtl="1""# } else { "" };
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Table 3"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="901700" y="1052513"/><a:ext cx="{w}" cy="741680"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr{rtl_attr} firstRow="1" bandRow="1"/><a:tblGrid>{grid}</a:tblGrid>{trs}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
    )
}

fn blank_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// Rewrite `ppt/slides/slide1.xml` through `f`.
fn patch_slide(bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            data = f(&String::from_utf8(data).expect("utf8")).into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide1").read_to_string(&mut s).expect("read");
    s
}

fn deck(rtl: bool, cols: &[u64], rows: &[&[&str]]) -> Vec<u8> {
    let frame = tbl_xml(rtl, cols, rows);
    patch_slide(&blank_deck(), |x| x.replacen("</p:spTree>", &format!("{frame}</p:spTree>"), 1))
}

fn table_of(bytes: &[u8]) -> Table {
    let p = deckcraft_pptx::import(bytes).expect("import");
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Table(t) => Some(t.clone()),
            _ => None,
        })
        .expect("the table is imported")
}

fn rtl_of(t: &Table) -> bool {
    serde_json::to_value(t).expect("serialize")["rtl"].as_bool().unwrap_or(false)
}

/// The x span of visible cell (r, c), table-local points.
fn span(t: &Table, r: usize, c: usize) -> (f64, f64) {
    let heights = vec![29.2; t.rows.len()];
    let (_, _, rect) = table_cell_rects(t, &heights).into_iter().find(|(cr, cc, _)| (*cr, *cc) == (r, c)).expect("cell is visible");
    (rect.x0, rect.x1)
}

fn near(got: (f64, f64), want: (f64, f64)) -> bool {
    (got.0 - want.0).abs() < 0.05 && (got.1 - want.1).abs() < 0.05
}

const A: f64 = 1782704.0 / EMU_PT; // 140.37 pt
const B: f64 = 5905559.0 / EMU_PT; // 465.00 pt

#[test]
fn rtl_flag_is_read() {
    let t = table_of(&deck(true, &TWO_COLS, &[&["a", "b"], &["c", "d"]]));
    assert!(rtl_of(&t), "a:tblPr rtl=\"1\" sets the table's rtl flag");
}

#[test]
fn ltr_table_has_no_rtl() {
    let t = table_of(&deck(false, &TWO_COLS, &[&["a", "b"], &["c", "d"]]));
    assert!(!rtl_of(&t));
}

#[test]
fn rtl_round_trips() {
    let p = deckcraft_pptx::import(&deck(true, &TWO_COLS, &[&["a", "b"], &["c", "d"]])).expect("import");
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    let pr = xml.split("<a:tblPr").nth(1).and_then(|s| s.split('>').next()).expect("a:tblPr written");
    assert!(pr.contains(r#"rtl="1""#), "tblPr was <a:tblPr{pr}>");

    let p = deckcraft_pptx::import(&deck(false, &TWO_COLS, &[&["a", "b"], &["c", "d"]])).expect("import");
    let xml = slide_xml(&deckcraft_pptx::export(&p).expect("export"));
    let pr = xml.split("<a:tblPr").nth(1).and_then(|s| s.split('>').next()).unwrap_or("");
    assert!(!pr.contains("rtl="), "LTR table must not gain rtl: <a:tblPr{pr}>");
}

/// Measured on PowerPoint's PDF: the interior rule is at table-local 464.5 pt (one 96-dpi pixel
/// from 465.00), i.e. the 140.37 pt first column is at the right.
#[test]
fn rtl_first_column_is_on_the_right() {
    let t = table_of(&deck(true, &TWO_COLS, &[&["a", "b"], &["c", "d"]]));
    assert!(near(span(&t, 0, 0), (B, A + B)), "cell (0,0) at {:?}", span(&t, 0, 0));
    assert!(near(span(&t, 0, 1), (0.0, B)), "cell (0,1) at {:?}", span(&t, 0, 1));
    assert!(near(span(&t, 1, 0), (B, A + B)), "cell (1,0) at {:?}", span(&t, 1, 0));
}

#[test]
fn rtl_merged_cell_spans_from_the_right() {
    let cols = [100 * 12700, 200 * 12700, 300 * 12700];
    let t = table_of(&deck(true, &cols, &[&["span2", "hmerge", "x"], &["a", "b", "c"]]));
    assert!(near(span(&t, 0, 0), (300.0, 600.0)), "merged (0,0) at {:?}", span(&t, 0, 0));
    assert!(near(span(&t, 0, 2), (0.0, 300.0)), "(0,2) at {:?}", span(&t, 0, 2));
    assert!(near(span(&t, 1, 2), (0.0, 300.0)), "(1,2) at {:?}", span(&t, 1, 2));
}

#[test]
fn ltr_layout_unchanged() {
    let t = table_of(&deck(false, &TWO_COLS, &[&["a", "b"], &["c", "d"]]));
    assert!(near(span(&t, 0, 0), (0.0, A)), "cell (0,0) at {:?}", span(&t, 0, 0));
    assert!(near(span(&t, 0, 1), (A, A + B)), "cell (0,1) at {:?}", span(&t, 0, 1));
}
