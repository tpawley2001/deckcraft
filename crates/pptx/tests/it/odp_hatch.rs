//! OpenDocument (.odp): hatch fills (`draw:hatch`) open as pattern fills, so a pattern-filled shape
//! saved as .odp keeps its pattern and colours when it is opened again.

use deckcraft_geom::Xfrm;
use deckcraft_model::style::{ColorBase, PatternFill};
use deckcraft_model::{ColorRef, Fill, LayoutType, Rgba, Shape, ShapeId, defaults};

const PRESETS: &[&str] =
    &["horz", "narHorz", "dkHorz", "vert", "narVert", "dkVert", "upDiag", "ltUpDiag", "dnDiag", "ltDnDiag", "smGrid", "cross", "diagCross"];

fn round_trip(preset: &str) -> Option<Fill> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut rect =
        Shape { id, name: "Hatched".into(), xfrm: Some(Xfrm { x: 100.0, y: 100.0, w: 200.0, h: 100.0, ..Default::default() }), ..Default::default() };
    rect.fill = Some(Fill::Pattern(PatternFill {
        preset: preset.into(),
        fg: ColorRef::rgb(Rgba::rgb(0xc0, 0x00, 0x00)),
        bg: ColorRef::rgb(Rgba::rgb(0xff, 0xff, 0xcc)),
    }));
    slide.shapes.push(rect);
    p.slides.push(slide.into());
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let shape = back.slides.first()?.shapes.iter().find(|s| s.name == "Hatched" || s.fill.as_ref().is_some_and(|f| !matches!(f, Fill::None)))?;
    shape.fill.clone()
}

fn rgb(c: &ColorRef) -> Option<(u8, u8, u8)> {
    match c.base {
        ColorBase::Rgb { rgb } => Some((rgb.r, rgb.g, rgb.b)),
        _ => None,
    }
}

#[test]
fn pattern_fills_saved_as_odp_hatches_open_as_the_same_pattern() {
    let mut wrong = vec![];
    for &preset in PRESETS {
        match round_trip(preset) {
            Some(Fill::Pattern(pf)) => {
                if pf.preset != preset || rgb(&pf.fg) != Some((0xc0, 0, 0)) || rgb(&pf.bg) != Some((0xff, 0xff, 0xcc)) {
                    wrong.push(format!("{preset} -> {} fg {:?} bg {:?}", pf.preset, rgb(&pf.fg), rgb(&pf.bg)));
                }
            }
            other => wrong.push(format!("{preset} -> {other:?}")),
        }
    }
    assert!(wrong.is_empty(), "hatches that did not read back as their pattern:\n{}", wrong.join("\n"));
}
