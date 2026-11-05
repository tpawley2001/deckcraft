//! Synthetic guards for field metadata defaults and cache edits.
use deckcraft_model::{LayoutType, Paragraph, Run, Shape, ShapeId, TextBody, defaults, text::RunKind};
use std::{
    io::{Cursor, Read},
    sync::Arc,
};

const ID: &str = "{abcdef01-2345-6789-abcd-0123456789ef}";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

fn field() -> Run {
    let mut run = Run::new("cached");
    run.kind = RunKind::Field { field: "datetime1".into() };
    run.field_id = Some(ID.into());
    run.field_ppr = Some(format!(r#"<a:pPr xmlns:a="{A}" algn="r"><a:tabLst><a:tab pos="25400" algn="l"/></a:tabLst></a:pPr>"#));
    run
}

fn package(run: Run) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    slide.shapes.push(Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        text: Some(TextBody { paragraphs: vec![Paragraph { runs: vec![run], ..Default::default() }], ..Default::default() }),
        ..Default::default()
    });
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn imported_run(bytes: &[u8]) -> Run {
    let p = deckcraft_pptx::import(bytes).expect("import");
    p.slides[0].shapes[0].text.as_ref().expect("text").paragraphs[0].runs[0].clone()
}

#[test]
fn missing_and_invalid_ids_use_stable_fallback() {
    for id in [None, Some(""), Some("not-a-guid"), Some("{abcdef01-2345-6789-abcd-0123456789ez}"), Some("abcdef01-2345-6789-abcd-0123456789ef")] {
        let mut run = field();
        run.field_id = id.map(str::to_owned);
        let bytes = package(run);
        let first = imported_run(&bytes);
        let generated = first.field_id.as_ref().expect("generated id");
        assert_eq!(generated.len(), 38);
        assert_ne!(generated, ID);
        assert_eq!(first.field_id, imported_run(&package(first.clone())).field_id);
        assert_eq!(
            bytes,
            package({
                let mut r = field();
                r.field_id = id.map(str::to_owned);
                r
            })
        );
    }
}

#[test]
fn editing_cached_text_keeps_identity_and_local_properties() {
    let bytes = package(field());
    let mut p = deckcraft_pptx::import(&bytes).expect("import");
    let run = &mut Arc::make_mut(&mut p.slides[0]).shapes[0].text.as_mut().expect("text").paragraphs[0].runs[0];
    let original_ppr = run.field_ppr.clone();
    run.text = "edited & cached".into();
    let p: deckcraft_model::Presentation = serde_json::from_slice(&serde_json::to_vec(&p).expect("encode")).expect("decode");
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let run = imported_run(&bytes);
    assert_eq!(run.text, "edited & cached");
    assert_eq!(run.field_id.as_deref(), Some(ID));
    assert_eq!(run.field_ppr, original_ppr);
    assert_eq!(run.kind, RunKind::Field { field: "datetime1".into() });
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut xml = String::new();
    zip.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut xml).expect("xml");
    let fld = xml.split("<a:fld").nth(1).expect("field").split("</a:fld>").next().expect("end");
    assert!(fld.find("</a:rPr>").or_else(|| fld.find("<a:rPr/>")).expect("rPr") < fld.find("<a:pPr").expect("pPr"));
    assert!(fld.find("</a:pPr>").expect("pPr end") < fld.find("<a:t>").expect("text"));
}

#[test]
fn relationship_bearing_field_properties_are_omitted() {
    let mut run = field();
    run.field_ppr = Some(format!(
        r#"<a:pPr xmlns:a="{A}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><a:buBlip><a:blip r:embed="rId9"/></a:buBlip></a:pPr>"#
    ));
    let run = imported_run(&package(run));
    assert!(run.field_ppr.is_none());
    assert_eq!(run.field_id.as_deref(), Some(ID));
}

#[test]
fn old_native_fields_default_metadata_to_none() {
    let run: Run = serde_json::from_str(r#"{"text":"7","kind":{"kind":"field","field":"slidenum"}}"#).expect("old run");
    assert!(run.field_id.is_none());
    assert!(run.field_ppr.is_none());
    assert_eq!(run.content(), "7");
}
