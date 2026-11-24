//! A chart title whose rich-text runs differ in weight, slant or size keeps each run's own style
//! (`Chart::title_runs`); a title with one style leaves `title_runs` empty.

use super::read_chart_xml;
use deckcraft_model::chart::TitleRun;

/// A column chart whose `c:title` is `title`.
fn chart(title: &str) -> Vec<u8> {
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart>{title}<c:autoTitleDeleted val="0"/><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:delete val="1"/></c:catAx><c:valAx><c:axId val="2"/><c:delete val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
    )
    .into_bytes()
}

fn run(text: &str, bold: Option<bool>, size: Option<f64>, new_paragraph: bool) -> TitleRun {
    TitleRun { text: text.into(), bold, italic: None, size, new_paragraph }
}

#[test]
fn a_bold_run_after_a_regular_one_keeps_its_weight() {
    let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1862" b="0" i="0" baseline="0"/></a:pPr><a:r><a:rPr lang="en-US" dirty="0"/><a:t>Test </a:t></a:r><a:r><a:rPr lang="en-US" b="1" dirty="0"/><a:t>title</a:t></a:r><a:endParaRPr lang="ru-RU" b="1" dirty="0"/></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
    let c = read_chart_xml(&chart(t)).unwrap();
    assert_eq!(c.title.as_deref(), Some("Test title"));
    // Effective values: the run's own, else the paragraph defaults' (b="0", i="0", sz 18.62).
    let want = vec![
        TitleRun { text: "Test ".into(), bold: Some(false), italic: Some(false), size: Some(18.62), new_paragraph: false },
        TitleRun { text: "title".into(), bold: Some(true), italic: Some(false), size: Some(18.62), new_paragraph: false },
    ];
    assert_eq!(c.title_runs, want);
}

#[test]
fn a_second_paragraph_at_its_own_size_is_a_new_line() {
    let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr lang="en-US" sz="1400" dirty="0"/><a:t>Average scores</a:t></a:r><a:r><a:rPr lang="en-US" sz="1400" baseline="0" dirty="0"/><a:t> 1</a:t></a:r></a:p><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr lang="en-US" sz="1200" baseline="0" dirty="0"/><a:t>(relative)</a:t></a:r><a:endParaRPr lang="en-US" sz="1200" dirty="0"/></a:p></c:rich></c:tx><c:layout/></c:title>"#;
    let c = read_chart_xml(&chart(t)).unwrap();
    let want = vec![run("Average scores", None, Some(14.0), false), run(" 1", None, Some(14.0), false), run("(relative)", None, Some(12.0), true)];
    assert_eq!(c.title_runs, want);
}

#[test]
fn runs_that_differ_only_in_language_or_baseline_leave_the_title_plain() {
    let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr lang="en-US" baseline="0" dirty="0"/><a:t>BAR</a:t></a:r><a:r><a:rPr lang="de-DE" err="1"/><a:t> Chart</a:t></a:r></a:p></c:rich></c:tx></c:title>"#;
    let c = read_chart_xml(&chart(t)).unwrap();
    assert_eq!(c.title.as_deref(), Some("BAR Chart"));
    assert!(c.title_runs.is_empty(), "{:?}", c.title_runs);
}

#[test]
fn a_one_run_title_leaves_the_runs_empty() {
    let t =
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang="en-US" b="1" sz="2000"/><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx></c:title>"#;
    let c = read_chart_xml(&chart(t)).unwrap();
    assert!(c.title_runs.is_empty());
    assert_eq!((c.title_bold, c.title_size), (Some(true), Some(20.0)));
}

#[test]
fn the_runs_survive_a_write_and_read_back() {
    let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1862" b="0" i="0"/></a:pPr><a:r><a:rPr lang="en-US"/><a:t>Test </a:t></a:r><a:r><a:rPr lang="en-US" b="1"/><a:t>title</a:t></a:r></a:p><a:p><a:r><a:rPr lang="en-US" sz="1200" i="1"/><a:t>small</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
    let c = read_chart_xml(&chart(t)).unwrap();
    assert_eq!(c.title_runs.len(), 3);
    let xml = crate::write::chart::chart_xml(&c).0;
    let back = read_chart_xml(&xml).unwrap();
    assert_eq!(back.title_runs, c.title_runs);
}
