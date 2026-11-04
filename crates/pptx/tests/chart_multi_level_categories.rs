//! Multi-level category axes (`c:multiLvlStrRef`, ECMA-376 Part 1 §21.2.2.102; cache §21.2.2.101,
//! levels §21.2.2.94): every level is read into the chart (leaves in `categories`, outer levels in
//! `category_levels`, innermost first, blank = continues the label before it) and written back
//! when the chart is rebuilt; `c:noMultiLvlLbl` (§21.2.2.118) round-trips.
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};
use quick_xml::Reader;
use quick_xml::events::Event;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

fn chart_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

fn with_chart_part(xml: &str) -> Presentation {
    let bytes = deckcraft_pptx::export(&chart_deck()).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut replaced = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") && !name.contains("_rels") {
            data = xml.as_bytes().to_vec();
            replaced = true;
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    assert!(replaced, "the exported deck has a chart part");
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn chart(p: &Presentation) -> &Chart {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("chart")
}

const LEAVES: [&str; 8] = ["SF", "LA", "NY", "Albany", "London", "Surrey", "Glasgow", "Edinburgh"];

fn lvl(points: &[(usize, &str)]) -> String {
    let pts: String = points.iter().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!("<c:lvl>{pts}</c:lvl>")
}

fn cat() -> String {
    let leaves: Vec<(usize, &str)> = LEAVES.iter().copied().enumerate().collect();
    format!(
        r#"<c:cat><c:multiLvlStrRef><c:f>Sheet1!$A$2:$C$9</c:f><c:multiLvlStrCache><c:ptCount val="8"/>{}{}{}</c:multiLvlStrCache></c:multiLvlStrRef></c:cat>"#,
        lvl(&leaves),
        lvl(&[(0, "CA"), (2, "NY"), (4, "GB"), (6, "Scotland")]),
        lvl(&[(0, "US"), (4, "UK")]),
    )
}

fn xml(no_multi: Option<&str>) -> String {
    let vals: String = (0..8).map(|i| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, i + 1)).collect();
    let nml = no_multi.map(|v| format!(r#"<c:noMultiLvlLbl val="{v}"/>"#)).unwrap_or_default();
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/>{cat}<c:val><c:numLit><c:ptCount val="8"/>{vals}</c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/>{nml}</c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#,
        cat = cat()
    )
}

/// Edits the chart (so the writer rebuilds its XML), saves, and returns the saved chart part's XML
/// and the reopened deck.
fn save_edited(mut p: Presentation) -> (String, Presentation) {
    if let ShapeKind::Chart(c) = &mut Arc::make_mut(&mut p.slides[0]).shapes[0].kind {
        c.title = Some("Edited".into());
    }
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).expect("zip");
    let mut charts = String::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            entry.read_to_string(&mut charts).expect("read");
        }
    }
    (charts, deckcraft_pptx::import(&bytes).expect("reimport"))
}

/// What the first series' `c:cat` holds in saved chart XML: (ref kind, cache ptCount, the pt idx
/// sets of each `c:lvl` in file order), and the category axis's `c:noMultiLvlLbl` value.
#[derive(Debug, Default)]
struct SavedCat {
    kind: Option<String>,
    pt_count: Option<String>,
    levels: Vec<Vec<usize>>,
    no_multi: Option<String>,
}

fn saved_cat(xml: &str) -> SavedCat {
    let mut r = Reader::from_str(xml);
    let mut out = SavedCat::default();
    let mut stack: Vec<String> = vec![];
    let mut cats_seen = 0;
    loop {
        let ev = r.read_event().expect("xml");
        let (start, empty) = match &ev {
            Event::Start(e) => (Some(e.clone()), false),
            Event::Empty(e) => (Some(e.clone()), true),
            Event::End(_) => {
                stack.pop();
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        let Some(e) = start else { continue };
        let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
        let val = || {
            e.attributes()
                .flatten()
                .find(|a| a.key.local_name().as_ref() == b"val" || a.key.local_name().as_ref() == b"idx")
                .map(|a| String::from_utf8_lossy(&a.value).into_owned())
        };
        let parent = stack.last().map(String::as_str);
        if name == "cat" {
            cats_seen += 1;
        }
        let first_cat = cats_seen == 1 && stack.iter().any(|s| s == "cat");
        if first_cat && parent == Some("cat") {
            out.kind = Some(name.clone());
        }
        if first_cat && name == "ptCount" && parent.is_some_and(|p| p.ends_with("Cache")) {
            out.pt_count = val();
        }
        if first_cat && name == "lvl" {
            out.levels.push(vec![]);
        }
        if first_cat
            && name == "pt"
            && parent == Some("lvl")
            && let (Some(l), Some(i)) = (out.levels.last_mut(), val().and_then(|v| v.parse().ok()))
        {
            l.push(i);
        }
        if name == "noMultiLvlLbl" && parent == Some("catAx") {
            out.no_multi = val();
        }
        if !empty {
            stack.push(name);
        }
    }
    out
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(ToString::to_string).collect()
}

#[test]
fn every_level_is_read() {
    let p = with_chart_part(&xml(None));
    let c = chart(&p);
    assert_eq!(c.categories, s(&LEAVES), "leaf level");
    assert_eq!(
        c.category_levels,
        vec![s(&["CA", "", "NY", "", "GB", "", "Scotland", ""]), s(&["US", "", "", "", "UK", "", "", ""])],
        "outer levels, innermost first, blank = continues"
    );
}

#[test]
fn every_level_is_saved_when_the_chart_is_rebuilt() {
    let (saved, back) = save_edited(with_chart_part(&xml(None)));
    let cat = saved_cat(&saved);
    assert_eq!(cat.kind.as_deref(), Some("multiLvlStrRef"), "c:cat kind: {saved}");
    assert_eq!(cat.pt_count.as_deref(), Some("8"));
    assert_eq!(cat.levels, vec![(0..8).collect::<Vec<_>>(), vec![0, 2, 4, 6], vec![0, 4]], "c:lvl point indices, leaf first");
    let c = chart(&back);
    assert_eq!(c.categories, s(&LEAVES));
    assert_eq!(c.category_levels.len(), 2);
    assert_eq!(c.category_levels[1], s(&["US", "", "", "", "UK", "", "", ""]));
}

#[test]
fn no_multi_level_labels_round_trips() {
    let (saved, back) = save_edited(with_chart_part(&xml(Some("1"))));
    assert_eq!(saved_cat(&saved).no_multi.as_deref(), Some("1"), "c:noMultiLvlLbl kept");
    let (saved, _) = save_edited(back);
    assert_eq!(saved_cat(&saved).no_multi.as_deref(), Some("1"), "kept through a second save");
}

#[test]
fn single_level_categories_are_not_written_multi_level() {
    let (saved, back) = save_edited(chart_deck());
    let cat = saved_cat(&saved);
    assert_ne!(cat.kind.as_deref(), Some("multiLvlStrRef"), "a one-level chart keeps a plain category reference");
    assert!(chart(&back).category_levels.is_empty());
}
