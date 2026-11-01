//! Custom geometry text rectangle and connection sites in the model: read as fractions of the shape
//! box, resolved by connectors, and missing from older native files.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{CustomSite, Geom, LayoutType, Presentation, ShapeKind, defaults};

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn with_shapes(extra: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(deck())).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if e.name() == "ppt/slides/slide1.xml" {
            d = String::from_utf8(d).expect("utf8").replacen("</p:spTree>", &format!("{extra}</p:spTree>"), 1).into_bytes();
        }
        out.start_file(e.name(), zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn freeform(with_extras: bool) -> String {
    let extras = if with_extras {
        r#"<a:cxnLst><a:cxn ang="16200000"><a:pos x="hc" y="t"/></a:cxn><a:cxn ang="0"><a:pos x="r" y="vc"/></a:cxn><a:cxn ang="5400000"><a:pos x="q" y="b"/></a:cxn></a:cxnLst><a:rect l="q" t="t" r="r" b="b"/>"#
    } else {
        ""
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="10" name="Freeform 9"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="1000000" y="1000000"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst><a:gd name="q" fmla="*/ w 1 4"/></a:gdLst><a:ahLst/>{extras}<a:pathLst><a:path w="2000000" h="1000000"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="2000000" y="0"/></a:lnTo><a:lnTo><a:pt x="2000000" y="1000000"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom></p:spPr></p:sp>"#
    )
}

const CONNECTOR: &str = r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="11" name="Straight Connector 10"/><p:cNvCxnSpPr><a:stCxn id="10" idx="2"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="1500000" y="2000000"/><a:ext cx="1000000" cy="1000000"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom></p:spPr></p:cxnSp>"#;

fn custom(p: &Presentation) -> (Option<[f64; 4]>, Vec<CustomSite>) {
    let sh = p.slides[0].shapes.iter().find(|s| s.name == "Freeform 9").expect("freeform");
    match &sh.geom {
        Geom::Custom { text_rect, sites, .. } => (*text_rect, sites.clone()),
        g => panic!("{g:?}"),
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn reads_sites_and_text_rect_as_fractions() {
    let p = deckcraft_pptx::import(&with_shapes(&freeform(true))).expect("import");
    let (rect, sites) = custom(&p);
    let r = rect.expect("text rect");
    assert!(r.iter().zip([0.25, 0.0, 1.0, 1.0]).all(|(a, b)| close(*a, b)), "{r:?}");
    let want = [(0.5, 0.0, 270.0), (1.0, 0.5, 0.0), (0.25, 1.0, 90.0)];
    assert_eq!(sites.len(), 3);
    for (s, (x, y, a)) in sites.iter().zip(want) {
        assert!(close(s.x, x) && close(s.y, y) && close(s.ang, a), "{s:?}");
    }
    // Saving and reopening keeps the fractions.
    let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("reimport");
    let (rect2, sites2) = custom(&back);
    assert!(rect2.expect("rect").iter().zip(r).all(|(a, b)| close(*a, b)));
    assert_eq!(sites2.len(), 3);
    for (a, b) in sites2.iter().zip(&sites) {
        assert!(close(a.x, b.x) && close(a.y, b.y) && close(a.ang, b.ang), "{a:?} {b:?}");
    }
}

#[test]
fn without_rect_or_sites_text_uses_whole_box() {
    let p = deckcraft_pptx::import(&with_shapes(&freeform(false))).expect("import");
    assert_eq!(custom(&p), (None, vec![]));
}

#[test]
fn connector_resolves_to_the_freeform_site() {
    let mut p = deckcraft_pptx::import(&with_shapes(&format!("{}{CONNECTOR}", freeform(true)))).expect("import");
    let slide = Arc::make_mut(&mut p.slides[0]);
    let sh = slide.shapes.iter_mut().find(|s| s.name == "Freeform 9").expect("freeform");
    sh.xfrm = Some(deckcraft_geom::Xfrm::new(0.0, 0.0, 200.0, 100.0));
    let id = sh.id;
    let cxn = slide.shapes.iter().find(|s| s.name == "Straight Connector 10").expect("connector");
    assert!(matches!(cxn.kind, ShapeKind::Connector { start: Some((s, 2)), .. } if s == id), "{:?}", cxn.kind);
    let sel = deckcraft_engine::Selection::default();
    let sh = p.slides[0].shapes.iter().find(|s| s.id == id).expect("freeform");
    let sites = deckcraft_engine::connect::sites(&p, &sel, sh);
    let want = [(100.0, 0.0), (200.0, 50.0), (50.0, 100.0)];
    assert_eq!(sites.len(), 3, "{sites:?}");
    for (q, (x, y)) in sites.iter().zip(want) {
        assert!(close(q.x, x) && close(q.y, y), "{q:?}");
    }
    let mut doc = p.clone();
    deckcraft_engine::connect::reroute(&mut doc, &sel);
    let cxn = doc.slides[0].shapes.iter().find(|s| s.name == "Straight Connector 10").expect("connector");
    let (p0, _) = deckcraft_engine::connect::endpoints(&cxn.xfrm.expect("xfrm"));
    assert!(close(p0.x, 50.0) && close(p0.y, 100.0), "{p0:?}");
}

#[test]
fn old_native_geometry_without_the_fields_loads() {
    let g: Geom = serde_json::from_str(r#"{"kind":"custom","paths":[{"w":10,"h":10,"d":"M 0 0 L 10 10"}]}"#).expect("geom");
    let Geom::Custom { paths, text_rect, sites } = &g else { panic!("{g:?}") };
    assert_eq!((paths.len(), *text_rect, sites.len()), (1, None, 0));
    // Shapes without the fields don't write them either.
    let s = serde_json::to_string(&g).expect("json");
    assert!(!s.contains("textRect") && !s.contains("sites"), "{s}");
    let with = Geom::Custom { paths: paths.clone(), text_rect: Some([0.25, 0.0, 1.0, 1.0]), sites: vec![CustomSite { x: 0.5, y: 0.0, ang: 270.0 }] };
    let back: Geom = serde_json::from_str(&serde_json::to_string(&with).expect("json")).expect("geom");
    assert_eq!(back, with);
}
